//! The running wallpaper: which one is on, its options, and the messages the
//! wallpaper window receives. The window itself has no Tauri IPC, so
//! everything reaches it through `eval` or by the page asking the `fondo://`
//! protocol.

use crate::wallpaper_library::{WallpaperEntry, WallpaperKind};
use crate::wallpaper_protocol::ReportKind;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};

#[derive(Serialize, Clone, Default, Debug)]
pub struct WallpaperStatus {
    pub current: Option<String>,
    pub paused: bool,
    /// "idle", "ok" or "error".
    pub state: String,
    pub message: Option<String>,
}

pub fn normalize_fit(fit: &str) -> &'static str {
    match fit {
        "fit" => "fit",
        "stretch" => "stretch",
        _ => "fill",
    }
}

/// What the wallpaper page fetches from `/__plan`.
pub fn plan_json(
    entry: Option<&WallpaperEntry>,
    fit: &str,
    volume: u8,
    stream_url: Option<&str>,
) -> Value {
    json!({
        "entry": entry,
        "fit": normalize_fit(fit),
        "volume": volume.min(100),
        "streamUrl": stream_url,
    })
}

struct Runtime {
    current: Option<WallpaperEntry>,
    fit: String,
    volume: u8,
    /// The user's pause button.
    paused: bool,
    /// What the page was last told (user pause, a covering window or the battery).
    effective_paused: bool,
    pause_on_battery: bool,
    state: String,
    message: Option<String>,
    stream_url: Option<String>,
}

static RUNTIME: Mutex<Runtime> = Mutex::new(Runtime {
    current: None,
    fit: String::new(),
    volume: 0,
    paused: false,
    effective_paused: false,
    pause_on_battery: false,
    state: String::new(),
    message: None,
    stream_url: None,
});
static APP: OnceLock<AppHandle> = OnceLock::new();

fn runtime() -> std::sync::MutexGuard<'static, Runtime> {
    RUNTIME.lock().unwrap_or_else(|e| e.into_inner())
}

fn status_of(rt: &Runtime) -> WallpaperStatus {
    WallpaperStatus {
        current: rt.current.as_ref().map(|e| e.id.clone()),
        paused: rt.paused,
        state: if rt.state.is_empty() {
            "idle".into()
        } else {
            rt.state.clone()
        },
        message: rt.message.clone(),
    }
}

fn publish_plan(rt: &Runtime) {
    let fit = if rt.fit.is_empty() { "fill" } else { &rt.fit };
    crate::wallpaper_protocol::set_plan(
        plan_json(
            rt.current.as_ref(),
            fit,
            rt.volume,
            rt.stream_url.as_deref(),
        )
        .to_string(),
    );
}

/// True while the page is paused for any reason (feeds stop sending then).
pub fn is_paused() -> bool {
    runtime().effective_paused
}

/// What the pause decision depends on: (the user's button, «pause on battery»).
pub fn pause_inputs() -> (bool, bool) {
    let rt = runtime();
    (rt.paused, rt.pause_on_battery)
}

/// Pages and GIFs keep drawing unless something stops them, so they are replaced by a picture of
/// their last frame; a video simply keeps the frame it stopped on.
fn needs_freeze_frame(kind: WallpaperKind) -> bool {
    matches!(kind, WallpaperKind::Web | WallpaperKind::Gif)
}

/// The message that pauses or resumes the page. `freeze`: a picture of the last frame is ready to show.
fn pause_message(paused: bool, freeze: bool) -> Value {
    json!({ "t": "pause", "paused": paused, "freeze": paused && freeze })
}

