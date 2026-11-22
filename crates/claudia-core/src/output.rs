//! Turn a pet answer into the JSON a Claude Code hook prints on stdout.

use claudia_protocol::{Answer, PermissionChoice};
use serde_json::{json, Map, Value};

/// Which hook event is holding the prompt open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookSource {
    PermissionRequest,
    PreToolUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Permission,
    Question,
    Plan,
}

const DEFAULT_DENY: &str = "The user declined this action (answered from Claudia).";
const DEFAULT_KEEP_PLANNING: &str = "The user wants to keep planning. Revise the plan before asking again.";

fn permission_request(decision: Value) -> Value {
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } })
}

fn pre_tool_use(fields: Value) -> Value {
    let mut out = Map::new();
    out.insert("hookEventName".into(), json!("PreToolUse"));
    if let Value::Object(m) = fields {
        out.extend(m);
    }
    json!({ "hookSpecificOutput": Value::Object(out) })
}

fn non_empty(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|x| !x.is_empty())
}

/// Join chosen labels the way Claude Code's own AskUserQuestion UI does.
pub fn question_answers(answers: &std::collections::BTreeMap<String, Vec<String>>) -> Value {
    let mut m = Map::new();
    for (q, labels) in answers {
        let labels: Vec<&str> = labels.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        if !labels.is_empty() {
            m.insert(q.clone(), Value::String(labels.join(", ")));
        }
    }
    Value::Object(m)
}

pub fn build(
    source: HookSource,
    shape: Shape,
    tool_input: &Value,
    suggestions: Option<&Value>,
    answer: &Answer,
) -> Result<Value, String> {
    match (shape, answer) {
        (Shape::Permission, Answer::Permission { choice, message }) => {
            if source != HookSource::PermissionRequest {
                return Err("permission answers need a PermissionRequest hook".into());
            }
            Ok(match choice {
                PermissionChoice::Allow => permission_request(json!({ "behavior": "allow" })),
                PermissionChoice::AllowAlways => match suggestions.filter(|s| s.as_array().is_some_and(|a| !a.is_empty())) {
                    Some(s) => permission_request(json!({ "behavior": "allow", "updatedPermissions": s })),
                    None => permission_request(json!({ "behavior": "allow" })),
                },
                PermissionChoice::Deny => {
                    // Like the app: a bare "No" stops Claude; "No, and tell
                    // Claude…" with text lets it continue with the feedback.
                    let msg = non_empty(message);
                    permission_request(json!({
                        "behavior": "deny",
                        "message": msg.unwrap_or(DEFAULT_DENY),
                        "interrupt": msg.is_none(),
                    }))
                }
            })
        }
        (Shape::Question, Answer::Question { answers }) => {
            let mut input = tool_input.as_object().cloned().unwrap_or_default();
            input.insert("answers".into(), question_answers(answers));
            let input = Value::Object(input);
            Ok(match source {
                HookSource::PermissionRequest => {
                    permission_request(json!({ "behavior": "allow", "updatedInput": input }))
                }
                HookSource::PreToolUse => {
                    pre_tool_use(json!({ "permissionDecision": "allow", "updatedInput": input }))
                }
            })
        }
        (Shape::Plan, Answer::Plan { approve, feedback }) => {
            let fb = non_empty(feedback);
            Ok(match (source, approve) {
                (HookSource::PermissionRequest, true) => {
                    permission_request(json!({ "behavior": "allow", "updatedInput": tool_input }))
                }
                (HookSource::PermissionRequest, false) => permission_request(json!({
                    "behavior": "deny",
                    "message": fb.unwrap_or(DEFAULT_KEEP_PLANNING),
                    "interrupt": false,
                })),
                (HookSource::PreToolUse, true) => {
                    pre_tool_use(json!({ "permissionDecision": "allow", "updatedInput": tool_input }))
                }
                (HookSource::PreToolUse, false) => pre_tool_use(json!({
                    "permissionDecision": "deny",
                    "permissionDecisionReason": fb.unwrap_or(DEFAULT_KEEP_PLANNING),
                })),
            })
        }
        _ => Err("answer kind does not match the prompt".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn permission_allow_always_passes_suggestions() {
        let sug = json!([{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls:*"}],"behavior":"allow","destination":"localSettings"}]);
        let out = build(
            HookSource::PermissionRequest,
            Shape::Permission,
            &json!({}),
            Some(&sug),
            &Answer::Permission { choice: PermissionChoice::AllowAlways, message: None },
        )
        .unwrap();
        assert_eq!(out["hookSpecificOutput"]["decision"]["behavior"], "allow");
        assert_eq!(out["hookSpecificOutput"]["decision"]["updatedPermissions"], sug);
    }

    #[test]
    fn deny_with_and_without_message() {
        let a = build(HookSource::PermissionRequest, Shape::Permission, &json!({}), None,
            &Answer::Permission { choice: PermissionChoice::Deny, message: Some("use pnpm".into()) }).unwrap();
        assert_eq!(a["hookSpecificOutput"]["decision"]["message"], "use pnpm");
        assert_eq!(a["hookSpecificOutput"]["decision"]["interrupt"], false);
        let b = build(HookSource::PermissionRequest, Shape::Permission, &json!({}), None,
            &Answer::Permission { choice: PermissionChoice::Deny, message: Some("  ".into()) }).unwrap();
        assert_eq!(b["hookSpecificOutput"]["decision"]["interrupt"], true);
    }

    #[test]
    fn question_echoes_questions_and_adds_answers() {
        let input = json!({"questions":[{"question":"Lib?","header":"Lib","options":[{"label":"A","description":""},{"label":"B","description":""}],"multiSelect":true}]});
        let mut answers = BTreeMap::new();
        answers.insert("Lib?".to_string(), vec!["A".to_string(), "B".to_string()]);
        for src in [HookSource::PermissionRequest, HookSource::PreToolUse] {
            let out = build(src, Shape::Question, &input, None, &Answer::Question { answers: answers.clone() }).unwrap();
            let hso = &out["hookSpecificOutput"];
            let upd = if src == HookSource::PreToolUse {
                assert_eq!(hso["permissionDecision"], "allow");
                &hso["updatedInput"]
            } else {
                &hso["decision"]["updatedInput"]
            };
            assert_eq!(upd["questions"], input["questions"]);
            assert_eq!(upd["answers"]["Lib?"], "A, B");
        }
    }

    #[test]
    fn plan_reject_pretooluse() {
        let out = build(HookSource::PreToolUse, Shape::Plan, &json!({"plan":"x"}), None,
            &Answer::Plan { approve: false, feedback: Some("smaller".into()) }).unwrap();
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        assert_eq!(out["hookSpecificOutput"]["permissionDecisionReason"], "smaller");
    }

    #[test]
    fn mismatch_is_error() {
        assert!(build(HookSource::PermissionRequest, Shape::Plan, &json!({}), None,
            &Answer::Permission { choice: PermissionChoice::Allow, message: None }).is_err());
    }
}
