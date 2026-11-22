use serde::Deserialize;
use std::path::PathBuf;

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `~/.claudia` (override with `CLAUDIA_HOME`).
pub fn claudia_dir() -> PathBuf {
    std::env::var_os("CLAUDIA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".claudia"))
}

/// Claude Code's user settings file (honours `CLAUDE_CONFIG_DIR`).
pub fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".claude"))
        .join("settings.json")
}

#[cfg(unix)]
fn restrict(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}
#[cfg(not(unix))]
fn restrict(_: &std::path::Path) {}

/// Shared secret between daemon, hook shim and frontends.
pub fn load_or_create_token() -> std::io::Result<String> {
    let dir = claudia_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("token");
    if let Ok(t) = std::fs::read_to_string(&path) {
        let t = t.trim().to_string();
        if t.len() >= 32 {
            return Ok(t);
        }
    }
    let mut buf = [0u8; 24];
    getrandom::getrandom(&mut buf).map_err(|e| std::io::Error::other(e.to_string()))?;
    let token: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(&path, &token)?;
    restrict(&path);
    Ok(token)
}

pub fn create_private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    restrict(path);
    Ok(f)
}

/// `~/.claudia/config.json` — all fields optional.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub ws_port: Option<u16>,
    pub hook_port: Option<u16>,
    /// Hold PreToolUse for AskUserQuestion/ExitPlanMode (see EngineConfig).
    pub intercept_pretooluse_prompts: bool,
    /// Append every hook payload to ~/.claudia/events.jsonl (debugging).
    pub log_events: bool,
}

pub fn load_config() -> Config {
    std::fs::read_to_string(claudia_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
