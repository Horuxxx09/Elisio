//! Elisio's own wallpaper library: one folder per wallpaper, each with a
//! `LivelyInfo.json` (same format Lively uses, so importing is a copy).
//! Nothing here reads Lively's folders except `import_from_lively`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperKind {
    Web,
    Video,
    Gif,
    Picture,
    Youtube,
    Unsupported,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperEntry {
    pub id: String,
    pub title: String,
    pub kind: WallpaperKind,
    /// A file name inside the wallpaper's folder, or the URL for web and YouTube links.
    pub file_name: String,
    /// A file name inside the wallpaper's folder.
    pub thumbnail: Option<String>,
    pub start_seconds: Option<u32>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct ImportReport {
    pub copied: u32,
    pub skipped: u32,
    pub unsupported: Vec<String>,
}

pub fn kind_from_lively_type(t: i64) -> WallpaperKind {
    match t {
        1..=3 => WallpaperKind::Web,
        7 => WallpaperKind::Video,
        8 => WallpaperKind::Gif,
        10 => WallpaperKind::Youtube,
        11 => WallpaperKind::Picture,
        _ => WallpaperKind::Unsupported,
    }
}

/// Seconds from a YouTube link's `t=` or `start=`: `582`, `582s`, `9m42s`, `1h2m3s`.
pub fn youtube_start_seconds(url: &str) -> Option<u32> {
    let query = url
        .split_once('?')
        .map(|(_, q)| q)
        .or_else(|| url.split_once('#').map(|(_, f)| f))?;
    for pair in query.split(['&', '#']) {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if key == "t" || key == "start" {
            return parse_duration(value);
        }
    }
    None
}

fn parse_duration(value: &str) -> Option<u32> {
    if value.is_empty() {
        return None;
    }
    if value.chars().all(|c| c.is_ascii_digit()) {
        return value.parse().ok();
    }
    let (mut total, mut number, mut seen) = (0u32, String::new(), false);
    for c in value.chars() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let n: u32 = number.parse().ok()?;
        number.clear();
        total += n * match c {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        seen = true;
    }
    (seen && number.is_empty()).then_some(total)
}

/// True when `name` stays inside the wallpaper's folder (or is an http(s) link, for web and
/// YouTube). Anything else (`..`, drive letters, absolute paths, something that looks like a
/// command-line option) would let a downloaded wallpaper reach files outside its folder.
fn file_name_is_safe(kind: WallpaperKind, name: &str) -> bool {
    let is_link = name.starts_with("https://") || name.starts_with("http://");
    match kind {
        WallpaperKind::Unsupported => true,
        WallpaperKind::Youtube => is_link,
        WallpaperKind::Web if is_link => true,
        _ => {
            !name.starts_with(['/', '\\', '-'])
                && !name.contains(':')
                && !name.split(['/', '\\']).any(|part| part == "..")
        }
    }
}

pub fn parse_info(id: &str, json: &str) -> Result<WallpaperEntry, String> {
    let value: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("LivelyInfo.json: {e}"))?;
    let kind = kind_from_lively_type(
        value
            .get("Type")
            .and_then(|v| v.as_i64())
            .ok_or("LivelyInfo.json: missing Type")?,
    );
    let file_name = value
        .get("FileName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("LivelyInfo.json: missing FileName")?
        .to_string();
    let kind = if file_name_is_safe(kind, &file_name) {
        kind
    } else {
        WallpaperKind::Unsupported
    };
    let title = value
        .get("Title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(id)
        .to_string();
    let thumbnail = value
        .get("Thumbnail")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let start_seconds = (kind == WallpaperKind::Youtube)
        .then(|| youtube_start_seconds(&file_name))
        .flatten();
    Ok(WallpaperEntry {
        id: id.to_string(),
        title,
        kind,
        file_name,
        thumbnail,
        start_seconds,
    })
}

/// Lowercase, accents removed: "Árbol" sorts before "Zorro" whatever the case.
fn sort_key(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

const DEFAULT_THUMBNAILS: [&str; 3] = ["lively_t.jpg", "thumbnail.jpg", "thumbnail.png"];

fn read_entry(dir: &Path) -> Result<WallpaperEntry, String> {
    let id = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("bad folder name")?;
    let json = std::fs::read_to_string(dir.join("LivelyInfo.json")).map_err(|e| e.to_string())?;
    let mut entry = parse_info(id, &json)?;
    if entry
        .thumbnail
        .as_ref()
        .map(|t| !dir.join(t).exists())
        .unwrap_or(true)
    {
        entry.thumbnail = DEFAULT_THUMBNAILS
            .iter()
            .find(|n| dir.join(n).exists())
            .map(|n| n.to_string());
    }
    Ok(entry)
}

pub fn list(dir: &Path) -> Vec<WallpaperEntry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<WallpaperEntry> = read
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| read_entry(&e.path()).ok())
        .collect();
    entries.sort_by_key(|e| sort_key(&e.title));
    entries
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn import_from_lively(src_roots: &[PathBuf], dest: &Path) -> ImportReport {
    let mut report = ImportReport::default();
    for root in src_roots {
        let Ok(read) = std::fs::read_dir(root) else {
            continue;
        };
        for folder in read.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let Ok(entry) = read_entry(&folder) else {
                continue;
            };
            if entry.kind == WallpaperKind::Unsupported {
                report.unsupported.push(entry.title);
                continue;
            }
            let target = dest.join(&entry.id);
            if target.exists() {
                report.skipped += 1;
                continue;
            }
            if copy_dir(&folder, &target).is_ok() {
                report.copied += 1;
            } else {
                let _ = std::fs::remove_dir_all(&target);
            }
        }
    }
    report
}

fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
        .unwrap_or(0);
    format!(
        "{:08x}",
        (nanos as u32)
            ^ N.fetch_add(0x9e37, Ordering::SeqCst)
                .wrapping_mul(2654435761)
    )
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in sort_key(text).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(30).collect()
}

