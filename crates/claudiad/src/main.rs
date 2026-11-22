use claudia_core::EngineConfig;
use claudia_protocol::{DEFAULT_HOOK_PORT, DEFAULT_WS_PORT};
use claudiad::{install, paths, server};
use serde_json::Value;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
claudiad — Claudia daemon for Claude Code

USAGE:
  claudiad [run]                  start the daemon (default)
  claudiad install-hooks [--dry-run] [--hook-bin PATH]
                                  add Claudia hooks to ~/.claude/settings.json
  claudiad uninstall-hooks [--dry-run]
                                  remove them again
  claudiad status                 show daemon + hook status

FILES:
  ~/.claudia/token        shared secret (created on first run)
  ~/.claudia/config.json  {\"ws_port\", \"hook_port\", \"intercept_pretooluse_prompts\", \"log_events\"}
  ~/.claudia/bin/         installed hook shim
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let result = match args.first().map(String::as_str) {
        None | Some("run") => run(),
        Some("install-hooks") => install_hooks(flag("--dry-run"), value("--hook-bin")),
        Some("uninstall-hooks") => uninstall_hooks(flag("--dry-run")),
        Some("status") => status(),
        Some("-h" | "--help" | "help") => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("claudiad: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let cfg = paths::load_config();
    let token = paths::load_or_create_token().map_err(|e| format!("token: {e}"))?;
    let log_events = cfg.log_events || std::env::var_os("CLAUDIA_LOG_EVENTS").is_some();
    let opts = server::Options {
        ws_port: cfg.ws_port.unwrap_or(DEFAULT_WS_PORT),
        hook_port: cfg.hook_port.unwrap_or(DEFAULT_HOOK_PORT),
        token,
        engine: EngineConfig { intercept_pretooluse_prompts: cfg.intercept_pretooluse_prompts, ..Default::default() },
        event_log: log_events.then(|| paths::claudia_dir().join("events.jsonl")),
    };
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let srv = server::Server::bind(opts)
            .await
            .map_err(|e| format!("cannot listen (is claudiad already running?): {e}"))?;
        eprintln!("claudiad: frontends ws://{}/ws · hooks tcp://{}", srv.ws_addr, srv.hook_addr);
        tokio::select! {
            r = srv.run() => r.map_err(|e| e.to_string()),
            _ = tokio::signal::ctrl_c() => Ok(()),
        }
    })
}

fn read_settings(path: &PathBuf) -> Result<Value, String> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(Value::Object(Default::default())),
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{} is not valid JSON: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Object(Default::default())),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

fn write_settings(path: &PathBuf, value: &Value) -> Result<(), String> {
    if path.exists() {
        let bak = path.with_extension("json.claudia-bak");
        std::fs::copy(path, &bak).map_err(|e| format!("backup: {e}"))?;
        eprintln!("backup written to {}", bak.display());
    } else if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    text.push('\n');
    let tmp = path.with_extension("json.claudia-tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn shim_name() -> &'static str {
    if cfg!(windows) { "claudia-hook.exe" } else { "claudia-hook" }
}

fn install_hooks(dry_run: bool, hook_bin: Option<String>) -> Result<(), String> {
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;

    // Copy the shim to a stable location so settings.json survives the app
    // being moved or rebuilt.
    let source = match hook_bin {
        Some(p) => PathBuf::from(p),
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .map(|d| d.join(shim_name()))
            .ok_or("cannot locate claudia-hook")?,
    };
    if !source.exists() {
        return Err(format!("hook shim not found at {} (use --hook-bin)", source.display()));
    }
    let target = paths::claudia_dir().join("bin").join(shim_name());
    let command = install::shell_quote(&target.to_string_lossy());
    let updated = install::install(&settings, &command);

    if dry_run {
        println!("Would copy {} → {}", source.display(), target.display());
        println!("Would write {}:", settings_path.display());
        println!("{}", serde_json::to_string_pretty(&updated["hooks"]).unwrap_or_default());
        return Ok(());
    }
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    if source != target {
        // Write to a temp name and rename so a running shim is never torn.
        let tmp = target.with_extension("new");
        std::fs::copy(&source, &tmp).map_err(|e| format!("copy shim: {e}"))?;
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    }
    clear_quarantine(&target);
    paths::load_or_create_token().map_err(|e| e.to_string())?;
    write_settings(&settings_path, &updated)?;
    println!("Claudia hooks installed in {}", settings_path.display());
    Ok(())
}

/// A shim copied out of a downloaded (quarantined) app keeps the
/// com.apple.quarantine attribute, and Gatekeeper would then block it when
/// Claude Code runs it. The user already approved the app it came from, so
/// drop the attribute from our copy.
#[cfg(target_os = "macos")]
fn clear_quarantine(path: &std::path::Path) {
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args(["-d", "com.apple.quarantine"])
        .arg(path)
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(not(target_os = "macos"))]
fn clear_quarantine(_: &std::path::Path) {}

fn uninstall_hooks(dry_run: bool) -> Result<(), String> {
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;
    if !install::installed(&settings) {
        println!("No Claudia hooks in {}", settings_path.display());
        return Ok(());
    }
    let updated = install::uninstall(&settings);
    if dry_run {
        println!("{}", serde_json::to_string_pretty(&updated).unwrap_or_default());
        return Ok(());
    }
    write_settings(&settings_path, &updated)?;
    println!("Claudia hooks removed from {}", settings_path.display());
    Ok(())
}

fn status() -> Result<(), String> {
    let cfg = paths::load_config();
    let port = cfg.ws_port.unwrap_or(DEFAULT_WS_PORT);
    let running = std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(300),
    )
    .is_ok();
    let settings = read_settings(&paths::claude_settings())?;
    println!("daemon: {}", if running { format!("listening on 127.0.0.1:{port}") } else { "not running".into() });
    println!("hooks:  {}", if install::installed(&settings) { "installed" } else { "not installed" });
    Ok(())
}
