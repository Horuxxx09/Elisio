//! Puts a window behind the desktop icons (the way Lively does), so a video or
//! web page can act as the wallpaper.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachStrategy {
    /// Windows 11 24H2 and later: the icons' view lives inside `Progman`.
    ProgmanChild,
    /// Older layout: a `WorkerW` sits behind the window that holds the icons.
    WorkerW,
}

#[derive(Debug, Clone, Default)]
pub struct DesktopTree {
    pub progman: isize,
    /// `SHELLDLL_DefView` (the icons) is a child of `Progman`.
    pub defview_in_progman: bool,
    /// The icons' view itself, whichever window holds it.
    pub defview: isize,
    pub workerw_behind_defview: Option<isize>,
}

pub fn pick_strategy(tree: &DesktopTree) -> Option<AttachStrategy> {
    if tree.defview_in_progman {
        Some(AttachStrategy::ProgmanChild)
    } else if tree.workerw_behind_defview.is_some() {
        Some(AttachStrategy::WorkerW)
    } else {
        None
    }
}

/// True when the wallpaper window lost its place: no parent, or a parent that
/// is neither `Progman` nor the `WorkerW` we attached to.
pub fn needs_reattach(current_parent: isize, progman: isize, expected: Option<isize>) -> bool {
    current_parent == 0 || (current_parent != progman && Some(current_parent) != expected)
}

/// Label of the wallpaper window for its n-th incarnation. After Explorer
/// restarts, Tauri still lists the dead window under the old label, so each
/// new window needs a new one.
pub fn window_label(generation: u32) -> String {
    if generation == 0 {
        "wallpaper".to_string()
    } else {
        format!("wallpaper-{generation}")
    }
}

/// Monitor edges (left, top, right, bottom) to window (x, y, width, height).
/// True when the window no longer covers the monitor exactly (resolution or scale changed,
/// a projector became the main screen). Both rectangles are (x, y, width, height) in screen pixels.
pub fn needs_resize(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    window != monitor
}

pub fn monitor_window_rect(monitor: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (
        monitor.0,
        monitor.1,
        monitor.2 - monitor.0,
        monitor.3 - monitor.1,
    )
}

// ---------------------------------------------------------------------------
// Windows glue. Not unit-testable: it is checked by looking at the screen.
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use tauri::{AppHandle, Manager, WebviewWindowBuilder};
use windows::core::w;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetParent, GetWindowLongPtrW, GetWindowRect, IsWindow,
    SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
    SMTO_NORMAL, SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};

/// Label of the config template in tauri.conf.json.
const TEMPLATE_LABEL: &str = "wallpaper";
/// Which incarnation of the window is current (see `window_label`).
static GENERATION: AtomicU32 = AtomicU32::new(0);

pub fn current_label() -> String {
    window_label(GENERATION.load(Ordering::SeqCst))
}

fn hwnd_of(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

/// Looks at how this Windows lays out the desktop. Also asks Explorer to
/// create the `WorkerW` window (message 0x052C), as Lively does.
pub fn read_desktop_tree() -> DesktopTree {
    unsafe {
        let Ok(progman) = FindWindowW(w!("Progman"), None) else {
            return DesktopTree::default();
        };
        let mut _result = 0usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(0x1),
            SMTO_NORMAL,
            1000,
            Some(&mut _result),
        );
        let mut tree = DesktopTree {
            progman: progman.0 as isize,
            ..Default::default()
        };
        if let Ok(defview) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None) {
            tree.defview_in_progman = true;
            tree.defview = defview.0 as isize;
            return tree;
        }
        // Classic layout: a top-level WorkerW holds the icons; the next
        // WorkerW in the list is the one behind them.
        unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let tree = &mut *(lparam.0 as *mut DesktopTree);
            if let Ok(defview) = FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None) {
                tree.defview = defview.0 as isize;
                if let Ok(behind) = FindWindowExW(None, Some(hwnd), w!("WorkerW"), None) {
                    tree.workerw_behind_defview = Some(behind.0 as isize);
                }
                return BOOL(0);
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(each), LPARAM(&mut tree as *mut DesktopTree as isize));
        tree
    }
}

