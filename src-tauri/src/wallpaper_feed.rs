//! What Lively gives a web wallpaper besides its properties: the sound
//! spectrum, the current song and system numbers. Each feed only runs when the
//! wallpaper's own code asks for it (it mentions the Lively function), so a
//! wallpaper that ignores them costs nothing.

use crate::system::SystemSnapshot;
use serde_json::{json, Value};
use std::path::Path;

/// Which Lively callbacks a wallpaper's code mentions.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ApiUsage {
    pub audio: bool,
    pub track: bool,
    pub system: bool,
}

pub const BANDS: usize = 128;

/// Looks through the wallpaper's .js/.html files for the Lively callbacks.
pub fn detect_api_usage(dir: &Path) -> ApiUsage {
    let mut usage = ApiUsage::default();
    scan(dir, 0, &mut usage);
    usage
}

fn scan(dir: &Path, depth: u32, usage: &mut ApiUsage) {
    const MAX_FILE: u64 = 8 * 1024 * 1024;
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if depth < 4 {
                scan(&path, depth + 1, usage);
            }
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "js" | "html" | "htm") || meta.len() > MAX_FILE {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        usage.audio |= text.contains("livelyAudioListener");
        usage.track |= text.contains("livelyCurrentTrack");
        usage.system |= text.contains("livelySystemInformation");
    }
}

/// Turns raw mono samples into `bands` levels between 0 and 1 (all 0 for silence).
pub fn spectrum_bands(samples: &[f32], bands: usize) -> Vec<f32> {
    use rustfft::num_complex::Complex;
    if bands == 0 {
        return Vec::new();
    }
    let n = bands * 4;
    // The newest `n` samples, padded with silence in front when there are fewer.
    let recent = &samples[samples.len().saturating_sub(n)..];
    let mut input = vec![Complex::new(0.0f32, 0.0); n];
    let offset = n - recent.len();
    for (i, sample) in recent.iter().enumerate() {
        let k = offset + i;
        let hann = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * k as f32 / n as f32).cos());
        input[k] = Complex::new(sample * hann, 0.0);
    }
    if recent.iter().all(|s| *s == 0.0) {
        return vec![0.0; bands];
    }
    rustfft::FftPlanner::<f32>::new()
        .plan_fft_forward(n)
        .process(&mut input);
    // A full-scale sine under a Hann window peaks at n / 4.
    let scale = n as f32 / 4.0;
    let level = |bin: usize| {
        let db = 20.0 * (input[bin].norm() / scale + 1e-9).log10();
        ((db + 60.0) / 60.0).clamp(0.0, 1.0)
    };
    (0..bands)
        .map(|b| (level(2 * b + 1) + level(2 * b + 2)) / 2.0)
        .collect()
}

/// `media-update` event payload → what `livelyCurrentTrack` receives
/// (`null` when nothing is playing).
pub fn track_json(event: &Value) -> Value {
    if event.get("has_media").and_then(Value::as_bool) != Some(true) {
        return Value::Null;
    }
    let text = |key: &str| {
        event
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let thumbnail = event
        .get("artwork")
        .and_then(|a| a.get(0))
        .and_then(Value::as_str)
        .map(|art| {
            art.split_once("base64,")
                .map(|(_, data)| data)
                .unwrap_or(art)
                .to_string()
        });
    json!({ "Title": text("title"), "Artist": text("artist"), "Thumbnail": thumbnail })
}

/// Names that don't change while Elisio runs.
#[derive(Debug, Default, Clone)]
pub struct SystemNames {
    pub cpu: String,
    pub gpu: String,
    pub net_card: String,
}

/// System numbers in the shape `livelySystemInformation` receives.
pub fn system_json(names: &SystemNames, snap: &SystemSnapshot) -> Value {
    const MB: u64 = 1024 * 1024;
    let available = snap
        .memory_total_bytes
        .saturating_sub(snap.memory_used_bytes);
    json!({
        "NameCpu": names.cpu,
        "NameGpu": names.gpu,
        "NameNetCard": names.net_card,
        "TotalRam": snap.memory_total_bytes / MB,
        "CurrentRamAvail": available / MB,
        "CurrentCpu": snap.cpu_percent,
        "CurrentGpu3D": snap.gpu_percent.unwrap_or(0),
        "CurrentNetDown": snap.net_down_bps,
        "CurrentNetUp": snap.net_up_bps,
    })
}

// ---------------------------------------------------------------------------
// Live feeds. Not unit-tested: they need a sound card, a media session and a
// wallpaper window; they are checked on the real desktop.
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Listener};

