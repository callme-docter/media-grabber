# Media Grabber - design

Approved 2026-11-26.

## Why
The user is tired of ad-filled, sketchy download sites. They want their own Rust desktop app to
download from YouTube, TikTok, Instagram Reels, X/Twitter and SoundCloud in many formats.

## Goals
- Paste a link, pick a format, pick a folder, download. Progress and speed per item.
- Formats: MP4 (best / 1080p / 720p), WEBM, MKV, MP3, M4A, FLAC, WAV, OPUS.
- Single native `.exe`, no browser engine.

## Non-goals (for now)
Playlists, logins/cookies, private posts, a browser extension.

## Anti-goals
Anything that itself looks sketchy: bundled adware, unofficial binary mirrors, telemetry.

## Approaches
1. **Rust GUI wrapping yt-dlp + ffmpeg** (picked). yt-dlp is the maintained, open-source
   extractor for all five sites; ffmpeg converts. The app is the UI, queue and engine manager.
2. Pure-Rust extractors (e.g. rusty_ytdl): YouTube only, breaks on site changes. Rejected.
3. Web UI (Tauri): adds a webview and a JS stack for no gain here. Rejected.

## How
- `eframe`/`egui` window. Link box, format combo, folder picker (`rfd`), Download, queue.
- Each download runs `yt-dlp` as a child process on its own thread, with `--newline` and a
  `--progress-template` that the app parses for percent, speed and ETA.
- Engine: on first run, download `yt-dlp.exe` and an ffmpeg build from their official GitHub
  releases into `%LOCALAPPDATA%\media-grabber\bin`. "Update engine" runs `yt-dlp -U`.
- Folder and format choice saved in a small settings file.

## Left to the builder
Exact layout and colours, error wording, the ffmpeg build used (official yt-dlp FFmpeg-Builds).
