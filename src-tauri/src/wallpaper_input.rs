//! Sends the mouse to interactive web wallpapers while the cursor is over the
//! desktop. The wallpaper window sits behind the icons, so it never gets real
//! mouse input; the cursor is read by polling instead (no low-level hooks).

/// Pixels on the screen → CSS pixels inside the wallpaper window, whose
/// top-left corner is at `monitor_origin`.
pub fn to_css_point(px: (i32, i32), monitor_origin: (i32, i32), scale: f64) -> (f64, f64) {
    (
        (px.0 - monitor_origin.0) as f64 / scale,
        (px.1 - monitor_origin.1) as f64 / scale,
    )
}

/// Windows' DPI (96 = 100 %) as a scale factor. Read live: the number tao stores for a child
/// window goes stale when the screen scale changes.
pub fn dpi_scale(dpi: u32) -> f64 {
    if dpi == 0 {
        1.0
    } else {
        dpi as f64 / 96.0
    }
}

/// Windows that make up the bare desktop (the cursor is "on the desktop" over these).
pub fn is_desktop_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Progman" | "WorkerW" | "SHELLDLL_DefView" | "SysListView32"
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSample {
    pub x: f64,
    pub y: f64,
    pub left_down: bool,
}

/// DOM events to fire when going from `prev` to `now`.
pub fn mouse_events(prev: &MouseSample, now: &MouseSample) -> Vec<&'static str> {
    let mut events = Vec::new();
    if prev.x != now.x || prev.y != now.y {
        events.push("mousemove");
    }
    match (prev.left_down, now.left_down) {
        (false, true) => events.push("mousedown"),
        (true, false) => events.extend(["mouseup", "click"]),
        _ => {}
    }
    events
}

// ---------------------------------------------------------------------------
// Poller. Checked on the real desktop, not in unit tests.
// ---------------------------------------------------------------------------

use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, IsChild, WindowFromPoint,
};

static GUARD: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// One reading: the sample in CSS pixels, if the cursor is over the desktop.
fn read(app: &AppHandle) -> Option<MouseSample> {
    let window = app.get_webview_window(&crate::wallpaper_attach::current_label())?;
    let hwnd = window.hwnd().ok()?;
    let origin = window.outer_position().ok()?;
    unsafe {
        let scale = dpi_scale(windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd));
        let mut point = POINT::default();
        GetCursorPos(&mut point).ok()?;
        let under: HWND = WindowFromPoint(point);
        if under.0.is_null() {
            return None;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(under, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        let ours = under == hwnd || IsChild(hwnd, under).as_bool();
        if !ours && !is_desktop_class(&class) {
            return None;
        }
        let (x, y) = to_css_point((point.x, point.y), (origin.x, origin.y), scale);
        let left_down = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
        Some(MouseSample { x, y, left_down })
    }
}

/// Polls the cursor ~60 times a second until `stop_input`. Safe to call again.
pub fn start_input(app: &AppHandle) {
    let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *guard = Some(stop.clone());
    let app = app.clone();
    std::thread::spawn(move || {
        let mut previous: Option<MouseSample> = None;
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(16));
            if crate::wallpaper::is_paused() {
                previous = None;
                continue;
            }
            let now = read(&app);
            if let (Some(before), Some(after)) = (previous.as_ref(), now.as_ref()) {
                for kind in mouse_events(before, after) {
                    crate::wallpaper::push(
                        &app,
                        &json!({ "t": "mouse", "type": kind, "x": after.x, "y": after.y }),
                    );
                }
            }
            previous = now;
        }
    });
}

pub fn stop_input() {
    if let Some(stop) = GUARD.lock().unwrap_or_else(|e| e.into_inner()).take() {
        stop.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, left_down: bool) -> MouseSample {
        MouseSample { x, y, left_down }
    }

    #[test]
    fn dpi_becomes_a_scale_and_a_zero_dpi_is_one_to_one() {
        assert_eq!(dpi_scale(96), 1.0);
        assert_eq!(dpi_scale(120), 1.25);
        assert_eq!(dpi_scale(144), 1.5);
        assert_eq!(dpi_scale(0), 1.0);
    }

    #[test]
    fn css_point_divides_by_the_scale() {
        assert_eq!(to_css_point((1920, 540), (0, 0), 1.25), (1536.0, 432.0));
    }

    #[test]
    fn css_point_is_relative_to_a_monitor_left_of_the_main_one() {
        assert_eq!(to_css_point((-960, 100), (-1920, 0), 1.25), (768.0, 80.0));
    }

    #[test]
    fn only_desktop_windows_count() {
        for class in ["Progman", "WorkerW", "SHELLDLL_DefView", "SysListView32"] {
            assert!(is_desktop_class(class), "{class}");
        }
        for class in ["Chrome_WidgetWin_1", "CabinetWClass", "Shell_TrayWnd", ""] {
            assert!(!is_desktop_class(class), "{class}");
        }
    }

    #[test]
    fn no_change_fires_nothing() {
        assert!(mouse_events(&at(5.0, 5.0, false), &at(5.0, 5.0, false)).is_empty());
        assert!(mouse_events(&at(5.0, 5.0, true), &at(5.0, 5.0, true)).is_empty());
    }

    #[test]
    fn moving_fires_mousemove() {
        assert_eq!(
            mouse_events(&at(5.0, 5.0, false), &at(6.0, 5.0, false)),
            vec!["mousemove"]
        );
        assert_eq!(
            mouse_events(&at(5.0, 5.0, false), &at(5.0, 9.5, false)),
            vec!["mousemove"]
        );
    }

    #[test]
    fn pressing_fires_mousedown_and_releasing_fires_mouseup_then_click() {
        assert_eq!(
            mouse_events(&at(5.0, 5.0, false), &at(5.0, 5.0, true)),
            vec!["mousedown"]
        );
        assert_eq!(
            mouse_events(&at(5.0, 5.0, true), &at(5.0, 5.0, false)),
            vec!["mouseup", "click"]
        );
    }

    #[test]
    fn moving_while_pressing_moves_first() {
        assert_eq!(
            mouse_events(&at(5.0, 5.0, false), &at(8.0, 5.0, true)),
            vec!["mousemove", "mousedown"]
        );
        assert_eq!(
            mouse_events(&at(5.0, 5.0, true), &at(8.0, 5.0, true)),
            vec!["mousemove"]
        );
    }
}
