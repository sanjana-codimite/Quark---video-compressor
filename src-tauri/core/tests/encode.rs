//! Runs whole jobs with the real FFmpeg. `npm run setup` has to download it first.
#![cfg(windows)]

use quark_core::domain::job::{
    AudioFormat, Codec, Container, JobEvent, JobKind, JobSpec, QualityPreset, RateMode, Speed, Trim,
};
use quark_core::domain::media::{Hdr, Source};
use quark_core::error::AppError;
use quark_core::infra::ffmpeg::ProcessGuard;
use quark_core::services::{estimate, preview, probe, runner, Context};
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio::sync::watch;

const TOOLS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vendor/ffmpeg");

const HDR10: &str = "log-level=error:hdr10=1:repeat-headers=1:max-cll=1000,400:\
    master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1)";

fn tool(name: &str) -> PathBuf {
    Path::new(TOOLS).join(format!("{name}.exe"))
}

/// A temporary folder with everything a job needs.
struct Lab {
    folder: tempfile::TempDir,
    guard: ProcessGuard,
}

impl Lab {
    fn new() -> Self {
        assert!(tool("ffmpeg").exists(), "run `npm run setup` first");
        let lab = Self {
            folder: tempfile::tempdir().unwrap(),
            guard: ProcessGuard::new().unwrap(),
        };
        std::fs::create_dir(lab.path("previews")).unwrap();
        std::fs::create_dir(lab.path("jobs")).unwrap();
        lab
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn context(&self) -> Context<'_> {
        Context {
            guard: &self.guard,
            ffmpeg: tool("ffmpeg"),
            ffprobe: tool("ffprobe"),
            previews_dir: self.path("previews"),
            jobs_dir: self.path("jobs"),
        }
    }

    /// Makes a test video and returns its path. FFmpeg runs inside the folder, so
    /// `args` can use plain file names. They must not contain spaces.
    fn make(&self, args: &str, name: &str) -> String {
        let path = self.path(name);
        let status = Command::new(tool("ffmpeg"))
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(args.split_whitespace())
            .arg(&path)
            .current_dir(self.folder.path())
            .status()
            .unwrap();
        assert!(status.success(), "could not make {name}");
        path.to_str().unwrap().to_string()
    }

    /// 8 seconds of 1280 × 720 with a tone.
    fn sample(&self, name: &str) -> String {
        self.make(
            "-f lavfi -i testsrc2=s=1280x720:r=30:d=8 -f lavfi -i sine=d=8 \
             -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p -c:a aac",
            name,
        )
    }

    /// 2 silent seconds in any size.
    fn silent(&self, size: &str, pix_fmt: &str) -> String {
        let args = format!(
            "-f lavfi -i testsrc2=s={size}:r=30:d=2 \
             -c:v libx264 -preset ultrafast -pix_fmt {pix_fmt}"
        );
        self.make(&args, "silent.mp4")
    }

    /// 2 silent seconds in HDR10, with brightness data.
    fn hdr10(&self) -> String {
        let args = format!(
            "-f lavfi -i testsrc2=s=640x360:r=30:d=2 \
             -vf format=yuv420p10le,setparams=range=tv:color_primaries=bt2020:\
             color_trc=smpte2084:colorspace=bt2020nc \
             -c:v libx265 -preset ultrafast -pix_fmt yuv420p10le \
             -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc \
             -x265-params {HDR10}"
        );
        self.make(&args, "hdr10.mkv")
    }

    async fn run(&self, spec: &JobSpec) -> JobEvent {
        let (_stop, stopped) = watch::channel(false);
        runner::run(&self.context(), "job", spec, None, stopped, |_| {}).await
    }

    /// Runs a job that has to succeed, and returns the path of the new file.
    async fn finish(&self, spec: &JobSpec) -> PathBuf {
        match self.run(spec).await {
            JobEvent::Done {
                output, size_bytes, ..
            } => {
                let path = PathBuf::from(output);
                assert_eq!(std::fs::metadata(&path).unwrap().len(), size_bytes);
                assert_eq!(std::fs::read_dir(self.path("jobs")).unwrap().count(), 0);
                path
            }
            other => panic!("the job did not finish: {other:?}"),
        }
    }

    /// Runs a job that has to succeed, and reads the new file.
    async fn convert(&self, spec: &JobSpec) -> Source {
        let path = self.finish(spec).await;
        read(path.to_str().unwrap()).await
    }
}

async fn read(path: &str) -> Source {
    probe::probe(&tool("ffprobe"), path).await.unwrap()
}