/// Takes a picture of what the wallpaper page shows right now (only the page: no desktop icons)
/// and keeps it for `/__freeze.png`. WebView2 draws on the GPU, so a screen grab of the window
/// would come out black; the browser itself takes the picture.
fn capture_frozen_frame(app: &AppHandle) -> bool {
    use webview2_com::CapturePreviewCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
    use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
    crate::wallpaper_protocol::set_freeze(None);
    let Some(window) = app.get_webview_window(&crate::wallpaper_attach::current_label()) else {
        return false;
    };
    let (sender, receiver) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
    let asked = window.with_webview(move |webview| unsafe {
        let failed = sender.clone();
        let started = (|| -> windows::core::Result<()> {
            let core = webview.controller().CoreWebView2()?;
            let stream: IStream = windows::Win32::UI::Shell::SHCreateMemStream(None)
                .ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            let reader = stream.clone();
            let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                let bytes = (|| -> Option<Vec<u8>> {
                    result.ok()?;
                    let mut stat = STATSTG::default();
                    reader.Stat(&mut stat, STATFLAG_NONAME).ok()?;
                    let len = stat.cbSize as usize;
                    reader.Seek(0, STREAM_SEEK_SET, None).ok()?;
                    let mut buffer = vec![0u8; len];
                    let mut read = 0u32;
                    reader
                        .Read(buffer.as_mut_ptr() as *mut _, len as u32, Some(&mut read))
                        .ok()
                        .ok()?;
                    buffer.truncate(read as usize);
                    (!buffer.is_empty()).then_some(buffer)
                })();
                let _ = sender.send(bytes);
                Ok(())
            }));
            core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )
        })();
        if started.is_err() {
            let _ = failed.send(None);
        }
    });
    if asked.is_err() {
        return false;
    }
    match receiver.recv_timeout(std::time::Duration::from_secs(3)) {
        Ok(Some(png)) => {
            crate::wallpaper_protocol::set_freeze(Some(png));
            true
        }
        _ => false,
    }
}

/// A page that loads while the screen is already covered has not drawn anything yet; a picture
/// taken now would be empty. Two seconds later, if it is still paused, it gets its frozen frame.
fn freeze_later(app: &AppHandle) {
    let (id, kind) = {
        let rt = runtime();
        match rt.current.as_ref() {
            Some(entry) => (entry.id.clone(), entry.kind),
            None => return,
        }
    };
    if !needs_freeze_frame(kind) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let same = {
            let rt = runtime();
            rt.effective_paused && rt.current.as_ref().map(|e| e.id == id).unwrap_or(false)
        };
        if same && capture_frozen_frame(&app) {
            push(&app, &pause_message(true, true));
        }
    });
}

/// Tells the page to pause or resume, only when that differs from what it was last told.
/// The window stays visible, so the desktop shows the last frame and not Windows' own background.
pub fn apply_pause(app: &AppHandle, paused: bool) {
    let kind = {
        let mut rt = runtime();
        if rt.current.is_none() || rt.effective_paused == paused {
            return;
        }
        rt.effective_paused = paused;
        rt.current.as_ref().map(|e| e.kind)
    };
    let freeze =
        paused && kind.map(needs_freeze_frame).unwrap_or(false) && capture_frozen_frame(app);
    push(app, &pause_message(paused, freeze));
}

/// Sends a message to the page in the wallpaper window (see `wallpaper-main.ts`).
pub fn push(app: &AppHandle, message: &Value) {
    if let Some(window) = app.get_webview_window(&crate::wallpaper_attach::current_label()) {
        let _ = window.eval(format!(
            "window.__elisio&&window.__elisio.deliver({message})"
        ));
    }
}

/// Sends every saved property to the page, as Lively does when a page loads.
fn push_all_properties(app: &AppHandle, id: &str) {
    for prop in crate::wallpaper_properties::properties_for(id).unwrap_or_default() {
        if let Some((name, value)) = crate::wallpaper_properties::listener_args(&prop) {
            push(app, &json!({ "t": "prop", "name": name, "value": value }));
        }
    }
}

/// Called by `wallpaper_set_property`: tell the page if that wallpaper is the one on.
pub fn push_property(app: &AppHandle, id: &str, name: &str, value: &Value) {
    if runtime()
        .current
        .as_ref()
        .map(|e| e.id == id)
        .unwrap_or(false)
    {
        push(app, &json!({ "t": "prop", "name": name, "value": value }));
    }
}

fn on_report(kind: ReportKind) {
    let Some(app) = APP.get() else { return };
    match kind {
        ReportKind::Ready => {
            let id = runtime().current.as_ref().map(|e| e.id.clone());
            if let Some(id) = id {
                push_all_properties(app, &id);
            }
            crate::wallpaper_feed::resend_track(app);
            if is_paused() {
                push(app, &pause_message(true, false));
                freeze_later(app);
            }
        }
        ReportKind::StreamError => YT_WAKE.store(true, Ordering::SeqCst),
        ReportKind::CodecError => begin_conversion(app),
    }
}

