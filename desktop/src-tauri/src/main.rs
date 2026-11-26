// No console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod daemon;
mod pet;
mod prefs;
mod tray;

use daemon::{CliResult, Connection, Daemon};
use prefs::Prefs;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

/// Brings the waiting card to the front (macOS: ⌥⌘C).
pub const FOCUS_SHORTCUT: &str = "ctrl+alt+shift+KeyC";

// MARK: commands

#[tauri::command]
async fn connection(app: AppHandle) -> Result<Connection, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Daemon>().ensure())
        .await
        .map_err(|e| e.to_string())?
}

/// The page sent `shutdown`: wait for our daemon to exit; the page's
/// reconnect loop then starts a new one.
#[tauri::command]
async fn daemon_stopped(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || app.state::<Daemon>().reap()).await;
}

#[tauri::command]
async fn cli(args: Vec<String>) -> Result<CliResult, String> {
    tauri::async_runtime::spawn_blocking(move || daemon::cli(&args)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_regions(app: AppHandle, regions: Vec<pet::Rect>) {
    *app.state::<pet::PetState>().rects.lock().unwrap() = regions;
}

#[tauri::command]
fn pet_ready(app: AppHandle) {
    if let Some(w) = app.get_webview_window(pet::LABEL) {
        pet::announce(&w);
    }
}

#[tauri::command]
fn set_interactive(app: AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window(pet::LABEL) {
        pet::set_interactive(&w, on);
    }
}

#[tauri::command]
fn notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    app.notification().builder().title(title).body(body).show().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_prefs(app: AppHandle) -> Value {
    app.state::<Prefs>().all()
}

#[tauri::command]
fn set_prefs(app: AppHandle, patch: Value) {
    app.state::<Prefs>().update(&patch);
    let _ = app.emit("prefs", app.state::<Prefs>().all());
}

#[tauri::command]
fn update_tray(app: AppHandle, info: tray::TrayInfo) {
    tray::update(&app, info);
}

#[tauri::command]
fn open_window(app: AppHandle, name: String) -> Result<(), String> {
    match name.as_str() {
        "settings" => open_settings(&app),
        "setup" => open_setup(&app),
        _ => return Err(format!("unknown window {name}")),
    }
    Ok(())
}

#[tauri::command]
fn set_hidden(app: AppHandle, hidden: bool) {
    apply_hidden(&app, hidden);
}

#[tauri::command]
fn reset_position(app: AppHandle) {
    pet::reset(&app);
}

#[tauri::command]
fn autostart(app: AppHandle, enable: Option<bool>) -> Result<bool, String> {
    let a = app.autolaunch();
    match enable {
        Some(true) => a.enable().map_err(|e| e.to_string())?,
        Some(false) => a.disable().map_err(|e| e.to_string())?,
        None => {}
    }
    a.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn app_info() -> Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "shortcut": shortcut_label(),
    })
}

#[tauri::command]
fn quit(app: AppHandle) {
    shut_down(&app);
}

// MARK: helpers

pub fn shortcut_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌃⌥⇧C"
    } else {
        "Ctrl+Alt+Shift+C"
    }
}

pub fn apply_hidden(app: &AppHandle, hidden: bool) {
    app.state::<Prefs>().set("hidden", Value::Bool(hidden));
    if let Some(w) = app.get_webview_window(pet::LABEL) {
        let _ = if hidden { w.hide() } else { w.show() };
    }
    tray::refresh(app);
    let _ = app.emit("prefs", app.state::<Prefs>().all());
}

fn show_existing(app: &AppHandle, label: &str) -> bool {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return true;
    }
    false
}

pub fn open_settings(app: &AppHandle) {
    if show_existing(app, "settings") {
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("Claudia Settings")
        .inner_size(660.0, 600.0)
        .min_inner_size(560.0, 460.0)
        .center()
        .build();
}

pub fn open_setup(app: &AppHandle) {
    if show_existing(app, "setup") {
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("setup.html".into()))
        .title("Welcome to Claudia")
        .inner_size(560.0, 520.0)
        .resizable(false)
        .center()
        .build();
}

/// Show the crab and give its window the keyboard (hotkey, tray).
pub fn focus_card(app: &AppHandle) {
    if app.state::<Prefs>().bool("hidden", false) {
        apply_hidden(app, false);
    }
    if let Some(w) = app.get_webview_window(pet::LABEL) {
        pet::set_interactive(&w, true);
        let _ = w.emit_to(pet::LABEL, "focus-card", ());
    }
}

pub fn shut_down(app: &AppHandle) {
    app.state::<Daemon>().stop();
    app.exit(0);
}

/// First launch: the Setup Assistant, unless hooks are already installed.
fn first_run(app: AppHandle) {
    std::thread::spawn(move || {
        let prefs = app.state::<Prefs>();
        if prefs.bool("setupDone", false) {
            return;
        }
        let installed = daemon::cli(&["status".into(), "--json".into()])
            .ok()
            .and_then(|r| serde_json::from_str::<Value>(&r.stdout).ok())
            .and_then(|v| v.pointer("/hooks/installed").and_then(Value::as_bool))
            .unwrap_or(false);
        if installed {
            prefs.set("setupDone", Value::Bool(true));
        } else {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || open_setup(&a));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_settings(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        focus_card(app);
                    }
                })
                .build(),
        )
        .manage(Daemon::default())
        .manage(Prefs::load())
        .manage(pet::PetState::default())
        .invoke_handler(tauri::generate_handler![
            connection,
            daemon_stopped,
            cli,
            set_regions,
            pet_ready,
            set_interactive,
            notify,
            get_prefs,
            set_prefs,
            update_tray,
            open_window,
            set_hidden,
            reset_position,
            autostart,
            app_info,
            quit,
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            pet::create(&handle, &app.state::<Prefs>())?;
            tray::create(&handle)?;
            if let Err(e) = app.global_shortcut().register(FOCUS_SHORTCUT) {
                eprintln!("claudia: focus shortcut unavailable: {e}");
            }
            pet::track(handle.clone());
            first_run(handle);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Moved(_) if window.label() == pet::LABEL => {
                if let Some(w) = window.app_handle().get_webview_window(pet::LABEL) {
                    pet::on_moved(&w);
                }
            }
            WindowEvent::CloseRequested { api, .. } if window.label() == pet::LABEL => {
                // Alt+F4 on the crab hides it; Quit is in the tray.
                api.prevent_close();
                apply_hidden(window.app_handle(), true);
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building Claudia")
        .run(|app, event| match event {
            // Closing Settings must not quit the app.
            tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            tauri::RunEvent::Exit => app.state::<Daemon>().stop(),
            _ => {}
        });
}
