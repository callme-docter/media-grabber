//! One download: runs yt-dlp for a link and follows its progress.

use crate::{engine, formats::Format};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub enum Status {
    Starting,
    Downloading { percent: f32, speed: String, eta: String },
    Converting,
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

impl Status {
    pub fn active(&self) -> bool {
        matches!(self, Status::Starting | Status::Downloading { .. } | Status::Converting)
    }
}

pub struct Job {
    pub url: String,
    pub format: Format,
    pub title: String,
    pub status: Status,
    dir: PathBuf,
    temp: PathBuf,
    child: Option<Child>,
    error: String,
    saved: Option<PathBuf>,
}

pub type Shared = Arc<Mutex<Job>>;

#[derive(Debug, PartialEq)]
enum Event {
    Title(String),
    Progress { percent: f32, speed: String, eta: String },
    Converting,
    Saved(PathBuf),
    Error(String),
}

/// Everything yt-dlp is told, with the link last after `--` so it can never be read as an option.
/// yt-dlp only ever sees the job's own `work` folder: pointed at the output folder, it took an
/// earlier format of the same video as "already downloaded" and deleted it while converting.
pub fn args(url: &str, format: Format, work: &Path, bin: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec!["--ffmpeg-location".into(), bin.into(), "-P".into(), work.into()];
    for s in [
        // Without this the Windows build prints cp1252, and paths with ’ or emoji came back wrong.
        "--encoding", "utf-8",
        "-o", "%(title).150B [%(id)s].%(ext)s",
        "--no-playlist", "--no-mtime", "--newline", "--progress", "--embed-metadata",
        "--progress-template", "download:MGP %(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s",
        "--progress-template", "postprocess:MGC %(progress.postprocessor)s",
        "--print", "before_dl:MGT %(title)s",
        "--print", "after_move:MGD %(filepath)s",
    ] {
        a.push(s.into());
    }
    a.extend(format.args().into_iter().map(OsString::from));
    a.push("--".into());
    a.push(url.into());
    a
}

fn parse(line: &str) -> Option<Event> {
    let line = line.trim_end();
    if let Some(rest) = line.strip_prefix("MGP ") {
        let mut parts = rest.split('|').map(str::trim);
        let percent = parts.next()?.trim_end_matches('%').trim().parse().unwrap_or(0.0);
        let speed = parts.next().unwrap_or_default().to_string();
        let eta = parts.next().unwrap_or_default().to_string();
        Some(Event::Progress { percent, speed, eta })
    } else if let Some(t) = line.strip_prefix("MGT ") {
        Some(Event::Title(t.to_string()))
    } else if line.starts_with("MGC ") {
        Some(Event::Converting)
    } else if let Some(p) = line.strip_prefix("MGD ") {
        Some(Event::Saved(PathBuf::from(p)))
    } else {
        line.strip_prefix("ERROR: ").map(|e| Event::Error(friendly(e)))
    }
}

/// Turns the yt-dlp errors people will hit most into something readable.
fn friendly(error: &str) -> String {
    if error.contains("[Instagram]") && (error.contains("empty media response") || error.contains("login")) {
        "Instagram won't show this post without a login. Only public posts can be downloaded.".into()
    } else if error.contains("Requested format is not available") {
        "This link has nothing in that format. A GIF needs a link with a video.".into()
    } else {
        error.to_string()
    }
}

pub fn start(url: &str, format: Format, dir: &Path, bin: &Path, on_change: impl Fn() + Send + Sync + 'static) -> Shared {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let temp = std::env::temp_dir()
        .join("media-grabber")
        .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let job = Arc::new(Mutex::new(Job {
        url: url.to_string(),
        format,
        title: String::new(),
        status: Status::Starting,
        dir: dir.to_path_buf(),
        temp: temp.clone(),
        child: None,
        error: String::new(),
        saved: None,
    }));
    let mut cmd = Command::new(bin.join("yt-dlp.exe"));
    cmd.args(args(url, format, &temp, bin))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    engine::hide_window(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            job.lock().unwrap().status = Status::Failed(format!("Couldn't start yt-dlp: {e}"));
            return job;
        }
    };
    let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    job.lock().unwrap().child = Some(child);
    let on_change: Arc<dyn Fn() + Send + Sync> = Arc::new(on_change);
    // yt-dlp in quiet mode may put progress on either stream, so both are parsed the same way.
    let readers = [follow(out, job.clone(), on_change.clone()), follow(err, job.clone(), on_change.clone())];
    let j = job.clone();
    thread::spawn(move || {
        for r in readers {
            let _ = r.join();
        }
        finish(&j);
        on_change();
    });
    job
}

fn follow(stream: impl Read + Send + 'static, job: Shared, on_change: Arc<dyn Fn() + Send + Sync>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            if let Some(event) = parse(&String::from_utf8_lossy(&line)) {
                apply(&mut job.lock().unwrap(), event);
                on_change();
            }
        }
    })
}

