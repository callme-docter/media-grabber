# Media Grabber

**Download videos and music from YouTube, TikTok, Instagram, X (Twitter) and SoundCloud, without the sketchy websites.**

You know those "free video downloader" sites: pop-ups, fake download buttons, a new tab every time you click. Media Grabber is a small Windows app that does the same job on your own computer. Paste a link, pick a format, press Download. No ads, no accounts, no tracking.

## What it can do

- **Five sites out of the box:** YouTube, TikTok, Instagram Reels, X/Twitter and SoundCloud. Hundreds of other sites work too, because it's built on [yt-dlp](https://github.com/yt-dlp/yt-dlp).
- **Eleven formats:**
  - Video: MP4 (best quality, 1080p or 720p), WEBM, MKV
  - GIF: the first 30 seconds, up to 480 pixels, no sound
  - Audio: MP3, M4A, FLAC, WAV, OPUS
- **Several links at once:** paste one per line and they all download side by side, each with its own progress bar, speed and time left.
- **Files land where you want them,** named after the video's title, with the title and artist written into the file.
- **Remembers your choices:** your folder and favourite format are still there next time.

## How to download it

1. Go to the [latest release](../../releases/latest) and download `media-grabber.exe`.
2. Put it anywhere you like (your Desktop is fine) and double-click it. There's nothing to install.
3. Windows might say "Windows protected your PC", because the app isn't signed by a big company. Click **More info**, then **Run anyway**.
4. The first time it opens, it spends a minute setting itself up (see below). After that it starts straight away.
5. It also adds itself to the Start menu, so next time you can just type "Media Grabber" in the Windows search bar. If you move the exe, open it once from its new spot and the shortcut follows.

To remove it, delete the exe, the `Media Grabber` shortcut in the Start menu, and the `%LOCALAPPDATA%\media-grabber` folder.

Windows 10 or 11, 64-bit.

## How to use it

1. Copy a link from YouTube, TikTok, Instagram, X or SoundCloud.
2. Paste it into the big box. Several links? One per line.
3. Pick a format (MP3 if you only want the sound) and a folder.
4. Press **Download**. When it says **Saved**, click **Show in folder**.

If a site suddenly stops working, press **Update engine** in the top right. Sites change things all the time, and the update is usually all it takes.

## How it works

Media Grabber is the friendly window. The heavy lifting is done by two well-known open-source tools:

- **[yt-dlp](https://github.com/yt-dlp/yt-dlp)** finds the video on the site and downloads it.
- **[ffmpeg](https://ffmpeg.org)** converts it into the format you picked (for example, turning a video into an MP3).

The app doesn't ship with these. The first time you run it, it downloads them from their official GitHub pages ([yt-dlp](https://github.com/yt-dlp/yt-dlp/releases) and the [ffmpeg builds](https://github.com/yt-dlp/FFmpeg-Builds/releases) the yt-dlp team publishes), and keeps them in `%LOCALAPPDATA%\media-grabber\bin`. Nothing comes from a mirror or a random website.

When you press Download, the app runs yt-dlp in the background (no black console windows), reads its progress to fill in your progress bar, and moves the finished file into your folder.

## Good to know

- **Only public posts.** Private Instagram posts and anything behind a login can't be downloaded.
- **One video at a time from a playlist.** A link to a video inside a playlist downloads just that video.
- **Only download what you're allowed to.** Your own uploads, Creative Commons stuff, things the creator lets you save. Respect the people who made it.

## Build it yourself

It's written in Rust with [egui](https://github.com/emilk/egui). You need a recent stable Rust (it's built with 1.100).

```
cargo build --release
```

The app ends up in `target/release/media-grabber.exe`.

`cargo test` runs the unit tests. `cargo test -- --ignored --nocapture` does real downloads; set `MG_URLS` to try your own links, and `MG_ALL=1` to try every format.

## License

MIT. yt-dlp (Unlicense) and ffmpeg (GPL) have their own licences, and neither is included in this repository.