/// What ffprobe prints about the first frame and the streams.
fn details(path: &Path) -> String {
    let output = Command::new(tool("ffprobe"))
        .args(["-v", "error", "-select_streams", "v:0"])
        .args(["-show_streams", "-show_frames", "-read_intervals", "%+#1"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn spec(input: &str, kind: JobKind) -> JobSpec {
    JobSpec {
        input: input.to_string(),
        output: Path::new(input)
            .with_file_name("out")
            .to_str()
            .unwrap()
            .to_string(),
        kind,
        trim: None,
        resize: None,
        fps: None,
    }
}

fn video(container: Container, codec: Codec) -> JobKind {
    JobKind::Video {
        container,
        codec,
        speed: Speed::Faster,
        rate: RateMode::Quality {
            preset: QualityPreset::Balanced,
        },
    }
}

fn target(codec: Codec, megabytes: f64) -> JobKind {
    JobKind::Video {
        container: Container::Mp4,
        codec,
        speed: Speed::Faster,
        rate: RateMode::TargetSize { megabytes },
    }
}

fn from_two_to_five() -> Option<Trim> {
    Some(Trim {
        start_sec: 2.0,
        end_sec: 5.0,
    })
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected about {expected}, but got {actual}"
    );
}

#[tokio::test]
async fn every_codec_makes_a_valid_file() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let before = std::fs::read(&input).unwrap();
    for (codec, name) in [
        (Codec::H264, "h264"),
        (Codec::H265, "hevc"),
        (Codec::Av1, "av1"),
    ] {
        let result = lab.convert(&spec(&input, video(Container::Mp4, codec))).await;
        assert_eq!(result.info.video.codec, name);
        assert_eq!(result.info.audio.len(), 1);
        assert_near(result.info.duration_sec, 8.0, 0.1);
        assert_eq!(result.comment.as_deref(), Some("Compressed with Quark"));
    }
    assert!(before == std::fs::read(&input).unwrap(), "the original changed");
}

#[tokio::test]
async fn existing_files_are_never_replaced() {
    let lab = Lab::new();
    let input = lab.silent("640x360", "yuv420p");
    std::fs::write(lab.path("out.mp4"), "keep me").unwrap();
    let path = lab
        .finish(&spec(&input, video(Container::Mp4, Codec::H264)))
        .await;
    assert_eq!(path, lab.path("out (1).mp4"));
    assert_eq!(
        std::fs::read_to_string(lab.path("out.mp4")).unwrap(),
        "keep me"
    );
}

#[tokio::test]
async fn unusual_file_names_work() {
    let lab = Lab::new();
    let input = lab.sample("Tom & Anna's 100% day, ශ්‍රී ලංකා 日本.mp4");
    let output = lab.path("Tom & Anna's 100% day, ශ්‍රී ලංකා 日本_compressed.mp4");
    // Two passes, because the first one leaves notes that the second has to find.
    let job = JobSpec {
        output: output.to_str().unwrap().to_string(),
        ..spec(&input, target(Codec::H265, 1.0))
    };
    assert_eq!(lab.finish(&job).await, output);
}

#[tokio::test]
async fn target_size_is_respected() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let small = JobSpec {
        resize: Some(480),
        ..spec(&input, target(Codec::H264, 1.0))
    };
    for job in [spec(&input, target(Codec::H265, 1.0)), small] {
        let path = lab.finish(&job).await;
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size <= 1_000_000, "the file has {size} bytes");
    }
}

#[tokio::test]
async fn an_impossible_target_is_explained() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let event = lab.run(&spec(&input, target(Codec::H264, 1.0))).await;
    assert!(matches!(
        event,
        JobEvent::Failed {
            error: AppError::TargetTooSmall {
                suggested_resize: Some(480),
                ..
            }
        }
    ));
}

#[tokio::test]
async fn exact_trim_has_the_right_length() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let job = JobSpec {
        trim: from_two_to_five(),
        ..spec(&input, video(Container::Mp4, Codec::H265))
    };
    let result = lab.convert(&job).await;
    assert_near(result.info.duration_sec, 3.0, 0.1);
}

#[tokio::test]
async fn quick_trim_copies_the_streams() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let job = JobSpec {
        trim: from_two_to_five(),
        ..spec(&input, JobKind::QuickTrim)
    };
    let result = lab.convert(&job).await;
    assert_eq!(result.info.video.codec, "h264");
    assert_eq!(result.info.audio.len(), 1);
    assert!(result.info.duration_sec > 2.9);
}

#[tokio::test]
async fn odd_sizes_become_even() {
    let lab = Lab::new();
    let input = lab.silent("641x361", "yuv444p");
    let result = lab
        .convert(&spec(&input, video(Container::Mp4, Codec::H265)))
        .await;
    let video = result.info.video;
    assert_eq!((video.width, video.height), (640, 360));
}

