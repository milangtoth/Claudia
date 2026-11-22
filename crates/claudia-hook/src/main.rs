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

fn may_block(payload: &Value) -> bool {
    let event = payload.get("hook_event_name").and_then(Value::as_str).unwrap_or("");
    let tool = payload.get("tool_name").and_then(Value::as_str).unwrap_or("");
    event == "PermissionRequest" || (event == "PreToolUse" && matches!(tool, "AskUserQuestion" | "ExitPlanMode"))
}

fn run() -> Option<String> {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).ok()?;
    let payload: Value = serde_json::from_str(&input).ok()?;
    let token = std::fs::read_to_string(claudia_dir()?.join("token")).ok()?.trim().to_string();
    let port = std::env::var("CLAUDIA_HOOK_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_HOOK_PORT);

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
