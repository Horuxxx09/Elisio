//! The `fondo://` protocol: serves a wallpaper's files to its page, never
//! anything outside the wallpaper's own folder, and slips the Lively-API shim
//! into HTML pages.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use tauri::http::{Request, Response};

pub const SHIM_JS: &str = include_str!("wallpaper_shim.js");
pub const SHIM_PATH: &str = "/__elisio_shim.js";
/// Largest slice sent for one `Range` request, so a 4K video is never read whole.
pub const CHUNK: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    StreamError,
    /// The wallpaper page finished loading and wants its current state.
    Ready,
    /// A local video could not be decoded by the browser (task 6 converts it).
    CodecError,
}

/// Id of the wallpaper on screen (taken from the plan).
static CURRENT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static PLAN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The last picture of a paused wallpaper (PNG), served at `/__freeze.png`.
static FREEZE: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

pub fn set_freeze(png: Option<Vec<u8>>) {
    *FREEZE.lock().unwrap_or_else(|e| e.into_inner()) = png;
}

/// What the wallpaper window should play (JSON). Served at `/__plan`.
pub fn set_plan(json: String) {
    let id = serde_json::from_str::<serde_json::Value>(&json)
        .ok()
        .and_then(|v| {
            v.pointer("/entry/id")
                .and_then(|id| id.as_str().map(str::to_string))
        });
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = id;
    *PLAN.lock().unwrap_or_else(|e| e.into_inner()) = json;
}

pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `url_path` is the path of a `fondo://` URL: `/<wallpaper id>/<file…>`.
/// `None` when it leaves the wallpaper's folder or the file does not exist.
pub fn resolve_path(root: &Path, url_path: &str) -> Option<PathBuf> {
    let decoded = percent_decode(url_path)?.replace('\\', "/");
    let segments: Vec<&str> = decoded.trim_start_matches('/').split('/').collect();
    if segments.len() < 2
        || segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == ".." || s.contains(':'))
    {
        return None;
    }
    let wallpaper = root.join(segments[0]).canonicalize().ok()?;
    let file = segments
        .iter()
        .fold(root.to_path_buf(), |p, s| p.join(s))
        .canonicalize()
        .ok()?;
    (file.starts_with(&wallpaper) && file.is_file()).then_some(file)
}

/// Lively serves each wallpaper as the root of its own site, so pages ask for
/// `/js/app.js`. Here the root holds every wallpaper, so a path that does not
/// start with a wallpaper folder is taken to belong to the wallpaper on screen.
pub fn rooted_path(root: &Path, current: Option<&str>, url_path: &str) -> String {
    let Some(current) = current else {
        return url_path.to_string();
    };
    let first = url_path
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or("");
    let names_a_wallpaper =
        !first.is_empty() && !first.contains(['\\', ':', '%']) && root.join(first).is_dir();
    if names_a_wallpaper {
        url_path.to_string()
    } else {
        format!("/{current}/{}", url_path.trim_start_matches('/'))
    }
}

/// An HTTP `Range` header as inclusive byte positions inside a file of `len` bytes.
pub fn parse_range(header: &str, len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    if len == 0 || spec.contains(',') {
        return None;
    }
    let (from, to) = spec.split_once('-')?;
    if from.is_empty() {
        let n: u64 = to.parse().ok().filter(|n| *n > 0)?;
        return Some((len.saturating_sub(n), len - 1));
    }
    let start: u64 = from.parse().ok()?;
    let end = if to.is_empty() {
        len - 1
    } else {
        to.parse::<u64>().ok()?.min(len - 1)
    };
    (start < len && start <= end).then_some((start, end))
}

const SHIM_TAG: &str = "<script src=\"/__elisio_shim.js\"></script>";

/// Byte index just after the first `<name …>` tag that is not inside a comment.
fn after_tag(html: &str, lower: &str, name: &str, comments: &[(usize, usize)]) -> Option<usize> {
    let needle = format!("<{name}");
    let mut from = 0;
    while let Some(found) = lower[from..].find(&needle) {
        let at = from + found;
        from = at + needle.len();
        let next = lower.as_bytes().get(from).copied().unwrap_or(b'>');
        if next.is_ascii_alphanumeric() || comments.iter().any(|(s, e)| at >= *s && at < *e) {
            continue;
        }
        return html[at..].find('>').map(|close| at + close + 1);
    }
    None
}

