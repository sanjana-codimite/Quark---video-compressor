use super::media::MediaInfo;
use super::presets::can_remux;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

/// A longer GIF is often larger than the video it came from.
pub const MAX_GIF_SEC: f64 = 15.0;

/// Sizes a video can be reduced to, named by their short side. Largest first.
pub const RESIZE_STEPS: [u32; 5] = [2160, 1440, 1080, 720, 480];

const FPS_STEPS: [u32; 3] = [60, 30, 24];
const SHORTEST_TRIM_SEC: f64 = 0.1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trim {
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub input: String,
    pub output: String,
    pub kind: JobKind,
    pub trim: Option<Trim>,
    pub resize: Option<u32>,
    pub fps: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobKind {
    Video {
        container: Container,
        codec: Codec,
        speed: Speed,
        rate: RateMode,
    },
    QuickTrim,
    Remux {
        container: Container,
    },
    Gif {
        width: u32,
        fps: u32,
    },
    Audio {
        format: AudioFormat,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Codec {
    H264,
    H265,
    Av1,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    Faster,
    Normal,
    Best,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AudioFormat {
    Mp3,
    M4a,
    Wav,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum QualityPreset {
    High,
    Balanced,
    Smallest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RateMode {
    Quality { preset: QualityPreset },
    TargetSize { megabytes: f64 },
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobEvent {
    Started {
        job_id: String,
    },
    Progress {
        percent: f32,
        eta_sec: Option<u64>,
        speed: Option<f32>,
        size_bytes: u64,
        pass: u8,
        passes: u8,
    },
    Verifying,
    Done {
        output: String,
        size_bytes: u64,
        original_bytes: u64,
    },
    Failed {
        error: AppError,
    },
    Cancelled,
}

impl JobSpec {
    /// The selected part of the source, as start and length in seconds.
    pub fn range(&self, info: &MediaInfo) -> (f64, f64) {
        match &self.trim {
            Some(trim) => {
                let end = trim.end_sec.min(info.duration_sec);
                (trim.start_sec, (end - trim.start_sec).max(0.0))
            }
            None => (0.0, info.duration_sec),
        }
    }

    /// How long the finished file should be, in seconds.
    pub fn output_sec(&self, info: &MediaInfo) -> f64 {
        let (_, length) = self.range(info);
        match self.kind {
            JobKind::Gif { .. } => length.min(MAX_GIF_SEC),
            _ => length,
        }
    }

    /// Rejects settings that cannot work together.
    pub fn validate(&self, info: &MediaInfo) -> AppResult<()> {
        if same_path(&self.input, &self.output) {
            return invalid("The new file needs a different name from the original.");
        }
        self.validate_trim(info)?;
        if self.resize.is_some_and(|side| !RESIZE_STEPS.contains(&side)) {
            return invalid("This size is not supported.");
        }
        if self.fps.is_some_and(|fps| !FPS_STEPS.contains(&fps)) {
            return invalid("This frame rate is not supported.");
        }
        self.validate_kind(info)
    }

    fn validate_trim(&self, info: &MediaInfo) -> AppResult<()> {
        let Some(trim) = &self.trim else {
            return Ok(());
        };
        if !trim.start_sec.is_finite() || !trim.end_sec.is_finite() || trim.start_sec < 0.0 {
            return invalid("The start or end time is not valid.");
        }
        if trim.end_sec <= trim.start_sec {
            return invalid("The end must be after the start.");
        }
        if trim.start_sec >= info.duration_sec {
            return invalid("The start is after the end of the video.");
        }
        let (_, length) = self.range(info);
        if length < SHORTEST_TRIM_SEC {
            return invalid("The selected part is too short.");
        }
        Ok(())
    }

    fn validate_kind(&self, info: &MediaInfo) -> AppResult<()> {
        match &self.kind {
            JobKind::Video {
                container,
                codec,
                rate,
                ..
            } => {
                if *container == Container::Webm && *codec != Codec::Av1 {
                    return invalid("WebM only works with \"Smallest file\".");
                }
                if let RateMode::TargetSize { megabytes } = rate {
                    if *codec == Codec::Av1 {
                        return invalid("\"Smallest file\" is not available with a target size.");
                    }
                    if !megabytes.is_finite() || *megabytes <= 0.0 {
                        return invalid("The target size must be more than 0 MB.");
                    }
                }
            }
            JobKind::QuickTrim => {
                if self.trim.is_none() {
                    return invalid("Quick trim needs a start and an end.");
                }
                if self.resize.is_some() || self.fps.is_some() {
                    return invalid("Quick trim can't change the size or the frame rate.");
                }
            }
            JobKind::Remux { container } => {
                if self.trim.is_some() || self.resize.is_some() || self.fps.is_some() {
                    return invalid("Changing only the file type can't also edit the video.");
                }
                if !can_remux(info, *container) {
                    return invalid("This file type can't hold this video without converting it.");
                }
            }
            JobKind::Gif { width, fps } => {
                if !(64..=1920).contains(width) || !(1..=50).contains(fps) {
                    return invalid("This GIF size or frame rate is not supported.");
                }
            }
            JobKind::Audio { .. } => {
                if info.audio.is_empty() {
                    return invalid("This video has no sound.");
                }
            }
        }
        Ok(())
    }
}

fn invalid(reason: &str) -> AppResult<()> {
    Err(AppError::InvalidJob {
        reason: reason.to_string(),
    })
}

/// Windows ignores letter case in paths and accepts both kinds of slash.
fn same_path(a: &str, b: &str) -> bool {
    let normal = |path: &str| path.replace('/', "\\").to_lowercase();
    normal(a) == normal(b)
}

#[cfg(test)]
mod tests {
    use super::super::media::samples;
    use super::*;

    fn compress() -> JobSpec {
        JobSpec {
            input: "C:\\Videos\\in.mp4".into(),
            output: "C:\\Videos\\out.mp4".into(),
            kind: JobKind::Video {
                container: Container::Mp4,
                codec: Codec::H265,
                speed: Speed::Normal,
                rate: RateMode::Quality {
                    preset: QualityPreset::Balanced,
                },
            },
            trim: None,
            resize: None,
            fps: None,
        }
    }

    fn with_kind(kind: JobKind) -> JobSpec {
        JobSpec { kind, ..compress() }
    }

    fn with_trim(start_sec: f64, end_sec: f64) -> JobSpec {
        JobSpec {
            trim: Some(Trim { start_sec, end_sec }),
            ..compress()
        }
    }

    fn is_valid(spec: &JobSpec) -> bool {
        match spec.validate(&samples::source().info) {
            Ok(()) => true,
            Err(AppError::InvalidJob { reason }) => {
                assert!(reason.ends_with('.'), "not a sentence: {reason}");
                false
            }
            Err(error) => panic!("unexpected error: {error}"),
        }
    }

    #[test]
    fn accepts_a_normal_job() {
        assert!(is_valid(&compress()));
        assert!(is_valid(&with_trim(2.0, 5.0)));
        assert!(is_valid(&JobSpec {
            resize: Some(720),
            fps: Some(30),
            ..with_trim(2.0, 5.0)
        }));
    }

    #[test]
    fn rejects_a_bad_trim() {
        assert!(!is_valid(&with_trim(5.0, 2.0)));
        assert!(!is_valid(&with_trim(5.0, 5.0)));
        assert!(!is_valid(&with_trim(-1.0, 5.0)));
        assert!(!is_valid(&with_trim(60.0, 70.0)));
        assert!(!is_valid(&with_trim(5.0, 5.01)));
        assert!(!is_valid(&with_trim(f64::NAN, 5.0)));
    }

    #[test]
    fn rejects_writing_over_the_original() {
        let mut spec = compress();
        spec.output = spec.input.clone();
        assert!(!is_valid(&spec));
        spec.output = "c:/videos/IN.MP4".into();
        assert!(!is_valid(&spec));
    }

    #[test]
    fn rejects_av1_with_a_target_size() {
        let target = |codec| {
            with_kind(JobKind::Video {
                container: Container::Mp4,
                codec,
                speed: Speed::Normal,
                rate: RateMode::TargetSize { megabytes: 25.0 },
            })
        };
        assert!(!is_valid(&target(Codec::Av1)));
        assert!(is_valid(&target(Codec::H264)));
        assert!(is_valid(&target(Codec::H265)));
    }

    #[test]
    fn rejects_webm_without_av1() {
        let webm = |codec| {
            with_kind(JobKind::Video {
                container: Container::Webm,
                codec,
                speed: Speed::Normal,
                rate: RateMode::Quality {
                    preset: QualityPreset::Balanced,
                },
            })
        };
        assert!(!is_valid(&webm(Codec::H264)));
        assert!(!is_valid(&webm(Codec::H265)));
        assert!(is_valid(&webm(Codec::Av1)));
    }

    #[test]
    fn rejects_unknown_sizes_and_frame_rates() {
        assert!(!is_valid(&JobSpec {
            resize: Some(700),
            ..compress()
        }));
        assert!(!is_valid(&JobSpec {
            fps: Some(25),
            ..compress()
        }));
        assert!(!is_valid(&with_kind(JobKind::Gif { width: 10, fps: 12 })));
        assert!(is_valid(&with_kind(JobKind::Gif {
            width: 480,
            fps: 12
        })));
    }

    #[test]
    fn copying_jobs_cannot_edit_the_video() {
        assert!(!is_valid(&with_kind(JobKind::QuickTrim)));
        let quick = JobSpec {
            kind: JobKind::QuickTrim,
            ..with_trim(2.0, 5.0)
        };
        assert!(is_valid(&quick));
        assert!(!is_valid(&JobSpec {
            resize: Some(720),
            ..quick
        }));

        let remux = with_kind(JobKind::Remux {
            container: Container::Mkv,
        });
        assert!(is_valid(&remux));
        assert!(!is_valid(&JobSpec {
            fps: Some(30),
            ..remux
        }));
        assert!(!is_valid(&with_kind(JobKind::Remux {
            container: Container::Webm,
        })));
    }

    #[test]
    fn sound_needs_an_audio_track() {
        let spec = with_kind(JobKind::Audio {
            format: AudioFormat::Mp3,
        });
        assert!(is_valid(&spec));
        let mut silent = samples::source().info;
        silent.audio.clear();
        assert!(spec.validate(&silent).is_err());
    }

    #[test]
    fn output_length_follows_the_trim_and_the_gif_limit() {
        let info = samples::source().info;
        assert_eq!(compress().output_sec(&info), 60.0);
        assert_eq!(with_trim(2.0, 5.0).output_sec(&info), 3.0);
        // The end may be a little past the last frame.
        assert_eq!(with_trim(50.0, 60.4).output_sec(&info), 10.0);
        let gif = with_kind(JobKind::Gif {
            width: 480,
            fps: 12,
        });
        assert_eq!(gif.output_sec(&info), MAX_GIF_SEC);
    }

    #[test]
    fn reads_the_json_sent_by_the_interface() {
        let json = r#"{
            "input": "a.mp4",
            "output": "b.mp4",
            "kind": {
                "type": "video",
                "container": "mp4",
                "codec": "h265",
                "speed": "normal",
                "rate": { "type": "targetSize", "megabytes": 25 }
            },
            "trim": { "startSec": 1, "endSec": 2.5 },
            "resize": 720,
            "fps": null
        }"#;
        let spec: JobSpec = serde_json::from_str(json).unwrap();
        assert_eq!(
            spec.trim,
            Some(Trim {
                start_sec: 1.0,
                end_sec: 2.5
            })
        );
        assert_eq!(
            spec.kind,
            JobKind::Video {
                container: Container::Mp4,
                codec: Codec::H265,
                speed: Speed::Normal,
                rate: RateMode::TargetSize { megabytes: 25.0 },
            }
        );
        let quick: JobKind = serde_json::from_str(r#"{ "type": "quickTrim" }"#).unwrap();
        assert_eq!(quick, JobKind::QuickTrim);
    }

    #[test]
    fn events_use_the_names_the_interface_expects() {
        let done = serde_json::to_value(JobEvent::Done {
            output: "b.mp4".into(),
            size_bytes: 1,
            original_bytes: 2,
        })
        .unwrap();
        assert_eq!(done["type"], "done");
        assert_eq!(done["sizeBytes"], 1);
        assert_eq!(done["originalBytes"], 2);

        let failed = serde_json::to_value(JobEvent::Failed {
            error: AppError::TargetTooSmall {
                target_mb: 1.0,
                min_mb: 5.5,
                suggested_resize: Some(720),
            },
        })
        .unwrap();
        assert_eq!(failed["error"]["code"], "TargetTooSmall");
        assert_eq!(failed["error"]["minMb"], 5.5);
        assert_eq!(failed["error"]["suggestedResize"], 720);
    }
}
