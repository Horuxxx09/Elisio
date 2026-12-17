//! Pauses the wallpaper when it cannot be seen (a window covers the screen)
//! or when the user asked for it, so it costs no battery or processor time.

pub struct PauseFacts {
    /// A normal window covers the wallpaper's monitor.
    pub covered: bool,
    pub on_battery: bool,
    /// The user's choice «pause on battery».
    pub pause_on_battery: bool,
    /// The user pressed pause.
    pub user_paused: bool,
}

pub fn should_pause(facts: &PauseFacts) -> bool {
    facts.covered || facts.user_paused || (facts.on_battery && facts.pause_on_battery)
}

/// Windows rectangles are `(left, top, right, bottom)`. A window "covers" the
/// monitor when it reaches every edge, give or take `tolerance` pixels (the
/// taskbar is not part of a maximized window).
pub fn covers_monitor(
    win: (i32, i32, i32, i32),
    monitor: (i32, i32, i32, i32),
    tolerance: i32,
) -> bool {
    win.0 <= monitor.0 + tolerance
        && win.1 <= monitor.1 + tolerance
        && win.2 >= monitor.2 - tolerance
        && win.3 >= monitor.3 - tolerance
}

// ---------------------------------------------------------------------------
// Watcher. Checked on the real desktop (a maximized window over Rain), not in
// unit tests: it needs real windows.
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::AppHandle;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, IsZoomed, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Taskbar plus a margin; at 125 % scaling the taskbar alone is 60 px.
const TOLERANCE: i32 = 80;

/// Windows that are always on screen without hiding the desktop.
const IGNORED_CLASSES: [&str; 7] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
];

struct Scan {
    monitor: HMONITOR,
    rect: (i32, i32, i32, i32),
    own_pid: u32,
    /// Class and title-less description of the window that covers the screen.
    found: Option<String>,
}

unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let scan = &mut *(lparam.0 as *mut Scan);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return true.into();
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok()
        && cloaked != 0
    {
        return true.into();
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == scan.own_pid {
        return true.into();
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) != 0 {
        return true.into();
    }
    let mut class = [0u16; 128];
    let len = GetClassNameW(hwnd, &mut class) as usize;
    let class = String::from_utf16_lossy(&class[..len]);
    if IGNORED_CLASSES.contains(&class.as_str()) {
        return true.into();
    }
    if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != scan.monitor {
        return true.into();
    }
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() {
        return true.into();
    }
    if IsZoomed(hwnd).as_bool()
        || covers_monitor((r.left, r.top, r.right, r.bottom), scan.rect, TOLERANCE)
    {
        scan.found = Some(class);
        return false.into();
    }
    true.into()
}

/// The class of a window that hides the desktop of the main monitor, if any.
fn covering_window() -> Option<String> {
    unsafe {
        let monitor = MonitorFromPoint(
            windows::Win32::Foundation::POINT { x: 0, y: 0 },
            MONITOR_DEFAULTTOPRIMARY,
        );
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let mut scan = Scan {
            monitor,
            rect: (
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right,
                info.rcMonitor.bottom,
            ),
            own_pid: std::process::id(),
            found: None,
        };
        let _ = EnumWindows(Some(visit), LPARAM(&mut scan as *mut Scan as isize));
        scan.found
    }
}

fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.ACLineStatus == 0
}

static GUARD: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static LAST_COVER: Mutex<Option<String>> = Mutex::new(None);

/// Looks at the desktop now and tells the wallpaper to pause or resume if that changed.
pub fn evaluate(app: &AppHandle) {
    let cover = covering_window();
    {
        let mut last = LAST_COVER.lock().unwrap_or_else(|e| e.into_inner());
        if *last != cover {
            crate::diagnostics::record("wallpaper_pause", &format!("covered_by={cover:?}"));
            *last = cover.clone();
        }
    }
    let (user_paused, pause_on_battery) = crate::wallpaper::pause_inputs();
    let facts = PauseFacts {
        covered: cover.is_some(),
        on_battery: on_battery(),
        pause_on_battery,
        user_paused,
    };
    crate::wallpaper::apply_pause(app, should_pause(&facts));
}

/// Checks once a second while a wallpaper is on. Safe to call again.
pub fn start_watcher(app: &AppHandle) {
    let mut guard = GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *guard = Some(stop.clone());
    let app = app.clone();
    std::thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            evaluate(&app);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

pub fn stop_watcher() {
    if let Some(stop) = GUARD.lock().unwrap_or_else(|e| e.into_inner()).take() {
        stop.store(true, Ordering::SeqCst);
    }
    *LAST_COVER.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(
        covered: bool,
        on_battery: bool,
        pause_on_battery: bool,
        user_paused: bool,
    ) -> PauseFacts {
        PauseFacts {
            covered,
            on_battery,
            pause_on_battery,
            user_paused,
        }
    }

    #[test]
    fn nothing_to_pause_for_keeps_playing() {
        assert!(!should_pause(&facts(false, false, false, false)));
    }

    #[test]
    fn a_covering_window_pauses() {
        assert!(should_pause(&facts(true, false, false, false)));
    }

    #[test]
    fn the_user_can_pause() {
        assert!(should_pause(&facts(false, false, false, true)));
    }

    #[test]
    fn battery_pauses_only_when_the_user_chose_it() {
        assert!(should_pause(&facts(false, true, true, false)));
        assert!(!should_pause(&facts(false, true, false, false)));
        assert!(!should_pause(&facts(false, false, true, false)));
    }

    const MON: (i32, i32, i32, i32) = (0, 0, 1920, 1080);

    #[test]
    fn a_window_equal_to_the_monitor_covers_it() {
        assert!(covers_monitor(MON, MON, 0));
    }

    #[test]
    fn a_maximized_window_that_leaves_the_taskbar_covers_it() {
        assert!(covers_monitor((0, 0, 1920, 1080 - 48), MON, 60));
        // Maximized windows overhang the screen by a few pixels.
        assert!(covers_monitor((-8, -8, 1928, 1032), MON, 60));
    }

    #[test]
    fn half_a_window_does_not_cover() {
        assert!(!covers_monitor((0, 0, 960, 1080), MON, 60));
        assert!(!covers_monitor((0, 0, 1920, 540), MON, 60));
        assert!(!covers_monitor((400, 200, 1500, 900), MON, 60));
    }

    #[test]
    fn a_window_on_another_monitor_does_not_cover_this_one() {
        assert!(!covers_monitor((1920, 0, 3840, 1080), MON, 60));
    }
}
