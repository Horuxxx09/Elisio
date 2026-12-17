//! Converts a video the browser cannot decode (for example HEVC without the
//! Windows extension) to H.264 with ffmpeg, in place, in the background.

use std::path::{Path, PathBuf};

/// Height at which converted videos are capped: the screen this was made for is 1080p.
pub const HEIGHT_CAP: u32 = 1080;

/// True for codecs WebView2 may fail on and ffmpeg can turn into H.264.
pub fn needs_transcode(codec: &str) -> bool {
    !matches!(
        codec.trim().to_lowercase().as_str(),
        "h264" | "vp8" | "vp9" | "av1"
    )
}

pub fn ffmpeg_args(input: &Path, output: &Path, height_cap: u32) -> Vec<String> {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    [
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-progress",
        "pipe:1",
        "-i",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([
        text(input),
        "-vf".to_string(),
        format!("scale=-2:'min({height_cap},ih)'"),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-crf".to_string(),
        "18".to_string(),
        "-preset".to_string(),
        "medium".to_string(),
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-c:a".to_string(),
        "copy".to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        text(output),
    ])
    .collect()
}

pub fn ffprobe_codec_args(file: &Path) -> Vec<String> {
    [
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=codec_name",
        "-of",
        "csv=p=0",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([file.to_string_lossy().into_owned()])
    .collect()
}

pub fn ffprobe_duration_args(file: &Path) -> Vec<String> {
    [
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "csv=p=0",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain([file.to_string_lossy().into_owned()])
    .collect()
}

/// First non-empty line of ffprobe's output.
pub fn parse_probe_value(stdout: &str) -> Option<String> {
    stdout
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(String::from)
}

/// Microseconds from an ffmpeg `-progress` line such as `out_time_us=1234000`.
pub fn parse_progress_us(line: &str) -> Option<u64> {
    line.trim().strip_prefix("out_time_us=")?.parse().ok()
}

/// 0–100, never above 99 until the process has actually finished.
pub fn percent(done_us: u64, total_us: u64) -> u8 {
    if total_us == 0 {
        return 0;
    }
    ((done_us.saturating_mul(100) / total_us).min(99)) as u8
}

/// The `LivelyInfo.json` text with `FileName` replaced.
pub fn with_file_name(info_json: &str, new_name: &str) -> Result<String, String> {
    let mut value: serde_json::Value =
        serde_json::from_str(info_json.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("LivelyInfo.json: {e}"))?;
    value["FileName"] = new_name.into();
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// A tool (`ffmpeg`, `ffprobe`, `yt-dlp`) from PATH, WinGet's links or packages, or Elisio's tools folder.
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}.exe");
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join(&exe))
                .collect()
        })
        .unwrap_or_default();
    candidates.push(
        local
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join(&exe),
    );
    if let Ok(packages) = std::fs::read_dir(local.join("Microsoft").join("WinGet").join("Packages"))
    {
        let wanted = name.to_lowercase();
        for package in packages.flatten().filter(|p| {
            let folder = p.file_name().to_string_lossy().to_lowercase();
            folder.contains(&wanted) || (wanted.starts_with("ff") && folder.contains("ffmpeg"))
        }) {
            candidates.push(package.path().join(&exe));
            if let Ok(inner) = std::fs::read_dir(package.path()) {
                for folder in inner.flatten() {
                    candidates.push(folder.path().join(&exe));
                    candidates.push(folder.path().join("bin").join(&exe));
                }
            }
        }
    }
    candidates.push(local.join("Elisio").join("herramientas").join(&exe));
    candidates.into_iter().find(|p| p.is_file())
}

