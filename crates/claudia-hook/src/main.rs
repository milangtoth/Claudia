//! `claudia-hook` — the command Claude Code runs for every hook event.
//!
//! Reads the hook JSON from stdin, forwards it to `claudiad` over loopback
//! TCP and prints the daemon's decision (if any) on stdout.
//!
//! Golden rule: this program must never get in Claude's way. Any failure
//! (daemon not running, bad token, timeout) means "print nothing, exit 0",
//! which Claude Code treats as "no opinion".

use claudia_protocol::{HookReply, HookRequest, DEFAULT_HOOK_PORT};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

fn claudia_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("CLAUDIA_HOME") {
        return Some(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".claudia"))
}

/// Port of the daemon's hook listener: `CLAUDIA_HOOK_PORT` if set, else
/// `hook_port` from `<claudia dir>/config.json`, else the default. Any parse
/// problem falls back quietly — the shim must never get in Claude's way.
fn hook_port(env: Option<String>, config: Option<String>) -> u16 {
    if let Some(p) = env.and_then(|p| p.trim().parse().ok()) {
        return p;
    }
    config
        .and_then(|c| serde_json::from_str::<Value>(&c).ok())
        .and_then(|v| v.get("hook_port").and_then(Value::as_u64))
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
        .unwrap_or(DEFAULT_HOOK_PORT)
}

fn may_block(payload: &Value) -> bool {
    let event = payload.get("hook_event_name").and_then(Value::as_str).unwrap_or("");
    let tool = payload.get("tool_name").and_then(Value::as_str).unwrap_or("");
    event == "PermissionRequest" || (event == "PreToolUse" && matches!(tool, "AskUserQuestion" | "ExitPlanMode"))
}

fn run() -> Option<String> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let payload: Value = serde_json::from_str(&input).ok()?;
    let dir = claudia_dir()?;
    let token = std::fs::read_to_string(dir.join("token")).ok()?.trim().to_string();
    let port = hook_port(
        std::env::var("CLAUDIA_HOOK_PORT").ok(),
        std::fs::read_to_string(dir.join("config.json")).ok(),
    );

    let blocking = may_block(&payload);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    stream.set_nodelay(true).ok();
    stream.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    // Prompts wait for a human; everything else must be quick.
    stream.set_read_timeout(if blocking { None } else { Some(Duration::from_secs(2)) }).ok()?;

    let mut line = serde_json::to_string(&HookRequest { token, payload }).ok()?;
    line.push('\n');
    stream.write_all(line.as_bytes()).ok()?;
    // NB: do not shut down the write half — the daemon treats EOF as
    // "Claude cancelled this hook".

    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply).ok()?;
    let reply: HookReply = serde_json::from_str(&reply).ok()?;
    reply.output.map(|v| v.to_string())
}

fn main() {
    if let Some(out) = run() {
        let mut stdout = std::io::stdout();
        let _ = stdout.write_all(out.as_bytes());
        let _ = stdout.flush();
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_port_precedence() {
        let cfg = Some(r#"{ "hook_port": 50001, "log_events": false }"#.to_string());
        assert_eq!(hook_port(None, None), DEFAULT_HOOK_PORT);
        assert_eq!(hook_port(None, cfg.clone()), 50001);
        assert_eq!(hook_port(Some("50002".into()), cfg.clone()), 50002, "env wins");
        assert_eq!(hook_port(Some("nope".into()), cfg), 50001, "bad env falls back to config");
    }

    #[test]
    fn hook_port_ignores_bad_config() {
        for c in ["not json", "{}", r#"{"hook_port":"50001"}"#, r#"{"hook_port":70000}"#, r#"{"hook_port":0}"#] {
            assert_eq!(hook_port(None, Some(c.into())), DEFAULT_HOOK_PORT, "{c}");
        }
    }
}
