//! YouTube wallpapers: yt-dlp turns the link into a direct video address that
//! a `<video>` can play. The address expires, so it is asked for again.

use std::path::{Path, PathBuf};

/// Arguments that print the direct address of a video-only H.264 stream up to 1080p.
pub fn ytdlp_args(url: &str) -> Vec<String> {
    // `--ignore-config`: the user's own yt-dlp settings (cookies, output templates) never apply here.
    // `--`: whatever the link says, it is read as a link and not as an option.
    ["--ignore-config", "-g", "-f", "bv*[vcodec^=avc1][height<=1080]/bv*[height<=1080]", "--no-playlist", "--no-warnings", "--"]
        .iter()
        .map(|s| s.to_string())
        .chain([url.to_string()])
        .collect()
}

/// The first address in yt-dlp's output.
pub fn parse_stream_output(stdout: &str) -> Option<String> {
    stdout.lines().map(str::trim).find(|l| l.starts_with("http")).map(String::from)
}

/// Seconds since the Unix epoch at which a googlevideo address stops working (`expire=`).
pub fn stream_expiry(direct_url: &str) -> Option<u64> {
    let query = direct_url.split_once('?')?.1;
    query.split('&').find_map(|pair| pair.strip_prefix("expire=")).and_then(|v| v.parse().ok())
}

/// True when the address is within 10 minutes of expiring, or its expiry is unknown.
pub fn needs_refresh(expiry: Option<u64>, now: u64) -> bool {
    expiry.map(|e| e <= now + 600).unwrap_or(true)
}

/// How long to wait before asking again: until 10 minutes before expiry, at least a minute.
pub fn refresh_delay_secs(expiry: Option<u64>, now: u64) -> u64 {
    match expiry {
        Some(e) => e.saturating_sub(now).saturating_sub(600).max(60),
        None => 1800,
    }
}

/// True when `bytes` hash to the SHA-256 that `sums_text` (yt-dlp's `SHA2-256SUMS`) lists for `name`.
pub fn verify(bytes: &[u8], sums_text: &str, name: &str) -> bool {
    use sha2::{Digest, Sha256};
    let actual: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    sums_text.lines().any(|line| {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next()) {
            (Some(hash), Some(file)) => file.trim_start_matches('*') == name && hash.to_lowercase() == actual,
            _ => false,
        }
    })
}

pub fn find_ytdlp() -> Option<PathBuf> {
    crate::wallpaper_codec::find_tool("yt-dlp")
}

fn tools_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Elisio").join("herramientas")
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let curl = Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32").join("curl.exe");
    let status = std::process::Command::new(curl)
        .args(["-fsSL", "--max-time", "300", "-o"])
        .arg(dest)
        .arg(url)
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    status.success().then_some(()).ok_or_else(|| format!("Could not download {url}"))
}

const RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

