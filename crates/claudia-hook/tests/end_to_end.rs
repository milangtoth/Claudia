//! Runs the real daemon in-process and the real `claudia-hook` binary,
//! with a fake pet frontend on the WebSocket.

use claudia_core::EngineConfig;
use claudiad::server::{Options, Server};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

fn home() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("claudia-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("token"), TOKEN).unwrap();
    dir
}

/// Run the shim with `payload` on stdin; returns (stdout, elapsed).
fn shim(port: u16, payload: &Value) -> (String, Duration) {
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_claudia-hook"))
        .env("CLAUDIA_HOME", home())
        .env("CLAUDIA_HOOK_PORT", port.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "shim must always exit 0");
    (String::from_utf8(out.stdout).unwrap(), start.elapsed())
}

fn perm(cmd: &str) -> Value {
    json!({"hook_event_name":"PermissionRequest","session_id":"e2e","cwd":"/tmp/proj",
           "tool_name":"Bash","tool_input":{"command":cmd}})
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

#[tokio::test(flavor = "multi_thread")]
async fn hook_round_trip() {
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
    let (ws_addr, hook_port) = (srv.ws_addr, srv.hook_addr.port());
    tokio::spawn(srv.run());

    // Daemon down (wrong port): instant pass-through.
    let (out, t) = tokio::task::spawn_blocking(|| shim(1, &perm("ls"))).await.unwrap();
    assert_eq!(out, "");
    assert!(t < Duration::from_secs(2), "{t:?}");

    // No frontend connected: prompt passes straight through.
    let (out, _) = tokio::task::spawn_blocking(move || shim(hook_port, &perm("ls"))).await.unwrap();
    assert_eq!(out, "");

    // Bad token is rejected.
    let bad = tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token=nope")).await;
    assert!(bad.is_err());

    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{ws_addr}/ws?token={TOKEN}")).await.unwrap();
    next_state(&mut ws, |_| true).await;

    // Observer events return immediately with no output.
    let obs = json!({"hook_event_name":"PreToolUse","session_id":"e2e","cwd":"/tmp/proj",
                     "tool_name":"Read","tool_input":{"file_path":"/tmp/proj/a.rs"}});
    let (out, _) = tokio::task::spawn_blocking(move || shim(hook_port, &obs)).await.unwrap();
    assert_eq!(out, "");
    let st = next_state(&mut ws, |v| v["headline"] == "Reading a.rs · proj").await;
    assert_eq!(st["mood"], "working");

    // Permission: held until the pet answers.
    let pending = tokio::task::spawn_blocking(move || shim(hook_port, &perm("cargo build")));
    let st = next_state(&mut ws, |v| !v["prompts"].as_array().unwrap().is_empty()).await;
    assert_eq!(st["mood"], "needs_input");
    let p = &st["prompts"][0];
    assert_eq!(p["kind"], "permission");
    assert_eq!(p["body"], "cargo build");
    let id = p["id"].as_u64().unwrap();
    ws.send(Message::Text(
        json!({"type":"answer","id":id,"answer":{"kind":"permission","choice":"deny","message":"use make"}}).to_string().into(),
    ))
    .await
    .unwrap();
    let (out, _) = pending.await.unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PermissionRequest");
    assert_eq!(out["hookSpecificOutput"]["decision"]["behavior"], "deny");
    assert_eq!(out["hookSpecificOutput"]["decision"]["message"], "use make");

    // Release ("answer in Claude app") → shim exits with no output.
    let pending = tokio::task::spawn_blocking(move || shim(hook_port, &perm("make")));
    let st = next_state(&mut ws, |v| !v["prompts"].as_array().unwrap().is_empty()).await;
    let id = st["prompts"][0]["id"].as_u64().unwrap();
    ws.send(Message::Text(json!({"type":"release","id":id}).to_string().into())).await.unwrap();
    assert_eq!(pending.await.unwrap().0, "");

    // Hook killed by Claude (user answered in the app) → card disappears.
    let mut child = Command::new(env!("CARGO_BIN_EXE_claudia-hook"))
        .env("CLAUDIA_HOME", home())
        .env("CLAUDIA_HOOK_PORT", hook_port.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(perm("rm x").to_string().as_bytes()).unwrap();
    next_state(&mut ws, |v| !v["prompts"].as_array().unwrap().is_empty()).await;
    child.kill().unwrap();
    child.wait().unwrap();
    next_state(&mut ws, |v| v["prompts"].as_array().unwrap().is_empty()).await;

    // Frontend disconnect releases waiting prompts.
    let pending = tokio::task::spawn_blocking(move || shim(hook_port, &perm("sleep 1")));
    next_state(&mut ws, |v| !v["prompts"].as_array().unwrap().is_empty()).await;
    drop(ws);
    let (out, t) = pending.await.unwrap();
    assert_eq!(out, "");
    assert!(t < Duration::from_secs(5));
}