fn write_info(
    dir: &Path,
    title: &str,
    lively_type: i64,
    file_name: &str,
    thumbnail: Option<&str>,
) -> Result<(), String> {
    let mut info = serde_json::json!({ "AppVersion": "elisio", "Title": title, "Type": lively_type, "FileName": file_name });
    if let Some(t) = thumbnail {
        info["Thumbnail"] = t.into();
    }
    std::fs::write(
        dir.join("LivelyInfo.json"),
        serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn add_file(dest: &Path, file: &Path) -> Result<WallpaperEntry, String> {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Bad file name")?;
    let stem = file.file_stem().and_then(|n| n.to_str()).unwrap_or(name);
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let (lively_type, own_thumbnail) = match ext.as_str() {
        "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" => (7, false),
        "gif" => (8, true),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => (11, true),
        _ => return Err(format!("Unsupported file type: .{ext}")),
    };
    let id = format!("{}-{}", slug(stem), unique_suffix());
    let dir = dest.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = std::fs::copy(file, dir.join(name))
        .map_err(|e| e.to_string())
        .and_then(|_| write_info(&dir, stem, lively_type, name, own_thumbnail.then_some(name)));
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(error);
    }
    read_entry(&dir)
}

fn youtube_video_id(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_lowercase();
    if ![
        "youtu.be",
        "youtube.com",
        "www.youtube.com",
        "m.youtube.com",
        "music.youtube.com",
    ]
    .contains(&host.as_str())
    {
        return None;
    }
    let id = if host == "youtu.be" {
        path.split(['?', '#', '/']).next().unwrap_or("").to_string()
    } else if let Some(query) = path.split_once('?').map(|(_, q)| q) {
        query
            .split('&')
            .find_map(|p| p.strip_prefix("v="))
            .unwrap_or("")
            .to_string()
    } else {
        path.rsplit('/').next().unwrap_or("").to_string()
    };
    let id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    (!id.is_empty()).then_some(id)
}

pub fn add_youtube(dest: &Path, url: &str) -> Result<WallpaperEntry, String> {
    let url = url.trim();
    let video = youtube_video_id(url).ok_or("Not a YouTube link")?;
    let mut id = format!("youtube-{video}");
    if dest.join(&id).exists() {
        id = format!("{id}-{}", unique_suffix());
    }
    let dir = dest.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if let Err(error) = write_info(&dir, &format!("YouTube {video}"), 10, url, None) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(error);
    }
    read_entry(&dir)
}

pub fn remove(dest: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\']) || id == "." || id.contains("..") {
        return Err("Bad wallpaper id".into());
    }
    let dir = dest.join(id);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn library_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default())
        .join("Elisio")
        .join("fondos")
}

