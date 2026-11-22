# Claudia 🦀

A desktop pet for Claude Code. A pixel crab in the Claude Code style floats
above all your windows and reacts to what Claude is doing:

| Crab | Meaning |
|---|---|
| asleep, Zzz | no active sessions |
| looking up, thought dots | thinking |
| scuttling, with a tool badge | reading, editing, running, searching… |
| bouncing "!" | Claude needs you |
| claws up, sparkle | done, ready for review |
| dizzy | something failed |

When Claude needs input, the crab shows the same prompt as the Claude app and
sends your answer straight back to Claude, so you never switch windows:

- **permission requests:** Yes / Yes, don't ask again / No, with feedback;
- **AskUserQuestion:** single choice, multiple choice, or "Other";
- **plan approval** (ExitPlanMode).

You can still answer in the Claude app instead. Whichever answers first wins,
and the crab's card disappears.

## Build and run (macOS 14+)

```bash
./macos/build-app.sh
```

```bash
open dist/Claudia.app
```

Then open the crab's menu-bar icon and choose **Install Claude Code Hooks…**,
or run this from a terminal:

```bash
dist/Claudia.app/Contents/Resources/bin/claudiad install-hooks
```

This adds Claudia's hooks to `~/.claude/settings.json`, keeps everything
already there, and saves a backup as `settings.json.claudia-bak`. To remove
them, run `claudiad uninstall-hooks`. New Claude sessions pick up the hooks.

### Using it

- Drag the crab anywhere. Click it to list sessions, or to focus the pending card.
- **⌥⌘C** focuses the top card from any app. Then **1–4** picks an option,
  **Return** confirms and **Esc** denies. Focus returns to your app afterwards.
- Menu bar options: Hide/Show, Do Not Disturb (prompts go only to the Claude
  app), Reset Position, Launch at Login.

## Architecture

```
crates/claudia-protocol  wire types (the contract every frontend speaks)
crates/claudia-core      pure logic: events → mood/headline, prompt queue, answer → hook JSON
crates/claudiad          daemon (tokio/axum): hook listener + WebSocket hub + hook installer
crates/claudia-hook      tiny shim Claude Code runs per hook event; never blocks Claude
macos/ClaudiaPet         SwiftUI/AppKit frontend (floating NSPanel, sprite crab, prompt cards)
assets/crab/crab.json    the crab's pixel art and animations, shared by every frontend
tools/make_crab_sprites.py  source of truth for the art: edit it, then rerun it to regenerate crab.json
tools/make_app_icon.swift   renders the app icon from crab.json (build-app.sh runs it)
```

Everything except `macos/` is portable Rust. A Windows or Linux pet only needs
a new frontend that speaks [docs/protocol.md](docs/protocol.md).

### Safety

- The pet never approves anything on its own. Every allow comes from your click or keypress.
- Claude Code still applies your deny and ask rules after a hook allows something.
- Sockets bind to `127.0.0.1` and require the token in `~/.claudia/token`.
- If the daemon or pet isn't running, the hook exits silently and Claude behaves normally.
- Quitting the pet hands any open prompts back to the Claude app.

### Configuration: `~/.claudia/config.json`

```json
{ "ws_port": 47823, "hook_port": 47824, "intercept_pretooluse_prompts": false, "log_events": false }
```

- `intercept_pretooluse_prompts`: answer AskUserQuestion and plans through
  `PreToolUse`. Only needed if your Claude host doesn't send them through
  `PermissionRequest`. It blocks the host's own question UI until the pet
  answers or you click "Answer in Claude app".
- `log_events`: append raw hook payloads to `~/.claudia/events.jsonl`. Useful for debugging.

## Development

```bash
cargo test --workspace
```

```bash
CLAUDIA_BIN_DIR=$PWD/target/release swift run --package-path macos/ClaudiaPet
```

To review the art, render every frame of every animation into one image
(add animation-name prefixes such as `idle work.` to filter, and set
`CLAUDIA_SHEET_SCALE=8` to zoom in):

```bash
python3 tools/make_crab_sprites.py && swift run --package-path macos/ClaudiaPet ClaudiaPet --render-sheet sheet.png
```

`CLAUDIA_SNAPSHOT_DIR=/some/dir` makes the macOS app write a PNG of its window
after every state change, which helps with UI work without Screen Recording
permission.
