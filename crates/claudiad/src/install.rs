//! Add / remove Claudia's hooks in Claude Code's `settings.json` without
//! touching anything else in it.

use serde_json::{json, Map, Value};

/// Marker used to recognise our own hook entries.
pub const MARKER: &str = "claudia-hook";

/// (event, matcher, timeout seconds)
const EVENTS: &[(&str, Option<&str>, u32)] = &[
    ("SessionStart", None, 10),
    ("SessionEnd", None, 10),
    ("UserPromptSubmit", None, 10),
    // Long timeout: AskUserQuestion / ExitPlanMode may be held when
    // `intercept_pretooluse_prompts` is on. Other tools return instantly.
    ("PreToolUse", Some("*"), 3600),
    ("PermissionRequest", Some("*"), 3600),
    ("PostToolUse", Some("*"), 10),
    ("PostToolUseFailure", Some("*"), 10),
    ("Notification", None, 10),
    ("Stop", None, 10),
    ("StopFailure", None, 10),
    ("SubagentStart", None, 10),
    ("SubagentStop", None, 10),
    ("PreCompact", None, 10),
    ("PostCompact", None, 10),
];

fn is_ours(hook: &Value) -> bool {
    hook.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(MARKER))
}

/// Quote a path for the shell Claude Code runs hook commands in.
pub fn shell_quote(path: &str) -> String {
    quote_for(path, cfg!(windows))
}

/// On Windows Claude Code runs hook commands through Git Bash (cmd.exe when
/// Git isn't installed). Forward slashes in double quotes work in both;
/// `$` and backticks are escaped for bash (`"` can't occur in a Windows path).
pub fn quote_for(path: &str, windows: bool) -> String {
    if windows {
        let p = path.replace('\\', "/").replace('$', "\\$").replace('`', "\\`");
        format!("\"{p}\"")
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    }
}

/// Settings with every Claudia hook removed (empty groups pruned).
pub fn uninstall(settings: &Value) -> Value {
    let mut s = settings.clone();
    let Some(root) = s.as_object_mut() else { return s };
    let Some(Value::Object(hooks)) = root.get_mut("hooks") else { return s };
    let events: Vec<String> = hooks.keys().cloned().collect();
    for ev in events {
        let Some(Value::Array(groups)) = hooks.get_mut(&ev) else { continue };
        for g in groups.iter_mut() {
            if let Some(Value::Array(list)) = g.get_mut("hooks") {
                list.retain(|h| !is_ours(h));
            }
        }
        groups.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|l| !l.is_empty()));
        if groups.is_empty() {
            hooks.remove(&ev);
        }
    }
    if hooks.is_empty() {
        root.remove("hooks");
    }
    s
}

/// Settings with Claudia's hooks (re)installed, calling `command`.
pub fn install(settings: &Value, command: &str) -> Value {
    let mut s = uninstall(settings);
    if !s.is_object() {
        s = Value::Object(Map::new());
    }
    let root = s.as_object_mut().unwrap();
    let hooks = root.entry("hooks").or_insert_with(|| Value::Object(Map::new()));
    if !hooks.is_object() {
        *hooks = Value::Object(Map::new());
    }
    let hooks = hooks.as_object_mut().unwrap();
    for (event, matcher, timeout) in EVENTS {
        let mut group = Map::new();
        if let Some(m) = matcher {
            group.insert("matcher".into(), json!(m));
        }
        group.insert("hooks".into(), json!([{ "type": "command", "command": command, "timeout": timeout }]));
        let arr = hooks.entry(*event).or_insert_with(|| json!([]));
        if let Value::Array(a) = arr {
            a.push(Value::Object(group));
        }
    }
    s
}

pub fn installed(settings: &Value) -> bool {
    settings
        .get("hooks")
        .and_then(Value::as_object)
        .is_some_and(|h| {
            h.values().filter_map(Value::as_array).flatten().any(|g| {
                g.get("hooks").and_then(Value::as_array).is_some_and(|l| l.iter().any(is_ours))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_preserves_user_hooks_and_keys() {
        let original = json!({
            "model": "opus",
            "hooks": {
                "PreToolUse": [{"matcher":"Bash","hooks":[{"type":"command","command":"my-guard.sh"}]}]
            },
            "env": {"A":"1"}
        });
        let inst = install(&original, "'/Users/me/.claudia/bin/claudia-hook'");
        assert!(installed(&inst));
        let pre = inst["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["hooks"][0]["command"], "my-guard.sh");
        assert_eq!(inst["hooks"]["PermissionRequest"][0]["matcher"], "*");
        assert!(inst["hooks"]["Stop"][0].get("matcher").is_none());
        // idempotent
        assert_eq!(install(&inst, "'/Users/me/.claudia/bin/claudia-hook'"), inst);
        // key order preserved
        let keys: Vec<&String> = inst.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "hooks", "env"]);
        let un = uninstall(&inst);
        assert_eq!(un, original);
        assert!(!installed(&un));
    }

    #[test]
    fn uninstall_drops_empty_hooks_section() {
        let inst = install(&json!({}), "claudia-hook");
        assert_eq!(uninstall(&inst), json!({}));
    }

    #[test]
    fn windows_quoting() {
        assert_eq!(
            quote_for(r"C:\Users\Ana Tóth\.claudia\bin\claudia-hook.exe", true),
            r#""C:/Users/Ana Tóth/.claudia/bin/claudia-hook.exe""#
        );
        assert_eq!(quote_for(r"C:\a$b`c\x.exe", true), r#""C:/a\$b\`c/x.exe""#);
        // Still recognised as ours by the marker.
        assert!(quote_for(r"C:\x\claudia-hook.exe", true).contains(MARKER));
    }

    #[test]
    fn quoting() {
        if !cfg!(windows) {
            assert_eq!(shell_quote("/a b/it's"), r"'/a b/it'\''s'");
        }
    }
}