/// Where Lively keeps wallpapers (Store or classic install). Read once, on import.
fn lively_roots() -> Vec<PathBuf> {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    let mut libraries = vec![local.join("Lively Wallpaper").join("Library")];
    if let Ok(read) = std::fs::read_dir(local.join("Packages")) {
        for package in read
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("LivelyWallpaper"))
        {
            libraries.push(
                package
                    .path()
                    .join("LocalCache")
                    .join("Local")
                    .join("Lively Wallpaper")
                    .join("Library"),
            );
        }
    }
    libraries
        .into_iter()
        .flat_map(|lib| [lib.join("wallpapers"), lib.join("SaveData").join("wptmp")])
        .filter(|p| p.is_dir())
        .collect()
}

/// True when Lively Wallpaper's library is on this computer (to offer the import).
#[tauri::command]
pub async fn wallpaper_has_lively() -> bool {
    !lively_roots().is_empty()
}

#[tauri::command]
pub async fn wallpaper_list() -> Vec<WallpaperEntry> {
    list(&library_dir())
}

#[tauri::command]
pub async fn wallpaper_import_lively() -> Result<ImportReport, String> {
    let roots = lively_roots();
    if roots.is_empty() {
        return Err("Lively Wallpaper library not found".into());
    }
    std::fs::create_dir_all(library_dir()).map_err(|e| e.to_string())?;
    Ok(import_from_lively(&roots, &library_dir()))
}

#[tauri::command]
pub async fn wallpaper_add_file(path: String) -> Result<WallpaperEntry, String> {
    std::fs::create_dir_all(library_dir()).map_err(|e| e.to_string())?;
    add_file(&library_dir(), Path::new(&path))
}

#[tauri::command]
pub async fn wallpaper_add_youtube(url: String) -> Result<WallpaperEntry, String> {
    std::fs::create_dir_all(library_dir()).map_err(|e| e.to_string())?;
    add_youtube(&library_dir(), &url)
}