/// Bumped on every start and stop; a YouTube thread from an older generation ends.
static YT_GENERATION: AtomicU32 = AtomicU32::new(0);
/// Set when the page reports that the stream stopped working.
static YT_WAKE: AtomicBool = AtomicBool::new(false);

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Seconds still to wait before another yt-dlp call, given the seconds since the last one:
/// calls are at least 30 s apart, so a link that keeps failing does not hammer YouTube.
fn respacing_secs(since_last: u64) -> u64 {
    30u64.saturating_sub(since_last)
}

/// Waits up to `secs`, or until the page reports a broken stream. False if this generation ended.
fn wait_or_wake(generation: u32, secs: u64) -> bool {
    for _ in 0..secs {
        if YT_GENERATION.load(Ordering::SeqCst) != generation {
            return false;
        }
        if YT_WAKE.swap(false, Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    YT_GENERATION.load(Ordering::SeqCst) == generation
}

/// Asks yt-dlp for the stream address, hands it to the page, and asks again before it expires.
fn keep_youtube_stream(app: AppHandle, entry: WallpaperEntry) {
    let generation = YT_GENERATION.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut last_call: Option<std::time::Instant> = None;
        loop {
            if let Some(at) = last_call {
                let wait = respacing_secs(at.elapsed().as_secs());
                if wait > 0 && !wait_or_sleep(generation, wait) {
                    return;
                }
            }
            last_call = Some(std::time::Instant::now());
            let delay = match crate::wallpaper_youtube::resolve(&entry.file_name) {
                Ok(stream) => {
                    if YT_GENERATION.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    let delay = crate::wallpaper_youtube::refresh_delay_secs(
                        crate::wallpaper_youtube::stream_expiry(&stream),
                        now_secs(),
                    );
                    {
                        let mut rt = runtime();
                        rt.stream_url = Some(stream);
                        rt.state = "ok".into();
                        rt.message = None;
                        publish_plan(&rt);
                    }
                    push(&app, &json!({ "t": "reload" }));
                    delay
                }
                Err(error) => {
                    if YT_GENERATION.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    // Keep the last picture; try again in a minute.
                    set_state("error", Some(error));
                    60
                }
            };
            if !wait_or_wake(generation, delay) {
                return;
            }
        }
    });
}

