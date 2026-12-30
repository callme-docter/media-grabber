//! The formats you can pick, and the yt-dlp arguments each one needs.

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Format {
    Mp4Best,
    Mp4_1080,
    Mp4_720,
    Webm,
    Mkv,
    Gif,
    Mp3,
    M4a,
    Flac,
    Wav,
    Opus,
}

/// Fits the GIF in 480x480 at 15 fps with its own colour palette. It's cut to 30 s because GIFs are
/// huge, and cut inside the filter because palettegen would otherwise read the whole video first.
const GIF: &str = "VideoConvertor:-an -vf \"trim=duration=30,fps=15,\
    scale='min(480,iw)':'min(480,ih)':force_original_aspect_ratio=decrease:flags=lanczos,\
    split[a][b];[a]palettegen[p];[b][p]paletteuse=dither=bayer:bayer_scale=5\"";

impl Format {
    pub const ALL: [Format; 11] = [
        Format::Mp4Best,
        Format::Mp4_1080,
        Format::Mp4_720,
        Format::Webm,
        Format::Mkv,
        Format::Gif,
        Format::Mp3,
        Format::M4a,
        Format::Flac,
        Format::Wav,
        Format::Opus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Format::Mp4Best => "MP4 video - best quality",
            Format::Mp4_1080 => "MP4 video - 1080p",
            Format::Mp4_720 => "MP4 video - 720p",
            Format::Webm => "WEBM video",
            Format::Mkv => "MKV video",
            Format::Gif => "GIF - first 30 seconds",
            Format::Mp3 => "MP3 audio",
            Format::M4a => "M4A audio",
            Format::Flac => "FLAC audio",
            Format::Wav => "WAV audio",
            Format::Opus => "OPUS audio",
        }
    }

    #[cfg(test)]
    pub fn ext(self) -> &'static str {
        match self {
            Format::Mp4Best | Format::Mp4_1080 | Format::Mp4_720 => "mp4",
            Format::Webm => "webm",
            Format::Mkv => "mkv",
            Format::Gif => "gif",
            Format::Mp3 => "mp3",
            Format::M4a => "m4a",
            Format::Flac => "flac",
            Format::Wav => "wav",
            Format::Opus => "opus",
        }
    }

    pub fn args(self) -> Vec<&'static str> {
        // Prefer H.264/AAC streams so the MP4 plays everywhere; remux catches single non-MP4 files.
        let mp4 = |sort| vec!["-f", "bv*+ba/b", "-S", sort, "--merge-output-format", "mp4", "--remux-video", "mp4"];
        let audio = |codec| vec!["-f", "ba/b", "-x", "--audio-format", codec, "--audio-quality", "0"];
        match self {
            Format::Mp4Best => mp4("res,ext:mp4:m4a"),
            Format::Mp4_1080 => mp4("res:1080,ext:mp4:m4a"),
            Format::Mp4_720 => mp4("res:720,ext:mp4:m4a"),
            // WEBM only holds VP8/VP9/AV1, so a TikTok or X H.264 file has to be re-encoded.
            Format::Webm => vec!["-f", "bv*+ba/b", "-S", "ext:webm:webm", "--recode-video", "webm"],
            Format::Mkv => vec!["-f", "bv*+ba/b", "--remux-video", "mkv"],
            Format::Gif => vec!["-f", "bv*", "-S", "res:480", "--recode-video", "gif", "--postprocessor-args", GIF],
            Format::Mp3 => audio("mp3"),
            Format::M4a => audio("m4a"),
            Format::Flac => audio("flac"),
            Format::Wav => audio("wav"),
            Format::Opus => audio("opus"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mp3_extracts_audio() {
        let a = Format::Mp3.args();
        assert!(a.contains(&"-x"));
        assert!(a.windows(2).any(|w| w == ["--audio-format", "mp3"]));
    }

    #[test]
    fn p1080_caps_height() {
        assert!(Format::Mp4_1080.args().iter().any(|a| a.contains("res:1080")));
    }
}
