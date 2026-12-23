use super::estimate::rough_bytes;
use super::probe::{inspect, probe, Report};
use super::Context;
use crate::domain::args::{self, plan_rate, Rate, VideoSettings};
use crate::domain::bitrate::{retry_kbps, Bitrates, BYTES_PER_MB};
use crate::domain::job::{JobEvent, JobKind, JobSpec, RateMode};
use crate::domain::media::Source;
use crate::domain::naming;
use crate::domain::progress::{ProgressParser, Span};
use crate::error::{AppError, AppResult};
use crate::infra::ffmpeg::{self, RunEnd};
use crate::infra::files;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// The interface gets at most five updates per second.
const UPDATE_GAP: Duration = Duration::from_millis(200);

/// How often the second pass is repeated when the file came out too big.
const MAX_RETRIES: u8 = 2;

/// Does a whole job: checks the settings, encodes, verifies the file and gives
/// it its name. Returns the last event: `Done`, `Failed` or `Cancelled`.
pub async fn run(
    context: &Context<'_>,
    job_id: &str,
    spec: &JobSpec,
    estimated_bytes: Option<u64>,
    cancel: watch::Receiver<bool>,
    on_event: impl FnMut(JobEvent) + Send,
) -> JobEvent {
    let job_dir = context.jobs_dir.join(job_id);
    let result = execute(context, &job_dir, spec, estimated_bytes, cancel, on_event).await;
    files::remove_folder(&job_dir).await;
    match result {
        Ok(Some(done)) => done,
        Ok(None) => JobEvent::Cancelled,
        Err(error) => JobEvent::Failed { error },
    }
}

/// `None` means it was cancelled. Whatever happens, no unfinished file is left.
async fn execute(
    context: &Context<'_>,
    job_dir: &Path,
    spec: &JobSpec,
    estimated_bytes: Option<u64>,
    cancel: watch::Receiver<bool>,
    on_event: impl FnMut(JobEvent) + Send,
) -> AppResult<Option<JobEvent>> {
    let source = probe(&context.ffprobe, &spec.input).await?;
    spec.validate(&source.info)?;

    let extension = naming::extension(&spec.kind, Path::new(&spec.input));
    let wanted = naming::with_extension(Path::new(&spec.output), extension);
    let folder = wanted.parent().unwrap_or(Path::new("."));
    let expected_bytes = estimated_bytes.unwrap_or_else(|| rough_bytes(&source, spec));
    let needed_bytes = expected_bytes + expected_bytes / 10;
    files::check_space(folder, needed_bytes)?;
    files::create_folder(job_dir)?;
    let partial = naming::partial_path(&wanted, Path::exists);
    files::create_new(&partial)?;

    let job = Job {
        context,
        source: &source,
        spec,
        job_dir,
        partial: &partial,
        cancel,
        on_event,
    };
    let result = job.run(&wanted).await;
    if !matches!(result, Ok(Some(_))) {
        files::remove_file(&partial).await;
    }
    result.map_err(|error| explain(error, folder, needed_bytes))
}

struct Job<'a, F> {
    context: &'a Context<'a>,
    source: &'a Source,
    spec: &'a JobSpec,
    /// FFmpeg's working folder. The first pass leaves its notes here.
    job_dir: &'a Path,
    partial: &'a Path,
    cancel: watch::Receiver<bool>,
    on_event: F,
}

