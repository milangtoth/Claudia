//! Platform-independent brain of Claudia: turns Claude Code hook events into
//! a crab mood, keeps the queue of prompts waiting for an answer, and builds
//! the hook output for an answer. No I/O and no clocks — callers pass `now`.

pub mod describe;
pub mod output;

use claudia_protocol::*;
use output::{HookSource, Shape};
use serde_json::Value;
use std::collections::BTreeMap;

pub use output::build as build_output;

#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Also hold `PreToolUse` for AskUserQuestion / ExitPlanMode (for hosts
    /// where those never reach `PermissionRequest`). This blocks the host's
    /// own UI until the pet answers or releases, so it is off by default.
    pub intercept_pretooluse_prompts: bool,
    /// Idle sessions fall asleep after this long without events.
    pub sleep_after_ms: u64,
    /// "Done" turns back into idle after this long.
    pub done_for_ms: u64,
    /// Thinking/Working with no events for this long is assumed dead.
    pub busy_stale_ms: u64,
    pub error_for_ms: u64,
    /// Sessions with no events for this long are forgotten.
    pub forget_after_ms: u64,
    /// After a tool finishes, keep showing it this long before "thinking",
    /// so fast tools stay visible and back-to-back tools don't flicker.
    pub settle_ms: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            intercept_pretooluse_prompts: false,
            sleep_after_ms: 5 * 60_000,
            done_for_ms: 30 * 60_000,
            busy_stale_ms: 15 * 60_000,
            error_for_ms: 10_000,
            forget_after_ms: 6 * 3_600_000,
            settle_ms: 1_500,
        }
    }
}

#[derive(Debug, Clone)]
struct Session {
    id: String,
    cwd: String,
    title: Option<String>,
    mood: Mood,
    activity: Option<Activity>,
    last_message: Option<String>,
    awaiting_app: bool,
    subagents: u32,
    updated_at_ms: u64,
    mood_since_ms: u64,
    /// While `Working` after a tool finished: when to fall back to thinking.
    settle_at_ms: Option<u64>,
}

impl Session {
    fn project(&self) -> String {
        let b = describe::basename(&self.cwd);
        if b.is_empty() { "Claude".into() } else { b }
    }

    fn set_mood(&mut self, mood: Mood, now: u64) {
        if self.mood != mood {
            self.mood = mood;
            self.mood_since_ms = now;
        }
    }
}

#[derive(Debug, Clone)]
struct Pending {
    view: PromptView,
    source: HookSource,
    shape: Shape,
    tool_name: String,
    tool_input: Value,
    suggestions: Option<Value>,
}

/// What the caller must do after feeding a hook event in.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HookOutcome {
    /// Keep the hook connection open until this prompt is answered.
    pub hold: Option<PromptId>,
    /// Prompts that were evidently answered in Claude itself; release their
    /// waiting hooks with no output.
    pub resolved_elsewhere: Vec<PromptId>,
}

#[derive(Debug, Default)]
pub struct Engine {
    pub config: EngineConfig,
    sessions: BTreeMap<String, Session>,
    prompts: Vec<Pending>,
    next_id: PromptId,
    dnd: bool,
    usage: Usage,
    /// The current exhaustion came from the statusline (a window at 100%),
    /// not from a hook. Only then may lower statusline numbers clear it: a
    /// statusline run right after a rate-limit failure can still carry
    /// the older, lower percentages.
    exhausted_by_statusline: bool,
}

/// Exhaustion with no known reset time is dropped after this long (the
/// longest common window), so it can never stick forever.
const EXHAUSTED_MAX_MS: u64 = 5 * 60 * 60_000;

#[derive(Debug, PartialEq, Eq)]
pub enum AnswerError {
    UnknownPrompt,
    Invalid(String),
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

impl Engine {
    pub fn new(config: EngineConfig) -> Self {
        Self { config, next_id: 1, ..Default::default() }
    }

    pub fn dnd(&self) -> bool {
        self.dnd
    }

    pub fn set_dnd(&mut self, on: bool) {
        self.dnd = on;
    }

    pub fn pending_ids(&self) -> Vec<PromptId> {
        self.prompts.iter().map(|p| p.view.id).collect()
    }

