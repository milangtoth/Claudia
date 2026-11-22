//! A running daemon picks up config.json changes without a restart.

use claudia_core::EngineConfig;
use claudia_protocol::{HookKind, HookRequest};
use claudiad::server::{Options, Server, Stop};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn send_hook(port: u16) {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let req = HookRequest {
        token: TOKEN.into(),
        kind: HookKind::Hook,
        payload: serde_json::json!({ "hook_event_name": "UserPromptSubmit", "session_id": "s", "cwd": "/tmp/p" }),
    };
    writeln!(s, "{}", serde_json::to_string(&req).unwrap()).unwrap();
    let _ = std::io::Read::read_to_string(&mut s, &mut String::new());
}

async fn eventually(what: &str, f: impl Fn() -> bool) {
    for _ in 0..40 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for {what}");
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn reloads_logging_and_stops_on_port_change() {
    let dir = std::env::temp_dir().join(format!("claudia-reload-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config.json");
    let log = dir.join("events.jsonl");
    let _ = std::fs::remove_file(&log);
    write(&cfg, "{}");

    let srv = Server::bind(Options {
        ws_port: 0,
        hook_port: 0,
        token: TOKEN.into(),
        engine: EngineConfig::default(),
        event_log: None,
        watch_config: Some(cfg.clone()),
        event_log_path: Some(log.clone()),
        force_log: false,
        claude_json: None,
        usage_from_claude_code: false,
    })
    .await
    .unwrap();
    let (ws, hook) = (srv.ws_addr.port(), srv.hook_addr.port());
    let run = tokio::spawn(srv.run());

    // Logging off: nothing written.
    tokio::task::spawn_blocking(move || send_hook(hook)).await.unwrap();
    assert!(!log.exists());

    // Turn logging on (same ports): the next hook is logged.
    write(&cfg, &format!(r#"{{"ws_port":{ws},"hook_port":{hook},"log_events":true}}"#));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    tokio::task::spawn_blocking(move || send_hook(hook)).await.unwrap();
    eventually("event log", || std::fs::read_to_string(&log).is_ok_and(|s| s.contains("UserPromptSubmit"))).await;

    // An invalid file is ignored, not fatal.
    write(&cfg, "{ nope");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!run.is_finished());

    // A port change stops the server so it can start on the new port.
    write(&cfg, &format!(r#"{{"ws_port":{ws},"hook_port":{}}}"#, hook.wrapping_add(1).max(1)));
    let stop = tokio::time::timeout(Duration::from_secs(5), run).await.expect("server did not stop");
    assert_eq!(stop.unwrap().unwrap(), Stop::PortsChanged);
    std::fs::remove_dir_all(&dir).unwrap();
}