impl<F: FnMut(JobEvent) + Send> Job<'_, F> {
    async fn run(mut self, wanted: &Path) -> AppResult<Option<JobEvent>> {
        if !self.encode().await? {
            return Ok(None);
        }
        (self.on_event)(JobEvent::Verifying);
        verify(self.context, self.source, self.spec, self.partial).await?;
        let is_cancelled = *self.cancel.borrow();
        if is_cancelled {
            return Ok(None);
        }
        let size_bytes = files::file_size(self.partial).await?;
        let output = files::publish(self.partial, wanted).await?;
        Ok(Some(JobEvent::Done {
            output: files::text(&output),
            size_bytes,
            original_bytes: self.source.info.size_bytes,
        }))
    }

    /// Returns false when cancelled, like the methods below.
    async fn encode(&mut self) -> AppResult<bool> {
        let (source, spec) = (self.source, self.spec);
        let output = files::text(self.partial);
        let args = match &spec.kind {
            JobKind::Video {
                container,
                codec,
                speed,
                rate: mode,
            } => {
                let settings = VideoSettings {
                    container: *container,
                    codec: *codec,
                    speed: *speed,
                };
                match (plan_rate(source, spec, *codec, mode)?, mode) {
                    (Rate::Fixed(bitrates), RateMode::TargetSize { megabytes }) => {
                        let target_bytes = (megabytes * BYTES_PER_MB) as u64;
                        return self.two_passes(settings, bitrates, target_bytes).await;
                    }
                    (rate, _) => args::video(source, spec, settings, rate, &output),
                }
            }
            JobKind::QuickTrim => args::quick_trim(source, spec, &output),
            JobKind::Remux { container } => args::remux(source, *container, &output),
            JobKind::Gif { width, fps } => {
                let (start_sec, _) = spec.range(&source.info);
                let length_sec = spec.output_sec(&source.info);
                args::gif(source, start_sec, length_sec, *width, *fps, &output)
            }
            JobKind::Audio { format } => args::audio(source, spec, *format, &output),
        };
        self.pass(args, Span::WHOLE, 1, 1).await
    }

    /// Measures the video first, and then spends the bits where they are needed.
    async fn two_passes(
        &mut self,
        settings: VideoSettings,
        mut bitrates: Bitrates,
        target_bytes: u64,
    ) -> AppResult<bool> {
        let (source, spec) = (self.source, self.spec);
        let output = files::text(self.partial);
        let first = args::video(source, spec, settings, Rate::FirstPass(bitrates), &output);
        if !self.pass(first, Span::FIRST_PASS, 1, 2).await? {
            return Ok(false);
        }
        // Passes after the second are retries. They start from the original too.
        for number in 2..=(2 + MAX_RETRIES) {
            let second = args::video(source, spec, settings, Rate::SecondPass(bitrates), &output);
            if !self.pass(second, Span::SECOND_PASS, number, number).await? {
                return Ok(false);
            }
            let actual_bytes = files::file_size(self.partial).await?;
            if actual_bytes <= target_bytes {
                break;
            }
            bitrates.video_kbps = retry_kbps(bitrates.video_kbps, target_bytes, actual_bytes);
        }
        Ok(true)
    }

    /// Runs FFmpeg once and passes its progress on.
    async fn pass(
        &mut self,
        args: Vec<String>,
        span: Span,
        pass: u8,
        passes: u8,
    ) -> AppResult<bool> {
        let total_sec = self.spec.output_sec(&self.source.info);
        let started = Instant::now();
        let mut last_update: Option<Instant> = None;
        let mut parser = ProgressParser::default();
        let on_event = &mut self.on_event;
        let end = ffmpeg::run(
            self.context.guard,
            self.context.ffmpeg.clone(),
            args,
            self.job_dir.to_path_buf(),
            self.cancel.clone(),
            |line| {
                let Some(snapshot) = parser.push(line) else {
                    return;
                };
                if last_update.is_some_and(|last| last.elapsed() < UPDATE_GAP) {
                    return;
                }
                last_update = Some(Instant::now());
                let percent = span.percent(snapshot.done_sec, total_sec);
                on_event(JobEvent::Progress {
                    percent,
                    eta_sec: span.eta_sec(percent, started.elapsed().as_secs_f64()),
                    speed: snapshot.speed,
                    size_bytes: snapshot.size_bytes,
                    pass,
                    passes,
                });
            },
        )
        .await?;
        Ok(matches!(end, RunEnd::Finished))
    }
}

async fn verify(
    context: &Context<'_>,
    source: &Source,
    spec: &JobSpec,
    partial: &Path,
) -> AppResult<()> {
    let report = inspect(&context.ffprobe, partial)
        .await
        .map_err(|_| broken("The finished file can't be read."))?;
    check(&report, source, spec).map_err(broken)
}

fn broken(details: impl Into<String>) -> AppError {
    AppError::EncodeFailed {
        details: details.into(),
    }
}

/// Compares the finished file with what the job should have made.
fn check(report: &Report, source: &Source, spec: &JobSpec) -> Result<(), String> {
    let expected = args::expected(source, spec);
    if expected.video && !report.has_video() {
        return Err("The finished file has no picture.".to_string());
    }
    // A short audio track can end before the trimmed part starts, and is then
    // left out. So only complete videos must have all their tracks.
    let (wanted, found) = (expected.audio_tracks, report.audio_tracks());
    if spec.trim.is_none() && found != wanted {
        return Err(format!(
            "Expected {wanted} audio tracks in the finished file, but found {found}."
        ));
    }
    // Quick trim starts at an earlier frame, so it can be longer.
    if spec.kind == JobKind::QuickTrim {
        return Ok(());
    }
    let expected_sec = spec.output_sec(&source.info);
    let tolerance_sec = (expected_sec * 0.01).max(1.0);
    let longest_sec = expected_sec + tolerance_sec;
    // A video is as long as its longest track, so the picture or the sound on its
    // own can end earlier.
    let shortest_sec = match spec.kind {
        JobKind::Gif { .. } | JobKind::Audio { .. } => 0.0,
        _ => expected_sec - tolerance_sec,
    };
    match report.duration_sec() {
        Some(actual_sec) if (shortest_sec..=longest_sec).contains(&actual_sec) => Ok(()),
        Some(actual_sec) => Err(format!(
            "The finished file should be {expected_sec:.1} seconds long, but it is {actual_sec:.1}."
        )),
        // GIF files do not store their length.
        None if matches!(spec.kind, JobKind::Gif { .. }) => Ok(()),
        None => Err("The finished file has no length.".to_string()),
    }
}

