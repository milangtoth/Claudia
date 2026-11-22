//! Wire types shared by the Claudia daemon, the hook shim and every frontend.
//!
//! Two channels use these types:
//! * **Hook channel** (shim → daemon, line-delimited JSON over loopback TCP):
//!   [`HookRequest`] in, [`HookReply`] out.
//! * **Frontend channel** (WebSocket): the daemon pushes [`ServerMsg`], the
//!   frontend sends [`ClientMsg`].
//!
//! Frontends are intentionally "dumb": all interpretation of Claude Code
//! events (mood, headline text, prompt summaries) happens in the daemon so a
//! new platform UI only has to render a [`StateSnapshot`].

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// 2 added [`StateSnapshot::usage`] and [`HookRequest::kind`]; both are
/// optional, so version 1 peers still work.
pub const PROTOCOL_VERSION: u32 = 2;
pub const DEFAULT_WS_PORT: u16 = 47823;
pub const DEFAULT_HOOK_PORT: u16 = 47824;

// ───────────────────────────── hook channel ─────────────────────────────

/// One line sent by `claudia-hook` to the daemon.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookRequest {
    pub token: String,
    /// What `payload` is. Absent from older shims (= a hook event).
    #[serde(default, skip_serializing_if = "HookKind::is_hook")]
    pub kind: HookKind,
    /// The raw JSON Claude Code wrote to the hook's stdin.
    pub payload: Value,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookKind {
    /// A Claude Code hook event; the shim waits for a [`HookReply`].
    #[default]
    Hook,
    /// Claude Code's statusline input, forwarded fire-and-forget: the
    /// daemon sends no reply.
    Statusline,
}

impl HookKind {
    pub fn is_hook(&self) -> bool {
        *self == HookKind::Hook
    }
}

/// One line sent back to `claudia-hook`. `output` is printed verbatim to
/// stdout (Claude Code reads it as the hook's decision); `None` means
/// "no opinion" and the shim prints nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HookReply {
    pub output: Option<Value>,
}

// ───────────────────────────── state ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Sleeping,
    Idle,
    Done,
    Thinking,
    Compacting,
    Working,
    Error,
    NeedsInput,
}