/// Makes `hwnd` a child of the desktop, right behind the icons, covering the
/// primary monitor in physical pixels.
pub fn attach(hwnd: isize) -> Result<AttachStrategy, String> {
    unsafe {
        let tree = read_desktop_tree();
        let strategy = pick_strategy(&tree).ok_or("This Windows has no desktop layout we know")?;
        let parent = match strategy {
            AttachStrategy::ProgmanChild => hwnd_of(tree.progman),
            AttachStrategy::WorkerW => hwnd_of(tree.workerw_behind_defview.ok_or("No WorkerW")?),
        };
        let window = hwnd_of(hwnd);

        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        let style =
            (style & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0)) | WS_CHILD.0 | WS_VISIBLE.0;
        SetWindowLongPtrW(window, GWL_STYLE, style as isize);
        let ex = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let ex = (ex & !WS_EX_APPWINDOW.0) | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;
        SetWindowLongPtrW(window, GWL_EXSTYLE, ex as isize);

        SetParent(window, Some(parent)).map_err(|e| format!("SetParent failed: {e}"))?;

        // Size: the primary monitor, in physical pixels, relative to the parent.
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err("GetMonitorInfo failed".into());
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcMonitor;
        let (_, _, width, height) = monitor_window_rect((left, top, right, bottom));
        let mut origin = POINT { x: left, y: top };
        let _ = ScreenToClient(parent, &mut origin);

        // Behind the icons: after the icons' view in Progman's list.
        let insert_after = match strategy {
            AttachStrategy::ProgmanChild => Some(hwnd_of(tree.defview)),
            AttachStrategy::WorkerW => None,
        };
        SetWindowPos(
            window,
            insert_after,
            origin.x,
            origin.y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
        .map_err(|e| format!("SetWindowPos failed: {e}"))?;
        Ok(strategy)
    }
}

/// The primary monitor as (x, y, width, height) in physical pixels.
fn primary_monitor_rect() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcMonitor;
        Some(monitor_window_rect((left, top, right, bottom)))
    }
}

/// True when the window's size or place on the screen no longer matches the primary monitor.
fn window_needs_resize(hwnd: HWND) -> bool {
    let Some(monitor) = primary_monitor_rect() else {
        return false;
    };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    needs_resize(
        (
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        ),
        monitor,
    )
}

static WATCH_GENERATION: AtomicU32 = AtomicU32::new(0);
static EXPECTED_PARENT: AtomicIsize = AtomicIsize::new(0);
static STOPPING: AtomicBool = AtomicBool::new(false);

/// Builds the wallpaper window from its config template and attaches it.
/// A window that is still alive is closed first; one that died with Explorer
/// is simply replaced under a new label.
pub fn create_and_attach(app: &AppHandle) -> Result<AttachStrategy, String> {
    if let Some(old) = app.get_webview_window(&current_label()) {
        let alive = old
            .hwnd()
            .map(|h| unsafe { IsWindow(Some(h)).as_bool() })
            .unwrap_or(false);
        let _ = old.destroy();
        if alive {
            let started = std::time::Instant::now();
            while app.get_webview_window(&current_label()).is_some() {
                if started.elapsed() > std::time::Duration::from_secs(5) {
                    return Err("The old wallpaper window did not close".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        } else {
            GENERATION.fetch_add(1, Ordering::SeqCst);
        }
    }
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == TEMPLATE_LABEL)
        .ok_or("Missing wallpaper window template")?
        .clone();
    config.label = current_label();
    let window = WebviewWindowBuilder::from_config(app, &config)
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let strategy = attach(hwnd)?;
    EXPECTED_PARENT.store(
        read_desktop_tree().workerw_behind_defview.unwrap_or(0),
        Ordering::Relaxed,
    );
    Ok(strategy)
}

/// Every 2 s checks the window still sits under the desktop. If Explorer
/// restarted, the child died with its parent: build it again.
fn spawn_watcher(app: AppHandle) {
    let generation = WATCH_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if STOPPING.load(Ordering::Relaxed) || WATCH_GENERATION.load(Ordering::SeqCst) != generation
        {
            return;
        }
        enum Fix {
            Nothing,
            /// Alive but under the wrong parent: attach again.
            Reattach(isize),
            /// Gone (it died with Explorer): build a new one.
            Rebuild,
        }
        let fix = match app
            .get_webview_window(&current_label())
            .and_then(|w| w.hwnd().ok())
        {
            None => Fix::Rebuild,
            Some(h) => unsafe {
                if !IsWindow(Some(h)).as_bool() {
                    Fix::Rebuild
                } else {
                    let progman = FindWindowW(w!("Progman"), None)
                        .map(|p| p.0 as isize)
                        .unwrap_or(0);
                    let expected = EXPECTED_PARENT.load(Ordering::Relaxed);
                    let parent = GetParent(h).map(|p| p.0 as isize).unwrap_or(0);
                    if needs_reattach(parent, progman, (expected != 0).then_some(expected))
                        || window_needs_resize(h)
                    {
                        Fix::Reattach(h.0 as isize)
                    } else {
                        Fix::Nothing
                    }
                }
            },
        };
        let outcome = match fix {
            Fix::Nothing => Ok(()),
            Fix::Reattach(hwnd) => attach(hwnd).map(|_| ()),
            Fix::Rebuild => create_and_attach(&app).map(|_| ()),
        };
        if let Err(error) = outcome {
            crate::diagnostics::record("wallpaper_reattach", &error);
        }
    });
}

