//! Finds or fetches the engine (yt-dlp, ffmpeg, ffprobe) in %LOCALAPPDATA%\media-grabber\bin.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// Official builds only: yt-dlp itself, and the ffmpeg builds the yt-dlp team publishes for it.
const YT_DLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const FFMPEG: &str = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
const TOOLS: [&str; 3] = ["yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe"];

pub fn bin_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("media-grabber")
        .join("bin")
}

pub fn ready(dir: &Path) -> bool {
    TOOLS.iter().all(|t| dir.join(t).is_file())
}

/// Stops a child process from flashing a console window.
pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}

pub fn install(dir: &Path, report: &dyn Fn(String)) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    if !dir.join("yt-dlp.exe").is_file() {
        fetch(YT_DLP, &dir.join("yt-dlp.exe"), "yt-dlp", report)?;
    }
    if !dir.join("ffmpeg.exe").is_file() || !dir.join("ffprobe.exe").is_file() {
        let zip = dir.join("ffmpeg.zip");
        fetch(FFMPEG, &zip, "ffmpeg", report)?;
        report("Unpacking ffmpeg...".into());
        let result = unzip_tools(&zip, dir);
        let _ = fs::remove_file(&zip);
        result?;
    }
    report("Engine ready.".into());
    Ok(())
}

/// Updates yt-dlp (sites change often, and a new yt-dlp is what keeps them working).
pub fn update(dir: &Path, report: &dyn Fn(String)) -> Result<String, String> {
    report("Checking for a newer yt-dlp...".into());
    let mut cmd = Command::new(dir.join("yt-dlp.exe"));
    cmd.arg("-U");
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("Done.").to_string();
    if out.status.success() { Ok(last) } else { Err(last) }
}

// Written to a .part file and renamed at the end, so a broken download never counts as installed.
fn fetch(url: &str, dest: &Path, name: &str, report: &dyn Fn(String)) -> Result<(), String> {
    report(format!("Downloading {name}..."));
    let resp = ureq::get(url).call().map_err(|e| format!("couldn't download {name}: {e}"))?;
    let total: Option<u64> = resp.header("Content-Length").and_then(|v| v.parse().ok());
    let part = dest.with_extension("part");
    let mut file = File::create(&part).map_err(|e| e.to_string())?;
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let (mut done, mut last) = (0u64, Instant::now());
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("download of {name} broke off: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(250) {
            last = Instant::now();
            let mb = |b: u64| b / 1_048_576;
            report(match total {
                Some(t) => format!("Downloading {name}: {} / {} MB", mb(done), mb(t)),
                None => format!("Downloading {name}: {} MB", mb(done)),
            });
        }
    }
    drop(file);
    fs::rename(&part, dest).map_err(|e| e.to_string())
}

fn unzip_tools(zip: &Path, dir: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(File::open(zip).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    for tool in ["ffmpeg.exe", "ffprobe.exe"] {
        let entry = archive
            .file_names()
            .filter_map(Result::ok)
            .find(|n| n.ends_with(&format!("/bin/{tool}")))
            .map(|n| n.into_owned())
            .ok_or(format!("{tool} not found in the ffmpeg download"))?;
        let mut src = archive.by_name(&entry).map_err(|e| e.to_string())?;
        let part = dir.join(tool).with_extension("part");
        std::io::copy(&mut src, &mut File::create(&part).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&part, dir.join(tool)).map_err(|e| e.to_string())?;
    }
    Ok(())
}
