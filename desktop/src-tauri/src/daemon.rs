//! Finding, starting and talking to `claudiad` (same rules as the macOS app's
//! DaemonClient / ClaudiadCLI).

use serde::Serialize;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const DEFAULT_WS_PORT: u16 = 47823;

/// `CLAUDIA_HOME`, else `<profile>/.claudia`. On Windows the profile folder
/// comes first: Git Bash sets its own `HOME`, and the daemon and the hook
/// must agree on one folder.
pub fn claudia_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CLAUDIA_HOME") {
        return PathBuf::from(d);
    }
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    } else {
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    };
    home.map(PathBuf::from).unwrap_or_default().join(".claudia")
}

pub fn ws_port() -> u16 {
    std::fs::read_to_string(claudia_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("ws_port")?.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
        .unwrap_or(DEFAULT_WS_PORT)
}

fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// A bundled helper (`claudiad`, `claudia-hook`): `CLAUDIA_BIN_DIR`, then next
/// to this executable (where the installer puts them), then — in debug
/// builds — the workspace's own `target` folder.
pub fn helper(name: &str) -> Option<PathBuf> {
    let file = exe_name(name);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("CLAUDIA_BIN_DIR") {
        dirs.push(PathBuf::from(d));
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(d);
    }
    if cfg!(debug_assertions) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        dirs.push(root.join("debug"));
        dirs.push(root.join("release"));
    }
    dirs.into_iter().map(|d| d.join(&file)).find(|p| p.is_file())
}

#[cfg(windows)]
fn no_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_window(_: &mut Command) {}

/// `GET /health` answered by claudiad.
pub fn healthy(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_millis(700)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(400)));
    if s.write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").is_err() {
        return false;
    }
    let mut buf = Vec::new();
    let _ = s.take(4096).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).contains("\"claudiad\"")
}

#[derive(Default)]
pub struct Daemon {
    child: Mutex<Option<Child>>,
}

#[derive(Serialize)]
pub struct Connection {
    pub port: u16,
    pub token: String,
}

impl Daemon {
    /// Make sure a daemon is running (start one if not) and return how to
    /// reach it.
    pub fn ensure(&self) -> Result<Connection, String> {
        let port = ws_port();
        if !healthy(port) {
            self.spawn()?;
            let deadline = Instant::now() + Duration::from_secs(4);
            while !healthy(port) {
                if Instant::now() > deadline {
                    return Err("Claudia's background service didn't start".into());
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        let token = std::fs::read_to_string(claudia_dir().join("token"))
            .map_err(|e| format!("token: {e}"))?
            .trim()
            .to_string();
        Ok(Connection { port, token })
    }

    fn spawn(&self) -> Result<(), String> {
        let mut slot = self.child.lock().unwrap();
        if let Some(c) = slot.as_mut() {
            if matches!(c.try_wait(), Ok(None)) {
                return Ok(()); // ours, still starting
            }
        }
        let bin = helper("claudiad").ok_or("claudiad is missing next to Claudia")?;
        let mut cmd = Command::new(bin);
        cmd.arg("run").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        no_window(&mut cmd);
        *slot = Some(cmd.spawn().map_err(|e| format!("starting claudiad: {e}"))?);
        Ok(())
    }

    /// Stop the daemon we started (on quit). Held prompts fall back to
    /// Claude's own UI.
    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// After the page sent `shutdown`: reap our child so the next `ensure`
    /// starts a fresh one.
    pub fn reap(&self) {
        let mut slot = self.child.lock().unwrap();
        if let Some(c) = slot.as_mut() {
            let deadline = Instant::now() + Duration::from_secs(3);
            while matches!(c.try_wait(), Ok(None)) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        *slot = None;
    }
}

#[derive(Serialize)]
pub struct CliResult {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// The `claudiad` commands the UI may run.
const ALLOWED: &[&str] = &[
    "status",
    "config",
    "install-hooks",
    "uninstall-hooks",
    "install-statusline",
    "uninstall-statusline",
    "--version",
];

pub fn cli(args: &[String]) -> Result<CliResult, String> {
    let first = args.first().map(String::as_str).unwrap_or("");
    if !ALLOWED.contains(&first) {
        return Err(format!("not allowed: {first}"));
    }
    let bin = helper("claudiad").ok_or("claudiad is missing next to Claudia")?;
    let mut cmd = Command::new(bin);
    cmd.args(args);
    // Point the hooks at the bundled shim (copied to ~/.claudia/bin).
    if matches!(first, "install-hooks" | "install-statusline") {
        if let Some(shim) = helper("claudia-hook") {
            cmd.arg("--hook-bin").arg(shim);
        }
    }
    cmd.stdin(Stdio::null());
    no_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("running claudiad: {e}"))?;
    Ok(CliResult {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
