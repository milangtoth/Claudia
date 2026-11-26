//! The notification-area icon and its menu (the macOS app's menu-bar menu).

use crate::{apply_hidden, focus_card, open_settings, open_setup, pet, shut_down};
use crate::prefs::Prefs;
use serde::Deserialize;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

const ID: &str = "claudia";

#[derive(Deserialize, Default, Clone)]
pub struct TrayInfo {
    pub headline: String,
    #[serde(default)]
    pub usage: Vec<String>,
    #[serde(default)]
    pub dnd: bool,
    #[serde(default)]
    pub waiting: bool,
}

fn menu(app: &AppHandle, info: &TrayInfo) -> tauri::Result<Menu<Wry>> {
    let hidden = app.state::<Prefs>().bool("hidden", false);
    let m = Menu::new(app)?;
    m.append(&MenuItem::with_id(app, "status", &info.headline, false, None::<&str>)?)?;
    for (i, line) in info.usage.iter().enumerate() {
        m.append(&MenuItem::with_id(app, format!("usage{i}"), line, false, None::<&str>)?)?;
    }
    m.append(&PredefinedMenuItem::separator(app)?)?;
    if info.waiting {
        m.append(&MenuItem::with_id(app, "focus", format!("Answer Claude ({})", crate::shortcut_label()), true, None::<&str>)?)?;
    }
    m.append(&CheckMenuItem::with_id(app, "show", "Show Crab", true, !hidden, None::<&str>)?)?;
    m.append(&CheckMenuItem::with_id(app, "dnd", "Do Not Disturb", true, info.dnd, None::<&str>)?)?;
    m.append(&MenuItem::with_id(app, "reset", "Reset Position", true, None::<&str>)?)?;
    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?)?;
    m.append(&MenuItem::with_id(app, "setup", "Setup Assistant…", true, None::<&str>)?)?;
    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "quit", "Quit Claudia", true, None::<&str>)?)?;
    Ok(m)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let info = TrayInfo { headline: "Starting…".into(), ..Default::default() };
    app.manage(std::sync::Mutex::new(info.clone()));
    let mut b = TrayIconBuilder::with_id(ID)
        .tooltip("Claudia")
        .menu(&menu(app, &info)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "focus" => focus_card(app),
            "show" => {
                let hidden = app.state::<Prefs>().bool("hidden", false);
                apply_hidden(app, !hidden);
            }
            "dnd" => {
                let on = !app.state::<std::sync::Mutex<TrayInfo>>().lock().unwrap().dnd;
                let _ = app.emit_to(pet::LABEL, "set-dnd", on);
            }
            "reset" => pet::reset(app),
            "settings" => open_settings(app),
            "setup" => open_setup(app),
            "quit" => shut_down(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            // Left click: show the crab (and the card, if one waits).
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let app = tray.app_handle();
                if app.state::<std::sync::Mutex<TrayInfo>>().lock().unwrap().waiting {
                    focus_card(app);
                } else {
                    apply_hidden(app, false);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

pub fn refresh(app: &AppHandle) {
    let info = app.state::<std::sync::Mutex<TrayInfo>>().lock().unwrap().clone();
    if let (Some(tray), Ok(m)) = (app.tray_by_id(ID), menu(app, &info)) {
        let _ = tray.set_menu(Some(m));
    }
}

pub fn update(app: &AppHandle, info: TrayInfo) {
    let tip = if info.headline.is_empty() { "Claudia".to_string() } else { format!("Claudia · {}", info.headline) };
    *app.state::<std::sync::Mutex<TrayInfo>>().lock().unwrap() = info;
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(tip));
    }
    refresh(app);
}