/// Sleeps `secs` in one-second steps; false if this generation ended meanwhile.
fn wait_or_sleep(generation: u32, secs: u64) -> bool {
    for _ in 0..secs {
        if YT_GENERATION.load(Ordering::SeqCst) != generation {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    YT_GENERATION.load(Ordering::SeqCst) == generation
}

static CONVERTING: AtomicBool = AtomicBool::new(false);

fn set_state(state: &str, message: Option<String>) {
    let mut rt = runtime();
    rt.state = state.to_string();
    rt.message = message;
}

/// The page could not decode the current local video: convert it to H.264, then reload.
fn begin_conversion(app: &AppHandle) {
    let Some(entry) = runtime()
        .current
        .clone()
        .filter(|e| e.kind == WallpaperKind::Video)
    else {
        return;
    };
    if CONVERTING.swap(true, Ordering::SeqCst) {
        return;
    }
    set_state("converting", Some("0 %".into()));
    let app = app.clone();
    std::thread::spawn(move || {
        let dir = crate::wallpaper_library::library_dir().join(&entry.id);
        let result = crate::wallpaper_codec::convert_in_place(&dir, &mut |p| {
            set_state("converting", Some(format!("{p} %")))
        });
        CONVERTING.store(false, Ordering::SeqCst);
        match result {
            Ok(_) => {
                let updated =
                    crate::wallpaper_library::list(&crate::wallpaper_library::library_dir())
                        .into_iter()
                        .find(|e| e.id == entry.id);
                let still_current = runtime()
                    .current
                    .as_ref()
                    .map(|e| e.id == entry.id)
                    .unwrap_or(false);
                if let (Some(updated), true) = (updated, still_current) {
                    let mut rt = runtime();
                    rt.current = Some(updated);
                    rt.state = "ok".into();
                    rt.message = None;
                    publish_plan(&rt);
                    drop(rt);
                    push(&app, &json!({ "t": "reload" }));
                } else {
                    set_state("ok", None);
                }
            }
            Err(error) => set_state("error", Some(error)),
        }
    });
}

/// A new wallpaper starts playing: the old one's pause and stream do not carry over.
fn reset_for_start(rt: &mut Runtime, entry: WallpaperEntry) {
    rt.current = Some(entry);
    rt.paused = false;
    rt.effective_paused = false;
    rt.stream_url = None;
}

/// The wallpaper is turned off: nothing is left paused for the next one.
fn reset_for_stop(rt: &mut Runtime) {
    rt.current = None;
    rt.paused = false;
    rt.effective_paused = false;
    rt.stream_url = None;
}

pub fn start(
    app: &AppHandle,
    id: &str,
    fit: Option<String>,
    volume: Option<u8>,
) -> Result<WallpaperStatus, String> {
    let entry = crate::wallpaper_library::list(&crate::wallpaper_library::library_dir())
        .into_iter()
        .find(|e| e.id == id)
        .ok_or("That wallpaper is not in the library")?;
    if entry.kind == WallpaperKind::Unsupported {
        return Err("That wallpaper type is not supported".into());
    }
    let _ = APP.set(app.clone());
    crate::wallpaper_protocol::set_report_handler(on_report);
    {
        let mut rt = runtime();
        if let Some(fit) = fit {
            rt.fit = normalize_fit(&fit).to_string();
        }
        if let Some(volume) = volume {
            rt.volume = volume.min(100);
        }
        reset_for_start(&mut rt, entry.clone());
        rt.state = "ok".into();
        rt.message = None;
        if entry.kind == WallpaperKind::Youtube {
            rt.state = "connecting".into();
        }
        publish_plan(&rt);
    }
    YT_GENERATION.fetch_add(1, Ordering::SeqCst);
    YT_WAKE.store(false, Ordering::SeqCst);
    if entry.kind == WallpaperKind::Web {
        let dir = crate::wallpaper_library::library_dir().join(&entry.id);
        crate::wallpaper_feed::start(app, crate::wallpaper_feed::detect_api_usage(&dir));
        crate::wallpaper_input::start_input(app);
    } else {
        crate::wallpaper_feed::stop();
        crate::wallpaper_input::stop_input();
    }
    let existed = crate::wallpaper_attach::window_alive(app);
    crate::wallpaper_attach::ensure_window(app)?;
    crate::wallpaper_pause::start_watcher(app);
    if existed {
        push(app, &json!({ "t": "reload" }));
    }
    if entry.kind == WallpaperKind::Youtube {
        keep_youtube_stream(app.clone(), entry);
    }
    Ok(status_of(&runtime()))
}

pub fn stop(app: &AppHandle) {
    YT_GENERATION.fetch_add(1, Ordering::SeqCst);
    crate::wallpaper_feed::stop();
    crate::wallpaper_pause::stop_watcher();
    crate::wallpaper_input::stop_input();
    crate::wallpaper_attach::stop(app);
    let mut rt = runtime();
    reset_for_stop(&mut rt);
    rt.state = "idle".into();
    rt.message = None;
    publish_plan(&rt);
}

#[tauri::command]
pub async fn wallpaper_start(
    app: AppHandle,
    id: String,
    fit: Option<String>,
    volume: Option<u8>,
) -> Result<WallpaperStatus, String> {
    start(&app, &id, fit, volume)
}

#[tauri::command]
pub async fn wallpaper_stop(app: AppHandle) {
    stop(&app);
}

#[tauri::command]
pub async fn wallpaper_set_paused(app: AppHandle, paused: bool) -> WallpaperStatus {
    runtime().paused = paused;
    crate::wallpaper_pause::evaluate(&app);
    status_of(&runtime())
}

#[tauri::command]
pub async fn wallpaper_set_options(
    app: AppHandle,
    fit: Option<String>,
    volume: Option<u8>,
    pause_on_battery: Option<bool>,
) {
    let mut rt = runtime();
    if let Some(flag) = pause_on_battery {
        rt.pause_on_battery = flag;
    }
    if let Some(fit) = fit {
        rt.fit = normalize_fit(&fit).to_string();
        push(&app, &json!({ "t": "fit", "value": rt.fit }));
    }
    if let Some(volume) = volume {
        rt.volume = volume.min(100);
        push(&app, &json!({ "t": "volume", "value": rt.volume }));
    }
    publish_plan(&rt);
}

#[tauri::command]
pub async fn wallpaper_status() -> WallpaperStatus {
    status_of(&runtime())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> WallpaperEntry {
        WallpaperEntry {
            id: "w1".into(),
            title: "T".into(),
            kind: WallpaperKind::Video,
            file_name: "a.mp4".into(),
            thumbnail: None,
            start_seconds: None,
        }
    }

    #[test]
    fn a_new_wallpaper_does_not_inherit_the_old_pause_and_turning_off_clears_it() {
        let mut rt = Runtime {
            current: None,
            fit: String::new(),
            volume: 0,
            paused: true,
            effective_paused: true,
            pause_on_battery: false,
            state: String::new(),
            message: None,
            stream_url: Some("old".into()),
        };
        reset_for_start(&mut rt, entry());
        assert!(!rt.paused && !rt.effective_paused);
        assert_eq!(rt.current.as_ref().map(|e| e.id.as_str()), Some("w1"));
        assert!(rt.stream_url.is_none());
        rt.paused = true;
        reset_for_stop(&mut rt);
        assert!(!rt.paused && !rt.effective_paused && rt.current.is_none());
    }

    #[test]
    fn only_pages_and_gifs_need_a_frozen_picture_because_a_video_keeps_its_last_frame() {
        assert!(needs_freeze_frame(WallpaperKind::Web));
        assert!(needs_freeze_frame(WallpaperKind::Gif));
        for kind in [
            WallpaperKind::Video,
            WallpaperKind::Youtube,
            WallpaperKind::Picture,
            WallpaperKind::Unsupported,
        ] {
            assert!(!needs_freeze_frame(kind), "{kind:?}");
        }
    }

    #[test]
    fn the_pause_message_says_whether_a_frozen_picture_is_ready() {
        assert_eq!(
            pause_message(true, true),
            json!({ "t": "pause", "paused": true, "freeze": true })
        );
        assert_eq!(
            pause_message(true, false),
            json!({ "t": "pause", "paused": true, "freeze": false })
        );
        assert_eq!(
            pause_message(false, true),
            json!({ "t": "pause", "paused": false, "freeze": false }),
            "resuming never freezes"
        );
    }

    #[test]
    fn yt_dlp_calls_are_at_least_thirty_seconds_apart() {
        assert_eq!(respacing_secs(0), 30);
        assert_eq!(respacing_secs(10), 20);
        assert_eq!(respacing_secs(30), 0);
        assert_eq!(respacing_secs(3600), 0);
    }

    #[test]
    fn fit_accepts_the_three_modes_and_falls_back_to_fill() {
        assert_eq!(normalize_fit("fill"), "fill");
        assert_eq!(normalize_fit("fit"), "fit");
        assert_eq!(normalize_fit("stretch"), "stretch");
        assert_eq!(normalize_fit("cover"), "fill");
        assert_eq!(normalize_fit(""), "fill");
    }

    #[test]
    fn the_plan_carries_the_entry_in_camel_case_and_the_options() {
        let e = entry();
        let plan = plan_json(Some(&e), "fit", 30, Some("https://x/y"));
        assert_eq!(plan["entry"]["id"], "w1");
        assert_eq!(plan["entry"]["fileName"], "a.mp4");
        assert_eq!(plan["entry"]["kind"], "video");
        assert_eq!(plan["fit"], "fit");
        assert_eq!(plan["volume"], 30);
        assert_eq!(plan["streamUrl"], "https://x/y");
    }

    #[test]
    fn with_nothing_playing_the_plan_has_a_null_entry() {
        let plan = plan_json(None, "bogus", 0, None);
        assert!(plan["entry"].is_null());
        assert_eq!(plan["fit"], "fill");
        assert!(plan["streamUrl"].is_null());
    }
}
