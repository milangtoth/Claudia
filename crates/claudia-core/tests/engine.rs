use claudia_core::{AnswerError, Engine, EngineConfig};
use claudia_protocol::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn ev(name: &str, extra: Value) -> Value {
    let mut v = json!({
        "hook_event_name": name,
        "session_id": "s1",
        "cwd": "/Users/me/code/claudia",
        "transcript_path": "/tmp/t.jsonl",
        "permission_mode": "default"
    });
    v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    v
}

fn engine() -> Engine {
    Engine::new(EngineConfig::default())
}

#[test]
fn turn_lifecycle_moods() {
    let mut e = engine();
    assert_eq!(e.snapshot().mood, Mood::Sleeping);
    e.handle_hook(&ev("SessionStart", json!({"source":"startup"})), 0, true);
    assert_eq!(e.snapshot().mood, Mood::Idle);
    e.handle_hook(&ev("UserPromptSubmit", json!({"prompt":"hi","session_title":"Fix bug"})), 1, true);
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::Thinking);
    assert_eq!(s.headline, "Thinking… · claudia");
    assert_eq!(s.sessions[0].title.as_deref(), Some("Fix bug"));
    e.handle_hook(&ev("PreToolUse", json!({"tool_name":"Edit","tool_input":{"file_path":"/x/main.rs"},"tool_use_id":"t1"})), 2, true);
    assert_eq!(e.snapshot().headline, "Editing main.rs · claudia");
    e.handle_hook(&ev("PostToolUse", json!({"tool_name":"Edit","tool_input":{"file_path":"/x/main.rs"},"tool_response":{}})), 3, true);
    // The finished tool stays on screen briefly before "thinking".
    assert_eq!(e.snapshot().mood, Mood::Working);
    assert!(!e.tick(1_000));
    assert!(e.tick(3 + 1_500));
    assert_eq!(e.snapshot().mood, Mood::Thinking);
    assert_eq!(e.snapshot().headline, "Thinking… · claudia");
    e.handle_hook(&ev("Stop", json!({"stop_hook_active":false,"last_assistant_message":"All fixed."})), 1_600, true);
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::Done);
    assert_eq!(s.sessions[0].last_message.as_deref(), Some("All fixed."));
    e.dismiss("s1", 1_700);
    assert_eq!(e.snapshot().mood, Mood::Idle);
    assert!(e.tick(1_700 + 5 * 60_000 + 1));
    assert_eq!(e.snapshot().mood, Mood::Sleeping);
    e.handle_hook(&ev("SessionEnd", json!({"reason":"exit"})), 10, true);
    assert!(e.snapshot().sessions.is_empty());
}

#[test]
fn permission_request_held_and_answered() {
    let mut e = engine();
    let out = e.handle_hook(
        &ev("PermissionRequest", json!({
            "tool_name":"Bash",
            "tool_input":{"command":"rm -rf build","description":"Clean build dir"},
            "permission_suggestions":[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"rm -rf build"}],"behavior":"allow","destination":"localSettings"}]
        })),
        0,
        true,
    );
    let id = out.hold.expect("held");
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::NeedsInput);
    assert_eq!(s.headline, "Needs your OK: Bash command · claudia");
    let PromptKind::Permission(p) = &s.prompts[0].kind else { panic!() };
    assert_eq!(p.body.as_deref(), Some("rm -rf build"));
    assert_eq!(p.subtitle.as_deref(), Some("Clean build dir"));
    assert_eq!(p.always_label.as_deref(), Some("Yes, and don't ask again for Bash(rm -rf build)"));

    assert_eq!(
        e.answer(id, &Answer::Plan { approve: true, feedback: None }).unwrap_err(),
        AnswerError::Invalid("answer kind does not match the prompt".into())
    );
    let outv = e.answer(id, &Answer::Permission { choice: PermissionChoice::Allow, message: None }).unwrap();
    assert_eq!(outv["hookSpecificOutput"]["decision"]["behavior"], "allow");
    assert!(e.snapshot().prompts.is_empty());
    assert_eq!(e.answer(id, &Answer::Permission { choice: PermissionChoice::Allow, message: None }).unwrap_err(), AnswerError::UnknownPrompt);
}

#[test]
fn no_frontend_or_dnd_passes_through() {
    let mut e = engine();
    let p = ev("PermissionRequest", json!({"tool_name":"Bash","tool_input":{"command":"ls"}}));
    assert_eq!(e.handle_hook(&p, 0, false).hold, None);
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::NeedsInput);
    assert_eq!(s.headline, "Waiting for you in Claude · claudia");
    e.set_dnd(true);
    assert_eq!(e.handle_hook(&p, 1, true).hold, None);
}

#[test]
fn answered_in_app_resolves_card() {
    let mut e = engine();
    let input = json!({"command":"ls"});
    let id = e
        .handle_hook(&ev("PermissionRequest", json!({"tool_name":"Bash","tool_input":input})), 0, true)
        .hold
        .unwrap();
    // A permission notification while the pet already shows the card must not flag "in app".
    e.handle_hook(&ev("Notification", json!({"notification_type":"permission_prompt","message":"needs permission"})), 1, true);
    assert!(!e.snapshot().sessions[0].awaiting_app);
    let out = e.handle_hook(&ev("PostToolUse", json!({"tool_name":"Bash","tool_input":input,"tool_response":{}})), 2, true);
    assert_eq!(out.resolved_elsewhere, vec![id]);
    assert!(e.snapshot().prompts.is_empty());
}