fn apply(job: &mut Job, event: Event) {
    let active = job.status.active();
    match event {
        Event::Title(t) => job.title = t,
        Event::Progress { percent, speed, eta } if active => job.status = Status::Downloading { percent, speed, eta },
        Event::Converting if active => job.status = Status::Converting,
        Event::Saved(p) => job.saved = Some(p),
        Event::Error(e) => job.error = e,
        _ => {}
    }
}

fn finish(job: &Shared) {
    let mut job = job.lock().unwrap();
    let exit = job.child.take().and_then(|mut c| c.wait().ok());
    if !matches!(job.status, Status::Cancelled) {
        job.status = match (exit, job.saved.clone()) {
            (Some(s), Some(file)) if s.success() => match move_into(&file, &job.dir) {
                Ok(dest) => Status::Done(dest),
                Err(e) => Status::Failed(format!("Downloaded, but couldn't put it in {}: {e}", job.dir.display())),
            },
            _ if !job.error.is_empty() => Status::Failed(job.error.clone()),
            _ => Status::Failed("yt-dlp stopped without saying why.".into()),
        };
    }
    let _ = std::fs::remove_dir_all(&job.temp); // also clears half-downloaded parts after a cancel
}

/// Moves the finished file into the chosen folder, replacing one of the same name.
fn move_into(file: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let dest = dir.join(file.file_name().unwrap_or_default());
    if std::fs::rename(file, &dest).is_err() {
        std::fs::copy(file, &dest)?; // rename fails across drives (temp on C:, folder on E:)
    }
    Ok(dest)
}

pub fn cancel(job: &Shared) {
    let mut job = job.lock().unwrap();
    if !job.status.active() {
        return;
    }
    job.status = Status::Cancelled;
    if let Some(child) = &job.child {
        // yt-dlp.exe is a launcher with the real process (and ffmpeg) under it, so kill the whole tree.
        let mut kill = Command::new("taskkill");
        kill.args(["/T", "/F", "/PID", &child.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
        engine::hide_window(&mut kill);
        let _ = kill.status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress() {
        let e = parse("MGP  45.3%|  2.31MiB/s|00:12\r").unwrap();
        assert_eq!(e, Event::Progress { percent: 45.3, speed: "2.31MiB/s".into(), eta: "00:12".into() });
    }

    #[test]
    fn parses_unknown_speed() {
        let e = parse("MGP N/A%|Unknown B/s|Unknown").unwrap();
        assert_eq!(e, Event::Progress { percent: 0.0, speed: "Unknown B/s".into(), eta: "Unknown".into() });
        assert_eq!(parse("ERROR: Video unavailable"), Some(Event::Error("Video unavailable".into())));
        assert_eq!(parse("[youtube] Extracting URL"), None);
    }

    #[test]
    fn args_end_with_link() {
        let a = args("-rm-rf", Format::Mp3, Path::new("C:/tmp"), Path::new("C:/bin"));
        assert_eq!(&a[a.len() - 2..], ["--".into(), OsString::from("-rm-rf")]);
    }

    #[test]
    fn explains_common_errors() {
        assert!(friendly("[Instagram] abc: Instagram sent an empty media response.").contains("public posts"));
        assert!(friendly("[soundcloud] 1: Requested format is not available. Use ...").contains("needs a link with a video"));
        assert_eq!(friendly("[youtube] x: Video unavailable"), "[youtube] x: Video unavailable");
    }

    /// Real downloads: `cargo test -- --ignored --nocapture`, optionally with MG_URLS="url1 url2"
    /// and MG_ALL=1 to try every format instead of MP4 720p and MP3.
    #[test]
    #[ignore]
    fn downloads_for_real() {
        let bin = engine::bin_dir();
        engine::install(&bin, &|m| println!("{m}")).unwrap();
        let dir = std::env::temp_dir().join("media-grabber-test");
        let _ = std::fs::remove_dir_all(&dir);
        let urls = std::env::var("MG_URLS").unwrap_or("https://www.youtube.com/watch?v=jNQXAC9IVRw".into());
        let mut saved = Vec::new();
        for url in urls.split_whitespace() {
            let formats = if std::env::var_os("MG_ALL").is_some() { Format::ALL.to_vec() } else { vec![Format::Mp4_720, Format::Mp3] };
            for format in formats {
                let job = start(url, format, &dir, &bin, || {});
                while job.lock().unwrap().status.active() {
                    thread::sleep(std::time::Duration::from_millis(300));
                }
                let job = job.lock().unwrap();
                println!("{url} {:?}: {:?} ({})", format, job.status, job.title);
                match &job.status {
                    Status::Done(p) => {
                        assert_eq!(p.extension().unwrap(), format.ext(), "{p:?}");
                        saved.push(p.clone());
                    }
                    other => panic!("{url} {format:?}: {other:?}"),
                }
            }
        }
        // A later format of the same video must not have eaten an earlier one.
        for p in &saved {
            assert!(p.is_file(), "{p:?} is gone");
        }
    }
}