/// Adds the shim script to an HTML page, once, without breaking the doctype.
pub fn inject_shim(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut comments = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<!--") {
        let start = from + start;
        let end = lower[start..]
            .find("-->")
            .map(|e| start + e + 3)
            .unwrap_or(lower.len());
        comments.push((start, end));
        from = end;
    }
    let at = after_tag(html, &lower, "head", &comments)
        .or_else(|| after_tag(html, &lower, "html", &comments))
        .or_else(|| {
            lower
                .find("<!doctype")
                .filter(|i| !comments.iter().any(|(s, e)| i >= s && i < e))
                .and_then(|i| html[i..].find('>').map(|c| i + c + 1))
        })
        .unwrap_or(0);
    format!("{}{}{}", &html[..at], SHIM_TAG, &html[at..])
}

pub fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn route_report(query: &str) -> Option<ReportKind> {
    query
        .split('&')
        .find_map(|pair| match pair.split_once('=') {
            Some(("kind", "stream-error")) => Some(ReportKind::StreamError),
            Some(("kind", "ready")) => Some(ReportKind::Ready),
            Some(("kind", "codec-error")) => Some(ReportKind::CodecError),
            _ => None,
        })
}

fn reply(
    status: u16,
    content_type: &str,
    body: Vec<u8>,
    extra: &[(&str, String)],
) -> Response<Cow<'static, [u8]>> {
    let mut builder = Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Accept-Ranges", "bytes")
        .header("Access-Control-Allow-Origin", "*");
    for (name, value) in extra {
        builder = builder.header(*name, value.as_str());
    }
    builder.body(Cow::Owned(body)).expect("a valid response")
}

pub fn handle(
    root: &Path,
    request: &Request<Vec<u8>>,
    chunk: u64,
    on_report: &dyn Fn(ReportKind),
) -> Response<Cow<'static, [u8]>> {
    let current = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    handle_for(root, current.as_deref(), request, chunk, on_report)
}

pub fn handle_for(
    root: &Path,
    current: Option<&str>,
    request: &Request<Vec<u8>>,
    chunk: u64,
    on_report: &dyn Fn(ReportKind),
) -> Response<Cow<'static, [u8]>> {
    use std::io::{Read, Seek, SeekFrom};
    let path = request.uri().path();
    if path == SHIM_PATH {
        return reply(200, "text/javascript", SHIM_JS.as_bytes().to_vec(), &[]);
    }
    if path == "/__plan" {
        let json = PLAN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        return reply(
            200,
            "application/json",
            json.into_bytes(),
            &[("Cache-Control", "no-store".to_string())],
        );
    }
    if path == "/__freeze.png" {
        return match FREEZE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            Some(png) => reply(
                200,
                "image/png",
                png,
                &[("Cache-Control", "no-store".to_string())],
            ),
            None => reply(404, "text/plain", b"not found".to_vec(), &[]),
        };
    }
    if path == "/__report" {
        if let Some(kind) = route_report(request.uri().query().unwrap_or("")) {
            on_report(kind);
        }
        return reply(204, "text/plain", Vec::new(), &[]);
    }
    let Some(file) = resolve_path(root, &rooted_path(root, current, path)) else {
        return reply(404, "text/plain", b"not found".to_vec(), &[]);
    };
    let mime = mime_for(&file);
    if mime.starts_with("text/html") {
        let html = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned());
        return match html {
            Ok(html) => reply(200, mime, inject_shim(&html).into_bytes(), &[]),
            Err(_) => reply(404, "text/plain", b"not found".to_vec(), &[]),
        };
    }
    let Ok(mut handle) = std::fs::File::open(&file) else {
        return reply(404, "text/plain", b"not found".to_vec(), &[]);
    };
    let len = handle.metadata().map(|m| m.len()).unwrap_or(0);
    let Some(range) = request.headers().get("range").and_then(|v| v.to_str().ok()) else {
        let mut body = Vec::with_capacity(len as usize);
        return match handle.read_to_end(&mut body) {
            Ok(_) => reply(200, mime, body, &[]),
            Err(_) => reply(404, "text/plain", b"not found".to_vec(), &[]),
        };
    };
    let Some((start, end)) = parse_range(range, len) else {
        return reply(
            416,
            "text/plain",
            Vec::new(),
            &[("Content-Range", format!("bytes */{len}"))],
        );
    };
    let end = end.min(start + chunk.max(1) - 1);
    let mut body = vec![0u8; (end - start + 1) as usize];
    if handle
        .seek(SeekFrom::Start(start))
        .and_then(|_| handle.read_exact(&mut body))
        .is_err()
    {
        return reply(404, "text/plain", b"not found".to_vec(), &[]);
    }
    reply(
        206,
        mime,
        body,
        &[("Content-Range", format!("bytes {start}-{end}/{len}"))],
    )
}

