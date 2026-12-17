//! Image side of the notch's Clipboard panel.
//!
//! Text history lives in the frontend. Images are too large for that, so each
//! copied image is saved as a PNG under the app's local data directory and the
//! frontend only keeps its id and a small thumbnail.

use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageEncoder, RgbaImage};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

/// Images above this pixel count are skipped rather than stored.
const MAX_PIXELS: u64 = 40_000_000;
const THUMB_MAX_WIDTH: u32 = 320;
const THUMB_MAX_HEIGHT: u32 = 120;

#[link(name = "user32")]
extern "system" {
    fn GetClipboardSequenceNumber() -> u32;
}

#[derive(Clone, Serialize)]
pub struct ClipboardImage {
    pub id: String,
    pub width: u32,
    pub height: u32,
    /// A small JPEG as a data URL.
    pub thumb: String,
}

fn images_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("clipboard");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Ids are made here from a timestamp; anything else is rejected so an id can
/// never name a path outside the clipboard directory.
fn image_path(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid clipboard image id".into());
    }
    Ok(images_dir(app)?.join(format!("{id}.png")))
}

/// Changes every time the system clipboard changes; cheap enough to poll.
#[tauri::command]
pub fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Saves the image currently on the clipboard, if there is one.
#[tauri::command(async)]
pub fn clipboard_capture_image(app: AppHandle) -> Result<Option<ClipboardImage>, String> {
    let Ok(clip) = app.clipboard().read_image() else {
        return Ok(None);
    };
    let (width, height) = (clip.width(), clip.height());
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Ok(None);
    }
    let Some(rgba) = RgbaImage::from_raw(width, height, clip.rgba().to_vec()) else {
        return Ok(None);
    };

    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis()
        .to_string();

    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            rgba.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    std::fs::write(image_path(&app, &id)?, &png).map_err(|e| e.to_string())?;

    let scale = (THUMB_MAX_WIDTH as f32 / width as f32)
        .min(THUMB_MAX_HEIGHT as f32 / height as f32)
        .min(1.0);
    let thumb_w = ((width as f32 * scale).round() as u32).max(1);
    let thumb_h = ((height as f32 * scale).round() as u32).max(1);
    let thumb_rgb =
        DynamicImage::ImageRgba8(image::imageops::thumbnail(&rgba, thumb_w, thumb_h)).to_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 78)
        .encode_image(&thumb_rgb)
        .map_err(|e| e.to_string())?;
    let thumb = format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&jpeg)
    );

    Ok(Some(ClipboardImage {
        id,
        width,
        height,
        thumb,
    }))
}

/// Puts a saved image back on the clipboard.
#[tauri::command(async)]
pub fn clipboard_copy_image(app: AppHandle, id: String) -> Result<(), String> {
    let bytes = std::fs::read(image_path(&app, &id)?).map_err(|e| e.to_string())?;
    let image = tauri::image::Image::from_bytes(&bytes).map_err(|e| e.to_string())?;
    app.clipboard()
        .write_image(&image)
        .map_err(|e| e.to_string())
}

/// Removes saved images that left the history.
#[tauri::command(async)]
pub fn clipboard_delete_images(app: AppHandle, ids: Vec<String>) {
    for id in ids {
        if let Ok(path) = image_path(&app, &id) {
            let _ = std::fs::remove_file(path);
        }
    }
}
