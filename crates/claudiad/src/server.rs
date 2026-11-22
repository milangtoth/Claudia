//! The daemon: hook listener (line JSON over loopback TCP) + WebSocket hub.

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use claudia_core::{AnswerError, Engine, EngineConfig};
use claudia_protocol::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, oneshot};

pub struct Options {
    pub ws_port: u16,
    pub hook_port: u16,
    pub token: String,
    pub engine: EngineConfig,
    /// Append raw hook payloads here (debug).
    pub event_log: Option<std::path::PathBuf>,
    /// Re-read this config file when it changes: logging and interception
    /// apply live; a port change stops the daemon so it restarts on the new
    /// ports (the app relaunches it).
    pub watch_config: Option<std::path::PathBuf>,
    /// Where events go when `log_events` is turned on by a reload.
    pub event_log_path: Option<std::path::PathBuf>,
    /// Keep logging regardless of config (CLAUDIA_LOG_EVENTS).
    pub force_log: bool,
    /// Claude Code's ~/.claude.json, read for its usage cache when it
    /// changes. `None` turns this off.
    pub claude_json: Option<std::path::PathBuf>,
    /// Start with that reading on (config `usage_from_claude_code`).
    pub usage_from_claude_code: bool,
}

/// Why [`Server::run`] returned.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// The configured ports changed; start again to listen on them.
    PortsChanged,
    /// A frontend asked the daemon to stop.
    Requested,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

struct Shared {
    engine: Mutex<Engine>,
    waiters: Mutex<HashMap<PromptId, oneshot::Sender<Option<Value>>>>,
    tx: broadcast::Sender<String>,
    frontends: AtomicUsize,
    token: String,
    log: Mutex<Option<std::fs::File>>,
    stop: Mutex<Option<oneshot::Sender<Stop>>>,
}

impl Shared {
    /// Hand waiting prompts back to Claude, then stop the server.
    fn stop(&self, why: Stop) {
        self.release_all();
        if let Some(tx) = self.stop.lock().unwrap().take() {
            let _ = tx.send(why);
        }
    }
}

impl Shared {
    fn send(&self, msg: &ServerMsg) {
        if let Ok(s) = serde_json::to_string(msg) {
            let _ = self.tx.send(s);
        }
    }

    fn state_msg(&self) -> ServerMsg {
        ServerMsg::State(self.engine.lock().unwrap().snapshot())
    }

    fn publish(&self) {
        self.send(&self.state_msg());
    }

    /// Complete a waiting hook. `None` = no opinion (Claude asks as usual).
    fn finish(&self, id: PromptId, output: Option<Value>, by: &str) {
        if let Some(tx) = self.waiters.lock().unwrap().remove(&id) {
            let _ = tx.send(output);
        }
        self.send(&ServerMsg::Resolved { id, by: by.into() });
    }

    fn release_all(&self) {
        let ids = {
            let mut e = self.engine.lock().unwrap();
            let ids = e.pending_ids();
            for id in &ids {
                e.remove_prompt(*id);
            }
            ids
        };
        for id in ids {
            self.finish(id, None, "released");
        }
    }

    fn token_ok(&self, given: &str) -> bool {
        // constant-time compare
        let a = self.token.as_bytes();
        let b = given.as_bytes();
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }
}

pub struct Server {
    pub ws_addr: SocketAddr,
    pub hook_addr: SocketAddr,
    ws: TcpListener,
    hook: TcpListener,
    shared: Arc<Shared>,
    watch: Option<Watch>,
    claude_cache: Option<ClaudeCache>,
}

/// Follows Claude Code's ~/.claude.json for its usage cache.
struct ClaudeCache {
    path: std::path::PathBuf,
    mtime: Option<SystemTime>,
    enabled: bool,
}

impl ClaudeCache {
    /// Read the file if it changed (or reading was just turned on). Returns
    /// true if the usage changed.
    fn check(&mut self, s: &Shared, enabled: bool) -> bool {
        if enabled != self.enabled {
            self.enabled = enabled;
            self.mtime = None;
            if !enabled {
                return s.engine.lock().unwrap().clear_usage_source("claude_code");
            }
        }
        if !self.enabled {
            return false;
        }
        let now = modified(&self.path);
        if now.is_none() || now == self.mtime {
            return false;
        }
        self.mtime = now;
        // The file also holds Claude Code's other state; only the usage
        // cache is looked at. A half-written file just waits for the next.
        let Ok(text) = std::fs::read_to_string(&self.path) else { return false };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return false };
        s.engine.lock().unwrap().update_usage_from_claude_code(&v, now_ms())
    }
}

struct Watch {
    path: std::path::PathBuf,
    mtime: Option<SystemTime>,
    log_path: Option<std::path::PathBuf>,
    force_log: bool,
    /// Latest `usage_from_claude_code` from the config.
    claude_cache_on: bool,
}

fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Watch {
    /// Apply a changed config. Returns true when the ports changed.
    fn check(&mut self, s: &Shared, ws_port: u16, hook_port: u16) -> bool {
        let now = modified(&self.path);
        if now == self.mtime {
            return false;
        }
        self.mtime = now;
        let cfg = match crate::paths::read_config(&self.path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("claudiad: ignoring config change: {e}");
                return false;
            }
        };
        if cfg.ws_port() != ws_port || cfg.hook_port() != hook_port {
            eprintln!("claudiad: ports changed, restarting");
            return true;
        }
        s.engine.lock().unwrap().config.intercept_pretooluse_prompts = cfg.intercept_pretooluse_prompts;
        self.claude_cache_on = cfg.usage_from_claude_code();
        let want_log = cfg.log_events || self.force_log;
        let mut log = s.log.lock().unwrap();
        match (want_log, log.is_some(), &self.log_path) {
            (true, false, Some(p)) => match crate::paths::create_private_file(p) {
                Ok(f) => *log = Some(f),
                Err(e) => eprintln!("claudiad: cannot open event log: {e}"),
            },
            (false, true, _) => *log = None,
            _ => {}
        }
        eprintln!("claudiad: config reloaded");
        false
    }
}

impl Server {
    pub async fn bind(opts: Options) -> std::io::Result<Server> {
        let ws = TcpListener::bind(("127.0.0.1", opts.ws_port)).await?;
        let hook = TcpListener::bind(("127.0.0.1", opts.hook_port)).await?;
        let log = match &opts.event_log {
            Some(p) => Some(crate::paths::create_private_file(p)?),
            None => None,
        };
        let (tx, _) = broadcast::channel(256);
        Ok(Server {
            ws_addr: ws.local_addr()?,
            hook_addr: hook.local_addr()?,
            ws,
            hook,
            shared: Arc::new(Shared {
                engine: Mutex::new(Engine::new(opts.engine)),
                waiters: Mutex::new(HashMap::new()),
                tx,
                frontends: AtomicUsize::new(0),
                token: opts.token,
                log: Mutex::new(log),
                stop: Mutex::new(None),
            }),
            watch: opts.watch_config.map(|path| Watch {
                mtime: modified(&path),
                path,
                log_path: opts.event_log_path,
                force_log: opts.force_log,
                claude_cache_on: opts.usage_from_claude_code,
            }),
            claude_cache: opts.claude_json.map(|path| ClaudeCache {
                path,
                mtime: None,
                enabled: opts.usage_from_claude_code,
            }),
        })
    }

    pub async fn run(self) -> std::io::Result<Stop> {
        let shared = self.shared.clone();
        let (stop_tx, stop_rx) = oneshot::channel::<Stop>();
        *shared.stop.lock().unwrap() = Some(stop_tx);

        // Clock: sleep / stale transitions, config reload.
        let s = shared.clone();
        let mut watch = self.watch;
        let mut claude_cache = self.claude_cache;
        let (ws_port, hook_port) = (self.ws_addr.port(), self.hook_addr.port());
        tokio::spawn(async move {
            let mut iv = tokio::time::interval(Duration::from_secs(1));
            loop {
                iv.tick().await;
                if watch.as_mut().is_some_and(|w| w.check(&s, ws_port, hook_port)) {
                    s.stop(Stop::PortsChanged);
                    return;
                }
                let mut changed = s.engine.lock().unwrap().tick(now_ms());
                if let Some(c) = claude_cache.as_mut() {
                    let on = watch.as_ref().map_or(c.enabled, |w| w.claude_cache_on);
                    changed |= c.check(&s, on);
                }
                if changed {
                    s.publish();
                }
            }
        });

        // Hook listener.
        let s = shared.clone();
        let hook = self.hook;
        tokio::spawn(async move {
            loop {
                if let Ok((stream, _)) = hook.accept().await {
                    let s = s.clone();
                    tokio::spawn(async move { handle_hook(s, stream).await });
                }
            }
        });

        let app = Router::new()
            .route("/health", get(health))
            .route("/ws", get(ws_upgrade))
            .with_state(shared);
        // Not a graceful shutdown: open WebSockets would hold it forever.
        // The caller exits right after, closing every connection.
        tokio::select! {
            r = axum::serve(self.ws, app) => r.map(|_| Stop::PortsChanged),
            stop = stop_rx => match stop {
                Ok(why) => Ok(why),
                // The sender lives in `shared` until a stop is sent.
                Err(_) => std::future::pending().await,
            },
        }
    }
}

async fn health() -> Json<Value> {
    Json(json!({ "ok": true, "app": "claudiad", "protocol": PROTOCOL_VERSION, "version": env!("CARGO_PKG_VERSION") }))
}

