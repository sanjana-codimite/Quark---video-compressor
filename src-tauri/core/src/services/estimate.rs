use super::Context;
use crate::domain::args::{self, plan_rate, Rate, VideoSettings};
use crate::domain::bitrate::{estimate_bytes, sample_starts, BYTES_PER_MB, SAMPLE_SEC};
use crate::domain::job::{AudioFormat, JobKind, JobSpec, RateMode};
use crate::domain::media::Source;
use crate::domain::presets::convert_kbps;
use crate::error::AppResult;
use crate::infra::ffmpeg::{self, RunEnd};
use crate::infra::files;
use serde::Serialize;
use std::path::Path;
use tokio::sync::watch;
use uuid::Uuid;

/// How far the real size can be from an estimate made from samples.
const MARGIN: f64 = 0.15;

/// For copied sound when the file does not say how much it uses.
const USUAL_AUDIO_BITS: u64 = 192_000;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SizeEstimate {
    pub low_bytes: u64,
    pub high_bytes: u64,
}

impl SizeEstimate {
    fn exact(bytes: u64) -> Self {
        Self {
            low_bytes: bytes,
            high_bytes: bytes,
        }
    }

    fn about(bytes: u64) -> Self {
        Self {
            low_bytes: (bytes as f64 * (1.0 - MARGIN)).round() as u64,
            high_bytes: (bytes as f64 * (1.0 + MARGIN)).round() as u64,
        }
    }

    pub fn middle_bytes(&self) -> u64 {
        self.low_bytes / 2 + self.high_bytes / 2
    }
}

/// What to encode as a sample.
enum Sample {
    Video(VideoSettings, Rate),
    Gif { width: u32, fps: u32 },
}

/// Predicts the size of the finished file. `None` means it was cancelled.
pub async fn estimate(
    context: &Context<'_>,
    source: &Source,
    spec: &JobSpec,
    cancel: watch::Receiver<bool>,
) -> AppResult<Option<SizeEstimate>> {
    spec.validate(&source.info)?;
    let Some(sample) = plan_sample(source, spec)? else {
        return Ok(Some(SizeEstimate::exact(rough_bytes(source, spec))));
    };
    let name = format!("estimate-{}", Uuid::new_v4());
    let folder = context.previews_dir.join(name);
    files::create_folder(&folder)?;
    let result = measure(context, source, spec, &sample, &folder, cancel).await;
    files::remove_folder(&folder).await;
    Ok(result?.map(SizeEstimate::about))
}

/// `None` when the size is known without encoding anything.
fn plan_sample(source: &Source, spec: &JobSpec) -> AppResult<Option<Sample>> {
    match &spec.kind {
        JobKind::Video {
            container,
            codec,
            speed,
            rate,
        } => {
            let settings = VideoSettings {
                container: *container,
                codec: *codec,
                speed: *speed,
            };
            match plan_rate(source, spec, *codec, rate)? {
                rate @ Rate::Quality(_) => Ok(Some(Sample::Video(settings, rate))),
                _ => Ok(None),
            }
        }
        JobKind::Gif { width, fps } => Ok(Some(Sample::Gif {
            width: *width,
            fps: *fps,
        })),
        _ => Ok(None),
    }
}

async fn measure(
    context: &Context<'_>,
    source: &Source,
    spec: &JobSpec,
    sample: &Sample,
    folder: &Path,
    cancel: watch::Receiver<bool>,
) -> AppResult<Option<u64>> {
    let (start_sec, _) = spec.range(&source.info);
    let length_sec = spec.output_sec(&source.info);
    let sample_sec = length_sec.min(SAMPLE_SEC);
    let starts = sample_starts(start_sec, length_sec);
    let mut sample_bytes = 0;
    for (number, at_sec) in starts.iter().enumerate() {
        let ending = match sample {
            Sample::Video(..) => "mkv",
            Sample::Gif { .. } => "gif",
        };
        let path = folder.join(format!("{number}.{ending}"));
        let output = files::text(&path);
        let args = match sample {
            Sample::Video(settings, rate) => {
                args::sample(source, spec, *settings, *rate, *at_sec, sample_sec, &output)
            }
            Sample::Gif { width, fps } => {
                args::gif(source, *at_sec, sample_sec, *width, *fps, &output)
            }
        };
        let end = ffmpeg::run(
            context.guard,
            context.ffmpeg.clone(),
            args,
            folder.to_path_buf(),
            cancel.clone(),
            |_| {},
        )
        .await?;
        if matches!(end, RunEnd::Cancelled) {
            return Ok(None);
        }
        sample_bytes += files::file_size(&path).await?;
    }
    let measured_sec = sample_sec * starts.len() as f64;
    Ok(Some(estimate_bytes(
        sample_bytes,
        measured_sec,
        length_sec,
        sound_bytes(source, spec),
    )))
}