impl Mood {
    /// Priority used to pick the crab's mood when several sessions run.
    pub fn priority(self) -> u8 {
        match self {
            Mood::Sleeping => 0,
            Mood::Idle => 1,
            Mood::Done => 2,
            Mood::Thinking => 3,
            Mood::Compacting => 4,
            Mood::Working => 5,
            Mood::Error => 6,
            Mood::NeedsInput => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Read,
    Edit,
    Run,
    Search,
    Web,
    Agent,
    Mcp,
    Plan,
    Ask,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub kind: ActivityKind,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionView {
    pub id: String,
    pub project: String,
    pub cwd: String,
    pub title: Option<String>,
    pub mood: Mood,
    pub activity: Option<Activity>,
    /// Claude's last message when the turn finished (for "ready for review").
    pub last_message: Option<String>,
    /// Claude is waiting on something the pet cannot answer (shown in app).
    pub awaiting_app: bool,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub protocol: u32,
    /// Aggregate mood across all sessions — what the crab should look like.
    pub mood: Mood,
    /// One-line status for the crab's speech bubble.
    pub headline: String,
    /// Session the headline refers to.
    pub focus_session: Option<String>,
    pub sessions: Vec<SessionView>,
    /// Pending prompts, oldest first. The first one is "the" card.
    pub prompts: Vec<PromptView>,
    pub dnd: bool,
    /// Claude plan usage. Empty until a statusline update or a usage-limit
    /// event arrives.
    #[serde(default)]
    pub usage: Usage,
}

/// Claude subscription usage, from the statusline (percentages) and hooks
/// (limit reached).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    #[serde(default)]
    pub five_hour: Option<UsageWindow>,
    #[serde(default)]
    pub seven_day: Option<UsageWindow>,
    #[serde(default)]
    pub spend: Option<SpendWindow>,
    /// Set while Claude is stopped by a usage limit.
    #[serde(default)]
    pub exhausted: Option<Exhaustion>,
    /// When the percentages were measured (0 = never).
    #[serde(default)]
    pub updated_at_ms: u64,
    /// Where they came from: "statusline" (Claude Code's statusline input)
    /// or "claude_code" (Claude Code's own usage cache in ~/.claude.json).
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageWindow {
    /// 0–100.
    pub used_percent: f64,
    /// Unix seconds.
    #[serde(default)]
    pub resets_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpendWindow {
    pub used_percent: f64,
    #[serde(default)]
    pub resets_at: Option<u64>,
    #[serde(default)]
    pub used_usd: Option<f64>,
    #[serde(default)]
    pub limit_usd: Option<f64>,
    #[serde(default)]
    pub period: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Exhaustion {
    /// Which limit: "five_hour", "seven_day", "spend", or "unknown" when
    /// only a hook reported it.
    pub limit: String,
    pub since_ms: u64,
    /// Unix seconds, when known.
    #[serde(default)]
    pub resets_at: Option<u64>,
    /// Claude Code will retry by itself when the limit resets.
    #[serde(default)]
    pub auto_resume: bool,
}

// ───────────────────────────── prompts ─────────────────────────────

pub type PromptId = u64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptView {
    pub id: PromptId,
    pub session_id: String,
    pub project: String,
    pub session_title: Option<String>,
    pub created_at_ms: u64,
    #[serde(flatten)]
    pub kind: PromptKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PromptKind {
    Permission(PermissionPrompt),
    Question(QuestionPrompt),
    Plan(PlanPrompt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyFormat {
    Text,
    Code,
    Diff,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionPrompt {
    pub tool_name: String,
    /// e.g. "Bash command", "Edit file", "Fetch".
    pub title: String,
    /// e.g. the file path, URL, or the command's description.
    pub subtitle: Option<String>,
    pub body: Option<String>,
    pub body_format: BodyFormat,
    /// Mirrors Claude Code's "Do you want to proceed?" options.
    pub allow_label: String,
    /// Present when Claude Code offered "don't ask again" rules.
    pub always_label: Option<String>,
    pub deny_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub question: String,
    #[serde(default)]
    pub header: String,
    pub options: Vec<QuestionOption>,
    #[serde(default, rename = "multiSelect", alias = "multi_select")]
    pub multi_select: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionPrompt {
    pub questions: Vec<Question>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanPrompt {
    /// Markdown plan text.
    pub plan: String,
}

// ───────────────────────────── answers ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionChoice {
    Allow,
    AllowAlways,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answer {
    Permission {
        choice: PermissionChoice,
        /// Optional "tell Claude what to do differently" text on deny.
        #[serde(default)]
        message: Option<String>,
    },
    Question {
        /// question text → chosen labels (or one free-text "Other" answer).
        answers: BTreeMap<String, Vec<String>>,
    },
    Plan {
        approve: bool,
        #[serde(default)]
        feedback: Option<String>,
    },
}

// ───────────────────────────── frontend channel ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    State(StateSnapshot),
    /// A prompt was answered somewhere (pet, app, or timed out) — lets the
    /// frontend play a reaction. `by` is "pet", "elsewhere" or "released".
    Resolved { id: PromptId, by: String },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        client: String,
        #[serde(default)]
        version: Option<String>,
    },
    Answer {
        id: PromptId,
        answer: Answer,
    },
    /// "Answer in Claude app instead" — hand the prompt back to Claude Code.
    Release { id: PromptId },
    /// Clear a session's "done / ready for review" state.
    Dismiss { session_id: String },
    SetDnd { on: bool },
    /// Stop the daemon (waiting prompts go back to Claude). The app
    /// relaunches it: used by "Restart daemon" and "Repair connection".
    Shutdown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_view_flattens_kind() {
        let p = PromptView {
            id: 1,
            session_id: "s".into(),
            project: "p".into(),
            session_title: None,
            created_at_ms: 0,
            kind: PromptKind::Plan(PlanPrompt { plan: "# hi".into() }),
        };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["kind"], "plan");
        assert_eq!(v["plan"], "# hi");
    }

    #[test]
    fn version_1_compatibility() {
        // A v1 snapshot (no usage) still parses.
        let v1 = r#"{"protocol":1,"mood":"idle","headline":"Idle","focus_session":null,"sessions":[],"prompts":[],"dnd":false}"#;
        let s: StateSnapshot = serde_json::from_str(v1).unwrap();
        assert_eq!(s.usage, Usage::default());
        // A v1 shim request (no kind) is a hook; hooks serialize without kind.
        let r: HookRequest = serde_json::from_str(r#"{"token":"t","payload":{}}"#).unwrap();
        assert_eq!(r.kind, HookKind::Hook);
        assert!(!serde_json::to_string(&r).unwrap().contains("kind"));
        let r: HookRequest = serde_json::from_str(r#"{"token":"t","kind":"statusline","payload":{}}"#).unwrap();
        assert_eq!(r.kind, HookKind::Statusline);
    }

    #[test]
    fn client_msgs_parse() {
        let m: ClientMsg = serde_json::from_str(
            r#"{"type":"answer","id":3,"answer":{"kind":"permission","choice":"allow_always"}}"#,
        )
        .unwrap();
        assert!(matches!(
            m,
            ClientMsg::Answer { id: 3, answer: Answer::Permission { choice: PermissionChoice::AllowAlways, .. } }
        ));
        let q: Question = serde_json::from_str(
            r#"{"question":"Q?","header":"H","options":[{"label":"a","description":"d"}],"multiSelect":true}"#,
        )
        .unwrap();
        assert!(q.multi_select);
    }
}
