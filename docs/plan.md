# Media Grabber Implementation Plan

**Goal:** a native Rust desktop app that downloads from YouTube, TikTok, Instagram, X and SoundCloud
into 10 formats, using yt-dlp and ffmpeg it fetches itself.

**Architecture:** `eframe` UI on the main thread. Each download is a hidden `yt-dlp.exe` child
process; two reader threads parse its output into a shared `Job` the UI draws every frame.
The engine (yt-dlp, ffmpeg, ffprobe) lives in `%LOCALAPPDATA%\media-grabber\bin`.

**Tech stack:** Rust 1.100, eframe (persistence), rfd, ureq 2, zip (deflate only), serde.

**Spec:** `docs/design.md`

## Global constraints
- Engine binaries only from `github.com/yt-dlp/yt-dlp` and `github.com/yt-dlp/FFmpeg-Builds`.
- No console windows: `windows_subsystem = "windows"`, children spawned with `CREATE_NO_WINDOW`.
- Links reach yt-dlp after `--`, never through a shell.

## Review focus
1. A "link" starting with `-` must not become a yt-dlp option: only `http(s)://` accepted, passed after `--`.
2. Non-ASCII titles (Japanese, emoji) must not break parsing: lossy UTF-8, `PYTHONUTF8=1`.
3. Cancel must stop the real download: yt-dlp.exe is a PyInstaller launcher, so kill the tree (`taskkill /T /F`).
4. A half-downloaded engine must not count as installed: write `.part`, then rename.
5. Closing the app mid-download must not leave hidden downloads running: cancel all on drop.

## Task 1: formats (`src/formats.rs`)
`enum Format { Mp4Best, Mp4_1080, Mp4_720, Webm, Mkv, Mp3, M4a, Flac, Wav, Opus }`,
`Format::ALL`, `label()`, `ext()`, `args() -> Vec<&'static str>`.
Tests: `mp3_extracts_audio` (contains `-x`, `--audio-format mp3`), `p1080_caps_height` (contains `res:1080`).

## Task 2: jobs (`src/job.rs`)
`args(url, format, dir, bin) -> Vec<OsString>` ending in `["--", url]`; `parse(line) -> Option<Event>`
for `MGP pct|speed|eta`, `MGT title`, `MGC pp`, `MGD path`, `ERROR:`; `start(...) -> Shared`;
`cancel(&Shared)`.
Tests: `parses_progress`, `parses_unknown_speed`, `args_end_with_link`, ignored `downloads_for_real`
(env `MG_URLS`, default a 19 s YouTube clip, in MP4 720p and MP3).

## Task 3: engine (`src/engine.rs`)
`bin_dir()`, `ready(dir)`, `install(dir, report)`, `update(dir, report)` (`yt-dlp -U`).

## Task 4: UI (`src/main.rs`)
Links box (several links, one per line), format combo, folder picker, Download, queue with
progress, Cancel / Show in folder / Remove, Clear finished, engine status with Update button.
Settings (folder, format) saved through eframe storage.

## Verify
`cargo test`, `cargo test -- --ignored` with real links, `cargo build --release`, launch and screenshot.
