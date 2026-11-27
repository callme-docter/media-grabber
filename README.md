# Media Grabber

A small Windows app that downloads videos and music from **YouTube, TikTok, Instagram, X/Twitter and SoundCloud**, with no ad-filled download websites.

Paste one or more links, pick a format, press **Download**.

## Download

Get `media-grabber.exe` from the [latest release](../../releases/latest) and run it. There's no installer.

On first run it downloads its engine from the official yt-dlp releases on GitHub: [yt-dlp](https://github.com/yt-dlp/yt-dlp) and the [ffmpeg builds](https://github.com/yt-dlp/FFmpeg-Builds) the yt-dlp team publishes. Both go into `%LOCALAPPDATA%\media-grabber\bin`. **Update engine** fetches a newer yt-dlp when a site stops working.

## Formats

- **Video:** MP4 (best, 1080p or 720p), WEBM, MKV.
- **Audio:** MP3, M4A, FLAC, WAV, OPUS.

Files go to the folder you choose, named after the title. Playlists aren't followed, and only public posts can be downloaded.

## Build it yourself

You need a recent stable Rust (it's built with 1.100).

```
cargo build --release
```

Run the tests with `cargo test`. `cargo test -- --ignored --nocapture` runs real downloads; set `MG_URLS` to try your own links.

## Notes

Only download what you have the right to. Media Grabber is a front end for yt-dlp and ffmpeg, which do the work; neither is bundled in this repository.