fn run_quiet(tool: &Path, args: &[String]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new(tool)
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("{}: {e}", tool.display()))?;
    if !output.status.success() {
        return Err(format!("{} failed", tool.display()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn probe_codec(file: &Path) -> Result<String, String> {
    let ffprobe = find_tool("ffprobe").ok_or("ffprobe not found")?;
    parse_probe_value(&run_quiet(&ffprobe, &ffprobe_codec_args(file))?)
        .ok_or_else(|| "No video stream".to_string())
}

/// Converts the wallpaper's video to H.264 next to the original, points the
/// folder's `LivelyInfo.json` at it and deletes the original. Returns the new file name.
pub fn convert_in_place(dir: &Path, on_progress: &mut dyn FnMut(u8)) -> Result<String, String> {
    use std::io::{BufRead, BufReader};
    use std::os::windows::process::CommandExt;
    let info_path = dir.join("LivelyInfo.json");
    let info = std::fs::read_to_string(&info_path).map_err(|e| e.to_string())?;
    let entry = crate::wallpaper_library::parse_info("x", &info)?;
    let input = dir.join(&entry.file_name);
    let codec = probe_codec(&input)?;
    if !needs_transcode(&codec) {
        return Err(format!(
            "The video is {codec}; converting it would not help"
        ));
    }
    let ffprobe = find_tool("ffprobe").ok_or("ffprobe not found")?;
    let ffmpeg = find_tool("ffmpeg").ok_or("ffmpeg not found")?;
    let total_us = (parse_probe_value(&run_quiet(&ffprobe, &ffprobe_duration_args(&input))?)
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 1_000_000.0) as u64;
    let stem = Path::new(&entry.file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let new_name = format!("{stem}.elisio.mp4");
    let output = dir.join(&new_name);
    let mut child = std::process::Command::new(&ffmpeg)
        .args(ffmpeg_args(&input, &output, HEIGHT_CAP))
        .creation_flags(0x0800_0000)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut last = 255u8;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(us) = parse_progress_us(&line) {
                let now = percent(us, total_us);
                if now != last {
                    last = now;
                    on_progress(now);
                }
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() || !output.is_file() {
        let _ = std::fs::remove_file(&output);
        return Err("ffmpeg could not convert the video".into());
    }
    std::fs::write(&info_path, with_file_name(&info, &new_name)?).map_err(|e| e.to_string())?;
    if input != output {
        let _ = std::fs::remove_file(&input);
    }
    Ok(new_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hevc_and_unknown_codecs_are_converted_but_h264_vp9_av1_are_not() {
        for yes in ["hevc", "h265", "HEVC", "mpeg2video", "wmv3", "", "zzz"] {
            assert!(needs_transcode(yes), "{yes}");
        }
        for no in ["h264", "H264", "vp8", "vp9", "av1"] {
            assert!(!needs_transcode(no), "{no}");
        }
    }

    #[test]
    fn ffmpeg_args_make_h264_yuv420p_with_a_height_cap_and_progress_on_stdout() {
        let args = ffmpeg_args(Path::new("in file.mp4"), Path::new("out.mp4"), 1080);
        let joined = args.join(" ");
        assert!(joined.contains("-pix_fmt yuv420p"));
        assert!(joined.contains("-c:v libx264"));
        assert!(joined.contains("-crf 18"));
        assert!(joined.contains("-movflags +faststart"));
        assert!(joined.contains("-c:a copy"));
        assert!(joined.contains("scale=-2:'min(1080,ih)'"));
        assert!(joined.contains("-progress pipe:1"));
        let i = args.iter().position(|a| a == "-i").unwrap();
        assert_eq!(args[i + 1], "in file.mp4");
        assert_eq!(args.last().unwrap(), "out.mp4");
        assert!(args.contains(&"-y".to_string()));
        let capped = ffmpeg_args(Path::new("a"), Path::new("b"), 2160).join(" ");
        assert!(capped.contains("min(2160,ih)"));
    }

    #[test]
    fn ffprobe_args_ask_for_the_first_video_codec_and_the_duration() {
        let codec = ffprobe_codec_args(Path::new("x.mp4")).join(" ");
        assert!(codec.contains("-select_streams v:0") && codec.contains("stream=codec_name"));
        assert!(codec.ends_with("x.mp4"));
        let duration = ffprobe_duration_args(Path::new("x.mp4")).join(" ");
        assert!(duration.contains("format=duration") && duration.ends_with("x.mp4"));
    }

    #[test]
    fn probe_output_is_the_first_non_empty_line() {
        assert_eq!(parse_probe_value("\r\nhevc\r\n").as_deref(), Some("hevc"));
        assert_eq!(parse_probe_value("  \n"), None);
        assert_eq!(parse_probe_value(""), None);
    }

    #[test]
    fn progress_lines_give_microseconds_and_other_lines_are_ignored() {
        assert_eq!(parse_progress_us("out_time_us=1234000"), Some(1_234_000));
        assert_eq!(parse_progress_us("out_time_us=N/A"), None);
        assert_eq!(parse_progress_us("frame=10"), None);
    }

    #[test]
    fn percent_is_proportional_capped_at_99_and_safe_for_zero_duration() {
        assert_eq!(percent(0, 100), 0);
        assert_eq!(percent(50, 100), 50);
        assert_eq!(percent(100, 100), 99);
        assert_eq!(percent(500, 100), 99);
        assert_eq!(percent(10, 0), 0);
    }

    #[test]
    fn with_file_name_changes_only_the_file_name() {
        let out = with_file_name(
            r#"{"Title":"Appa","Type":7,"FileName":"a.mp4","Thumbnail":"t.jpg"}"#,
            "a.elisio.mp4",
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["FileName"], "a.elisio.mp4");
        assert_eq!(v["Title"], "Appa");
        assert_eq!(v["Thumbnail"], "t.jpg");
        assert!(with_file_name("{ roto", "x").is_err());
    }

    #[test]
    fn find_tool_returns_none_for_a_tool_that_does_not_exist() {
        assert_eq!(find_tool("herramienta-que-no-existe-12345"), None);
    }
}
