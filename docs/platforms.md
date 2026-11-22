# Claudia on other platforms

Only macOS has a frontend today. This page is the checklist for a Windows or
Linux one. The backend already builds there: CI runs `cargo check` and the
engine and protocol tests on Linux and Windows.

## What is shared

| Piece | Crate | Platform notes |
|---|---|---|
| Wire types | `claudia-protocol` | Pure data. Keep it free of OS assumptions. |
| Engine (moods, prompts, usage) | `claudia-core` | Pure logic, no I/O. Keep it that way. |
| Daemon | `claudiad` | tokio + axum on `127.0.0.1`. Paths use `HOME` or `USERPROFILE`; file permissions are only tightened on Unix. |
| Hook shim | `claudia-hook` | std only. Runs the user's statusline through `sh -c` (Unix) or `cmd /C` (Windows). |
| Crab art | `assets/crab/crab.json` | Data; every frontend draws the same sprites. |

The contract is [protocol.md](protocol.md). A frontend never interprets
Claude Code events itself: it renders the daemon's `state`.

## What a frontend has to provide

1. **A floating window.** Transparent, borderless, always on top, never
   taking focus, on every virtual desktop and over full-screen apps.
   - macOS: a non-activating `NSPanel` at `.statusBar` level.
   - Windows: a layered `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` window.
   - Linux: X11 or Wayland differ. Wayland has no general always-on-top;
     a layer-shell overlay works on compositors that support it.
2. **Click-through outside the crab and cards.** Clicks on empty
   transparent areas must reach the app below. macOS toggles
   `ignoresMouseEvents` from the pointer position. Windows can use
   `WS_EX_TRANSPARENT` toggling or `WM_NCHITTEST` returning `HTTRANSPARENT`;
   X11 has input shapes.
3. **A stable crab.** Keep the crab's screen corner fixed while content
   above it grows or shrinks, and don't resize the window on hover (the
   macOS app reserves the bubble's space and fades it).
4. **A tray or menu-bar icon.** Show and hide, Do Not Disturb, Settings,
   Quit.
5. **A global hotkey** to focus the waiting prompt (macOS: ⌥⌘C), then
   1–9, Return and Esc to answer it.
6. **Notifications** for prompts while the crab is hidden, and for usage
   alerts. Ask for permission only when one is first due.
7. **Autostart** (macOS: `SMAppService`; Windows: the Run key or a Startup
   shortcut; Linux: an XDG autostart `.desktop` file).
8. **Daemon lifecycle.** Check `GET /health`; if it is down, spawn
   `claudiad run`; reconnect with backoff; read the port from
   `config.json` again before each attempt (a port change restarts the
   daemon).
9. **Setup without a terminal.** Run `claudiad install-hooks`,
   `install-statusline` and `config`, and read `claudiad status --json` to
   show what is set up.

## Packaging and security

- **Installers and signing:** macOS ships an ad-hoc signed zip (not yet
  notarized). Windows needs an installer and ideally Authenticode signing,
  or SmartScreen warns. Linux: AppImage, Flatpak or distro packages.
- **Firewall:** everything listens on `127.0.0.1` only, which should not
  trigger inbound firewall prompts. Never bind other interfaces.
- **Token:** `~/.claudia/token` is mode 0600 on Unix. On Windows the
  user profile ACLs apply; tighten them if the profile is shared.
- **Quarantine:** macOS strips `com.apple.quarantine` from the copied shim.
  Windows' equivalent is the Mark of the Web (`Zone.Identifier` stream) on
  downloaded files; the installer should not leave it on the shim.
- **Statusline shells:** Claude Code runs statusline commands through the
  user's shell. The shim mirrors that with `sh -c` and `cmd /C`. On Windows,
  check how Claude Code itself runs them (PowerShell vs `cmd`) before
  relying on this.
