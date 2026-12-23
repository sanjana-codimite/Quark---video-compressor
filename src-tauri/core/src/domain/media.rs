use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub duration_sec: f64,
    pub container: String,
    pub video: VideoStream,
    pub audio: Vec<AudioStream>,
    pub subtitles: Vec<SubtitleStream>,
    pub warnings: Vec<MediaWarning>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoStream {
    pub codec: String,
    /// As displayed, after rotation.
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bitrate: Option<u64>,
    pub pix_fmt: String,
    pub hdr: Hdr,
    pub interlaced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioStream {
    pub index: u32,
    pub codec: String,
    pub channels: u32,
    pub bitrate: Option<u64>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleStream {
    pub index: u32,
    pub codec: String,
    pub is_text: bool,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Hdr {
    None,
    Hdr10,
    Hlg,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MediaWarning {
    AlreadyCompressed,
    DolbyVision,
    ImageSubtitles,
    Interlaced,
}

/// `MediaInfo` plus the details that only the encoder needs. It never leaves Rust.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub info: MediaInfo,
    /// Position of the real video stream in the file. Cover images are skipped.
    pub video_index: u32,
    pub color: ColorTags,
    /// The file's own comment, if it has one.
    pub comment: Option<String>,
}

/// Colour names exactly as FFmpeg writes them, or `None` when the file has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorTags {
    pub primaries: Option<String>,
    pub transfer: Option<String>,
    pub matrix: Option<String>,
}

impl VideoStream {
    /// Frame rate as seen by the viewer. Deinterlacing turns both halves of an
    /// interlaced frame into a frame of its own, which doubles the rate.
    pub fn playback_fps(&self) -> f64 {
        if self.interlaced {
            self.fps * 2.0
        } else {
            self.fps
        }
    }

    /// The side that "1080p" or "720p" refers to.
    pub fn short_side(&self) -> u32 {
        self.width.min(self.height)
    }
}

#[cfg(test)]
pub mod samples {
    use super::*;

    /// A plain 1080p video: H.264, 30 fps, 60 seconds, one AAC track.
    pub fn source() -> Source {
        Source {
            info: MediaInfo {
                path: "in.mp4".into(),
                file_name: "in.mp4".into(),
                size_bytes: 60_000_000,
                duration_sec: 60.0,
                container: "mp4".into(),
                video: VideoStream {
                    codec: "h264".into(),
                    width: 1920,
                    height: 1080,
                    fps: 30.0,
                    bitrate: Some(7_800_000),
                    pix_fmt: "yuv420p".into(),
                    hdr: Hdr::None,
                    interlaced: false,
                },
                audio: vec![audio(1, "aac", 2)],
                subtitles: Vec::new(),
                warnings: Vec::new(),
            },
            video_index: 0,
            color: ColorTags::default(),
            comment: None,
        }
    }

    /// The same video in HDR10.
    pub fn hdr_source() -> Source {
        let mut source = source();
        source.info.video.codec = "hevc".into();
        source.info.video.pix_fmt = "yuv420p10le".into();
        source.info.video.hdr = Hdr::Hdr10;
        source.color = ColorTags {
            primaries: Some("bt2020".into()),
            transfer: Some("smpte2084".into()),
            matrix: Some("bt2020nc".into()),
        };
        source
    }

    pub fn audio(index: u32, codec: &str, channels: u32) -> AudioStream {
        AudioStream {
            index,
            codec: codec.into(),
            channels,
            bitrate: Some(128_000),
            language: None,
        }
    }

    pub fn subtitle(index: u32, codec: &str, is_text: bool) -> SubtitleStream {
        SubtitleStream {
            index,
            codec: codec.into(),
            is_text,
            language: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_names_match_the_interface() {
        let json = serde_json::to_value(samples::hdr_source().info).unwrap();
        assert_eq!(json["fileName"], "in.mp4");
        assert_eq!(json["sizeBytes"], 60_000_000);
        assert_eq!(json["durationSec"], 60.0);
        assert_eq!(json["video"]["pixFmt"], "yuv420p10le");
        assert_eq!(json["video"]["hdr"], "hdr10");
        assert_eq!(json["audio"][0]["channels"], 2);

        let warning = serde_json::to_value(MediaWarning::AlreadyCompressed).unwrap();
        assert_eq!(warning, "alreadyCompressed");
        let subtitle = serde_json::to_value(samples::subtitle(2, "subrip", true)).unwrap();
        assert_eq!(subtitle["isText"], true);
    }

    #[test]
    fn deinterlacing_doubles_the_frame_rate() {
        let mut video = samples::source().info.video;
        video.fps = 25.0;
        assert_eq!(video.playback_fps(), 25.0);
        video.interlaced = true;
        assert_eq!(video.playback_fps(), 50.0);
    }
}