#[tokio::test]
async fn resizing_works_in_both_directions() {
    let lab = Lab::new();
    for (size, expected) in [("1080x1920", (720, 1280)), ("640x360", (640, 360))] {
        let input = lab.silent(size, "yuv420p");
        let job = JobSpec {
            resize: Some(720),
            ..spec(&input, video(Container::Mp4, Codec::H264))
        };
        let video = lab.convert(&job).await.info.video;
        assert_eq!((video.width, video.height), expected);
    }
}

#[tokio::test]
async fn phone_videos_stay_upright() {
    let lab = Lab::new();
    lab.sample("flat.mp4");
    let turned = lab.make("-display_rotation 90 -i flat.mp4 -c copy", "turned.mp4");
    let before = read(&turned).await.info.video;
    assert_eq!((before.width, before.height), (720, 1280));

    let path = lab
        .finish(&spec(&turned, video(Container::Mp4, Codec::H264)))
        .await;
    let after = read(path.to_str().unwrap()).await.info.video;
    assert_eq!((after.width, after.height), (720, 1280));
    assert!(!details(&path).contains("rotation="));
}

#[tokio::test]
async fn hdr_is_kept_with_h265() {
    let lab = Lab::new();
    let input = lab.hdr10();
    assert_eq!(read(&input).await.info.video.hdr, Hdr::Hdr10);
    let path = lab
        .finish(&spec(&input, video(Container::Mp4, Codec::H265)))
        .await;
    let result = read(path.to_str().unwrap()).await;
    assert_eq!(result.info.video.hdr, Hdr::Hdr10);
    assert_eq!(result.info.video.pix_fmt, "yuv420p10le");
    let details = details(&path);
    assert!(details.contains("Mastering display metadata"));
    assert!(details.contains("Content light level metadata"));
}

#[tokio::test]
async fn hdr_becomes_sdr_with_h264() {
    let lab = Lab::new();
    let input = lab.hdr10();
    let result = lab
        .convert(&spec(&input, video(Container::Mp4, Codec::H264)))
        .await;
    assert_eq!(result.info.video.hdr, Hdr::None);
    assert_eq!(result.info.video.pix_fmt, "yuv420p");
    assert_eq!(result.color.transfer.as_deref(), Some("bt709"));
    assert_eq!(result.color.matrix.as_deref(), Some("bt709"));
}

#[tokio::test]
async fn silent_videos_work() {
    let lab = Lab::new();
    let input = lab.silent("640x360", "yuv420p");
    let result = lab
        .convert(&spec(&input, video(Container::Mkv, Codec::H265)))
        .await;
    assert!(result.info.audio.is_empty());
}

#[tokio::test]
async fn all_tracks_are_kept() {
    let lab = Lab::new();
    lab.sample("sample.mp4");
    let words = "1\n00:00:01,000 --> 00:00:03,000\nHello\n\n2\n00:00:04,000 --> 00:00:06,000\nBye\n";
    std::fs::write(lab.path("words.srt"), words).unwrap();
    let input = lab.make(
        "-i sample.mp4 -i words.srt -map 0:v -map 0:a -map 0:a -map 1:s -c copy",
        "tracks.mkv",
    );
    for (container, codec, subtitle) in [
        (Container::Mp4, Codec::H265, "mov_text"),
        (Container::Mkv, Codec::H264, "subrip"),
        (Container::Webm, Codec::Av1, "webvtt"),
    ] {
        let info = lab.convert(&spec(&input, video(container, codec))).await.info;
        assert_eq!(info.audio.len(), 2);
        assert_eq!(info.subtitles.len(), 1);
        assert_eq!(info.subtitles[0].codec, subtitle);
    }
}

#[tokio::test]
async fn changing_the_container_keeps_the_streams() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let kind = JobKind::Remux {
        container: Container::Mkv,
    };
    let path = lab.finish(&spec(&input, kind)).await;
    assert_eq!(path, lab.path("out.mkv"));
    let result = read(path.to_str().unwrap()).await;
    assert_eq!(result.info.video.codec, "h264");
    assert_near(result.info.duration_sec, 8.0, 0.1);
}

