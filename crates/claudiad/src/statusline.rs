//! Wrap / unwrap Claude Code's `statusLine` so Claudia sees plan usage.
//!
//! Installing replaces `statusLine` in settings.json with
//! `claudia-hook --statusline` and saves what was there in
//! `~/.claudia/statusline.json` (`{"original": …, "installed": …}`). The shim
//! runs the saved original command, so the user's statusline looks the same.
//! Uninstalling puts the original back exactly, but refuses if the user
//! changed `statusLine` since (their change wins).

use serde_json::{json, Map, Value};

pub const FLAG: &str = "--statusline";

/// The `statusLine` entry is Claudia's wrapper.
pub fn is_ours(status_line: &Value) -> bool {
    status_line
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| c.contains(crate::install::MARKER) && c.contains(FLAG))
}

pub fn installed(settings: &Value) -> bool {
    settings.get("statusLine").is_some_and(is_ours)
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// Already wrapped; nothing to do.
    AlreadyInstalled,
    /// Not wrapped; nothing to undo.
    NotInstalled,
    /// The wrapper was edited or replaced after install.
    Changed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Error::AlreadyInstalled => "the Claudia statusline is already installed",
            Error::NotInstalled => "the Claudia statusline is not installed",
            Error::Changed => {
                "statusLine in settings.json changed after Claudia installed it; leaving it alone \
                 (use --force to restore your original statusline anyway)"
            }
        })
    }
}

/// (new settings, contents for statusline.json). `shim_command` is the
/// quoted path of the installed `claudia-hook`.
pub fn install(settings: &Value, shim_command: &str) -> Result<(Value, Value), Error> {
    let original = settings.get("statusLine").cloned();
    if original.as_ref().is_some_and(is_ours) {
        return Err(Error::AlreadyInstalled);
    }
    // Keep padding, refreshInterval and anything else the user set.
    let mut ours = match &original {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    ours.insert("type".into(), json!("command"));
    ours.insert("command".into(), json!(format!("{shim_command} {FLAG}")));
    let ours = Value::Object(ours);

    let mut s = settings.clone();
    if !s.is_object() {
        s = Value::Object(Map::new());
    }
    s.as_object_mut().unwrap().insert("statusLine".into(), ours.clone());
    let saved = json!({ "original": original, "installed": ours });
    Ok((s, saved))
}

/// Settings with the user's original statusline restored. `saved` is
/// statusline.json (None if missing).
pub fn uninstall(settings: &Value, saved: Option<&Value>, force: bool) -> Result<Value, Error> {
    let current = settings.get("statusLine");
    let original = saved.and_then(|s| s.get("original")).filter(|o| !o.is_null());
    match current {
        Some(c) if is_ours(c) => {
            let edited = saved.and_then(|s| s.get("installed")).is_some_and(|i| i != c);
            if edited && !force {
                return Err(Error::Changed);
            }
        }
        // Someone replaced the wrapper: theirs wins unless forced.
        Some(_) if saved.is_some() && !force => return Err(Error::Changed),
        _ if !force || saved.is_none() => return Err(Error::NotInstalled),
        _ => {}
    }
    let mut s = settings.clone();
    if let Some(root) = s.as_object_mut() {
        match original {
            Some(o) => {
                root.insert("statusLine".into(), o.clone());
            }
            None => {
                root.remove("statusLine");
            }
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIM: &str = "'/home/u/.claudia/bin/claudia-hook'";

    #[test]
    fn round_trip_restores_the_original_exactly() {
        let settings = json!({
            "theme": "dark",
            "statusLine": {"type":"command","command":"~/bin/line.sh","padding":2,"refreshInterval":5}
        });
        let (wrapped, saved) = install(&settings, SHIM).unwrap();
        let sl = &wrapped["statusLine"];
        assert!(is_ours(sl));
        assert_eq!(sl["command"], format!("{SHIM} --statusline"));
        assert_eq!((sl["padding"].clone(), sl["refreshInterval"].clone()), (json!(2), json!(5)));
        assert_eq!(wrapped["theme"], "dark");
        assert_eq!(saved["original"], settings["statusLine"]);
        assert_eq!(install(&wrapped, SHIM).unwrap_err(), Error::AlreadyInstalled);

        assert_eq!(uninstall(&wrapped, Some(&saved), false).unwrap(), settings);
    }

    #[test]
    fn no_original_means_key_removed() {
        let settings = json!({"theme":"dark"});
        let (wrapped, saved) = install(&settings, SHIM).unwrap();
        assert!(saved["original"].is_null());
        assert_eq!(wrapped["statusLine"]["type"], "command");
        assert_eq!(uninstall(&wrapped, Some(&saved), false).unwrap(), settings);
    }

    #[test]
    fn user_changes_win() {
        let settings = json!({"statusLine":{"type":"command","command":"mine"}});
        let (wrapped, saved) = install(&settings, SHIM).unwrap();

        // Replaced by something else.
        let mut replaced = wrapped.clone();
        replaced["statusLine"] = json!({"type":"command","command":"newer"});
        assert_eq!(uninstall(&replaced, Some(&saved), false).unwrap_err(), Error::Changed);
        assert_eq!(uninstall(&replaced, Some(&saved), true).unwrap(), settings);

        // Our wrapper, but edited.
        let mut edited = wrapped.clone();
        edited["statusLine"]["padding"] = json!(4);
        assert_eq!(uninstall(&edited, Some(&saved), false).unwrap_err(), Error::Changed);

        // Never installed.
        assert_eq!(uninstall(&settings, None, false).unwrap_err(), Error::NotInstalled);
        // Wrapper present but statusline.json lost: drop the wrapper.
        assert_eq!(uninstall(&wrapped, None, false).unwrap(), json!({}));
    }
}