static REPORT_HANDLER: std::sync::OnceLock<fn(ReportKind)> = std::sync::OnceLock::new();

/// The YouTube module (task 7) registers here to hear about stream errors.
pub fn set_report_handler(handler: fn(ReportKind)) {
    let _ = REPORT_HANDLER.set(handler);
}

/// Entry point for `register_uri_scheme_protocol("fondo", …)`.
pub fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    handle(
        &crate::wallpaper_library::library_dir(),
        &request,
        CHUNK,
        &|kind| {
            if let Some(handler) = REPORT_HANDLER.get() {
                handler(kind);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::Tmp;
    use std::cell::Cell;
    use std::fs;

    fn lib() -> Tmp {
        let tmp = Tmp::new();
        let w = tmp.path().join("w1");
        fs::create_dir_all(w.join("js")).unwrap();
        fs::write(
            w.join("index.html"),
            "<!doctype html><html><head><title>t</title></head><body>hola</body></html>",
        )
        .unwrap();
        fs::write(w.join("a b.html"), "<p>espacio</p>").unwrap();
        fs::write(w.join("canción.txt"), "tilde").unwrap();
        fs::write(w.join("js").join("app.js"), "//js").unwrap();
        fs::write(w.join("clip.mp4"), (0u8..100).collect::<Vec<u8>>()).unwrap();
        let other = tmp.path().join("w2");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("secreto.txt"), "otro fondo").unwrap();
        tmp
    }

    fn get(
        root: &Path,
        path: &str,
        range: Option<&str>,
        chunk: u64,
    ) -> (Response<Cow<'static, [u8]>>, Option<ReportKind>) {
        let mut builder = Request::builder().uri(format!("http://fondo.localhost{path}"));
        if let Some(r) = range {
            builder = builder.header("Range", r);
        }
        let seen = Cell::new(None);
        let response = handle(root, &builder.body(Vec::new()).unwrap(), chunk, &|k| {
            seen.set(Some(k))
        });
        (response, seen.get())
    }

    #[test]
    fn the_frozen_frame_is_served_as_a_png_only_while_there_is_one() {
        let t = Tmp::new();
        set_freeze(None);
        assert_eq!(get(t.path(), "/__freeze.png", None, CHUNK).0.status(), 404);
        set_freeze(Some(vec![137, 80, 78, 71]));
        let (r, _) = get(t.path(), "/__freeze.png?t=1", None, CHUNK);
        assert_eq!(r.status(), 200);
        assert_eq!(header(&r, "Content-Type"), "image/png");
        assert_eq!(header(&r, "Cache-Control"), "no-store");
        assert_eq!(r.body().as_ref(), &[137u8, 80, 78, 71][..]);
        set_freeze(None);
        assert_eq!(get(t.path(), "/__freeze.png", None, CHUNK).0.status(), 404);
    }

    fn header(r: &Response<Cow<'static, [u8]>>, name: &str) -> String {
        r.headers()
            .get(name)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn rooted_path_gives_absolute_paths_to_the_wallpaper_on_screen() {
        let t = lib();
        assert_eq!(
            rooted_path(t.path(), Some("w1"), "/js/app.js"),
            "/w1/js/app.js"
        );
        assert_eq!(
            rooted_path(t.path(), Some("w1"), "/index.html"),
            "/w1/index.html"
        );
    }

    #[test]
    fn rooted_path_leaves_paths_that_already_name_a_wallpaper() {
        let t = lib();
        assert_eq!(
            rooted_path(t.path(), Some("w1"), "/w2/secreto.txt"),
            "/w2/secreto.txt"
        );
        assert_eq!(
            rooted_path(t.path(), Some("w1"), "/w1/js/app.js"),
            "/w1/js/app.js"
        );
        assert_eq!(rooted_path(t.path(), None, "/js/app.js"), "/js/app.js");
    }

    #[test]
    fn root_absolute_request_is_served_from_the_current_wallpaper() {
        let t = lib();
        let request = Request::builder()
            .uri("http://fondo.localhost/js/app.js")
            .body(Vec::new())
            .unwrap();
        let ok = handle_for(t.path(), Some("w1"), &request, CHUNK, &|_| {});
        assert_eq!(ok.status(), 200);
        assert_eq!(ok.body().as_ref(), b"//js");
        let none = handle_for(t.path(), None, &request, CHUNK, &|_| {});
        assert_eq!(none.status(), 404);
    }

    #[test]
    fn root_absolute_request_still_cannot_leave_the_wallpaper() {
        let t = lib();
        for bad in [
            "/../w2/secreto.txt",
            "/js/../../w2/secreto.txt",
            "/%2e%2e/w2/secreto.txt",
        ] {
            let request = Request::builder()
                .uri(format!("http://fondo.localhost{bad}"))
                .body(Vec::new())
                .unwrap();
            assert_eq!(
                handle_for(t.path(), Some("w1"), &request, CHUNK, &|_| {}).status(),
                404,
                "{bad}"
            );
        }
    }

    #[test]
    fn percent_decode_handles_spaces_utf8_and_bad_sequences() {
        assert_eq!(percent_decode("a%20b").as_deref(), Some("a b"));
        assert_eq!(percent_decode("canci%C3%B3n").as_deref(), Some("canción"));
        assert_eq!(percent_decode("100%"), None);
        assert_eq!(percent_decode("%ZZ"), None);
        assert_eq!(percent_decode("%FF"), None);
    }

    #[test]
    fn resolve_path_opens_files_with_spaces_and_accents() {
        let t = lib();
        assert!(resolve_path(t.path(), "/w1/a%20b.html").is_some());
        assert!(resolve_path(t.path(), "w1/canci%C3%B3n.txt").is_some());
        assert!(resolve_path(t.path(), "/w1/js/app.js").is_some());
    }

    #[test]
    fn resolve_path_never_leaves_the_wallpaper_folder() {
        let t = lib();
        for bad in [
            "/w1/../w2/secreto.txt",
            "/w1/%2e%2e/w2/secreto.txt",
            "/w1/js/../../w2/secreto.txt",
            "/w1/..%5Cw2%5Csecreto.txt",
            "/C:/Windows/win.ini",
            "/w1/C:/Windows/win.ini",
            "/w1//",
            "/w1/",
            "/w1",
            "/",
            "/w1/no-existe.html",
            "/w9/index.html",
        ] {
            assert_eq!(resolve_path(t.path(), bad), None, "{bad}");
        }
    }

    #[test]
    fn a_link_that_points_out_of_the_wallpaper_is_refused() {
        let t = lib();
        let link = t.path().join("w1").join("salida");
        if std::os::windows::fs::symlink_dir(t.path().join("w2"), &link).is_err() {
            eprintln!("(symlinks not allowed here: skipped)");
            return;
        }
        assert_eq!(resolve_path(t.path(), "/w1/salida/secreto.txt"), None);
    }

    #[test]
    fn parse_range_covers_closed_open_and_suffix_forms() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=990-5000", 1000), Some((990, 999)));
        assert_eq!(parse_range("bytes=2000-", 1000), None);
        assert_eq!(parse_range("bytes=50-10", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    #[test]
    fn inject_shim_goes_in_the_head_once() {
        let out =
            inject_shim("<!doctype html><html><head><title>t</title></head><body></body></html>");
        assert_eq!(out.matches("__elisio_shim.js").count(), 1);
        assert!(out.find("<head>").unwrap() < out.find("__elisio_shim.js").unwrap());
        assert!(out.starts_with("<!doctype html>"));
    }

    #[test]
    fn inject_shim_ignores_a_head_that_sits_inside_a_comment() {
        let out = inject_shim("<!-- <head> -->\n<html><HEAD lang=x><meta></HEAD></html>");
        assert_eq!(out.matches("__elisio_shim.js").count(), 1);
        assert!(out.find("<HEAD lang=x>").unwrap() < out.find("__elisio_shim.js").unwrap());
    }

    #[test]
    fn inject_shim_without_a_head_keeps_the_doctype_first() {
        let out = inject_shim("<!DOCTYPE html><div>x</div>");
        assert!(out.starts_with("<!DOCTYPE html>"));
        assert_eq!(out.matches("__elisio_shim.js").count(), 1);
        let bare = inject_shim("<div>x</div>");
        assert!(bare.contains("__elisio_shim.js") && bare.ends_with("<div>x</div>"));
    }

    #[test]
    fn mime_types_cover_what_wallpapers_ship() {
        let m = |f: &str| mime_for(Path::new(f));
        assert_eq!(m("a.mp4"), "video/mp4");
        assert_eq!(m("a.WEBM"), "video/webm");
        assert_eq!(m("a.js"), "text/javascript");
        assert_eq!(m("a.json"), "application/json");
        assert_eq!(m("a.woff2"), "font/woff2");
        assert_eq!(m("a.gif"), "image/gif");
        assert_eq!(m("a.html"), "text/html; charset=utf-8");
        assert_eq!(m("a.xyz"), "application/octet-stream");
    }

    #[test]
    fn route_report_knows_stream_errors_and_page_ready() {
        assert_eq!(route_report("kind=ready"), Some(ReportKind::Ready));
        assert_eq!(
            route_report("kind=codec-error"),
            Some(ReportKind::CodecError)
        );
        assert_eq!(
            route_report("kind=stream-error"),
            Some(ReportKind::StreamError)
        );
        assert_eq!(
            route_report("x=1&kind=stream-error"),
            Some(ReportKind::StreamError)
        );
        assert_eq!(route_report("kind=otra"), None);
        assert_eq!(route_report(""), None);
    }

    #[test]
    fn html_pages_get_the_shim_and_the_shim_is_served() {
        let t = lib();
        let (page, _) = get(t.path(), "/w1/index.html", None, CHUNK);
        assert_eq!(page.status(), 200);
        assert!(String::from_utf8_lossy(page.body()).contains("__elisio_shim.js"));
        assert_eq!(header(&page, "content-type"), "text/html; charset=utf-8");
        assert_eq!(header(&page, "access-control-allow-origin"), "*");
        let (shim, _) = get(t.path(), SHIM_PATH, None, CHUNK);
        assert_eq!(shim.status(), 200);
        assert!(String::from_utf8_lossy(shim.body()).contains("livelyPropertyListener"));
        let (js, _) = get(t.path(), "/w1/js/app.js", None, CHUNK);
        assert_eq!(js.body().as_ref(), b"//js");
    }

    #[test]
    fn range_requests_answer_206_with_exactly_the_bytes_asked() {
        let t = lib();
        let (r, _) = get(t.path(), "/w1/clip.mp4", Some("bytes=10-19"), CHUNK);
        assert_eq!(r.status(), 206);
        assert_eq!(r.body().as_ref(), &(10u8..20).collect::<Vec<u8>>()[..]);
        assert_eq!(header(&r, "content-range"), "bytes 10-19/100");
        assert_eq!(header(&r, "accept-ranges"), "bytes");
    }

    #[test]
    fn an_open_ended_range_is_cut_to_the_chunk_size() {
        let t = lib();
        let (r, _) = get(t.path(), "/w1/clip.mp4", Some("bytes=0-"), 10);
        assert_eq!(r.status(), 206);
        assert_eq!(r.body().len(), 10);
        assert_eq!(header(&r, "content-range"), "bytes 0-9/100");
    }

    #[test]
    fn a_range_past_the_end_is_416_and_a_missing_file_is_404() {
        let t = lib();
        let (r, _) = get(t.path(), "/w1/clip.mp4", Some("bytes=500-"), CHUNK);
        assert_eq!(r.status(), 416);
        assert_eq!(header(&r, "content-range"), "bytes */100");
        assert_eq!(get(t.path(), "/w1/nada.mp4", None, CHUNK).0.status(), 404);
        assert_eq!(
            get(t.path(), "/w1/../w2/secreto.txt", None, CHUNK)
                .0
                .status(),
            404
        );
    }

    #[test]
    fn a_full_request_without_range_returns_the_whole_file() {
        let t = lib();
        let (r, _) = get(t.path(), "/w1/clip.mp4", None, 10);
        assert_eq!(r.status(), 200);
        assert_eq!(r.body().len(), 100);
    }

    #[test]
    fn the_plan_route_serves_what_rust_stored_as_json() {
        let t = lib();
        set_plan(r#"{"fit":"fill"}"#.to_string());
        let (r, _) = get(t.path(), "/__plan", None, CHUNK);
        assert_eq!(r.status(), 200);
        assert_eq!(header(&r, "content-type"), "application/json");
        assert_eq!(header(&r, "cache-control"), "no-store");
        assert_eq!(r.body().as_ref(), br#"{"fit":"fill"}"#);
    }

    #[test]
    fn the_report_route_calls_back_and_answers_204_without_serving_files() {
        let t = lib();
        let (r, seen) = get(t.path(), "/__report?kind=stream-error", None, CHUNK);
        assert_eq!(r.status(), 204);
        assert_eq!(seen, Some(ReportKind::StreamError));
        let (r, seen) = get(t.path(), "/__report?kind=otra", None, CHUNK);
        assert_eq!(r.status(), 204);
        assert_eq!(seen, None);
    }
}
