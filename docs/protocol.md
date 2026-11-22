# Claudia protocol (v2)

Claudia is split so that **only the frontend is platform-specific**:

```
Claude Code ──hook──▶ claudia-hook ──TCP :47824──▶ claudiad ◀──WebSocket :47823──▶ frontend
            ◀─stdout─┘                              (Rust, any OS)                  (Swift today)
```

The Rust types are the source of truth: `crates/claudia-protocol/src/lib.rs`.
Everything listens on `127.0.0.1` only. Every connection must present the
token stored in `~/.claudia/token` (mode 0600, created by `claudiad`).

## Files

| Path | Purpose |
|---|---|
| `~/.claudia/token` | shared secret |
| `~/.claudia/config.json` | optional: `ws_port`, `hook_port`, `intercept_pretooluse_prompts`, `log_events` |
| `~/.claudia/bin/claudia-hook` | hook shim that `install-hooks` points settings.json at |
| `~/.claudia/events.jsonl` | raw hook payloads when `log_events` is on |
| `~/.claudia/statusline.json` | the user's own `statusLine`, saved by `install-statusline` and restored by `uninstall-statusline` |

A running daemon re-reads `config.json` within a second. `log_events` and
`intercept_pretooluse_prompts` apply at once; a port change makes the daemon
release held prompts and exit, so the frontend can start it on the new ports.
Change settings with `claudiad config KEY VALUE`, which validates them and
keeps keys it doesn't know. `claudiad status --json` reports everything a
settings screen needs.

`CLAUDIA_HOME` overrides `~/.claudia` for the daemon, the shim and the macOS app.

## Hook channel (shim → daemon)

The shim sends one line: `{"token": "...", "payload": <hook stdin JSON>}\n`.
A `"kind"` field says what the payload is: absent or `"hook"` for a hook
event, `"statusline"` for Claude Code's statusline input (see Usage below).
The daemon replies with one line: `{"output": <JSON or null>}\n`. A non-null
`output` is printed to stdout as the hook's decision.

The daemon replies **immediately** to observer events. It holds the
connection open only for prompts:

- `PermissionRequest` (always held while a frontend is connected and Do Not Disturb is off);
- `PreToolUse` for `AskUserQuestion` / `ExitPlanMode`, only when `intercept_pretooluse_prompts` is on.

If the shim's connection closes while a prompt is held (Claude killed the
hook, for example because you answered in the Claude app), the prompt is
dropped.

For `"kind":"statusline"` the daemon sends **no** reply: `claudia-hook
--statusline` writes the line and moves on, then runs the user's own
statusline command (from `statusline.json`) with the same stdin and passes
its stdout and exit code through.

The shim never blocks Claude. Any error (daemon down, bad token, timeout) means
it prints nothing and exits 0.

## Frontend channel (WebSocket)

Connect to `ws://127.0.0.1:47823/ws`, sending either `Authorization: Bearer <token>` or `?token=<token>`.
`GET /health` needs no auth and returns `{"ok":true,"app":"claudiad","protocol":2,"version":"0.2.0"}`.

### Server → client

```jsonc
{"type":"state", "protocol":2, "mood":"working", "headline":"Editing main.rs · claudia",
 "focus_session":"abc", "dnd":false,
 "sessions":[{"id":"abc","project":"claudia","cwd":"/…","title":"Fix bug","mood":"working",
              "activity":{"kind":"edit","text":"Editing main.rs"},"last_message":null,
              "awaiting_app":false,"updated_at_ms":1763820000000}],
 "prompts":[ /* PromptView, oldest first; render prompts[0] */ ],
 "usage":{ /* see Usage; absent from protocol 1 daemons */ }}

{"type":"resolved","id":7,"by":"pet"|"elsewhere"|"released"}
{"type":"error","message":"…"}
```

The full `state` is re-sent on every change, so a frontend can simply re-render it.

- **mood:** `sleeping` `idle` `done` `thinking` `compacting` `working` `error` `needs_input`
- **activity.kind:** `read` `edit` `run` `search` `web` `agent` `mcp` `plan` `ask` `other`

**PromptView** shares `id`, `session_id`, `project`, `session_title` and `created_at_ms`, plus one of:

```jsonc
{"kind":"permission","tool_name":"Bash","title":"Bash command","subtitle":"Run tests",
 "body":"cargo test","body_format":"code"|"diff"|"text"|"json",
 "allow_label":"Yes","always_label":"Yes, and don't ask again for Bash(cargo test:*)"|null,
 "deny_label":"No, and tell Claude what to do differently"}
{"kind":"question","questions":[{"question":"…","header":"…","multiSelect":false,
                                 "options":[{"label":"…","description":"…"}]}]}
{"kind":"plan","plan":"# markdown"}
```

### Client → server

```jsonc
{"type":"hello","client":"my-frontend","version":"1.0"}
{"type":"answer","id":7,"answer":{"kind":"permission","choice":"allow"|"allow_always"|"deny","message":"optional"}}
{"type":"answer","id":8,"answer":{"kind":"question","answers":{"<question text>":["label", "…"]}}}
{"type":"answer","id":9,"answer":{"kind":"plan","approve":false,"feedback":"optional"}}
{"type":"release","id":7}          // "Answer in Claude app": hand back to Claude's own UI
{"type":"dismiss","session_id":"abc"}  // clear "done"
{"type":"set_dnd","on":true}
{"type":"shutdown"}                // stop the daemon (held prompts are released); restart it yourself
```