/// Stops the feed threads when dropped.
struct FeedGuard {
    stop: Arc<AtomicBool>,
}

impl Drop for FeedGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

static GUARD: Mutex<Option<FeedGuard>> = Mutex::new(None);
/// The newest song the app reported; `media-update` only fires on a change.
static LAST_TRACK: Mutex<Value> = Mutex::new(Value::Null);
static TRACK_WANTED: AtomicBool = AtomicBool::new(false);
static LISTENING: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn track_message() -> Value {
    json!({ "t": "track", "data": lock(&LAST_TRACK).clone() })
}

/// Listens to the app's own song events once, so the last song is known when a
/// wallpaper that wants it starts.
fn ensure_track_listener(app: &AppHandle) {
    if LISTENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    app.listen("media-update", move |event| {
        let Ok(payload) = serde_json::from_str::<Value>(event.payload()) else {
            return;
        };
        *lock(&LAST_TRACK) = track_json(&payload);
        if TRACK_WANTED.load(Ordering::SeqCst) && !crate::wallpaper::is_paused() {
            crate::wallpaper::push(&handle, &track_message());
        }
    });
}

/// Starts the feeds this wallpaper's code asks for (replaces any running feeds).
pub fn start(app: &AppHandle, usage: ApiUsage) {
    stop();
    if usage == ApiUsage::default() {
        return;
    }
    let stop_flag = Arc::new(AtomicBool::new(false));
    *lock(&GUARD) = Some(FeedGuard {
        stop: stop_flag.clone(),
    });
    if usage.track {
        ensure_track_listener(app);
        TRACK_WANTED.store(true, Ordering::SeqCst);
        resend_track(app);
    }
    if usage.system {
        let (app, stop) = (app.clone(), stop_flag.clone());
        std::thread::spawn(move || system_loop(app, stop));
    }
    if usage.audio {
        let (app, stop) = (app.clone(), stop_flag);
        std::thread::spawn(move || audio_loop(app, stop));
    }
}

pub fn stop() {
    TRACK_WANTED.store(false, Ordering::SeqCst);
    *lock(&GUARD) = None;
}

/// The page just became ready: tell it the song that is playing now.
pub fn resend_track(app: &AppHandle) {
    if TRACK_WANTED.load(Ordering::SeqCst) {
        crate::wallpaper::push(app, &track_message());
    }
}

fn registry_text(key: windows::core::PCWSTR, value: windows::core::PCWSTR) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buffer = [0u16; 256];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..len]).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn system_names() -> &'static SystemNames {
    use windows::core::w;
    static NAMES: OnceLock<SystemNames> = OnceLock::new();
    NAMES.get_or_init(|| SystemNames {
        cpu: registry_text(w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString")).unwrap_or_else(|| "CPU".into()),
        gpu: registry_text(w!("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0000"), w!("DriverDesc"))
            .unwrap_or_else(|| "GPU".into()),
        net_card: "Network".into(),
    })
}

