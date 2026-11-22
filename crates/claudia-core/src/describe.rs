//! Human-readable descriptions of Claude Code tool calls: the crab's
//! "currently doing X" line and the body of permission cards.

use claudia_protocol::{Activity, ActivityKind, BodyFormat};
use serde_json::Value;

const MAX_BODY: usize = 6000;

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|x| !x.is_empty())
}

pub fn basename(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_string()
}

pub fn truncate(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut out: String = t.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn one_line(text: &str, max: usize) -> String {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let more = text.lines().filter(|l| !l.trim().is_empty()).count() > 1;
    let t = truncate(first, max);
    if more && !t.ends_with('…') {
        format!("{t} …")
    } else {
        t
    }
}

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

/// `mcp__server__tool` → `Some(("server", "tool"))`.
pub fn split_mcp(tool: &str) -> Option<(String, String)> {
    let rest = tool.strip_prefix("mcp__")?;
    let (server, name) = rest.split_once("__")?;
    Some((server.to_string(), name.to_string()))
}

pub fn activity(tool: &str, input: &Value) -> Activity {
    let file = || s(input, "file_path").or(s(input, "notebook_path")).or(s(input, "path")).map(basename);
    let (kind, text) = match tool {
        "Read" => (ActivityKind::Read, format!("Reading {}", file().unwrap_or_else(|| "a file".into()))),
        "Edit" | "MultiEdit" => (ActivityKind::Edit, format!("Editing {}", file().unwrap_or_else(|| "a file".into()))),
        "Write" => (ActivityKind::Edit, format!("Writing {}", file().unwrap_or_else(|| "a file".into()))),
        "NotebookEdit" => (ActivityKind::Edit, format!("Editing {}", file().unwrap_or_else(|| "a notebook".into()))),
        "Bash" | "PowerShell" => {
            let what = s(input, "description")
                .map(|d| one_line(d, 48))
                .or_else(|| s(input, "command").map(|c| one_line(c, 40)))
                .unwrap_or_else(|| "a command".into());
            (ActivityKind::Run, format!("Running {what}"))
        }
        "Grep" => (
            ActivityKind::Search,
            format!("Searching for {}", truncate(s(input, "pattern").unwrap_or("…"), 32)),
        ),
        "Glob" => (
            ActivityKind::Search,
            format!("Finding {}", truncate(s(input, "pattern").unwrap_or("files"), 32)),
        ),
        "WebFetch" => (
            ActivityKind::Web,
            format!("Reading {}", s(input, "url").map(host_of).unwrap_or_else(|| "the web".into())),
        ),
        "WebSearch" => (
            ActivityKind::Web,
            format!("Searching the web: {}", truncate(s(input, "query").unwrap_or("…"), 36)),
        ),
        "Task" | "Agent" => (
            ActivityKind::Agent,
            format!(
                "Delegating: {}",
                truncate(s(input, "description").unwrap_or("a subtask"), 40)
            ),
        ),
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => (ActivityKind::Plan, "Updating the to-do list".into()),
        "ExitPlanMode" => (ActivityKind::Plan, "Presenting a plan".into()),
        "EnterPlanMode" => (ActivityKind::Plan, "Planning".into()),
        "AskUserQuestion" => (ActivityKind::Ask, "Asking you a question".into()),
        "Skill" => (
            ActivityKind::Other,
            format!("Using skill {}", s(input, "skill").unwrap_or("…")),
        ),
        other => match split_mcp(other) {
            Some((server, name)) => (ActivityKind::Mcp, format!("{server}: {}", name.replace('_', " "))),
            None => (ActivityKind::Other, format!("Using {other}")),
        },
    };
    Activity { kind, text }
}

pub struct PermissionSummary {
    pub title: String,
    pub subtitle: Option<String>,
    pub body: Option<String>,
    pub body_format: BodyFormat,
}

fn diff(old: &str, new: &str) -> String {
    let mut out = String::new();
    for l in old.lines() {
        out.push_str("- ");
        out.push_str(l);
        out.push('\n');
    }
    for l in new.lines() {
        out.push_str("+ ");
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn head_lines(text: &str, n: usize) -> String {
    let total = text.lines().count();
    let mut out: Vec<&str> = text.lines().take(n).collect();
    let more;
    if total > n {
        more = format!("… {} more lines", total - n);
        out.push(&more);
        return out.join("\n");
    }
    out.join("\n")
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

pub fn permission_summary(tool: &str, input: &Value) -> PermissionSummary {
    let path = s(input, "file_path").or(s(input, "notebook_path")).map(str::to_string);
    let (title, subtitle, body, body_format): (String, Option<String>, Option<String>, BodyFormat) = match tool {
        "Bash" | "PowerShell" => (
            format!("{tool} command"),
            s(input, "description").map(str::to_string),
            s(input, "command").map(str::to_string),
            BodyFormat::Code,
        ),
        "Edit" => (
            "Edit file".into(),
            path,
            Some(diff(s(input, "old_string").unwrap_or(""), s(input, "new_string").unwrap_or(""))),
            BodyFormat::Diff,
        ),
        "MultiEdit" => {
            let edits = input.get("edits").and_then(Value::as_array).cloned().unwrap_or_default();
            let body = edits
                .iter()
                .map(|e| diff(s(e, "old_string").unwrap_or(""), s(e, "new_string").unwrap_or("")))
                .collect::<Vec<_>>()
                .join("⋯\n");
            ("Edit file".into(), path, Some(body), BodyFormat::Diff)
        }
        "Write" => (
            "Write file".into(),
            path,
            s(input, "content").map(|c| head_lines(c, 80)),
            BodyFormat::Code,
        ),
        "NotebookEdit" => (
            "Edit notebook".into(),
            path,
            s(input, "new_source").map(|c| head_lines(c, 80)),
            BodyFormat::Code,
        ),
        "Read" => ("Read file".into(), path, None, BodyFormat::Text),
        "WebFetch" => (
            "Fetch".into(),
            s(input, "url").map(str::to_string),
            s(input, "prompt").map(str::to_string),
            BodyFormat::Text,
        ),
        "WebSearch" => (
            "Web search".into(),
            s(input, "query").map(str::to_string),
            None,
            BodyFormat::Text,
        ),
        "Grep" | "Glob" => (
            "Search files".into(),
            s(input, "pattern").map(str::to_string),
            s(input, "path").map(str::to_string),
            BodyFormat::Text,
        ),
        other => match split_mcp(other) {
            Some((server, name)) => (
                format!("{server} · {name}"),
                Some("MCP tool".into()),
                Some(pretty(input)),
                BodyFormat::Json,
            ),
            None => (other.to_string(), None, Some(pretty(input)), BodyFormat::Json),
        },
    };
    PermissionSummary {
        title,
        subtitle,
        body: body.filter(|b| !b.trim().is_empty()).map(|b| truncate(&b, MAX_BODY)),
        body_format,
    }
}

/// Label for the "don't ask again" option built from Claude Code's
/// `permission_suggestions` (PermissionUpdate entries).
pub fn always_label(suggestions: &Value) -> Option<String> {
    let arr = suggestions.as_array()?;
    let mut parts: Vec<String> = Vec::new();
    for sug in arr {
        match sug.get("type").and_then(Value::as_str) {
            Some("addRules") | Some("replaceRules") => {
                for r in sug.get("rules").and_then(Value::as_array).into_iter().flatten() {
                    let tool = s(r, "toolName").unwrap_or("");
                    match s(r, "ruleContent") {
                        Some(c) => parts.push(format!("{tool}({c})")),
                        None if !tool.is_empty() => parts.push(tool.to_string()),
                        None => {}
                    }
                }
            }
            Some("setMode") => {
                return Some(match s(sug, "mode") {
                    Some("acceptEdits") => "Yes, allow all edits during this session".into(),
                    Some(m) => format!("Yes, and switch to {m} mode"),
                    None => "Yes, and don't ask again".into(),
                });
            }
            Some("addDirectories") => {
                let dirs: Vec<String> = sug
                    .get("directories")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(basename)
                    .collect();
                if !dirs.is_empty() {
                    parts.push(format!("access to {}", dirs.join(", ")));
                }
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        if arr.is_empty() {
            None
        } else {
            Some("Yes, and don't ask again".into())
        }
    } else {
        Some(format!("Yes, and don't ask again for {}", truncate(&parts.join(", "), 60)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn activities() {
        assert_eq!(activity("Edit", &json!({"file_path":"/a/b/main.rs"})).text, "Editing main.rs");
        assert_eq!(
            activity("Bash", &json!({"command":"cargo test","description":"Run tests"})).text,
            "Running Run tests"
        );
        assert_eq!(activity("Bash", &json!({"command":"cargo test\necho hi"})).text, "Running cargo test …");
        assert_eq!(activity("mcp__github__create_issue", &json!({})).text, "github: create issue");
        assert_eq!(activity("WebFetch", &json!({"url":"https://docs.rs/x"})).text, "Reading docs.rs");
    }

    #[test]
    fn summaries() {
        let p = permission_summary("Edit", &json!({"file_path":"/x.rs","old_string":"a","new_string":"b"}));
        assert_eq!(p.body.unwrap(), "- a\n+ b");
        assert_eq!(p.subtitle.unwrap(), "/x.rs");
        let p = permission_summary("mcp__s__t", &json!({"k":1}));
        assert_eq!(p.title, "s · t");
    }

    #[test]
    fn always_labels() {
        assert_eq!(
            always_label(&json!([{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"npm test:*"}],"behavior":"allow","destination":"localSettings"}])).unwrap(),
            "Yes, and don't ask again for Bash(npm test:*)"
        );
        assert_eq!(
            always_label(&json!([{"type":"setMode","mode":"acceptEdits","destination":"session"}])).unwrap(),
            "Yes, allow all edits during this session"
        );
        assert!(always_label(&json!([])).is_none());
    }
}