/// yt-dlp from this PC, or the official release downloaded and checked against its published SHA-256.
pub fn ensure_ytdlp() -> Result<PathBuf, String> {
    if let Some(path) = find_ytdlp() {
        return Ok(path);
    }
    let dir = tools_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (exe, part, sums) = (dir.join("yt-dlp.exe"), dir.join("yt-dlp.exe.part"), dir.join("SHA2-256SUMS.part"));
    let result = (|| {
        download(&format!("{RELEASE}/yt-dlp.exe"), &part)?;
        download(&format!("{RELEASE}/SHA2-256SUMS"), &sums)?;
        let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
        let text = std::fs::read_to_string(&sums).map_err(|e| e.to_string())?;
        if !verify(&bytes, &text, "yt-dlp.exe") {
            return Err("The downloaded yt-dlp does not match its published SHA-256".to_string());
        }
        std::fs::rename(&part, &exe).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&sums);
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result.map(|_| exe)
}

/// The direct address of the video's stream.
pub fn resolve(url: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let ytdlp = ensure_ytdlp()?;
    let output = std::process::Command::new(ytdlp)
        .args(ytdlp_args(url))
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("yt-dlp: {e}"))?;
    if let Some(stream) = parse_stream_output(&String::from_utf8_lossy(&output.stdout)) {
        return Ok(stream);
    }
    let error = String::from_utf8_lossy(&output.stderr);
    Err(error.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("yt-dlp gave no address").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ytdlp_args_print_one_h264_video_stream_and_the_link_goes_last() {
        let args = ytdlp_args("https://youtu.be/abc?t=5");
        assert!(args.contains(&"-g".to_string()));
        assert!(args.contains(&"--no-playlist".to_string()));
        let format = &args[args.iter().position(|a| a == "-f").unwrap() + 1];
        assert!(format.contains("vcodec^=avc1") && format.contains("height<=1080"));
        assert_eq!(args.last().unwrap(), "https://youtu.be/abc?t=5");
    }

    #[test]
    fn the_link_can_never_be_read_as_an_option_and_the_users_config_is_ignored() {
        let args = ytdlp_args("--batch-file=lista.txt");
        assert!(args.contains(&"--ignore-config".to_string()));
        assert_eq!(&args[args.len() - 2..], ["--", "--batch-file=lista.txt"]);
    }

    #[test]
    fn the_stream_is_the_first_http_line_of_the_output() {
        assert_eq!(parse_stream_output("\r\nhttps://rr1.googlevideo.com/a\r\nhttps://rr1/b\r\n").as_deref(), Some("https://rr1.googlevideo.com/a"));
        assert_eq!(parse_stream_output("ERROR: no se pudo\n"), None);
        assert_eq!(parse_stream_output(""), None);
    }

    #[test]
    fn expiry_comes_from_the_expire_parameter() {
        assert_eq!(stream_expiry("https://x/videoplayback?expire=1800000000&a=b"), Some(1_800_000_000));
        assert_eq!(stream_expiry("https://x/videoplayback?a=b&expire=1800000000"), Some(1_800_000_000));
        assert_eq!(stream_expiry("https://x/videoplayback?a=b"), None);
        assert_eq!(stream_expiry("https://x/videoplayback?expire=zzz"), None);
    }

    #[test]
    fn refresh_is_due_within_ten_minutes_of_expiry_or_when_unknown() {
        assert!(needs_refresh(Some(1000 + 599), 1000));
        assert!(!needs_refresh(Some(1000 + 601), 1000));
        assert!(needs_refresh(Some(900), 1000), "already expired");
        assert!(needs_refresh(None, 1000));
    }

    #[test]
    fn the_wait_before_asking_again_is_at_least_a_minute() {
        assert_eq!(refresh_delay_secs(Some(1000 + 3600), 1000), 3000);
        assert_eq!(refresh_delay_secs(Some(1000 + 630), 1000), 60);
        assert_eq!(refresh_delay_secs(Some(900), 1000), 60);
        assert_eq!(refresh_delay_secs(None, 1000), 1800, "unknown expiry: every half hour");
    }

    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    #[test]
    fn verify_accepts_only_the_listed_hash_for_that_file_name() {
        let sums = format!("{HELLO}  yt-dlp.exe\n{}  yt-dlp\n", "0".repeat(64));
        assert!(verify(b"hello", &sums, "yt-dlp.exe"));
        assert!(!verify(b"hellO", &sums, "yt-dlp.exe"), "different bytes");
        assert!(!verify(b"hello", &sums, "yt-dlp"), "that name lists another hash");
        assert!(!verify(b"hello", &sums, "otro.exe"), "name not listed");
        assert!(!verify(b"hello", "", "yt-dlp.exe"));
    }

    #[test]
    fn verify_ignores_hex_case_and_the_binary_marker() {
        let sums = format!("{} *yt-dlp.exe\r\n", HELLO.to_uppercase());
        assert!(verify(b"hello", &sums, "yt-dlp.exe"));
    }

    #[test]
    fn find_ytdlp_is_a_real_file_or_none() {
        if let Some(path) = find_ytdlp() {
            assert!(path.is_file());
        }
    }
}