async fn handle_hook(s: Arc<Shared>, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let (r, mut w) = stream.into_split();
    let mut reader = BufReader::new(r);
    let mut line = String::new();
    match tokio::time::timeout(Duration::from_secs(5), reader.read_line(&mut line)).await {
        Ok(Ok(n)) if n > 0 => {}
        _ => return,
    }
    let Ok(req) = serde_json::from_str::<HookRequest>(&line) else { return };
    if !s.token_ok(&req.token) {
        return;
    }
    if req.kind == HookKind::Statusline {
        // Fire-and-forget: the shim doesn't wait for a reply.
        let changed = s.engine.lock().unwrap().update_usage(&req.payload, now_ms());
        if changed {
            s.publish();
        }
        return;
    }
    if let Some(f) = s.log.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{}", json!({ "at_ms": now_ms(), "payload": req.payload }));
    }

    let can_hold = s.frontends.load(Ordering::SeqCst) > 0;
    let (outcome, waiter) = {
        let mut e = s.engine.lock().unwrap();
        let outcome = e.handle_hook(&req.payload, now_ms(), can_hold);
        // Register the waiter while still holding the engine lock so an
        // answer can never arrive before we are listening for it.
        let waiter = outcome.hold.map(|id| {
            let (tx, rx) = oneshot::channel();
            s.waiters.lock().unwrap().insert(id, tx);
            (id, rx)
        });
        (outcome, waiter)
    };
    for id in &outcome.resolved_elsewhere {
        s.finish(*id, None, "elsewhere");
    }
    s.publish();

    let output = match waiter {
        None => None,
        Some((id, rx)) => {
            let mut probe = [0u8; 64];
            tokio::select! {
                res = rx => res.ok().flatten(),
                // Any read completion (EOF or stray bytes) means the shim
                // went away: Claude timed out or the user answered in-app.
                _ = reader.read(&mut probe) => {
                    let existed = s.engine.lock().unwrap().remove_prompt(id);
                    s.waiters.lock().unwrap().remove(&id);
                    if existed {
                        s.send(&ServerMsg::Resolved { id, by: "elsewhere".into() });
                        s.publish();
                    }
                    return;
                }
            }
        }
    };
    let mut reply = serde_json::to_string(&HookReply { output }).unwrap_or_else(|_| "{}".into());
    reply.push('\n');
    let _ = w.write_all(reply.as_bytes()).await;
    let _ = w.shutdown().await;
}

async fn ws_upgrade(
    State(s): State<Arc<Shared>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    ws: WebSocketUpgrade,
) -> Response {
    let bearer = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let given = bearer.or_else(|| q.get("token").cloned()).unwrap_or_default();
    if !s.token_ok(&given) {
        return (StatusCode::UNAUTHORIZED, "bad token").into_response();
    }
    ws.on_upgrade(move |socket| frontend(s, socket))
}

async fn frontend(s: Arc<Shared>, socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = s.tx.subscribe();
    s.frontends.fetch_add(1, Ordering::SeqCst);

    let first = serde_json::to_string(&s.state_msg()).unwrap_or_default();
    if sink.send(Message::Text(first.into())).await.is_err() {
        s.frontends.fetch_sub(1, Ordering::SeqCst);
        return;
    }

    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        loop {
            let msg = tokio::select! {
                m = rx.recv() => match m {
                    Ok(m) => m,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                m = direct_rx.recv() => match m { Some(m) => m, None => break },
            };
            if sink.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = stream.next().await {
        let text = match msg {
            Message::Text(t) => t.to_string(),
            Message::Close(_) => break,
            _ => continue,
        };
        let reply_err = |m: String| {
            let _ = direct_tx.send(serde_json::to_string(&ServerMsg::Error { message: m }).unwrap_or_default());
        };
        let Ok(cmd) = serde_json::from_str::<ClientMsg>(&text) else {
            reply_err(format!("unrecognised message: {text}"));
            continue;
        };
        match cmd {
            ClientMsg::Hello { .. } => {}
            ClientMsg::Answer { id, answer } => {
                let res = s.engine.lock().unwrap().answer(id, &answer);
                match res {
                    Ok(out) => {
                        s.finish(id, Some(out), "pet");
                        s.publish();
                    }
                    Err(AnswerError::UnknownPrompt) => reply_err(format!("prompt {id} is no longer pending")),
                    Err(AnswerError::Invalid(m)) => reply_err(m),
                }
            }
            ClientMsg::Release { id } => {
                if s.engine.lock().unwrap().remove_prompt(id) {
                    s.finish(id, None, "released");
                    s.publish();
                }
            }
            ClientMsg::Dismiss { session_id } => {
                s.engine.lock().unwrap().dismiss(&session_id, now_ms());
                s.publish();
            }
            ClientMsg::SetDnd { on } => {
                s.engine.lock().unwrap().set_dnd(on);
                s.publish();
            }
            ClientMsg::Shutdown => {
                eprintln!("claudiad: stopping (asked by a frontend)");
                s.stop(Stop::Requested);
            }
        }
    }

    writer.abort();
    // Last pet gone: hand every waiting prompt back to Claude's own UI.
    if s.frontends.fetch_sub(1, Ordering::SeqCst) == 1 {
        s.release_all();
        s.publish();
    }
}
