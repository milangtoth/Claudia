# Changelog

All notable changes to Claudia are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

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

[0.1.1]: https://github.com/milangtoth/Claudia/releases/tag/v0.1.1
[0.1.0]: https://github.com/milangtoth/Claudia/releases/tag/v0.1.0
