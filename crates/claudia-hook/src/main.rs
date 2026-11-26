//! `claudia-hook` — the command Claude Code runs for every hook event.
//!
//! Reads the hook JSON from stdin, forwards it to `claudiad` over loopback
//! TCP and prints the daemon's decision (if any) on stdout.
//!
//! Golden rule: this program must never get in Claude's way. Any failure
//! (daemon not running, bad token, timeout) means "print nothing, exit 0",
//! which Claude Code treats as "no opinion".
//!
//! `claudia-hook --statusline` is Claude Code's statusline command instead:
//! it hands the statusline input (with the plan usage) to the daemon without
//! waiting, then runs the user's own statusline command, saved by
//! `claudiad install-statusline`, with the same input, and passes its output
//! and exit code through unchanged.

use claudia_protocol::{HookKind, HookReply, HookRequest, DEFAULT_HOOK_PORT};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

fn claudia_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("CLAUDIA_HOME") {
        return Some(PathBuf::from(d));
    }
    // Same rule as claudiad: on Windows the profile folder wins, because Git
    // Bash (which runs the hooks) sets a HOME of its own.
    let (first, second) = if cfg!(windows) { ("USERPROFILE", "HOME") } else { ("HOME", "USERPROFILE") };
    let home = std::env::var_os(first).or_else(|| std::env::var_os(second))?;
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
    let (token, port) = connection(&dir)?;

    let blocking = may_block(&payload);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    stream.set_nodelay(true).ok();
    stream.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    // Prompts wait for a human; everything else must be quick.
    stream.set_read_timeout(if blocking { None } else { Some(Duration::from_secs(2)) }).ok()?;

    let mut line = serde_json::to_string(&HookRequest { token, kind: HookKind::Hook, payload }).ok()?;
    line.push('\n');
    stream.write_all(line.as_bytes()).ok()?;
    // NB: do not shut down the write half — the daemon treats EOF as
    // "Claude cancelled this hook".

    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply).ok()?;
    let reply: HookReply = serde_json::from_str(&reply).ok()?;
    reply.output.map(|v| v.to_string())
}

/// Token and hook port, or None when Claudia isn't set up.
fn connection(dir: &std::path::Path) -> Option<(String, u16)> {
    let token = std::fs::read_to_string(dir.join("token")).ok()?.trim().to_string();
    let port = hook_port(
        std::env::var("CLAUDIA_HOOK_PORT").ok(),
        std::fs::read_to_string(dir.join("config.json")).ok(),
    );
    Some((token, port))
}

/// Send the statusline input to the daemon and return at once: no reply
/// is read, and a daemon that isn't listening costs one refused connect.
fn forward_statusline(dir: &std::path::Path, payload: Value) -> Option<()> {
    let (token, port) = connection(dir)?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(100)).ok()?;
    stream.set_write_timeout(Some(Duration::from_millis(100))).ok()?;
    let mut line = serde_json::to_string(&HookRequest { token, kind: HookKind::Statusline, payload }).ok()?;
    line.push('\n');
    stream.write_all(line.as_bytes()).ok()
}

/// The user's statusline command saved at install time, if any.
fn original_statusline(saved: Option<String>) -> Option<String> {
    let v: Value = serde_json::from_str(&saved?).ok()?;
    let cmd = v.get("original")?.get("command")?.as_str()?.trim();
    (!cmd.is_empty()).then(|| cmd.to_string())
}

/// Shown when the user had no statusline of their own.
fn usage_line(payload: &Value) -> String {
    let rl = payload.get("rate_limits");
    let part = |key: &str, label: &str| {
        let p = rl?.get(key)?.get("used_percentage")?.as_f64()?;
        Some(format!("{label} {}%", p.round() as i64))
    };
    let parts: Vec<String> = [part("five_hour", "5h"), part("seven_day", "7d"), part("spend_limit", "spend")]
        .into_iter()
        .flatten()
        .collect();
    if parts.is_empty() {
        "Claudia".into()
    } else {
        format!("Claudia · {}", parts.join(" · "))
    }
}

/// Git Bash, which Claude Code uses for commands on Windows:
/// `CLAUDE_CODE_GIT_BASH_PATH`, else `bash.exe` on PATH, else Git's default
/// install location.
#[cfg(windows)]
fn git_bash() -> Option<PathBuf> {
    let candidates = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH")
        .map(PathBuf::from)
        .into_iter()
        .chain(std::env::var_os("PATH").into_iter().flat_map(|p| {
            std::env::split_paths(&p).map(|d| d.join("bash.exe")).collect::<Vec<_>>()
        }))
        .chain(["C:\\Program Files\\Git\\bin\\bash.exe".into()]);
    for c in candidates {
        // WSL's launcher would run the command in Linux, not here.
        let wsl = c.to_string_lossy().to_ascii_lowercase().contains("\\windows\\system32");
        if c.is_file() && !wsl {
            return Some(c);
        }
    }
    None
}

fn run_command(cmd: &str, input: &[u8]) -> i32 {
    use std::process::{Command, Stdio};
    // The user's statusline was written for the shell Claude Code runs it
    // in: Git Bash. Without Git, cmd.exe (raw, so quotes stay as written).
    #[cfg(windows)]
    let mut c = match git_bash() {
        Some(bash) => {
            let mut c = Command::new(bash);
            c.args(["-c", cmd]);
            c
        }
        None => {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new("cmd");
            c.raw_arg("/C").raw_arg(cmd);
            c
        }
    };
    #[cfg(not(windows))]
    let mut c = {
        let mut c = Command::new("sh");
        c.args(["-c", cmd]);
        c
    };
    let child = c.stdin(Stdio::piped()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn();
    let Ok(mut child) = child else { return 1 };
    if let Some(mut stdin) = child.stdin.take() {
        // A command that doesn't read its input closes the pipe early.
        let _ = stdin.write_all(input);
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
}

fn statusline() -> i32 {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let payload: Option<Value> = serde_json::from_slice(&input).ok();
    let dir = claudia_dir();
    if let (Some(dir), Some(p)) = (&dir, &payload) {
        forward_statusline(dir, p.clone());
    }
    let saved = dir.and_then(|d| std::fs::read_to_string(d.join("statusline.json")).ok());
    match original_statusline(saved) {
        Some(cmd) => run_command(&cmd, &input),
        None => {
            println!("{}", usage_line(payload.as_ref().unwrap_or(&Value::Null)));
            0
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--statusline") {
        let code = statusline();
        let _ = std::io::stdout().flush();
        std::process::exit(code);
    }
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
    fn statusline_helpers() {
        let saved = r#"{"original":{"type":"command","command":"~/bin/line.sh","padding":1}}"#;
        assert_eq!(original_statusline(Some(saved.into())).as_deref(), Some("~/bin/line.sh"));
        assert_eq!(original_statusline(Some(r#"{"original":null}"#.into())), None);
        assert_eq!(original_statusline(Some("junk".into())), None);
        assert_eq!(original_statusline(None), None);
        let p = serde_json::json!({"rate_limits":{"five_hour":{"used_percentage":41.6},"seven_day":{"used_percentage":13}}});
        assert_eq!(usage_line(&p), "Claudia · 5h 42% · 7d 13%");
        assert_eq!(usage_line(&serde_json::json!({})), "Claudia");
    }

    #[test]
    fn hook_port_ignores_bad_config() {
        for c in ["not json", "{}", r#"{"hook_port":"50001"}"#, r#"{"hook_port":70000}"#, r#"{"hook_port":0}"#] {
            assert_eq!(hook_port(None, Some(c.into())), DEFAULT_HOOK_PORT, "{c}");
        }
    }
}