#[tauri::command]
pub async fn wallpaper_remove(id: String) -> Result<(), String> {
    remove(&library_dir(), &id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use crate::test_support::Tmp;

    fn wallpaper(root: &Path, id: &str, info: &str) -> PathBuf {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("LivelyInfo.json"), info).unwrap();
        dir
    }

    #[test]
    fn lively_types_map_to_kinds() {
        assert_eq!(kind_from_lively_type(1), WallpaperKind::Web);
        assert_eq!(kind_from_lively_type(2), WallpaperKind::Web);
        assert_eq!(kind_from_lively_type(3), WallpaperKind::Web);
        assert_eq!(kind_from_lively_type(7), WallpaperKind::Video);
        assert_eq!(kind_from_lively_type(8), WallpaperKind::Gif);
        assert_eq!(kind_from_lively_type(10), WallpaperKind::Youtube);
        assert_eq!(kind_from_lively_type(11), WallpaperKind::Picture);
        for unity_godot_app in [0, 4, 5, 6, 9, 99] {
            assert_eq!(
                kind_from_lively_type(unity_godot_app),
                WallpaperKind::Unsupported
            );
        }
    }

    #[test]
    fn youtube_start_reads_t_and_start_in_every_format() {
        assert_eq!(
            youtube_start_seconds("https://youtu.be/xxxxxxxxxxx?si=a&t=582"),
            Some(582)
        );
        assert_eq!(
            youtube_start_seconds("https://www.youtube.com/watch?v=abc&t=582s"),
            Some(582)
        );
        assert_eq!(
            youtube_start_seconds("https://www.youtube.com/watch?v=abc&start=90"),
            Some(90)
        );
        assert_eq!(
            youtube_start_seconds("https://youtu.be/abc?t=9m42s"),
            Some(582)
        );
        assert_eq!(
            youtube_start_seconds("https://youtu.be/abc?t=1h2m3s"),
            Some(3723)
        );
        assert_eq!(youtube_start_seconds("https://youtu.be/abc"), None);
        assert_eq!(youtube_start_seconds("https://youtu.be/abc?t=zzz"), None);
    }

    #[test]
    fn parse_info_reads_a_video_a_youtube_link_and_a_unity_app() {
        let video = parse_info(
            "a1",
            r#"{"Title":"Goku","Type":7,"FileName":"goku.mp4","Thumbnail":"t.jpg"}"#,
        )
        .unwrap();
        assert_eq!(video.kind, WallpaperKind::Video);
        assert_eq!(video.title, "Goku");
        assert_eq!(video.file_name, "goku.mp4");
        assert_eq!(video.thumbnail.as_deref(), Some("t.jpg"));
        assert_eq!(video.start_seconds, None);

        let yt = parse_info(
            "a2",
            r#"{"Title":"naruto","Type":10,"FileName":"https://youtu.be/SLGVHpZUnWg?si=Y&t=582"}"#,
        )
        .unwrap();
        assert_eq!(yt.kind, WallpaperKind::Youtube);
        assert_eq!(yt.start_seconds, Some(582));

        let unity =
            parse_info("a3", r#"{"Title":"Juego","Type":5,"FileName":"juego.exe"}"#).unwrap();
        assert_eq!(unity.kind, WallpaperKind::Unsupported);
    }

    #[test]
    fn parse_info_tolerates_a_byte_order_mark_and_a_missing_title() {
        let e = parse_info("a4", "\u{feff}{\"Type\":1,\"FileName\":\"index.html\"}").unwrap();
        assert_eq!(e.title, "a4");
    }

    #[test]
    fn a_file_name_that_leaves_the_folder_or_looks_like_an_option_is_not_supported() {
        let kind = |t: i64, name: &str| {
            let json = serde_json::json!({ "Type": t, "FileName": name }).to_string();
            parse_info("w", &json).unwrap().kind
        };
        for bad in [
            "..\\x.mp4",
            "../x.mp4",
            "a/../../x.mp4",
            "C:\\x.mp4",
            "/x.mp4",
            "\\\\server\\x.mp4",
        ] {
            assert_eq!(kind(7, bad), WallpaperKind::Unsupported, "{bad}");
        }
        assert_eq!(
            kind(10, "--batch-file=lista.txt"),
            WallpaperKind::Unsupported
        );
        assert_eq!(kind(10, "x.mp4"), WallpaperKind::Unsupported);
        assert_eq!(kind(7, "sub/a b é.mp4"), WallpaperKind::Video);
        assert_eq!(kind(3, "https://example.com/p"), WallpaperKind::Web);
        assert_eq!(kind(10, "https://youtu.be/abc"), WallpaperKind::Youtube);
    }

    #[test]
    fn parse_info_rejects_broken_json_and_missing_fields() {
        assert!(parse_info("x", "{not json").is_err());
        assert!(parse_info("x", r#"{"Title":"sin tipo","FileName":"a.mp4"}"#).is_err());
        assert!(parse_info("x", r#"{"Title":"sin archivo","Type":7}"#).is_err());
    }

    #[test]
    fn list_skips_a_broken_folder_and_keeps_the_rest_sorted_without_accents() {
        let tmp = Tmp::new();
        wallpaper(
            tmp.path(),
            "z",
            r#"{"Title":"Zorro","Type":7,"FileName":"z.mp4"}"#,
        );
        wallpaper(
            tmp.path(),
            "a",
            r#"{"Title":"Árbol","Type":7,"FileName":"a.mp4"}"#,
        );
        wallpaper(tmp.path(), "roto", "{ esto no es json");
        fs::create_dir_all(tmp.path().join("sin-info")).unwrap();
        let titles: Vec<String> = list(tmp.path()).into_iter().map(|e| e.title).collect();
        assert_eq!(titles, vec!["Árbol", "Zorro"]);
    }

    #[test]
    fn list_finds_a_default_thumbnail_when_the_info_names_none() {
        let tmp = Tmp::new();
        let dir = wallpaper(
            tmp.path(),
            "w",
            r#"{"Title":"W","Type":1,"FileName":"index.html"}"#,
        );
        fs::write(dir.join("lively_t.jpg"), b"x").unwrap();
        assert_eq!(
            list(tmp.path())[0].thumbnail.as_deref(),
            Some("lively_t.jpg")
        );
    }

    #[test]
    fn import_copies_from_both_lively_roots_and_leaves_the_source_untouched() {
        let src = Tmp::new();
        let dst = Tmp::new();
        let wallpapers = src.path().join("wallpapers");
        let wptmp = src.path().join("wptmp");
        let web = wallpaper(
            &wallpapers,
            "w1",
            r#"{"Title":"Rain","Type":1,"FileName":"index.html"}"#,
        );
        fs::write(web.join("license.txt"), b"MIT").unwrap();
        fs::create_dir_all(web.join("js")).unwrap();
        fs::write(web.join("js").join("app.js"), b"//").unwrap();
        let vid = wallpaper(
            &wptmp,
            "v1",
            r#"{"Title":"Goku","Type":7,"FileName":"goku.mp4"}"#,
        );
        fs::write(vid.join("goku.mp4"), b"video").unwrap();
        wallpaper(
            &wallpapers,
            "u1",
            r#"{"Title":"Un juego","Type":5,"FileName":"j.exe"}"#,
        );

        let before: Vec<_> = walk(src.path());
        let report = import_from_lively(&[wallpapers.clone(), wptmp.clone()], dst.path());
        assert_eq!(
            report,
            ImportReport {
                copied: 2,
                skipped: 0,
                unsupported: vec!["Un juego".to_string()]
            }
        );
        assert!(dst.path().join("w1").join("license.txt").exists());
        assert!(dst.path().join("w1").join("js").join("app.js").exists());
        assert!(dst.path().join("v1").join("goku.mp4").exists());
        assert!(!dst.path().join("u1").exists());
        assert_eq!(
            walk(src.path()),
            before,
            "the Lively folder must not change"
        );

        let again = import_from_lively(&[wallpapers, wptmp], dst.path());
        assert_eq!((again.copied, again.skipped), (0, 2));
    }

    fn walk(root: &Path) -> Vec<(PathBuf, u64)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push((p, e.metadata().unwrap().len()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn add_file_creates_a_folder_with_an_info_file_for_video_gif_and_picture() {
        let tmp = Tmp::new();
        let lib = Tmp::new();
        let mp4 = tmp.path().join("Mi video.mp4");
        fs::write(&mp4, b"v").unwrap();
        let e = add_file(lib.path(), &mp4).unwrap();
        assert_eq!(e.kind, WallpaperKind::Video);
        assert_eq!(e.title, "Mi video");
        assert!(lib.path().join(&e.id).join("Mi video.mp4").exists());
        assert_eq!(list(lib.path()).len(), 1);

        let gif = tmp.path().join("a.GIF");
        fs::write(&gif, b"g").unwrap();
        assert_eq!(add_file(lib.path(), &gif).unwrap().kind, WallpaperKind::Gif);
        let png = tmp.path().join("b.png");
        fs::write(&png, b"p").unwrap();
        let p = add_file(lib.path(), &png).unwrap();
        assert_eq!(p.kind, WallpaperKind::Picture);
        assert_eq!(p.thumbnail.as_deref(), Some("b.png"));

        let txt = tmp.path().join("c.txt");
        fs::write(&txt, b"t").unwrap();
        assert!(add_file(lib.path(), &txt).is_err());
    }

    #[test]
    fn add_youtube_accepts_youtube_links_only_and_keeps_the_start_time() {
        let lib = Tmp::new();
        let e = add_youtube(lib.path(), "https://youtu.be/SLGVHpZUnWg?t=582").unwrap();
        assert_eq!(e.kind, WallpaperKind::Youtube);
        assert_eq!(e.start_seconds, Some(582));
        assert_eq!(
            list(lib.path())[0].file_name,
            "https://youtu.be/SLGVHpZUnWg?t=582"
        );
        assert!(add_youtube(lib.path(), "https://example.com/video").is_err());
        assert!(add_youtube(lib.path(), "no es un enlace").is_err());
    }

    #[test]
    fn remove_deletes_the_folder_and_refuses_ids_that_climb_out() {
        let lib = Tmp::new();
        wallpaper(
            lib.path(),
            "w",
            r#"{"Title":"W","Type":1,"FileName":"index.html"}"#,
        );
        let outside = Tmp::new();
        fs::write(outside.path().join("keep.txt"), b"k").unwrap();
        assert!(remove(lib.path(), "../x").is_err());
        assert!(remove(lib.path(), "a/b").is_err());
        assert!(remove(lib.path(), "").is_err());
        remove(lib.path(), "w").unwrap();
        assert!(!lib.path().join("w").exists());
        assert!(outside.path().join("keep.txt").exists());
    }
}
