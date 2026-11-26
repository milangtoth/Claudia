//! The crab's window: a fixed-size, transparent, always-on-top window. The
//! crab sits in one bottom corner and cards grow upwards inside it, so the
//! window never resizes and the crab never moves. Clicks fall through
//! everywhere except the regions the page reports (crab, bubble, card).

use crate::prefs::Prefs;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, Position, Size, LogicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const LABEL: &str = "pet";
/// Logical size: a 360 px card plus room for shadows.
const WIDTH: f64 = 410.0;
const MAX_HEIGHT: f64 = 820.0;
/// Space kept between the crab's corner and the screen edge.
const MARGIN: f64 = 8.0;
/// The window bottom may not go above this (crab must stay reachable).
const MIN_VISIBLE: f64 = 140.0;

#[derive(Deserialize, Clone, Debug)]
pub struct Rect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Default)]
pub struct PetState {
    pub rects: Mutex<Vec<Rect>>,
    moved_at: Mutex<Option<Instant>>,
}

#[derive(Serialize, Clone)]
struct Geometry {
    leading: bool,
    /// Logical pixels of the window above the top of the screen.
    off_top: f64,
    height: f64,
}

fn height_for(work_h: f64) -> f64 {
    (work_h - 2.0 * MARGIN).clamp(300.0, MAX_HEIGHT)
}

pub fn create(app: &AppHandle, prefs: &Prefs) -> tauri::Result<WebviewWindow> {
    let hidden = prefs.bool("hidden", false);
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("pet.html".into()))
        .title("Claudia")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .focusable(false)
        .focused(false)
        .visible(false)
        .inner_size(WIDTH, 600.0);
    let win = builder.build()?;
    place(&win, prefs.get("position").and_then(|p| serde_json::from_value::<(i32, i32)>(p).ok()));
    if !hidden {
        let _ = win.show();
    }
    Ok(win)
}

/// Size the window for its monitor and put it at `pos` (physical top-left),
/// or in the bottom-right corner of the primary screen.
pub fn place(win: &WebviewWindow, pos: Option<(i32, i32)>) {
    let monitor = pos
        .and_then(|(x, y)| win.monitor_from_point(x as f64, y as f64).ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten())
        .or_else(|| win.current_monitor().ok().flatten());
    let Some(m) = monitor else { return };
    let scale = m.scale_factor();
    let work = m.work_area();
    let h = height_for(work.size.height as f64 / scale);
    let _ = win.set_size(Size::Logical(LogicalSize::new(WIDTH, h)));
    let (pw, ph) = ((WIDTH * scale) as i32, (h * scale) as i32);
    let margin = (MARGIN * scale) as i32;
    let (x, y) = pos.unwrap_or((
        work.position.x + work.size.width as i32 - pw - margin,
        work.position.y + work.size.height as i32 - ph - margin,
    ));
    let _ = win.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    *win.state::<PetState>().moved_at.lock().unwrap() = Some(Instant::now());
}

pub fn reset(app: &AppHandle) {
    app.state::<Prefs>().set("position", serde_json::Value::Null);
    if let Some(w) = app.get_webview_window(LABEL) {
        place(&w, None);
    }
}

/// Keep the crab on screen after a drag, remember the spot, and tell the
/// page which corner to lay out from.
fn settle(win: &WebviewWindow) {
    let Ok(pos) = win.outer_position() else { return };
    let Ok(size) = win.outer_size() else { return };
    let Some(m) = win.monitor_from_point(pos.x as f64 + size.width as f64 / 2.0, pos.y as f64 + size.height as f64)
        .ok()
        .flatten()
        .or_else(|| win.current_monitor().ok().flatten())
    else {
        return;
    };
    let scale = m.scale_factor();
    let work = m.work_area();
    let (wx, wy, ww, wh) = (work.position.x, work.position.y, work.size.width as i32, work.size.height as i32);
    let (w, h) = (size.width as i32, size.height as i32);
    let x = pos.x.clamp(wx, (wx + ww - w).max(wx));
    let bottom = (pos.y + h).clamp(wy + (MIN_VISIBLE * scale) as i32, wy + wh);
    let y = bottom - h;
    if (x, y) != (pos.x, pos.y) {
        let _ = win.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
    win.state::<Prefs>().set("position", json!([x, y]));
    let leading = (x + w / 2) < wx + ww / 2;
    let off_top = ((wy - y).max(0) as f64) / scale;
    let _ = win.emit_to(LABEL, "geometry", Geometry { leading, off_top, height: h as f64 / scale });
}

pub fn on_moved(win: &WebviewWindow) {
    *win.state::<PetState>().moved_at.lock().unwrap() = Some(Instant::now());
}

/// Called by the page once it has loaded, so it gets the first geometry.
pub fn announce(win: &WebviewWindow) {
    settle(win);
}

/// Make the window able to take keyboard focus (typing into a card, the
/// focus hotkey) or not (normal: clicking the crab never steals focus).
pub fn set_interactive(win: &WebviewWindow, on: bool) {
    let _ = win.set_focusable(on);
    if on {
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Click-through and hover tracking: poll the cursor and only accept the
/// mouse over the page's interactive regions.
pub fn track(app: AppHandle) {
    std::thread::spawn(move || {
        let mut ignoring: Option<bool> = None;
        let mut hover: Option<String> = None;
        loop {
            std::thread::sleep(Duration::from_millis(30));
            let Some(win) = app.get_webview_window(LABEL) else { continue };
            let state = app.state::<PetState>();

            // Settle ~300 ms after the last move (end of a drag).
            let due = {
                let mut m = state.moved_at.lock().unwrap();
                match *m {
                    Some(t) if t.elapsed() > Duration::from_millis(300) => {
                        *m = None;
                        true
                    }
                    _ => false,
                }
            };
            if due {
                settle(&win);
            }

            if !win.is_visible().unwrap_or(false) {
                continue;
            }
            let (Ok(cursor), Ok(pos), Ok(scale)) = (app.cursor_position(), win.outer_position(), win.scale_factor())
            else {
                continue;
            };
            let x = (cursor.x - pos.x as f64) / scale;
            let y = (cursor.y - pos.y as f64) / scale;
            let over = {
                let rects = state.rects.lock().unwrap();
                rects
                    .iter()
                    .find(|r| x >= r.x - 2.0 && x <= r.x + r.w + 2.0 && y >= r.y - 2.0 && y <= r.y + r.h + 2.0)
                    .map(|r| r.id.clone())
            };
            let ignore = over.is_none();
            if ignoring != Some(ignore) {
                let _ = win.set_ignore_cursor_events(ignore);
                ignoring = Some(ignore);
            }
            if over != hover {
                let _ = win.emit_to(LABEL, "hover", over.clone());
                hover = over;
            }
        }
    });
}
