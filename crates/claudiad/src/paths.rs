use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The user's home folder. On Windows the profile folder comes first: Git
/// Bash sets its own `HOME` for the hooks it runs, while an app started
/// from the desktop has none, and every Claudia process must agree.
pub fn home() -> PathBuf {
    let (first, second) = if cfg!(windows) { ("USERPROFILE", "HOME") } else { ("HOME", "USERPROFILE") };
    std::env::var_os(first)
        .or_else(|| std::env::var_os(second))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Move `from` over `to`. Windows refuses while another process (Claude
/// Code, the daemon's config check) has `to` open, so retry briefly there.
pub fn replace_file(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let tries = if cfg!(windows) { 20 } else { 1 };
    let mut last = None;
    for i in 0..tries {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        if i + 1 < tries {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    let _ = std::fs::remove_file(from);
    Err(last.unwrap())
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

/// Claude Code's own state file, where it caches the account's usage:
/// `$CLAUDE_CONFIG_DIR/.claude.json` for a separate profile, else
/// `~/.claude.json`.
pub fn claude_json() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) => PathBuf::from(d).join(".claude.json"),
        None => home().join(".claude.json"),
    }
}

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

/// `~/.claudia/config.json` — all fields optional. Keys Claudia doesn't
/// know are kept as they are when the file is rewritten.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ws_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hook_port: Option<u16>,
    /// Hold PreToolUse for AskUserQuestion/ExitPlanMode (see EngineConfig).
    #[serde(skip_serializing_if = "is_false")]
    pub intercept_pretooluse_prompts: bool,
    /// Append every hook payload to ~/.claudia/events.jsonl (debugging).
    #[serde(skip_serializing_if = "is_false")]
    pub log_events: bool,
    /// Read plan usage from Claude Code's cache in ~/.claude.json (default
    /// on). Works where the statusline doesn't run, like the desktop app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_from_claude_code: Option<bool>,
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Settable keys, for `claudiad config`.
pub const CONFIG_KEYS: &[&str] =
    &["ws_port", "hook_port", "intercept_pretooluse_prompts", "log_events", "usage_from_claude_code"];

impl Config {
    pub fn ws_port(&self) -> u16 {
        self.ws_port.unwrap_or(claudia_protocol::DEFAULT_WS_PORT)
    }

    pub fn hook_port(&self) -> u16 {
        self.hook_port.unwrap_or(claudia_protocol::DEFAULT_HOOK_PORT)
    }

    pub fn usage_from_claude_code(&self) -> bool {
        self.usage_from_claude_code.unwrap_or(true)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.ws_port == Some(0) || self.hook_port == Some(0) {
            return Err("ports must be between 1 and 65535".into());
        }
        if self.ws_port() == self.hook_port() {
            return Err(format!("ws_port and hook_port must differ (both {})", self.ws_port()));
        }
        Ok(())
    }

    /// Current value of a known key as JSON (`null` when unset).
    pub fn get(&self, key: &str) -> Result<serde_json::Value, String> {
        use serde_json::Value;
        Ok(match key {
            "ws_port" => Value::from(self.ws_port()),
            "hook_port" => Value::from(self.hook_port()),
            "intercept_pretooluse_prompts" => Value::from(self.intercept_pretooluse_prompts),
            "log_events" => Value::from(self.log_events),
            "usage_from_claude_code" => Value::from(self.usage_from_claude_code()),
            _ => return Err(unknown_key(key)),
        })
    }

    /// Set a known key from its command-line text (`default` clears it).
    /// All or nothing: on error the config is unchanged.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let mut next = self.clone();
        next.set_unchecked(key, value)?;
        next.validate()?;
        *self = next;
        Ok(())
    }

    fn set_unchecked(&mut self, key: &str, value: &str) -> Result<(), String> {
        let port = |v: &str| -> Result<Option<u16>, String> {
            if v == "default" {
                return Ok(None);
            }
            match v.parse::<u16>() {
                Ok(p) if p > 0 => Ok(Some(p)),
                _ => Err(format!("`{v}` is not a port (1-65535)")),
            }
        };
        let flag = |v: &str| -> Result<bool, String> {
            match v {
                "true" | "on" | "1" => Ok(true),
                "false" | "off" | "0" | "default" => Ok(false),
                _ => Err(format!("`{v}` is not true or false")),
            }
        };
        match key {
            "ws_port" => self.ws_port = port(value)?,
            "hook_port" => self.hook_port = port(value)?,
            "intercept_pretooluse_prompts" => self.intercept_pretooluse_prompts = flag(value)?,
            "log_events" => self.log_events = flag(value)?,
            "usage_from_claude_code" => {
                self.usage_from_claude_code = if value == "default" { None } else { Some(flag(value)?) }
            }
            _ => return Err(unknown_key(key)),
        }
        Ok(())
    }
}

fn unknown_key(key: &str) -> String {
    format!("unknown setting `{key}` (known: {})", CONFIG_KEYS.join(", "))
}

pub fn config_path() -> PathBuf {
    claudia_dir().join("config.json")
}

/// Missing or unreadable config means defaults (the daemon must start).
pub fn load_config() -> Config {
    read_config(&config_path()).unwrap_or_default()
}

/// Strict read: `Ok(default)` when missing, `Err` when present but invalid
/// (so a writer never replaces a file it could not understand).
pub fn read_config(path: &std::path::Path) -> Result<Config, String> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(Config::default()),
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{} is not valid: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

/// Validate, then write atomically (temp file + rename).
pub fn write_config(path: &std::path::Path, cfg: &Config) -> Result<(), String> {
    cfg.validate()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    text.push('\n');
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    replace_file(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_unknown_keys() {
        let dir = std::env::temp_dir().join(format!("claudia-cfg-{}", std::process::id()));
        let path = dir.join("config.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, r#"{"log_events":true,"future":{"x":1},"hook_port":5000}"#).unwrap();
        let mut c = read_config(&path).unwrap();
        assert!(c.log_events);
        c.set("ws_port", "5001").unwrap();
        write_config(&path, &c).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["future"]["x"], 1);
        assert_eq!(v["ws_port"], 5001);
        assert_eq!(v["hook_port"], 5000);
        assert_eq!(read_config(&path).unwrap(), c);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn validation() {
        let mut c = Config::default();
        assert!(c.set("ws_port", "0").is_err());
        assert!(c.set("ws_port", "70000").is_err());
        assert!(c.set("hook_port", &claudia_protocol::DEFAULT_WS_PORT.to_string()).is_err());
        assert!(c.set("log_events", "maybe").is_err());
        assert!(c.set("nope", "1").is_err());
        c.set("log_events", "on").unwrap();
        assert!(c.log_events);
        c.set("ws_port", "6000").unwrap();
        c.set("ws_port", "default").unwrap();
        assert_eq!(c.ws_port, None);
        assert!(c.usage_from_claude_code(), "on by default");
        c.set("usage_from_claude_code", "off").unwrap();
        assert!(!c.usage_from_claude_code());
        c.set("usage_from_claude_code", "default").unwrap();
        assert_eq!(c.usage_from_claude_code, None);
        // Defaults are left out of the file.
        assert_eq!(serde_json::to_string(&Config::default()).unwrap(), "{}");
    }

    #[test]
    fn invalid_file_is_an_error_not_defaults() {
        let dir = std::env::temp_dir().join(format!("claudia-cfg-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{ nope").unwrap();
        assert!(read_config(&path).is_err());
        assert_eq!(read_config(&dir.join("missing.json")).unwrap(), Config::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
