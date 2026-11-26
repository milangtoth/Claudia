use claudia_core::EngineConfig;
use claudiad::{install, paths, server, statusline};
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
  claudiad install-statusline [--dry-run] [--hook-bin PATH]
                                  wrap Claude Code's statusline to read plan
                                  usage (your own statusline keeps working)
  claudiad uninstall-statusline [--dry-run] [--force]
                                  restore your original statusline
  claudiad status [--json]        show daemon, hook and config status
  claudiad config [KEY [VALUE]]   show settings, or change one
                                  (VALUE `default` resets it; keys:
                                  ws_port, hook_port, log_events,
                                  intercept_pretooluse_prompts,
                                  usage_from_claude_code)
  claudiad --version

A running daemon picks up config changes within a second; changing a port
restarts it (the Claudia app relaunches it).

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
        Some("install-statusline") => install_statusline(flag("--dry-run"), value("--hook-bin")),
        Some("uninstall-statusline") => uninstall_statusline(flag("--dry-run"), flag("--force")),
        Some("status") => status(flag("--json")),
        Some("config") => config(args.get(1).map(String::as_str), args.get(2).map(String::as_str)),
        Some("-V" | "--version" | "version") => {
            println!("claudiad {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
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
    let force_log = std::env::var_os("CLAUDIA_LOG_EVENTS").is_some();
    let log_path = paths::claudia_dir().join("events.jsonl");
    let opts = server::Options {
        ws_port: cfg.ws_port(),
        hook_port: cfg.hook_port(),
        token,
        engine: EngineConfig { intercept_pretooluse_prompts: cfg.intercept_pretooluse_prompts, ..Default::default() },
        event_log: (cfg.log_events || force_log).then(|| log_path.clone()),
        watch_config: Some(paths::config_path()),
        event_log_path: Some(log_path),
        force_log,
        claude_json: Some(paths::claude_json()),
        usage_from_claude_code: cfg.usage_from_claude_code(),
    };
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let srv = server::Server::bind(opts)
            .await
            .map_err(|e| format!("cannot listen (is claudiad already running?): {e}"))?;
        eprintln!("claudiad: frontends ws://{}/ws · hooks tcp://{}", srv.ws_addr, srv.hook_addr);
        tokio::select! {
            r = srv.run() => r.map(|_stop| ()).map_err(|e| e.to_string()),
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
    paths::replace_file(&tmp, path).map_err(|e| e.to_string())
}

fn shim_name() -> &'static str {
    if cfg!(windows) { "claudia-hook.exe" } else { "claudia-hook" }
}

/// Where the shim comes from (next to this binary unless `--hook-bin`) and
/// where it is installed (`~/.claudia/bin`, so settings.json survives the
/// app being moved or rebuilt).
fn shim_paths(hook_bin: Option<String>) -> Result<(PathBuf, PathBuf), String> {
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
    Ok((source, paths::claudia_dir().join("bin").join(shim_name())))
}

fn copy_shim(source: &PathBuf, target: &PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    if source != target {
        // Write to a temp name and rename so a running shim is never torn.
        let tmp = target.with_extension("new");
        std::fs::copy(source, &tmp).map_err(|e| format!("copy shim: {e}"))?;
        move_aside_if_running(target);
        paths::replace_file(&tmp, target).map_err(|e| format!("install shim: {e}"))?;
    }
    clear_quarantine(target);
    paths::load_or_create_token().map_err(|e| e.to_string())?;
    Ok(())
}

fn install_hooks(dry_run: bool, hook_bin: Option<String>) -> Result<(), String> {
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;
    let (source, target) = shim_paths(hook_bin)?;
    let command = install::shell_quote(&target.to_string_lossy());
    let updated = install::install(&settings, &command);

    if dry_run {
        println!("Would copy {} → {}", source.display(), target.display());
        println!("Would write {}:", settings_path.display());
        println!("{}", serde_json::to_string_pretty(&updated["hooks"]).unwrap_or_default());
        return Ok(());
    }
    copy_shim(&source, &target)?;
    write_settings(&settings_path, &updated)?;
    println!("Claudia hooks installed in {}", settings_path.display());
    Ok(())
}

fn saved_statusline_path() -> PathBuf {
    paths::claudia_dir().join("statusline.json")
}

fn install_statusline(dry_run: bool, hook_bin: Option<String>) -> Result<(), String> {
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;
    let (source, target) = shim_paths(hook_bin)?;
    let command = install::shell_quote(&target.to_string_lossy());
    let (updated, saved) = match statusline::install(&settings, &command) {
        Err(statusline::Error::AlreadyInstalled) => {
            println!("The Claudia statusline is already installed");
            return Ok(());
        }
        r => r.map_err(|e| e.to_string())?,
    };
    if dry_run {
        println!("Would save your statusline to {}:", saved_statusline_path().display());
        println!("{}", serde_json::to_string_pretty(&saved["original"]).unwrap_or_default());
        println!("Would set statusLine in {}:", settings_path.display());
        println!("{}", serde_json::to_string_pretty(&updated["statusLine"]).unwrap_or_default());
        return Ok(());
    }
    copy_shim(&source, &target)?;
    // Save the original first, so the shim can run it from the first call.
    let mut text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(saved_statusline_path(), text).map_err(|e| e.to_string())?;
    write_settings(&settings_path, &updated)?;
    println!("Claudia statusline installed in {}", settings_path.display());
    Ok(())
}

fn uninstall_statusline(dry_run: bool, force: bool) -> Result<(), String> {
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;
    let saved_path = saved_statusline_path();
    let saved: Option<Value> = match std::fs::read_to_string(&saved_path) {
        Ok(t) => Some(serde_json::from_str(&t).map_err(|e| format!("{} is not valid JSON: {e}", saved_path.display()))?),
        Err(_) => None,
    };
    let updated = match statusline::uninstall(&settings, saved.as_ref(), force) {
        Err(statusline::Error::NotInstalled) => {
            println!("The Claudia statusline is not installed");
            return Ok(());
        }
        r => r.map_err(|e| e.to_string())?,
    };
    if dry_run {
        println!("{}", serde_json::to_string_pretty(&updated.get("statusLine")).unwrap_or_default());
        return Ok(());
    }
    write_settings(&settings_path, &updated)?;
    let _ = std::fs::remove_file(&saved_path);
    println!("Your original statusline is restored in {}", settings_path.display());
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

/// Windows' counterpart: the Mark of the Web, an alternate data stream on
/// files that came from a download.
#[cfg(windows)]
fn clear_quarantine(path: &std::path::Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let _ = std::fs::remove_file(stream);
}

#[cfg(not(any(target_os = "macos", windows)))]
fn clear_quarantine(_: &std::path::Path) {}

/// Windows can't replace a running .exe, and a held prompt keeps the shim
/// running for up to an hour. It can rename one, though: move the old shim
/// aside (running copies keep working) and clean up earlier leftovers.
#[cfg(windows)]
fn move_aside_if_running(target: &std::path::Path) {
    let Some(dir) = target.parent() else { return };
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with("claudia-hook.old-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    if target.exists() && std::fs::remove_file(target).is_err() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = std::fs::rename(target, dir.join(format!("claudia-hook.old-{stamp}.exe")));
    }
}

#[cfg(not(windows))]
fn move_aside_if_running(_: &std::path::Path) {}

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

/// GET /health on the daemon (std only, short timeouts).
fn daemon_health(port: u16) -> Option<Value> {
    use std::io::{Read, Write};
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let t = std::time::Duration::from_millis(400);
    let mut s = std::net::TcpStream::connect_timeout(&addr, t).ok()?;
    s.set_read_timeout(Some(t)).ok()?;
    s.write_all(b"GET /health HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut body = String::new();
    s.read_to_string(&mut body).ok()?;
    let json = body.split("\r\n\r\n").nth(1)?;
    serde_json::from_str(json).ok()
}

fn status_json() -> Result<Value, String> {
    let cfg_path = paths::config_path();
    let (cfg, cfg_error) = match paths::read_config(&cfg_path) {
        Ok(c) => (c, None),
        Err(e) => (paths::Config::default(), Some(e)),
    };
    let settings_path = paths::claude_settings();
    let settings = read_settings(&settings_path)?;
    let shim = paths::claudia_dir().join("bin").join(shim_name());
    let health = daemon_health(cfg.ws_port());
    Ok(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": claudia_protocol::PROTOCOL_VERSION,
        "daemon": {
            "running": health.is_some(),
            "version": health.as_ref().and_then(|h| h.get("version")).cloned(),
            "protocol": health.as_ref().and_then(|h| h.get("protocol")).cloned(),
        },
        "ports": { "ws": cfg.ws_port(), "hook": cfg.hook_port() },
        "config": {
            "path": cfg_path,
            "exists": cfg_path.exists(),
            "error": cfg_error,
            "log_events": cfg.log_events,
            "intercept_pretooluse_prompts": cfg.intercept_pretooluse_prompts,
            "usage_from_claude_code": cfg.usage_from_claude_code(),
        },
        "hooks": {
            "installed": install::installed(&settings),
            "settings": settings_path,
            "shim": shim,
            "shim_present": shim.exists(),
        },
        "statusline": {
            "installed": statusline::installed(&settings),
            "saved": saved_statusline_path().exists(),
        },
        "token_present": paths::claudia_dir().join("token").exists(),
    }))
}

fn status(json: bool) -> Result<(), String> {
    let st = status_json()?;
    if json {
        println!("{}", serde_json::to_string_pretty(&st).map_err(|e| e.to_string())?);
        return Ok(());
    }
    let ws = &st["ports"]["ws"];
    let daemon = if st["daemon"]["running"] == true {
        format!("listening on 127.0.0.1:{ws} (version {})", st["daemon"]["version"].as_str().unwrap_or("?"))
    } else {
        "not running".into()
    };
    println!("daemon: {daemon}");
    println!("hooks:  {}", if st["hooks"]["installed"] == true { "installed" } else { "not installed" });
    println!("usage:  {}", if st["statusline"]["installed"] == true { "statusline installed" } else { "statusline not installed" });
    if st["hooks"]["installed"] == true && st["hooks"]["shim_present"] != true {
        println!("        but the hook shim is missing: run `claudiad install-hooks` again");
    }
    if let Some(e) = st["config"]["error"].as_str() {
        println!("config: {e}");
    }
    Ok(())
}

fn config(key: Option<&str>, value: Option<&str>) -> Result<(), String> {
    let path = paths::config_path();
    let mut cfg = paths::read_config(&path)?;
    match (key, value) {
        (None, _) => {
            for k in paths::CONFIG_KEYS {
                println!("{k} = {}", cfg.get(k)?);
            }
        }
        (Some(k), None) => println!("{}", cfg.get(k)?),
        (Some(k), Some(v)) => {
            cfg.set(k, v)?;
            paths::write_config(&path, &cfg)?;
            println!("{k} = {}", cfg.get(k)?);
        }
    }
    Ok(())
}
