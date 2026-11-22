//! `claudia-hook --statusline`: forwards usage to the daemon and passes the
//! user's own statusline through untouched.

use claudia_core::EngineConfig;
use claudiad::server::{Options, Server};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

const TOKEN: &str = "fedcba9876543210fedcba9876543210fedcba9876543210";

fn home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("claudia-sl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("token"), TOKEN).unwrap();
    dir
}

/// Run `claudia-hook --statusline`; returns (stdout, exit code, elapsed).
fn statusline(home: &Path, port: u16, input: &str) -> (String, i32, Duration) {
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_claudia-hook"))
        .arg("--statusline")
        .env("CLAUDIA_HOME", home)
        .env("CLAUDIA_HOOK_PORT", port.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (String::from_utf8(out.stdout).unwrap(), out.status.code().unwrap_or(-1), start.elapsed())
}

fn input() -> String {
    json!({"model":{"display_name":"Opus"},"rate_limits":{
        "five_hour":{"used_percentage":41.6,"resets_at":4_000_000_000u64},
        "seven_day":{"used_percentage":13,"resets_at":4_100_000_000u64}}})
    .to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn statusline_forwards_usage_and_passes_through() {
    let srv = Server::bind(Options {
        ws_port: 0,
        hook_port: 0,
        token: TOKEN.into(),
        engine: EngineConfig::default(),
        event_log: None,
        watch_config: None,
        event_log_path: None,
        force_log: false,
        claude_json: None,
        usage_from_claude_code: false,
    })
    .await
    .unwrap();
    let (ws_addr, port) = (srv.ws_addr, srv.hook_addr.port());
    tokio::spawn(srv.run());
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token={TOKEN}")).await.unwrap();
    ws.next().await.unwrap().unwrap(); // initial state

    // No statusline of the user's own: Claudia's usage line.
    let h = home("plain");
    let i = input();
    let (out, code, _) = tokio::task::spawn_blocking({
        let h = h.clone();
        move || statusline(&h, port, &i)
    })
    .await
    .unwrap();
    assert_eq!((out.trim(), code), ("Claudia · 5h 42% · 7d 13%", 0));

    // The daemon got the usage.
    let state = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("ws closed") };
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "state" && !v["usage"]["five_hour"].is_null() {
                return v;
            }
        }
    })
    .await
    .expect("no usage state");
    assert_eq!(state["usage"]["five_hour"]["used_percent"], 41.6);
    assert_eq!(state["usage"]["seven_day"]["resets_at"], 4_100_000_000u64);

    // The user's own command: same stdin, its output and exit code.
    let h2 = home("own");
    std::fs::write(
        h2.join("statusline.json"),
        json!({"original":{"type":"command","command":"printf 'mine:'; head -c 9; exit 3"}}).to_string(),
    )
    .unwrap();
    let i = input();
    let (out, code, _) = tokio::task::spawn_blocking({
        let h2 = h2.clone();
        move || statusline(&h2, port, &i)
    })
    .await
    .unwrap();
    assert_eq!((out.as_str(), code), ("mine:{\"model\":", 3));

    // Daemon down: the user's statusline still runs, without delay.
    let i = input();
    let (out, code, t) = tokio::task::spawn_blocking({
        let h2 = h2.clone();
        move || statusline(&h2, 1, &i)
    })
    .await
    .unwrap();
    assert_eq!((out.as_str(), code), ("mine:{\"model\":", 3));
    assert!(t < Duration::from_millis(500), "took {t:?}");

    // Not JSON at all: still passed through.
    let (out, _, _) = tokio::task::spawn_blocking({
        let h2 = h2.clone();
        move || statusline(&h2, port, "garbage in")
    })
    .await
    .unwrap();
    assert_eq!(out, "mine:garbage i");

    for d in [h, h2] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_usage_cache_is_followed() {
    let dir = home("cache");
    let cfg = dir.join("config.json");
    let claude_json = dir.join(".claude.json");
    std::fs::write(&cfg, "{}").unwrap();
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(
        &claude_json,
        json!({"projects": {}, "cachedUsageUtilization": {"fetchedAtMs": now_ms, "utilization": {
            "five_hour": {"utilization": 66, "resets_at": "2099-01-01T00:00:00+00:00"},
            "seven_day": {"utilization": 41, "resets_at": "2099-01-05T00:00:00Z"}}}})
        .to_string(),
    )
    .unwrap();

    let srv = Server::bind(Options {
        ws_port: 0,
        hook_port: 0,
        token: TOKEN.into(),
        engine: EngineConfig::default(),
        event_log: None,
        watch_config: Some(cfg.clone()),
        event_log_path: None,
        force_log: false,
        claude_json: Some(claude_json.clone()),
        usage_from_claude_code: true,
    })
    .await
    .unwrap();
    let ws_addr = srv.ws_addr;
    let (ws_port, hook_port) = (srv.ws_addr.port(), srv.hook_addr.port());
    tokio::spawn(srv.run());
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token={TOKEN}")).await.unwrap();

    let s = next_state(&mut ws, |v| v["usage"]["source"] == "claude_code").await;
    assert_eq!(s["usage"]["five_hour"]["used_percent"], 66.0);
    assert_eq!(s["usage"]["seven_day"]["used_percent"], 41.0);

    // Turned off in config: the cached numbers go away.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    std::fs::write(
        &cfg,
        json!({"ws_port": ws_port, "hook_port": hook_port, "usage_from_claude_code": false}).to_string(),
    )
    .unwrap();
    let s = next_state(&mut ws, |v| v["usage"]["five_hour"].is_null()).await;
    assert!(s["usage"]["source"].is_null());
    let _ = std::fs::remove_dir_all(dir);
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next_state(ws: &mut Ws, pred: impl Fn(&Value) -> bool) -> Value {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("ws closed") };
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "state" && pred(&v) {
                return v;
            }
        }
    })
    .await
    .expect("timed out waiting for state")
}