/// FFmpeg reports a full drive as plain text.
fn explain(error: AppError, folder: &Path, needed_bytes: u64) -> AppError {
    match error {
        AppError::EncodeFailed { details } if details.contains("No space left on device") => {
            AppError::NoSpace {
                drive: files::drive_name(folder),
                needed_bytes,
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::job::{AudioFormat, Container, Trim};
    use crate::domain::media::samples;

    fn report(streams: &[&str], duration: &str) -> Report {
        let streams: Vec<String> = streams
            .iter()
            .enumerate()
            .map(|(index, kind)| format!(r#"{{ "index": {index}, "codec_type": "{kind}" }}"#))
            .collect();
        let json = format!(
            r#"{{ "streams": [{}], "format": {{ "duration": "{duration}" }} }}"#,
            streams.join(",")
        );
        serde_json::from_str(&json).unwrap()
    }

    fn spec(kind: JobKind) -> JobSpec {
        JobSpec {
            input: "in.mp4".into(),
            output: "out.mkv".into(),
            kind,
            trim: None,
            resize: None,
            fps: None,
        }
    }

    fn remux() -> JobSpec {
        spec(JobKind::Remux {
            container: Container::Mkv,
        })
    }

    fn trimmed(kind: JobKind) -> JobSpec {
        JobSpec {
            trim: Some(Trim {
                start_sec: 0.0,
                end_sec: 10.0,
            }),
            ..spec(kind)
        }
    }

    #[test]
    fn accepts_a_complete_file() {
        let source = samples::source();
        let spec = remux();
        assert!(check(&report(&["video", "audio"], "60.0"), &source, &spec).is_ok());
        assert!(check(&report(&["video", "audio"], "59.2"), &source, &spec).is_ok());
    }

    #[test]
    fn notices_missing_streams() {
        let source = samples::source();
        let spec = remux();
        assert!(check(&report(&["audio"], "60.0"), &source, &spec).is_err());
        assert!(check(&report(&["video"], "60.0"), &source, &spec).is_err());
    }

    #[test]
    fn notices_a_wrong_length() {
        let source = samples::source();
        let both = ["video", "audio"];
        assert!(check(&report(&both, "50.0"), &source, &remux()).is_err());
        assert!(check(&report(&both, "N/A"), &source, &remux()).is_err());
        // One percent of a longer video is more than a second.
        let mut long = samples::source();
        long.info.duration_sec = 1000.0;
        assert!(check(&report(&both, "991.0"), &long, &remux()).is_ok());
    }

    #[test]
    fn quick_trim_may_be_longer() {
        let source = samples::source();
        let spec = trimmed(JobKind::QuickTrim);
        assert!(check(&report(&["video", "audio"], "14.0"), &source, &spec).is_ok());
    }

    #[test]
    fn a_trimmed_part_may_be_silent() {
        let source = samples::source();
        let gif = JobKind::Gif {
            width: 480,
            fps: 12,
        };
        assert!(check(&report(&["video"], "N/A"), &source, &trimmed(gif)).is_ok());
    }

    #[test]
    fn sound_files_need_no_picture() {
        let source = samples::source();
        let spec = spec(JobKind::Audio {
            format: AudioFormat::Mp3,
        });
        assert!(check(&report(&["audio"], "60.0"), &source, &spec).is_ok());
        // The sound of a video can end before its picture does.
        assert!(check(&report(&["audio"], "45.0"), &source, &spec).is_ok());
        assert!(check(&report(&["audio"], "75.0"), &source, &spec).is_err());
        assert!(check(&report(&["audio"], "N/A"), &source, &spec).is_err());
    }

    #[test]
    fn recognises_a_full_drive() {
        let error = broken("av_interleaved_write_frame(): No space left on device");
        let error = explain(error, Path::new("videos"), 500);
        assert!(matches!(
            error,
            AppError::NoSpace {
                needed_bytes: 500,
                ..
            }
        ));
        let error = explain(broken("Conversion failed!"), Path::new("videos"), 500);
        assert!(matches!(error, AppError::EncodeFailed { .. }));
    }
}