    /// Feed one hook payload. `can_hold` is false when no frontend is
    /// connected — prompts then pass straight through to Claude's own UI.
    pub fn handle_hook(&mut self, payload: &Value, now: u64, can_hold: bool) -> HookOutcome {
        let can_hold = can_hold && !self.dnd;
        let mut out = HookOutcome::default();
        let Some(event) = str_field(payload, "hook_event_name") else { return out };
        let sid = str_field(payload, "session_id").unwrap_or("unknown").to_string();

        if event == "SessionEnd" {
            self.sessions.remove(&sid);
            out.resolved_elsewhere = self.drop_prompts(|p| p.view.session_id == sid);
            return out;
        }

        let session = self.sessions.entry(sid.clone()).or_insert_with(|| Session {
            id: sid.clone(),
            cwd: String::new(),
            title: None,
            mood: Mood::Idle,
            activity: None,
            last_message: None,
            awaiting_app: false,
            subagents: 0,
            updated_at_ms: now,
            mood_since_ms: now,
            settle_at_ms: None,
        });
        if let Some(cwd) = str_field(payload, "cwd") {
            if session.cwd.is_empty() || event == "SessionStart" {
                session.cwd = cwd.to_string();
            }
        }
        if let Some(t) = str_field(payload, "session_title").filter(|t| !t.is_empty()) {
            session.title = Some(t.to_string());
        }
        session.updated_at_ms = now;
        if event != "Notification" {
            session.awaiting_app = false;
            session.settle_at_ms = None;
        }

        let tool = str_field(payload, "tool_name").unwrap_or("").to_string();
        let input = payload.get("tool_input").cloned().unwrap_or(Value::Null);

        match event {
            "SessionStart" => {
                session.set_mood(Mood::Idle, now);
                session.activity = None;
            }
            "UserPromptSubmit" => {
                session.set_mood(Mood::Thinking, now);
                session.activity = None;
                session.last_message = None;
                out.resolved_elsewhere = self.drop_prompts(|p| p.view.session_id == sid);
            }
            "PreToolUse" => {
                session.set_mood(Mood::Working, now);
                session.activity = Some(describe::activity(&tool, &input));
                let interceptable = matches!(tool.as_str(), "AskUserQuestion" | "ExitPlanMode");
                if interceptable && self.config.intercept_pretooluse_prompts && can_hold {
                    out.hold = Some(self.add_prompt(&sid, HookSource::PreToolUse, &tool, input, None, now));
                }
            }
            "PermissionRequest" => {
                session.set_mood(Mood::Working, now);
                session.activity = Some(describe::activity(&tool, &input));
                if can_hold {
                    let sug = payload.get("permission_suggestions").cloned();
                    out.hold = Some(self.add_prompt(&sid, HookSource::PermissionRequest, &tool, input, sug, now));
                } else {
                    session.awaiting_app = true;
                }
            }
            "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => {
                // A tool ran, so Claude is answering again.
                self.usage.exhausted = None;
                if session.mood == Mood::Working && self.config.settle_ms > 0 {
                    session.settle_at_ms = Some(now + self.config.settle_ms);
                } else {
                    session.set_mood(Mood::Thinking, now);
                }
                out.resolved_elsewhere = self.resolve_matching(&sid, &tool, &input);
            }
            "SubagentStart" => {
                session.subagents += 1;
                session.set_mood(Mood::Working, now);
                let ty = str_field(payload, "agent_type").unwrap_or("subagent");
                session.activity = Some(Activity { kind: ActivityKind::Agent, text: format!("Running {ty} agent") });
            }
            "SubagentStop" => {
                session.subagents = session.subagents.saturating_sub(1);
            }
            "PreCompact" => {
                session.set_mood(Mood::Compacting, now);
                session.activity = None;
            }
            "PostCompact" => session.set_mood(Mood::Thinking, now),
            "Stop" => {
                self.usage.exhausted = None;
                session.set_mood(Mood::Done, now);
                session.activity = None;
                session.subagents = 0;
                session.last_message = str_field(payload, "last_assistant_message")
                    .map(|m| describe::truncate(m, 500))
                    .filter(|m| !m.is_empty());
                out.resolved_elsewhere = self.drop_prompts(|p| p.view.session_id == sid);
            }
            "StopFailure" if is_rate_limit(payload) => {
                // A usage limit is not a crash: the turn just ended. The
                // exhausted state lives in `usage`, not in the mood.
                session.set_mood(Mood::Idle, now);
                session.activity = None;
                session.subagents = 0;
                out.resolved_elsewhere = self.drop_prompts(|p| p.view.session_id == sid);
                self.mark_exhausted(now);
            }
            "StopFailure" => {
                session.set_mood(Mood::Error, now);
                session.activity = None;
                out.resolved_elsewhere = self.drop_prompts(|p| p.view.session_id == sid);
            }
            "Notification" => {
                let kind = str_field(payload, "notification_type").unwrap_or("");
                let has_card = self.prompts.iter().any(|p| p.view.session_id == sid);
                match kind {
                    "permission_prompt" | "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input"
                        if !has_card =>
                    {
                        session.awaiting_app = true;
                    }
                    "idle_prompt" if session.mood != Mood::Done => {
                        session.set_mood(Mood::Idle, now);
                        session.activity = None;
                    }
                    // Claude Code retried after a usage limit reset.
                    "quota_auto_resume_fired" => self.usage.exhausted = None,
                    // Auto-resume gave up or is off: stay exhausted until
                    // activity, a reset time or lower usage clears it.
                    "quota_auto_resume_stale" | "quota_auto_resume_disabled" => {
                        if let Some(e) = self.usage.exhausted.as_mut() {
                            e.auto_resume = false;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        out
    }

    fn add_prompt(
        &mut self,
        sid: &str,
        source: HookSource,
        tool: &str,
        input: Value,
        suggestions: Option<Value>,
        now: u64,
    ) -> PromptId {
        let id = self.next_id;
        self.next_id += 1;
        let session = &self.sessions[sid];
        let (shape, kind) = prompt_kind(tool, &input, suggestions.as_ref());
        self.prompts.push(Pending {
            view: PromptView {
                id,
                session_id: sid.to_string(),
                project: session.project(),
                session_title: session.title.clone(),
                created_at_ms: now,
                kind,
            },
            source,
            shape,
            tool_name: tool.to_string(),
            tool_input: input,
            suggestions,
        });
        id
    }

    fn drop_prompts(&mut self, pred: impl Fn(&Pending) -> bool) -> Vec<PromptId> {
        let ids: Vec<PromptId> = self.prompts.iter().filter(|p| pred(p)).map(|p| p.view.id).collect();
        self.prompts.retain(|p| !pred(p));
        ids
    }

    /// A tool finished: the matching prompt (if any) was answered in Claude.
    fn resolve_matching(&mut self, sid: &str, tool: &str, input: &Value) -> Vec<PromptId> {
        let same_tool: Vec<&Pending> =
            self.prompts.iter().filter(|p| p.view.session_id == sid && p.tool_name == tool).collect();
        let target = same_tool
            .iter()
            .find(|p| &p.tool_input == input)
            .or_else(|| if same_tool.len() == 1 { same_tool.first() } else { None })
            .map(|p| p.view.id);
        match target {
            Some(id) => self.drop_prompts(|p| p.view.id == id),
            None => vec![],
        }
    }

    /// The pet answered. Returns the hook output to print.
    pub fn answer(&mut self, id: PromptId, answer: &Answer) -> Result<Value, AnswerError> {
        let idx = self.prompts.iter().position(|p| p.view.id == id).ok_or(AnswerError::UnknownPrompt)?;
        let p = &self.prompts[idx];
        let out = output::build(p.source, p.shape, &p.tool_input, p.suggestions.as_ref(), answer)
            .map_err(AnswerError::Invalid)?;
        let p = self.prompts.remove(idx);
        if let Some(s) = self.sessions.get_mut(&p.view.session_id) {
            s.awaiting_app = false;
        }
        Ok(out)
    }

    /// Hand a prompt back to Claude's own UI, or forget one whose hook went
    /// away. Returns true if it existed.
    pub fn remove_prompt(&mut self, id: PromptId) -> bool {
        !self.drop_prompts(|p| p.view.id == id).is_empty()
    }

    pub fn dismiss(&mut self, session_id: &str, now: u64) {
        if let Some(s) = self.sessions.get_mut(session_id) {
            if matches!(s.mood, Mood::Done | Mood::Error) {
                s.set_mood(Mood::Idle, now);
                s.last_message = None;
            }
            s.awaiting_app = false;
        }
    }

    /// Time-based transitions (sleep, stale work, error flash). Returns true
    /// if anything visible changed.
    pub fn tick(&mut self, now: u64) -> bool {
        let c = self.config.clone();
        let mut changed = self.tick_usage(now);
        let before = self.sessions.len();
        self.sessions.retain(|_, s| now.saturating_sub(s.updated_at_ms) < c.forget_after_ms);
        changed |= before != self.sessions.len();
        for s in self.sessions.values_mut() {
            let quiet = now.saturating_sub(s.updated_at_ms);
            let in_mood = now.saturating_sub(s.mood_since_ms);
            if s.mood == Mood::Working && s.settle_at_ms.is_some_and(|t| now >= t) {
                s.settle_at_ms = None;
                s.set_mood(Mood::Thinking, now);
                changed = true;
                continue;
            }
            let next = match s.mood {
                Mood::Error if in_mood >= c.error_for_ms => Some(Mood::Idle),
                Mood::Done if in_mood >= c.done_for_ms => Some(Mood::Idle),
                Mood::Thinking | Mood::Working | Mood::Compacting if quiet >= c.busy_stale_ms => Some(Mood::Idle),
                Mood::Idle if quiet >= c.sleep_after_ms => Some(Mood::Sleeping),
                _ => None,
            };
            if let Some(m) = next {
                s.set_mood(m, now);
                if m != Mood::Done {
                    s.activity = None;
                }
                changed = true;
            }
        }
        changed
    }

    fn session_mood(&self, s: &Session) -> Mood {
        if s.awaiting_app || self.prompts.iter().any(|p| p.view.session_id == s.id) {
            Mood::NeedsInput
        } else {
            s.mood
        }
    }

    pub fn snapshot(&self) -> StateSnapshot {
        let mut sessions: Vec<SessionView> = self
            .sessions
            .values()
            .map(|s| SessionView {
                id: s.id.clone(),
                project: s.project(),
                cwd: s.cwd.clone(),
                title: s.title.clone(),
                mood: self.session_mood(s),
                activity: s.activity.clone(),
                last_message: s.last_message.clone(),
                awaiting_app: s.awaiting_app,
                updated_at_ms: s.updated_at_ms,
            })
            .collect();
        sessions.sort_by(|a, b| {
            b.mood.priority().cmp(&a.mood.priority()).then(b.updated_at_ms.cmp(&a.updated_at_ms))
        });

        let prompts: Vec<PromptView> = self.prompts.iter().map(|p| p.view.clone()).collect();
        // The focus is the session behind the first card, else the busiest.
        let focus = prompts
            .first()
            .and_then(|p| sessions.iter().find(|s| s.id == p.session_id))
            .or(sessions.first());
        let mood = focus.map(|s| s.mood).unwrap_or(Mood::Sleeping);
        let busy_others = sessions
            .iter()
            .filter(|s| Some(&s.id) != focus.map(|f| &f.id))
            .filter(|s| s.mood.priority() >= Mood::Thinking.priority())
            .count();

        let mut headline = match focus {
            None => "Zzz…".to_string(),
            Some(f) => {
                let core = match f.mood {
                    Mood::NeedsInput => match prompts.iter().find(|p| p.session_id == f.id).map(|p| &p.kind) {
                        Some(PromptKind::Permission(pp)) => format!("Needs your OK: {}", pp.title),
                        Some(PromptKind::Question(_)) => "Has a question for you".into(),
                        Some(PromptKind::Plan(_)) => "Plan ready for review".into(),
                        None => "Waiting for you in Claude".into(),
                    },
                    Mood::Working => f.activity.as_ref().map(|a| a.text.clone()).unwrap_or_else(|| "Working".into()),
                    Mood::Thinking => "Thinking…".into(),
                    Mood::Compacting => "Compacting context…".into(),
                    Mood::Done => "Done — ready for review".into(),
                    Mood::Error => "Hit an error".into(),
                    Mood::Idle => "Idle".into(),
                    Mood::Sleeping => "Zzz…".into(),
                };
                if matches!(f.mood, Mood::Sleeping) {
                    core
                } else {
                    format!("{core} · {}", f.project)
                }
            }
        };
        if self.usage.exhausted.is_some() && mood != Mood::NeedsInput {
            headline = "Claude usage limit reached".into();
        } else if busy_others > 0 {
            headline.push_str(&format!(" (+{busy_others} more)"));
        }

        StateSnapshot {
            protocol: PROTOCOL_VERSION,
            mood,
            headline,
            focus_session: focus.map(|s| s.id.clone()),
            sessions,
            prompts,
            dnd: self.dnd,
            usage: self.usage.clone(),
        }
    }

    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    /// Feed Claude Code's statusline input (its `rate_limits`). Returns true
    /// if anything changed.
    pub fn update_usage(&mut self, statusline: &Value, now: u64) -> bool {
        let Some(rl) = statusline.get("rate_limits").filter(|v| v.is_object()) else { return false };
        let spend = rl.get("spend_limit").and_then(|v| {
            let w = window(v)?;
            Some(SpendWindow {
                used_percent: w.used_percent,
                resets_at: w.resets_at,
                used_usd: v.get("used_usd").and_then(Value::as_f64),
                limit_usd: v.get("limit_usd").and_then(Value::as_f64),
                period: v.get("period").and_then(Value::as_str).map(str::to_string),
            })
        });
        let before = self.usage.clone();
        self.apply_windows(
            rl.get("five_hour").and_then(window),
            rl.get("seven_day").and_then(window),
            spend,
            now,
            "statusline",
            now,
        );
        // Statusline runs are frequent: a new timestamp alone isn't worth
        // publishing.
        let mut a = before;
        a.updated_at_ms = self.usage.updated_at_ms;
        a.source = self.usage.source.clone();
        a != self.usage
    }

    /// Feed `~/.claude.json`, where Claude Code caches the account's usage
    /// (`cachedUsageUtilization`). Used only when it is newer than what we
    /// have, so a fresher statusline reading wins. Returns true if anything
    /// changed. The format is Claude Code's own and undocumented: anything
    /// unexpected is ignored.
    pub fn update_usage_from_claude_code(&mut self, claude_json: &Value, now: u64) -> bool {
        let Some(cache) = claude_json.get("cachedUsageUtilization") else { return false };
        let Some(fetched) = cache.get("fetchedAtMs").and_then(Value::as_u64) else { return false };
        let Some(u) = cache.get("utilization").filter(|v| v.is_object()) else { return false };
        if fetched <= self.usage.updated_at_ms {
            return false;
        }
        let cached_window = |key: &str| -> Option<UsageWindow> {
            let w = u.get(key)?;
            let p = w.get("utilization")?.as_f64()?;
            Some(UsageWindow {
                used_percent: p.clamp(0.0, 100.0),
                resets_at: w.get("resets_at").and_then(Value::as_str).and_then(parse_rfc3339),
            })
        };
        let spend = u.get("extra_usage").filter(|e| e.get("is_enabled") == Some(&Value::Bool(true))).and_then(|e| {
            Some(SpendWindow {
                used_percent: e.get("utilization")?.as_f64()?.clamp(0.0, 100.0),
                resets_at: None,
                used_usd: None,
                limit_usd: None,
                period: Some("month".into()),
            })
        });
        let (five, seven) = (cached_window("five_hour"), cached_window("seven_day"));
        if five.is_none() && seven.is_none() && spend.is_none() {
            return false;
        }
        let before = self.usage.clone();
        self.apply_windows(five, seven, spend, fetched, "claude_code", now);
        before != self.usage
    }

    /// Forget the percentages if they came from `source` (when that source
    /// is turned off). Returns true if anything changed.
    pub fn clear_usage_source(&mut self, source: &str) -> bool {
        if self.usage.source.as_deref() != Some(source) {
            return false;
        }
        let exhausted = if self.exhausted_by_statusline { None } else { self.usage.exhausted.take() };
        self.usage = Usage { exhausted, ..Default::default() };
        self.exhausted_by_statusline = false;
        true
    }

    fn apply_windows(
        &mut self,
        five: Option<UsageWindow>,
        seven: Option<UsageWindow>,
        spend: Option<SpendWindow>,
        measured_at: u64,
        source: &str,
        now: u64,
    ) {
        self.usage.five_hour = five;
        self.usage.seven_day = seven;
        self.usage.spend = spend;
        self.usage.updated_at_ms = measured_at;
        self.usage.source = Some(source.into());
        // A window that already reset is empty, however old the reading.
        self.tick_usage(now);
        match self.full_window() {
            // A window at 100% means Claude is stopped, hook or not.
            Some((limit, resets_at)) => {
                let since = self.usage.exhausted.as_ref().map_or(now, |e| e.since_ms);
                let auto = self.usage.exhausted.as_ref().is_some_and(|e| e.auto_resume);
                if self.usage.exhausted.is_none() {
                    self.exhausted_by_statusline = true;
                }
                self.usage.exhausted =
                    Some(Exhaustion { limit: limit.into(), since_ms: since, resets_at, auto_resume: auto });
            }
            // Every reported window is below 100%: a limit the percentages
            // reported is gone.
            None if self.exhausted_by_statusline => self.usage.exhausted = None,
            None => {}
        }
    }

    /// The fullest window at 100%, if any.
    fn full_window(&self) -> Option<(&'static str, Option<u64>)> {
        let u = &self.usage;
        [
            ("five_hour", u.five_hour.as_ref().map(|w| (w.used_percent, w.resets_at))),
            ("seven_day", u.seven_day.as_ref().map(|w| (w.used_percent, w.resets_at))),
            ("spend", u.spend.as_ref().map(|w| (w.used_percent, w.resets_at))),
        ]
        .into_iter()
        .filter_map(|(name, w)| w.filter(|(p, _)| *p >= 100.0).map(|(_, r)| (name, r)))
        // The window that resets last is the one that keeps Claude stopped.
        .max_by_key(|(_, r)| r.unwrap_or(0))
    }

    fn mark_exhausted(&mut self, now: u64) {
        let (limit, resets_at) = self.full_window().unwrap_or(("unknown", None));
        self.exhausted_by_statusline = false;
        self.usage.exhausted = Some(Exhaustion {
            limit: limit.into(),
            since_ms: self.usage.exhausted.as_ref().map_or(now, |e| e.since_ms),
            resets_at,
            // Claude Code retries by itself unless a notification says not.
            auto_resume: true,
        });
    }

    fn tick_usage(&mut self, now: u64) -> bool {
        let secs = now / 1000;
        let mut changed = false;
        // A window whose reset time has passed is empty again.
        for w in [&mut self.usage.five_hour, &mut self.usage.seven_day] {
            if let Some(x) = w.as_mut().filter(|x| x.resets_at.is_some_and(|r| r <= secs)) {
                x.used_percent = 0.0;
                x.resets_at = None;
                changed = true;
            }
        }
        if let Some(x) = self.usage.spend.as_mut().filter(|x| x.resets_at.is_some_and(|r| r <= secs)) {
            x.used_percent = 0.0;
            x.resets_at = None;
            changed = true;
        }
        if let Some(e) = &self.usage.exhausted {
            let over = match e.resets_at {
                Some(r) => r <= secs,
                None => now.saturating_sub(e.since_ms) >= EXHAUSTED_MAX_MS,
            };
            if over {
                self.usage.exhausted = None;
                changed = true;
            }
        }
        changed
    }
}

fn window(v: &Value) -> Option<UsageWindow> {
    let p = v.get("used_percentage").and_then(Value::as_f64)?;
    Some(UsageWindow {
        used_percent: p.clamp(0.0, 100.0),
        resets_at: v.get("resets_at").and_then(Value::as_u64),
    })
}

/// Unix seconds from an RFC 3339 time such as
/// "2026-11-23T00:40:00.672490+00:00" (fraction and offset optional, `Z` ok).
pub fn parse_rfc3339(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r)?.parse().ok() };
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        let digits = r.bytes().take_while(u8::is_ascii_digit).count();
        rest = &r[digits..];
    }
    let offset = match rest {
        "" | "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let r = &rest[1..];
            if r.len() != 5 || r.as_bytes()[2] != b':' {
                return None;
            }
            sign * (r[0..2].parse::<i64>().ok()? * 3600 + r[3..5].parse::<i64>().ok()? * 60)
        }
    };
    // Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + sec - offset).ok()
}

/// `StopFailure` caused by a usage limit (`error` is "rate_limit", or an
/// object whose type is).
fn is_rate_limit(payload: &Value) -> bool {
    match payload.get("error") {
        Some(Value::String(s)) => s == "rate_limit",
        Some(Value::Object(o)) => o.get("type").and_then(Value::as_str) == Some("rate_limit"),
        _ => false,
    }
}

fn prompt_kind(tool: &str, input: &Value, suggestions: Option<&Value>) -> (Shape, PromptKind) {
    if tool == "AskUserQuestion" {
        if let Some(qs) = input
            .get("questions")
            .and_then(|q| serde_json::from_value::<Vec<Question>>(q.clone()).ok())
            .filter(|q| !q.is_empty())
        {
            return (Shape::Question, PromptKind::Question(QuestionPrompt { questions: qs }));
        }
    }
    if tool == "ExitPlanMode" {
        let plan = str_field(input, "plan").unwrap_or("(no plan text)").to_string();
        return (Shape::Plan, PromptKind::Plan(PlanPrompt { plan }));
    }
    let s = describe::permission_summary(tool, input);
    (
        Shape::Permission,
        PromptKind::Permission(PermissionPrompt {
            tool_name: tool.to_string(),
            title: s.title,
            subtitle: s.subtitle,
            body: s.body,
            body_format: s.body_format,
            allow_label: "Yes".into(),
            always_label: suggestions.and_then(describe::always_label),
            deny_label: "No, and tell Claude what to do differently".into(),
        }),
    )
}