fn system_loop(app: AppHandle, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        if !crate::wallpaper::is_paused() {
            let data = system_json(system_names(), &crate::system::sample_metrics());
            crate::wallpaper::push(&app, &json!({ "t": "system", "data": data }));
        }
        for _ in 0..10 {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn audio_loop(app: AppHandle, stop: Arc<AtomicBool>) {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    while !stop.load(Ordering::SeqCst) {
        // Returns when the sound device changes or fails; then try again.
        let _ = capture_session(&app, &stop);
        for _ in 0..10 {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// One loopback session on the default output device, until it changes or `stop`.
fn capture_session(app: &AppHandle, stop: &AtomicBool) -> Result<(), String> {
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator,
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

    const WINDOW: usize = BANDS * 4;
    const SILENT_FLAG: u32 = 0x2;
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &windows::Win32::Media::Audio::MMDeviceEnumerator,
            None,
            CLSCTX_ALL,
        )
        .map_err(|e| format!("enumerator: {e:?}"))?;
        let device_id = |device: &IMMDevice| -> String {
            match device.GetId() {
                Ok(id) => {
                    let text = windows::core::PCWSTR::from_raw(id.0)
                        .to_string()
                        .unwrap_or_default();
                    CoTaskMemFree(Some(id.0 as *const _));
                    text
                }
                Err(_) => String::new(),
            }
        };
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("device: {e:?}"))?;
        let current = device_id(&device);
        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("activate: {e:?}"))?;
        let format = client
            .GetMixFormat()
            .map_err(|e| format!("format: {e:?}"))?;
        let channels = (*format).nChannels as usize;
        let bits = (*format).wBitsPerSample as usize;
        let tag = (*format).wFormatTag;
        // WAVE_FORMAT_EXTENSIBLE keeps its sample type in the sub-format GUID, 24 bytes in.
        let is_float = tag == 3
            || (tag == 0xFFFE
                && std::ptr::read_unaligned((format as *const u8).add(24) as *const u32) == 3);
        let sample_rate = (*format).nSamplesPerSec;
        let init = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            10_000_000,
            0,
            format,
            Some(std::ptr::null()),
        );
        CoTaskMemFree(Some(format as *const _));
        init.map_err(|e| format!("initialize: {e:?}"))?;
        if channels == 0 || !matches!(bits, 16 | 24 | 32) {
            return Err(format!("unsupported format: {channels} ch, {bits} bits"));
        }
        let capture: IAudioCaptureClient =
            client.GetService().map_err(|e| format!("service: {e:?}"))?;
        client.Start().map_err(|e| format!("start: {e:?}"))?;
        let _ = sample_rate;

        let bytes = bits / 8;
        let mut ring: Vec<f32> = vec![0.0; WINDOW];
        let mut last_check = std::time::Instant::now();
        let outcome = loop {
            if stop.load(Ordering::SeqCst) {
                break Ok(());
            }
            std::thread::sleep(Duration::from_millis(33));
            if last_check.elapsed().as_secs() >= 2 {
                last_check = std::time::Instant::now();
                if let Ok(now) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                    if device_id(&now) != current {
                        break Ok(());
                    }
                }
            }
            let mut fresh: Vec<f32> = Vec::new();
            loop {
                match capture.GetNextPacketSize() {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(e) => return Err(format!("packet size: {e:?}")),
                }
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
                capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .map_err(|e| format!("buffer: {e:?}"))?;
                for frame in 0..frames as usize {
                    let mut sum = 0.0f32;
                    if flags & SILENT_FLAG == 0 && !data.is_null() {
                        for ch in 0..channels {
                            let at = data.add((frame * channels + ch) * bytes);
                            sum += match (bits, is_float) {
                                (32, true) => std::ptr::read_unaligned(at as *const f32),
                                (32, false) => {
                                    std::ptr::read_unaligned(at as *const i32) as f32
                                        / 2_147_483_648.0
                                }
                                (24, _) => {
                                    let raw = (*at.add(2) as i8 as i32) << 16
                                        | (*at.add(1) as i32) << 8
                                        | *at as i32;
                                    raw as f32 / 8_388_608.0
                                }
                                _ => std::ptr::read_unaligned(at as *const i16) as f32 / 32768.0,
                            };
                        }
                    }
                    fresh.push(sum / channels as f32);
                }
                let _ = capture.ReleaseBuffer(frames);
            }
            // Loopback sends nothing while nothing plays: that is silence.
            if fresh.is_empty() {
                ring.iter_mut().for_each(|v| *v = 0.0);
            } else {
                ring.extend_from_slice(&fresh);
                let excess = ring.len() - WINDOW;
                ring.drain(..excess);
            }
            if !crate::wallpaper::is_paused() {
                let bands: Vec<f32> = spectrum_bands(&ring, BANDS)
                    .iter()
                    .map(|v| (v * 1000.0).round() / 1000.0)
                    .collect();
                crate::wallpaper::push(app, &json!({ "t": "audio", "data": bands }));
            }
        };
        let _ = client.Stop();
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::Tmp;

    fn sine(bin: usize, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * bin as f32 * i as f32 / n as f32).sin())
            .collect()
    }

    #[test]
    fn detects_each_callback_in_nested_files() {
        let tmp = Tmp::new();
        std::fs::create_dir_all(tmp.path().join("js")).unwrap();
        std::fs::write(
            tmp.path().join("index.html"),
            "<script>function livelyAudioListener(a){}</script>",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("js").join("m.js"),
            "window.livelyCurrentTrack = t => {}",
        )
        .unwrap();
        let usage = detect_api_usage(tmp.path());
        assert_eq!(
            usage,
            ApiUsage {
                audio: true,
                track: true,
                system: false
            }
        );
    }

    #[test]
    fn detects_system_information_and_ignores_other_files() {
        let tmp = Tmp::new();
        std::fs::write(tmp.path().join("a.html"), "livelySystemInformation").unwrap();
        std::fs::write(
            tmp.path().join("notes.txt"),
            "livelyAudioListener livelyCurrentTrack",
        )
        .unwrap();
        let usage = detect_api_usage(tmp.path());
        assert_eq!(
            usage,
            ApiUsage {
                audio: false,
                track: false,
                system: true
            }
        );
    }

    #[test]
    fn plain_wallpaper_uses_no_feed() {
        let tmp = Tmp::new();
        std::fs::write(tmp.path().join("index.html"), "<canvas></canvas>").unwrap();
        assert_eq!(detect_api_usage(tmp.path()), ApiUsage::default());
        assert_eq!(
            detect_api_usage(&tmp.path().join("missing")),
            ApiUsage::default()
        );
    }

    #[test]
    fn silence_gives_exact_zeros() {
        let bands = spectrum_bands(&vec![0.0; 512], BANDS);
        assert_eq!(bands.len(), BANDS);
        assert!(bands.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn empty_input_gives_zeros_without_panicking() {
        let bands = spectrum_bands(&[], BANDS);
        assert_eq!(bands.len(), BANDS);
        assert!(bands.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn a_tone_peaks_in_its_own_band() {
        let bands = spectrum_bands(&sine(41, 512), BANDS);
        let peak = bands
            .iter()
            .cloned()
            .enumerate()
            .fold((0, 0.0f32), |a, (i, v)| if v > a.1 { (i, v) } else { a });
        assert_eq!(peak.0, 20, "bin 41 lands in band (41-1)/2");
        assert!(peak.1 > 0.8, "peak was {}", peak.1);
        assert!(bands[100] < 0.1, "far band was {}", bands[100]);
        assert!(bands.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn short_input_is_padded_and_loud_input_stays_in_range() {
        let loud: Vec<f32> = sine(10, 128).iter().map(|v| v * 40.0).collect();
        let bands = spectrum_bands(&loud, BANDS);
        assert_eq!(bands.len(), BANDS);
        assert!(bands.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn no_media_is_null() {
        assert_eq!(
            track_json(&json!({ "has_media": false, "title": "" })),
            Value::Null
        );
        assert_eq!(track_json(&json!({ "title": "x" })), Value::Null);
    }

    #[test]
    fn track_strips_the_data_url_prefix() {
        let event = json!({
            "has_media": true, "title": "Song", "artist": "Band",
            "artwork": ["data:image/png;base64,QUJD"]
        });
        assert_eq!(
            track_json(&event),
            json!({ "Title": "Song", "Artist": "Band", "Thumbnail": "QUJD" })
        );
    }

    #[test]
    fn track_without_artwork_has_null_thumbnail() {
        let event = json!({ "has_media": true, "title": "Song", "artist": "", "artwork": null });
        assert_eq!(
            track_json(&event),
            json!({ "Title": "Song", "Artist": "", "Thumbnail": null })
        );
    }

    #[test]
    fn system_numbers_use_lively_field_names_and_units() {
        let names = SystemNames {
            cpu: "CPU X".into(),
            gpu: "GPU Y".into(),
            net_card: "NIC Z".into(),
        };
        let snap = SystemSnapshot {
            cpu_percent: 37,
            memory_used_bytes: 6 * 1024 * 1024 * 1024,
            memory_total_bytes: 16 * 1024 * 1024 * 1024,
            net_down_bps: 5000,
            net_up_bps: 700,
            gpu_percent: Some(12),
            ..Default::default()
        };
        assert_eq!(
            system_json(&names, &snap),
            json!({
                "NameCpu": "CPU X", "NameGpu": "GPU Y", "NameNetCard": "NIC Z",
                "TotalRam": 16384, "CurrentRamAvail": 10240,
                "CurrentCpu": 37, "CurrentGpu3D": 12,
                "CurrentNetDown": 5000, "CurrentNetUp": 700
            })
        );
    }

    #[test]
    fn missing_gpu_counter_reads_as_zero() {
        let snap = SystemSnapshot {
            gpu_percent: None,
            ..Default::default()
        };
        assert_eq!(
            system_json(&SystemNames::default(), &snap)["CurrentGpu3D"],
            json!(0)
        );
    }
}
