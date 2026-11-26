<div align="center">

<img src="docs/images/app-icon.png" width="128" alt="Claudia app icon: an orange pixel crab on a charcoal tile">

# Claudia

**A desktop pet for Claude Code.**<br>
A little pixel crab that lives on top of your windows, shows what Claude is up to,<br>
and lets you answer Claude's prompts without leaving what you're doing.

[![Download](https://img.shields.io/github/v/release/milangtoth/Claudia?label=download&color=D97757)](https://github.com/milangtoth/Claudia/releases/latest)
[![macOS 14+](https://img.shields.io/badge/macOS-14%2B-000000?logo=apple&logoColor=white)](#requirements)
[![Rust](https://img.shields.io/badge/backend-Rust-DEA584?logo=rust&logoColor=white)](crates)
[![Swift](https://img.shields.io/badge/frontend-SwiftUI-F05138?logo=swift&logoColor=white)](macos/ClaudiaPet)
[![Claude Code hooks](https://img.shields.io/badge/works%20with-Claude%20Code-D97757)](https://docs.claude.com/en/docs/claude-code/hooks)
[![MIT License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

<br>

<img src="docs/images/crab-moods.gif" width="744" alt="The crab idling, thinking, editing with a pencil, asking for input, celebrating and sleeping">

</div>

---

## Why

Claude Code often works away in the background, and then quietly stops to wait
for you: a permission prompt, a question, a plan to approve. If its window is
hidden, you don't notice until you go and check.

Claudia sits in the corner of your screen, always on top. You can see at a
glance whether Claude is thinking, editing, running a command or done, and when
it needs you the crab hops up with the **same prompt the Claude app shows**.
Answer right there, and your reply goes straight back to Claude.

## Features

- 🦀 **An animated crab in Claude's own style:** flat pixel art, with a different
  animation for every state and a prop for every tool.
- 💬 **Answer prompts from the crab:**
  - permission requests, including "don't ask again" and "No, with feedback";
  - Claude's questions, with single or multiple choice and your own "Other" answer;
  - plan approval.
- ⌨️ **Keyboard first:** press **⌥⌘C** from any app, pick an option with **1–4**,
  and your focus goes right back to where you were.
- 🪟 **Always there, never in the way:** floats above full-screen apps and every
  Space, and clicks pass straight through the empty space around it.
- 🧵 **Several sessions at once:** prompts from every Claude session queue up in
  one place, each labelled with its project.
- 🔋 **Usage awareness:** see how much of your Claude plan you've used, get a
  heads-up at 80% and 95%, and a tired crab (not an error) when you hit the limit.
- ⚙️ **Set up without a terminal:** a setup assistant on first launch, and
  Settings to check, repair or change everything later.
- 🔒 **Local and safe:** nothing leaves your Mac, nothing is approved without
  you, and Claude works exactly as normal if Claudia isn't running.

## Meet the crab

<div align="center">
<table>
<tr>
<td align="center"><img src="docs/images/crab-idle.gif" width="120" alt="Idle crab bobbing and blinking"><br><sub><b>Idle</b></sub></td>
<td align="center"><img src="docs/images/crab-thinking.gif" width="120" alt="Thinking crab with a thought bubble"><br><sub><b>Thinking</b></sub></td>
<td align="center"><img src="docs/images/crab-working.gif" width="120" alt="Crab walking with a pencil"><br><sub><b>Editing</b></sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/crab-command.gif" width="120" alt="Crab typing on a tiny laptop"><br><sub><b>Running a command</b></sub></td>
<td align="center"><img src="docs/images/crab-subagent.gif" width="120" alt="Crab holding up a tiny crab"><br><sub><b>Running a subagent</b></sub></td>
<td align="center"><img src="docs/images/crab-needs-input.gif" width="120" alt="Crab jumping with an exclamation mark"><br><sub><b>Needs you</b></sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/crab-done.gif" width="120" alt="Crab celebrating with confetti"><br><sub><b>Done</b></sub></td>
<td align="center"><img src="docs/images/crab-error.gif" width="120" alt="Crab slumped under a rain cloud"><br><sub><b>Something failed</b></sub></td>
<td align="center"><img src="docs/images/crab-sleeping.gif" width="120" alt="Sleeping crab"><br><sub><b>Asleep</b></sub></td>
</tr>
<tr>
<td align="center" colspan="3"><img src="docs/images/crab-out-of-usage.gif" width="120" alt="Crab slumped under an empty battery"><br><sub><b>Out of usage</b></sub></td>
</tr>
</table>
</div>

The crab also holds a page while reading, a magnifying glass while searching, a
globe on the web, a clipboard while planning and a puzzle piece for MCP tools.
It tosses and catches the new prop each time Claude switches tools.

## Answer Claude without switching windows

<div align="center">
<img src="docs/images/card-permission.png" width="32%" alt="Permission prompt for a Bash command">
<img src="docs/images/card-edit.png" width="32%" alt="Permission prompt for a file edit, showing a diff">
<img src="docs/images/card-question.png" width="32%" alt="A question from Claude with three options">
</div>

Each card mirrors the prompt in the Claude app: the command or diff, the same
options and the same wording. You can still answer in the Claude app instead;
whichever you answer first wins, and the crab's card disappears.

## Requirements

- macOS 14 Sonoma or later, on Apple Silicon or Intel, or Windows 10 or 11
  (64-bit, preview)
- [Claude Code](https://docs.claude.com/en/docs/claude-code): the CLI, or the Code tab in the Claude desktop app

## Install

**1. Download**

Get **Claudia-x.y.z-macos.zip** from the
[latest release](https://github.com/milangtoth/Claudia/releases/latest), unzip
it, and move **Claudia.app** to your Applications folder.

**2. Open it**

Claudia isn't notarized by Apple yet, so macOS blocks it the first time you
open it. Open **System Settings → Privacy & Security**, scroll down to the
message about Claudia, and click **Open Anyway**. You only need to do this once.

<details>
<summary>Prefer the terminal?</summary>

```bash
xattr -dr com.apple.quarantine /Applications/Claudia.app
open /Applications/Claudia.app
```

</details>

The crab appears in the bottom-right corner, a crab icon appears in the menu
bar, and the setup assistant opens.

**3. Follow the setup assistant**

It connects Claudia to Claude Code, and optionally turns on notifications,
live usage updates in the terminal and launch at login. Connecting adds Claudia's hooks to
`~/.claude/settings.json`; everything already there is kept, and a backup is
saved next to it as `settings.json.claudia-bak`. Then start Claude on something
and watch the crab wake up.

You can rerun the assistant, or change any of it, from **Settings…** in the
menu-bar icon.

### Windows (preview)

1. Download **Claudia_x.y.z_x64-setup.exe** from the
   [latest release](https://github.com/milangtoth/Claudia/releases/latest) and
   run it. It installs for your user only and doesn't need admin rights.
2. The installer isn't signed yet, so SmartScreen warns about it. Click
   **More info → Run anyway**.
3. Follow the setup assistant, as on the Mac.

The crab sits above the taskbar. Its tray icon has Settings, Do Not Disturb
and Quit, and **Ctrl+Alt+Shift+C** brings a waiting card to the front.
Claude Code on Windows runs hooks through Git for Windows, which it needs
anyway.

### Build from source

You need [Rust](https://rustup.rs) (stable) and Xcode or the Xcode Command Line
Tools (Swift 5.10 or later).

```bash
git clone https://github.com/milangtoth/Claudia.git
cd Claudia
./macos/build-app.sh
open dist/Claudia.app
```

`./macos/build-app.sh --release` builds the universal (Apple Silicon and Intel)
app and the release zip instead. To install the hooks from a terminal, run
`dist/Claudia.app/Contents/Resources/bin/claudiad install-hooks`.

The Windows app is a [Tauri](https://tauri.app) app in `desktop/`. On Windows,
with Rust and the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`):

```bash
./desktop/prepare.sh --release            # builds claudiad and claudia-hook for bundling
cd desktop/src-tauri && cargo tauri build # writes the installer to target/release/bundle/nsis
```

## Usage

| | |
|---|---|
| **Move the crab** | Drag it anywhere. It remembers its spot. |
| **See all sessions** | Click the crab. |
| **Answer a prompt** | Click an option, or press **⌥⌘C** then **1–4**. **Return** confirms and **Esc** denies. |
| **Hand a prompt back to Claude** | Click **Answer in Claude app** on the card. |
| **Dismiss "Done"** | Click ✕ on the bubble. |
| **Pause the crab** | **Do Not Disturb** in the menu bar. Prompts then go only to the Claude app. |
| **Check usage** | Hover the crab, or open the menu-bar icon. See [Usage](#usage). |
| **Everything else** | **Settings…** in the menu bar (**⌘,**): hooks, notifications, ports, usage alerts, launch at login. |

### Usage

Claudia shows how much of your 5-hour and 7-day limits you've used: hover the
crab, open the menu-bar icon, or look in **Settings → Usage**. It reads the
numbers Claude Code already keeps in `~/.claude.json`, so this works in the
Claude desktop app and the terminal with nothing to set up. That file's format
isn't documented, so a Claude Code update could stop it working; you can turn
it off in Settings.

- **Live updates in the terminal (optional):** Claude Code also gives usage to
  its [statusline](https://docs.claude.com/en/docs/claude-code/statusline)
  after every reply. Turn on **Live updates from the terminal** in Settings and
  Claudia sits in front of your statusline: it reads the numbers, then runs your
  own statusline exactly as before (or shows a short usage line if you had
  none). Turning it off restores your original; if you changed it in the
  meantime, Claudia leaves yours alone. The desktop app doesn't run
  statuslines.
- **Alerts** come at 80% and 95%, once per level and limit window, and never
  during Do Not Disturb. Change the levels in **Settings → Usage**.
- **The limit-reached crab** comes from Claude Code's hooks, so it works even
  with both sources off.
- Usage is only reported for Claude subscriptions (such as Pro or Max).

## How it works

```mermaid
flowchart LR
    CC["Claude Code"] -- "hook event (JSON)" --> H["claudia-hook<br/><sub>tiny Rust shim</sub>"]
    H -- "loopback TCP" --> D["claudiad<br/><sub>Rust daemon</sub>"]
    D -- "WebSocket" --> F["Claudia.app<br/><sub>SwiftUI frontend</sub>"]
    F -- "your answer" --> D
    D -- "decision" --> H
    H -- "stdout" --> CC
```

1. Claude Code runs `claudia-hook` for every [hook event](https://docs.claude.com/en/docs/claude-code/hooks):
   sessions starting, tool calls, permission requests, finishing, and so on.
2. The hook passes the event to `claudiad`, which works out the crab's mood and
   what to show. For a prompt, it waits for your answer.
3. The macOS app draws the crab and the cards. When you answer, the decision goes
   back through the hook to Claude, in exactly the format Claude Code expects.

Everything except the macOS app is portable Rust, and the crab's art lives in
one shared file ([`assets/crab/crab.json`](assets/crab/crab.json)). A Windows or
Linux version only needs a new frontend that speaks the
[documented protocol](docs/protocol.md).

## Safety and privacy

- **You approve everything.** Claudia never answers on its own. Claude Code's own
  deny and ask rules still apply after you click allow.
- **Local only.** The daemon listens on `127.0.0.1` and requires a random token
  stored in `~/.claudia/token`. Nothing is sent anywhere else.
- **Fails safe.** If Claudia isn't running, the hook exits instantly and Claude
  works exactly as before. Quitting Claudia hands any open prompt back to the Claude app.

## Configuration

Everything below is also in **Settings → Claude Code**. From a terminal, use
`claudiad config` (it checks values and keeps the rest of the file); a running
Claudia picks up changes within a second:

```bash
claudiad config                 # show all settings
claudiad config log_events on   # change one; `default` resets it
```

The settings live in `~/.claudia/config.json`:

```json
{
  "ws_port": 47823,
  "hook_port": 47824,
  "intercept_pretooluse_prompts": false,
  "log_events": false,
  "usage_from_claude_code": true
}
```

| Key | What it does |
|---|---|
| `ws_port`, `hook_port` | Local ports used by the app and the hook. |
| `intercept_pretooluse_prompts` | Answer questions and plans through the `PreToolUse` hook. Only needed if your Claude host doesn't send them as permission requests. |
| `usage_from_claude_code` | Read plan usage from Claude Code's own cache in `~/.claude.json`. On by default. |
| `log_events` | Write every hook event to `~/.claudia/events.jsonl` for debugging. It includes commands and file contents, so leave it off normally. |

## Uninstall

In **Settings**, turn off live terminal updates if you turned them on (this
restores your own statusline) and click **Uninstall** next to the hooks. From a terminal, run
`claudiad uninstall-statusline` and `claudiad uninstall-hooks`. Only Claudia's
entries are removed. Then quit Claudia and delete `Claudia.app` and `~/.claudia`. On Windows,
uninstall Claudia from **Settings → Apps** after removing the hooks, then delete
`%USERPROFILE%\.claudia`.

## Development

```bash
cargo test --workspace                                      # protocol, engine, installers, end-to-end hook and statusline tests
./macos/test.sh                                             # Swift tests (usage alerts, sprites, panel geometry)
CLAUDIA_BIN_DIR=$PWD/target/release swift run --package-path macos/ClaudiaPet   # run the app from source
```

<details>
<summary><b>Project layout</b></summary>

```
crates/claudia-protocol      wire types: the contract every frontend speaks
crates/claudia-core          events → mood and headline, prompt queue, answer → hook output
crates/claudiad              daemon: hook listener, WebSocket hub, hook installer
crates/claudia-hook          the shim Claude Code runs for each hook event
macos/ClaudiaPet             SwiftUI/AppKit frontend: floating panel, crab, prompt cards
desktop/                     Tauri frontend for Windows: Rust shell (src-tauri) and HTML/JS UI (ui)
assets/crab/crab.json        the crab's pixel art and animations, shared by every frontend
tools/make_crab_sprites.py   source of the art; run it to regenerate crab.json
tools/make_app_icon.swift    renders the app icon from crab.json (build-app.sh runs it)
tools/make_readme_assets.swift  renders the GIFs and icon used in this README
docs/protocol.md             the hook and WebSocket protocol, and the sprite format
docs/platforms.md            what a Windows or Linux frontend has to provide
```

</details>

<details>
<summary><b>Working on the art</b></summary>

The art is defined in [`tools/make_crab_sprites.py`](tools/make_crab_sprites.py).
After editing it, regenerate the sheet and check every frame in one image:

```bash
python3 tools/make_crab_sprites.py
CLAUDIA_SHEET_SCALE=6 swift run --package-path macos/ClaudiaPet ClaudiaPet --render-sheet sheet.png
```

Add animation-name prefixes after the file name (for example `idle work.`) to
render only some animations. To refresh the README images, run
`swift tools/make_readme_assets.swift assets/crab/crab.json docs/images`.

</details>

<details>
<summary><b>Debugging tips</b></summary>

- `claudiad status` shows whether the daemon is running and the hooks and
  statusline are installed (`--json` for everything). **Settings → Claude Code →
  Copy Diagnostics** copies the same.
- `CLAUDIA_SNAPSHOT_DIR=/some/dir` makes the app save a PNG of its window after
  every change. This works without Screen Recording permission.
- `"log_events": true` in the config records every hook event Claudia receives.

</details>

## License

[MIT](LICENSE) © 2026 milangtoth

## Acknowledgements

- Inspired by the pets in OpenAI's Codex app.
- The crab's style follows Claude's mascot animations, as taken apart in
  [*Reverse-Engineering Claude AI's Mascot Animations*](https://tympanus.net/codrops/2026/05/05/reverse-engineering-claude-ais-mascot-animations-with-svg-and-gsap/) on Codrops.

<sub>Claudia is an unofficial fan project and is not affiliated with or endorsed by Anthropic. Claude and Claude Code are trademarks of Anthropic.</sub>