#[test]
fn stop_and_new_prompt_clear_cards() {
    let mut e = engine();
    e.handle_hook(&ev("PermissionRequest", json!({"tool_name":"Bash","tool_input":{"command":"a"}})), 0, true);
    let out = e.handle_hook(&ev("Stop", json!({})), 1, true);
    assert_eq!(out.resolved_elsewhere.len(), 1);
    e.handle_hook(&ev("PermissionRequest", json!({"tool_name":"Bash","tool_input":{"command":"b"}})), 2, true);
    let out = e.handle_hook(&ev("UserPromptSubmit", json!({"prompt":"x"})), 3, true);
    assert_eq!(out.resolved_elsewhere.len(), 1);
}

#[test]
fn ask_user_question_via_permission_request() {
    let mut e = engine();
    let input = json!({"questions":[{"question":"Which DB?","header":"DB","options":[{"label":"Postgres","description":"SQL"},{"label":"SQLite","description":"File"}],"multiSelect":false}]});
    let id = e
        .handle_hook(&ev("PermissionRequest", json!({"tool_name":"AskUserQuestion","tool_input":input})), 0, true)
        .hold
        .unwrap();
    let s = e.snapshot();
    assert_eq!(s.headline, "Has a question for you · claudia");
    let PromptKind::Question(q) = &s.prompts[0].kind else { panic!() };
    assert_eq!(q.questions[0].options[1].label, "SQLite");
    let mut answers = BTreeMap::new();
    answers.insert("Which DB?".into(), vec!["SQLite".into()]);
    let out = e.answer(id, &Answer::Question { answers }).unwrap();
    assert_eq!(out["hookSpecificOutput"]["decision"]["updatedInput"]["answers"]["Which DB?"], "SQLite");
}

#[test]
fn pretooluse_interception_is_opt_in() {
    let mut e = engine();
    let p = ev("PreToolUse", json!({"tool_name":"ExitPlanMode","tool_input":{"plan":"# Plan"}}));
    assert_eq!(e.handle_hook(&p, 0, true).hold, None);
    e.config.intercept_pretooluse_prompts = true;
    let id = e.handle_hook(&p, 1, true).hold.unwrap();
    assert_eq!(e.snapshot().headline, "Plan ready for review · claudia");
    let out = e.answer(id, &Answer::Plan { approve: true, feedback: None }).unwrap();
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "allow");
    assert_eq!(out["hookSpecificOutput"]["updatedInput"]["plan"], "# Plan");
}

#[test]
fn multiple_sessions_prioritise_needs_input() {
    let mut e = engine();
    e.handle_hook(&ev("PreToolUse", json!({"tool_name":"Read","tool_input":{"file_path":"/a/b.txt"}})), 0, true);
    let mut other = ev("PermissionRequest", json!({"tool_name":"WebFetch","tool_input":{"url":"https://x.dev/a","prompt":"p"}}));
    other["session_id"] = json!("s2");
    other["cwd"] = json!("/w/site");
    e.handle_hook(&other, 1, true);
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::NeedsInput);
    assert_eq!(s.focus_session.as_deref(), Some("s2"));
    assert_eq!(s.headline, "Needs your OK: Fetch · site (+1 more)");
    assert_eq!(s.prompts[0].project, "site");
}

#[test]
fn stale_work_and_error_expire() {
    let mut e = engine();
    e.handle_hook(&ev("StopFailure", json!({"error":"rate_limit"})), 0, true);
    assert_eq!(e.snapshot().mood, Mood::Error);
    e.tick(10_001);
    assert_eq!(e.snapshot().mood, Mood::Idle);
    e.handle_hook(&ev("PreToolUse", json!({"tool_name":"Bash","tool_input":{"command":"sleep 1"}})), 20_000, true);
    e.tick(20_000 + 15 * 60_000);
    assert_eq!(e.snapshot().mood, Mood::Idle);
}

#[test]
fn back_to_back_tools_never_blip_to_thinking() {
    let mut e = engine();
    let read = json!({"tool_name":"Read","tool_input":{"file_path":"/a/x.rs"}});
    let bash = json!({"tool_name":"Bash","tool_input":{"command":"ls"}});
    e.handle_hook(&ev("PreToolUse", read.clone()), 0, true);
    e.handle_hook(&ev("PostToolUse", read), 50, true);
    e.tick(800);
    assert_eq!(e.snapshot().mood, Mood::Working);
    e.handle_hook(&ev("PreToolUse", bash.clone()), 900, true);
    // the settle timer from the first tool must not fire mid-second-tool
    e.tick(1_600);
    let s = e.snapshot();
    assert_eq!(s.mood, Mood::Working);
    assert_eq!(s.headline, "Running ls · claudia");
    e.handle_hook(&ev("PostToolUse", bash), 2_000, true);
    e.tick(3_500);
    assert_eq!(e.snapshot().mood, Mood::Thinking);
}