When the last frontend disconnects, every held prompt is released.

### Usage

```jsonc
"usage": {
  "five_hour": {"used_percent": 42.0, "resets_at": 1763830000},   // unix seconds; null if unknown
  "seven_day": {"used_percent": 13.0, "resets_at": 1764300000},
  "spend": {"used_percent": 20.0, "resets_at": null, "used_usd": 4.0, "limit_usd": 20.0, "period": "month"},
  "exhausted": {"limit": "five_hour", "since_ms": 1763820000000, "resets_at": 1763830000, "auto_resume": true},
  "updated_at_ms": 1763820000000,       // when the numbers were measured
  "source": "claude_code"               // or "statusline"
}
```

Every field may be missing or `null`. Percentages come from two places, and
the newer reading wins:

- **`claude_code`:** Claude Code caches the account's usage in
  `~/.claude.json` (`cachedUsageUtilization`; `$CLAUDE_CONFIG_DIR/.claude.json`
  for another profile). The daemon re-reads it when the file changes, which
  works in the Claude desktop app too. The format is undocumented, so the
  daemon ignores anything it doesn't recognise. Config
  `usage_from_claude_code` (default `true`) turns this off.
- **`statusline`:** the optional statusline wrapper, which gets the numbers
  after every reply but only where a statusline runs (the terminal, not the
  desktop app).

Claude Code reports usage only for Claude subscriptions. `exhausted` also comes from hooks: a `StopFailure` with
`error: "rate_limit"` sets it, and such a stop is **not** an `error` mood.
It clears when Claude Code reports `quota_auto_resume_fired`, when a tool
runs or a turn ends normally, when `resets_at` passes, or (when the
statusline set it) when every window drops below 100%.

There is no `exhausted` mood: older frontends would fail to decode one. A
frontend shows the exhausted look itself: priority is `needs_input`, then
exhausted, then `error`, then everything else.

## Sprite asset (`assets/crab/crab.json`)

The crab's pixel art and animations are shared data, so every frontend shows
the same crab. The style is the flat Claude mascot: one colour, a rectangle
body, square eyes and hand nubs, and four thin legs; the character comes from
motion (bobbing, leg stretch and squash, jumps) rather than detail. The file is generated by `tools/make_crab_sprites.py` (edit that
file, then rerun it) and validated by `cargo test`.

```jsonc
{
  "width": 26, "height": 28,                  // canvas in pixels; draw at an integer scale (macOS uses 4)
  "palette": {"o": "#DD775B", "k": "#1F1D1C", …},     // one char → #RRGGBB or #RRGGBBAA
  "parts": {"body": {"x": 3, "y": 12, "rows": ["oooooooooooooooooooo", …]}, …},  // "." = transparent
  "animations": {
    "idle": {"loop": true, "frames": [{"ms": 700, "layers": [["leg.4",5,0], …, ["body",0,0], ["eyes.open",0,0]]}, …]}
  },
  "moods": {"idle": "idle", "working": "work.other", …},       // mood → looping animation
  "activities": {"run": "work.run", "edit": "work.edit", …},   // used while mood is "working"
  "transitions": {"enter_needs_input": "surprise", "leave_sleeping": "wake",
                  "activity_change": "work.{kind}.catch"},      // one-shots
  "states": {"usage_exhausted": "usage_exhausted"}             // looks the frontend derives itself
}
```

Playing it:

- **Drawing a frame:** draw its `layers` in order. Each layer is `[part, dx, dy]`. Draw each non-`.` pixel of the part at `(part.x + col + dx, part.y + row + dy)`.
- **Choosing the animation:** pick it from `moods[mood]`. While the mood is `working`, use `activities[activity.kind]` instead.
- **Transitions:** when the mood or activity changes, play the matching transition once (if there is one), then loop the new animation. For `activity_change`, `{kind}` is the activity animation name without `work.`.
  - `enter_needs_input`: plays when the crab starts needing input.
  - `leave_sleeping`: plays when the crab wakes from sleeping.
  - `activity_change`: plays when the crab starts a new kind of tool.
- **Timing:** frame timing comes from `ms`. Non-looping animations hold their last frame.

## Writing a new frontend

1. Start or attach to `claudiad`: check `/health`, and if it is down spawn `claudiad run`.
2. Read the token, open the WebSocket and render each `state`.
3. Draw the crab from `mood` and `focus.activity.kind` using the sprite asset above. Show `headline` in a bubble.
4. While `usage.exhausted` is set and the mood isn't `needs_input`, play `states.usage_exhausted`.
5. If `prompts` is non-empty, render `prompts[0]` as a card and send `answer` or `release`.
6. Keep the window always on top, without activating, on every desktop.

[platforms.md](platforms.md) lists what each platform has to provide.

See `macos/ClaudiaPet` for the reference implementation (`CrabSprite.swift`
loads and plays the sheet).
