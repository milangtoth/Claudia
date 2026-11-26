# Changelog

All notable changes to Claudia are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Claudia for Windows (preview): the crab, cards, tray icon, Settings and
  setup assistant as a [Tauri](https://tauri.app) app in `desktop/`, with a
  per-user installer. It speaks the same protocol and draws the same crab as
  the macOS app.

## [0.2.0] - 2026-11-22

### Added
- Settings window (menu bar → Settings…, ⌘,) with General, Claude Code, Usage
  and About tabs: hooks, daemon status and restart, connection repair, ports,
  event logging, notifications, prompt sound and launch at login, all applied
  without restarting.
- A setup assistant on first launch (rerun it from Settings → About).
- Usage awareness: your plan's 5-hour and 7-day usage in the bubble, menu and
  Settings, with alerts at 80% and 95% (configurable, silent during Do Not
  Disturb). Claudia reads the usage Claude Code caches in `~/.claude.json`,
  which works in the desktop app too, and optionally a statusline wrapper for
  live updates in terminal sessions (your own statusline keeps working and is
  restored exactly when you turn it off).
- A tired, empty-battery crab when Claude stops on a usage limit, with the
  reset time when known.
- `claudiad config` (including `usage_from_claude_code`), `claudiad status --json`, `claudiad --version`,
  `claudiad install-statusline` and `uninstall-statusline`.
- The daemon picks up `config.json` changes while running; a port change
  restarts it on the new ports.
- Swift tests, and CI checks of the backend on Linux and Windows.
- [docs/platforms.md](docs/platforms.md): what a Windows or Linux frontend needs.

### Fixed
- The crab no longer drops and gets its legs cut off when the status bubble
  wraps onto two lines: the panel is now sized for the wrapped text.
- Long question sets no longer run off the screen: the questions scroll, and
  the card's header and buttons stay in view.

### Changed
- A usage-limit stop no longer shows the error crab.
- Hook installation moved from the menu into Settings and the setup assistant.
- Protocol version 2 (adds usage, the statusline message and `shutdown`;
  version 1 apps and shims still work).

## [0.1.1] - 2026-11-22

### Fixed
- Setting `hook_port` in `~/.claudia/config.json` no longer disconnects the
  crab: the hook now reads the port from the config, not only from the
  `CLAUDIA_HOOK_PORT` environment variable.
- The crab and its status bubble no longer jump when the pointer passes over
  the crab. Showing the bubble on hover no longer resizes the panel, and the
  bubble waits a moment before hiding.
- The status bubble sits right above the crab instead of floating above the
  empty space the sprite keeps for props.

### Changed
- Claudia no longer asks for notification permission at launch. It asks the
  first time you hide the crab, since notifications are only sent while it's
  hidden.
- The app reports its real version to the daemon instead of a fixed "0.1.0".

## [0.1.0] - 2026-11-22

First public release.

### Added
- A floating, always-on-top pixel crab that shows what Claude Code is doing:
  idle, thinking, working (with a prop for each tool), needs input, done,
  error, compacting and asleep.
- Answer Claude's prompts from the crab: permission requests (including
  "don't ask again" and "No, with feedback"), questions (single choice,
  multiple choice and "Other") and plan approval.
- Keyboard control: ⌥⌘C focuses the top card from any app; 1–4, Return and Esc
  answer it.
- Prompts from several Claude sessions queue up in one place.
- Menu-bar item with Do Not Disturb, hook install and uninstall, and Launch at Login.
- Portable Rust backend (`claudiad`, `claudia-hook`) with a documented protocol
  and a shared sprite sheet, so other platforms only need a new frontend.

### Known limitations
- The app is not notarized: macOS asks you to allow it once in
  System Settings → Privacy & Security.
- Tested on macOS 26 on Apple Silicon. macOS 14–15 and Intel Macs are
  supported by the build but have not been tested on real hardware yet.

[0.2.0]: https://github.com/milangtoth/Claudia/releases/tag/v0.2.0
[0.1.1]: https://github.com/milangtoth/Claudia/releases/tag/v0.1.1
[0.1.0]: https://github.com/milangtoth/Claudia/releases/tag/v0.1.0