/// Size of the sound in a finished video.
fn sound_bytes(source: &Source, spec: &JobSpec) -> u64 {
    let JobKind::Video { container, .. } = &spec.kind else {
        return 0;
    };
    let bits: u64 = source
        .info
        .audio
        .iter()
        .map(
            |track| match convert_kbps(*container, track, spec.trim.is_some()) {
                Some(kbps) => u64::from(kbps) * 1000,
                None => track.bitrate.unwrap_or(USUAL_AUDIO_BITS),
            },
        )
        .sum();
    (bits as f64 / 8.0 * spec.output_sec(&source.info)) as u64
}

/// A size that needs no samples. Precise for jobs that copy data or aim at a
/// size, and a careful guess for the others.
pub fn rough_bytes(source: &Source, spec: &JobSpec) -> u64 {
    let info = &source.info;
    let length_sec = spec.output_sec(info);
    let bytes = match &spec.kind {
        JobKind::Video {
            rate: RateMode::TargetSize { megabytes },
            ..
        } => megabytes * BYTES_PER_MB,
        JobKind::Gif { width, fps } => {
            let width = f64::from((*width).min(info.video.width));
            let height = width * f64::from(info.video.height) / f64::from(info.video.width);
            // Half a byte for each pixel is a lot, even for a busy GIF.
            width * height * f64::from(*fps) * length_sec * 0.5
        }
        JobKind::Audio { format } => {
            let track = info.audio.first();
            let bits = match format {
                AudioFormat::Mp3 => 190_000.0,
                AudioFormat::M4a => track
                    .filter(|track| track.codec == "aac" && spec.trim.is_none())
                    .and_then(|track| track.bitrate)
                    .unwrap_or(USUAL_AUDIO_BITS) as f64,
                AudioFormat::Wav => {
                    48_000.0 * 16.0 * f64::from(track.map_or(2, |track| track.channels))
                }
            };
            bits / 8.0 * length_sec
        }
        _ => info.size_bytes as f64 * (length_sec / info.duration_sec).min(1.0),
    };
    bytes as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::job::{Codec, Container, QualityPreset, Speed, Trim};
    use crate::domain::media::samples;

    fn spec(kind: JobKind, trim: Option<Trim>) -> JobSpec {
        JobSpec {
            input: "in.mp4".into(),
            output: "out.mp4".into(),
            kind,
            trim,
            resize: None,
            fps: None,
        }
    }

    fn video(rate: RateMode) -> JobKind {
        JobKind::Video {
            container: Container::Mp4,
            codec: Codec::H265,
            speed: Speed::Normal,
            rate,
        }
    }

    fn ten_seconds() -> Option<Trim> {
        Some(Trim {
            start_sec: 5.0,
            end_sec: 15.0,
        })
    }

    #[test]
    fn copied_data_keeps_its_size() {
        let source = samples::source();
        let remux = JobKind::Remux {
            container: Container::Mkv,
        };
        assert_eq!(rough_bytes(&source, &spec(remux, None)), 60_000_000);
        let quick = spec(JobKind::QuickTrim, ten_seconds());
        assert_eq!(rough_bytes(&source, &quick), 10_000_000);
    }

    #[test]
    fn a_target_size_is_its_own_estimate() {
        let source = samples::source();
        let spec = spec(video(RateMode::TargetSize { megabytes: 25.0 }), None);
        assert_eq!(rough_bytes(&source, &spec), 25_000_000);
        assert!(plan_sample(&source, &spec).unwrap().is_none());
    }

    #[test]
    fn sound_files_depend_on_the_format() {
        let source = samples::source();
        let size = |format| rough_bytes(&source, &spec(JobKind::Audio { format }, None));
        // The sample source has 128 kbit/s of AAC for 60 seconds.
        assert_eq!(size(AudioFormat::M4a), 960_000);
        assert_eq!(size(AudioFormat::Wav), 11_520_000);
        assert!(size(AudioFormat::Mp3) > 1_000_000);
    }

    #[test]
    fn counts_copied_and_converted_sound() {
        let mut source = samples::source();
        source.info.audio[0].bitrate = Some(320_000);
        let kind = video(RateMode::Quality {
            preset: QualityPreset::Balanced,
        });
        assert_eq!(sound_bytes(&source, &spec(kind.clone(), None)), 2_400_000);
        // Trimmed sound is converted to 128 kbit/s.
        assert_eq!(sound_bytes(&source, &spec(kind, ten_seconds())), 160_000);
    }

    #[test]
    fn the_range_is_fifteen_percent_each_way() {
        let estimate = SizeEstimate::about(100_000_000);
        assert_eq!(estimate.low_bytes, 85_000_000);
        assert_eq!(estimate.middle_bytes(), 100_000_000);
        let json = serde_json::to_value(estimate).unwrap();
        assert!(json["highBytes"].is_u64());
    }
}