/// True when the wallpaper window exists and Windows still knows its handle.
pub fn window_alive(app: &AppHandle) -> bool {
    app.get_webview_window(&current_label())
        .and_then(|w| w.hwnd().ok())
        .map(|h| unsafe { IsWindow(Some(h)).as_bool() })
        .unwrap_or(false)
}

static WATCHER_RUNNING: AtomicBool = AtomicBool::new(false);

/// Makes sure the wallpaper window exists, sits behind the icons, and is watched.
pub fn ensure_window(app: &AppHandle) -> Result<(), String> {
    STOPPING.store(false, Ordering::Relaxed);
    // The watcher goes first: if the first attach fails (Explorer is still starting, say),
    // it keeps trying every 2 s instead of leaving the wallpaper "on" with no window.
    if !WATCHER_RUNNING.swap(true, Ordering::SeqCst) {
        spawn_watcher(app.clone());
    }
    if !window_alive(app) {
        if let Err(error) = create_and_attach(app) {
            crate::diagnostics::record("wallpaper_attach_first_try", &error);
        }
    }
    Ok(())
}

/// Closes the wallpaper window and stops the watcher.
pub fn stop(app: &AppHandle) {
    shutdown(app);
    WATCHER_RUNNING.store(false, Ordering::SeqCst);
}

/// Called when Elisio exits: no orphan window on the desktop.
pub fn shutdown(app: &AppHandle) {
    STOPPING.store(true, Ordering::Relaxed);
    WATCH_GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(&current_label()) {
        let _ = window.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(defview_in_progman: bool, workerw: Option<isize>) -> DesktopTree {
        DesktopTree {
            progman: 10,
            defview_in_progman,
            defview: 20,
            workerw_behind_defview: workerw,
        }
    }

    #[test]
    fn progman_child_layout_wins_when_icons_live_in_progman() {
        assert_eq!(
            pick_strategy(&tree(true, Some(30))),
            Some(AttachStrategy::ProgmanChild)
        );
        assert_eq!(
            pick_strategy(&tree(true, None)),
            Some(AttachStrategy::ProgmanChild)
        );
    }

    #[test]
    fn classic_layout_uses_the_workerw_behind_the_icons() {
        assert_eq!(
            pick_strategy(&tree(false, Some(30))),
            Some(AttachStrategy::WorkerW)
        );
    }

    #[test]
    fn no_known_layout_gives_no_strategy() {
        assert_eq!(pick_strategy(&tree(false, None)), None);
    }

    #[test]
    fn window_without_parent_needs_reattach() {
        assert!(needs_reattach(0, 10, None));
        assert!(needs_reattach(0, 10, Some(30)));
    }

    #[test]
    fn window_under_a_foreign_parent_needs_reattach() {
        assert!(needs_reattach(99, 10, Some(30)));
    }

    #[test]
    fn window_under_progman_or_its_workerw_stays() {
        assert!(!needs_reattach(10, 10, None));
        assert!(!needs_reattach(30, 10, Some(30)));
    }

    #[test]
    fn explorer_restart_changes_progman_and_forces_reattach() {
        // The old parent (10) is gone; the new Progman is 77.
        assert!(needs_reattach(10, 77, None));
    }

    #[test]
    fn first_window_keeps_the_template_label_and_later_ones_get_a_suffix() {
        assert_eq!(window_label(0), "wallpaper");
        assert_eq!(window_label(1), "wallpaper-1");
        assert_eq!(window_label(12), "wallpaper-12");
    }

    #[test]
    fn a_window_that_no_longer_matches_the_monitor_needs_resizing() {
        let monitor = (0, 0, 1920, 1080);
        assert!(!needs_resize((0, 0, 1920, 1080), monitor));
        assert!(
            needs_resize((0, 0, 1536, 864), monitor),
            "scale went from 125 % to 100 %"
        );
        assert!(
            needs_resize((0, 0, 1920, 1080), (0, 0, 2560, 1440)),
            "another resolution"
        );
        assert!(
            needs_resize((1920, 0, 1920, 1080), monitor),
            "the primary monitor moved"
        );
    }

    #[test]
    fn monitor_rect_is_origin_plus_size_in_physical_pixels() {
        assert_eq!(monitor_window_rect((0, 0, 1920, 1080)), (0, 0, 1920, 1080));
        assert_eq!(
            monitor_window_rect((-1920, 0, 0, 1080)),
            (-1920, 0, 1920, 1080)
        );
    }
}