#[tokio::test]
async fn gifs_and_sound_files_work() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let gif = JobSpec {
        trim: from_two_to_five(),
        ..spec(
            &input,
            JobKind::Gif {
                width: 480,
                fps: 12,
            },
        )
    };
    let result = lab.convert(&gif).await;
    assert_eq!(result.info.video.codec, "gif");
    assert_eq!(result.info.video.width, 480);
    assert_near(result.info.duration_sec, 3.0, 0.2);

    for (format, name) in [
        (AudioFormat::Mp3, "out.mp3"),
        (AudioFormat::M4a, "out.m4a"),
        (AudioFormat::Wav, "out.wav"),
    ] {
        let path = lab.finish(&spec(&input, JobKind::Audio { format })).await;
        assert_eq!(path, lab.path(name));
    }
}

#[tokio::test]
async fn cancelling_leaves_nothing_behind() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let kind = JobKind::Video {
        container: Container::Mp4,
        codec: Codec::H265,
        speed: Speed::Best,
        rate: RateMode::Quality {
            preset: QualityPreset::High,
        },
    };
    let (stop, stopped) = watch::channel(false);
    let event = runner::run(
        &lab.context(),
        "job",
        &spec(&input, kind),
        None,
        stopped,
        |event| {
            if matches!(event, JobEvent::Progress { percent, .. } if percent >= 50.0) {
                let _ = stop.send(true);
            }
        },
    )
    .await;

    assert!(matches!(event, JobEvent::Cancelled), "got {event:?}");
    assert!(!lab.path("out.partial.mp4").exists());
    assert!(!lab.path("out.mp4").exists());
    assert_eq!(std::fs::read_dir(lab.path("jobs")).unwrap().count(), 0);

    // Other tests run FFmpeg at the same time, so look for this folder only.
    // PowerShell 7 on GitHub passes on its own module folders, which hide this command.
    let output = Command::new("powershell")
        .env_remove("PSModulePath")
        .args(["-NoProfile", "-Command"])
        .arg("Get-CimInstance Win32_Process | Where-Object Name -eq 'ffmpeg.exe' | ForEach-Object CommandLine")
        .output()
        .unwrap();
    assert!(output.status.success(), "could not list the processes");
    let running = String::from_utf8_lossy(&output.stdout).into_owned();
    let folder = lab.folder.path().file_name().unwrap().to_str().unwrap();
    assert!(!running.contains(folder), "still running: {running}");
}

#[tokio::test]
async fn files_without_a_video_are_refused() {
    let lab = Lab::new();
    let tone = lab.make("-f lavfi -i sine=d=1", "tone.mp3");
    std::fs::write(lab.path("broken.mp4"), "this is not a video").unwrap();
    let ffprobe = tool("ffprobe");
    let missing = lab.path("missing.mp4");
    let broken = lab.path("broken.mp4");
    assert!(matches!(
        probe::probe(&ffprobe, &tone).await,
        Err(AppError::NotAVideo)
    ));
    assert!(matches!(
        probe::probe(&ffprobe, broken.to_str().unwrap()).await,
        Err(AppError::Unreadable)
    ));
    assert!(matches!(
        probe::probe(&ffprobe, missing.to_str().unwrap()).await,
        Err(AppError::FileNotFound)
    ));
}

#[tokio::test]
async fn previews_and_estimates_work() {
    let lab = Lab::new();
    let input = lab.sample("sample.mp4");
    let source = read(&input).await;
    let context = lab.context();
    let (_stop, stopped) = watch::channel(false);
    let job = JobSpec {
        fps: Some(24),
        ..spec(&input, video(Container::Mp4, Codec::H265))
    };

    let images = preview::compare(&context, &source, &job, 7.9, stopped.clone())
        .await
        .unwrap()
        .unwrap();
    assert!(Path::new(&images.original).is_file());
    assert!(Path::new(&images.compressed).is_file());

    let size = estimate::estimate(&context, &source, &job, stopped)
        .await
        .unwrap()
        .unwrap();
    assert!(size.low_bytes > 0 && size.low_bytes < size.high_bytes);

    let strip = preview::filmstrip(&context, &source).await.unwrap();
    assert_eq!(strip.len(), 12);
    assert!(strip.iter().all(|path| Path::new(path).is_file()));

    let last = preview::frame(&context, &source, source.info.duration_sec)
        .await
        .unwrap();
    assert!(Path::new(&last).is_file());
}

#[tokio::test]
async fn hdr_previews_work() {
    let lab = Lab::new();
    let input = lab.hdr10();
    let source = read(&input).await;
    for codec in [Codec::H264, Codec::H265] {
        let (_stop, stopped) = watch::channel(false);
        let job = spec(&input, video(Container::Mp4, codec));
        let images = preview::compare(&lab.context(), &source, &job, 0.0, stopped)
            .await
            .unwrap()
            .unwrap();
        assert!(Path::new(&images.original).is_file());
        assert!(Path::new(&images.compressed).is_file());
    }
}
