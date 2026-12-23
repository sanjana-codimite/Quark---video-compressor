//! Builds the FFmpeg argument lists. Every argument is a separate string, so
//! file names never need quoting.

use super::bitrate::{plan_target, Bitrates};
use super::filters::{gif_filters, output_picture, video_filters};
use super::job::{AudioFormat, Codec, Container, JobKind, JobSpec, QualityPreset, RateMode, Speed};
use super::media::{Hdr, MediaWarning, Source, SubtitleStream};
use super::presets::{convert_kbps, crf, encoder, encoder_preset};
use crate::error::AppResult;

/// Written into compressed files, so that Quark recognises them later.
pub const COMMENT: &str = "Compressed with Quark";

const COMMON: [&str; 8] = [
    "-hide_banner",
    "-loglevel",
    "error",
    "-nostdin",
    "-y",
    "-progress",
    "pipe:1",
    "-nostats",
];

/// Notes that the first pass leaves for the second. FFmpeg runs inside the job's
/// temporary folder, so short names are enough. They are also necessary: x265
/// splits its options at ":", which breaks full Windows paths.
const X264_NOTES: &str = "pass";
const X265_NOTES: &str = "x265.log";

/// Layouts that both AAC and Opus accept. Films often use "5.1(side)", which Opus refuses.
const SURROUND: &str = "aformat=channel_layouts=mono|stereo|3.0|quad|5.0|5.1|6.1|7.1";

/// The settings that every pass, preview and estimate of a video job share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoSettings {
    pub container: Container,
    pub codec: Codec,
    pub speed: Speed,
}

/// What decides the size of the picture data in one FFmpeg run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rate {
    Quality(QualityPreset),
    /// A single run at a fixed bitrate, for previews.
    Fixed(Bitrates),
    /// First of two passes. Measures the video and writes no file.
    FirstPass(Bitrates),
    /// Second of two passes.
    SecondPass(Bitrates),
}

/// Streams that a finished file must contain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    pub video: bool,
    pub audio_tracks: usize,
}

/// Turns the chosen quality or target size into a rate. A target size becomes a
/// fixed bitrate, or an error that says what would make it possible.
pub fn plan_rate(
    source: &Source,
    spec: &JobSpec,
    codec: Codec,
    mode: &RateMode,
) -> AppResult<Rate> {
    match mode {
        RateMode::Quality { preset } => Ok(Rate::Quality(*preset)),
        RateMode::TargetSize { megabytes } => {
            let picture = output_picture(&source.info.video, spec.resize, spec.fps);
            let duration_sec = spec.output_sec(&source.info);
            let audio_tracks = source.info.audio.len();
            plan_target(*megabytes, duration_sec, audio_tracks, codec, &picture).map(Rate::Fixed)
        }
    }
}

/// One run of a full video job.
pub fn video(
    source: &Source,
    spec: &JobSpec,
    settings: VideoSettings,
    rate: Rate,
    output: &str,
) -> Vec<String> {
    let mut args = Args::new();
    args.open(source, spec);
    args.map(source.video_index);
    if let Rate::FirstPass(_) = rate {
        args.picture(source, spec, settings, rate);
        args.add(&["-an", "-f", "null", "-"]);
        return args.0;
    }

    let container = settings.container;
    let subtitles = kept_subtitles(source, container);
    args.map_sound_and_subtitles(source, &subtitles);
    args.picture(source, spec, settings, rate);
    let fixed_kbps = match rate {
        Rate::SecondPass(bitrates) | Rate::Fixed(bitrates) => Some(bitrates.audio_kbps),
        _ => None,
    };
    args.audio(source, container, spec.trim.is_some(), fixed_kbps);
    args.subtitles(&subtitles, container);
    args.details(container);
    if source.comment.is_none() {
        args.set("-metadata", format!("comment={COMMENT}"));
    }
    args.push(output);
    args.0
}

/// Cuts without encoding. Only possible at certain frames, so it can start early.
pub fn quick_trim(source: &Source, spec: &JobSpec, output: &str) -> Vec<String> {
    let mut args = Args::new();
    args.open(source, spec);
    args.map(source.video_index);
    args.map_sound_and_subtitles(source, &[]);
    args.add(&["-c", "copy", "-avoid_negative_ts", "make_zero"]);
    if output.ends_with(".mp4") {
        args.set("-movflags", "+faststart");
    }
    args.push(output);
    args.0
}

/// Moves the streams to another container without encoding them.
pub fn remux(source: &Source, container: Container, output: &str) -> Vec<String> {
    let mut args = Args::new();
    let subtitles = kept_subtitles(source, container);
    args.set("-i", &source.info.path);
    args.map(source.video_index);
    args.map_sound_and_subtitles(source, &subtitles);
    args.set("-c", "copy");
    if container == Container::Mp4 && source.info.video.codec == "hevc" {
        args.set("-tag:v", "hvc1");
    }
    args.subtitles(&subtitles, container);
    args.details(container);
    args.push(output);
    args.0
}

/// The length is limited before `-i`. The palette is made from everything that is
/// read, so a limit on the output would pull the whole video into memory first.
pub fn gif(
    source: &Source,
    start_sec: f64,
    length_sec: f64,
    width: u32,
    fps: u32,
    output: &str,
) -> Vec<String> {
    let mut args = Args::new();
    args.open_part(&source.info.path, start_sec, length_sec);
    args.map(source.video_index);
    args.set("-vf", gif_filters(source, width, fps));
    args.push(output);
    args.0
}

/// Saves the first audio track as a sound file.
pub fn audio(source: &Source, spec: &JobSpec, format: AudioFormat, output: &str) -> Vec<String> {
    let mut args = Args::new();
    args.open(source, spec);
    let mut can_copy = false;
    if let Some(track) = source.info.audio.first() {
        args.map(track.index);
        can_copy = track.codec == "aac" && spec.trim.is_none();
    }
    args.push("-vn");
    match format {
        AudioFormat::Mp3 => args.add(&["-c:a", "libmp3lame", "-q:a", "2"]),
        AudioFormat::M4a if can_copy => args.add(&["-c:a", "copy"]),
        AudioFormat::M4a => args.add(&["-c:a", "aac", "-b:a", "192k"]),
        AudioFormat::Wav => args.add(&["-c:a", "pcm_s16le"]),
    }
    args.push(output);
    args.0
}

/// A short piece without sound, for the preview and the size estimate.
/// Samples are always MKV, which needs no finishing work.
pub fn sample(
    source: &Source,
    spec: &JobSpec,
    settings: VideoSettings,
    rate: Rate,
    start_sec: f64,
    length_sec: f64,
    output: &str,
) -> Vec<String> {
    let settings = VideoSettings {
        container: Container::Mkv,
        ..settings
    };
    let mut args = Args::new();
    args.open_part(&source.info.path, start_sec, length_sec);
    args.map(source.video_index);
    args.picture(source, spec, settings, rate);
    args.push("-an");
    args.push(output);
    args.0
}

/// Saves one frame of a clip as an image. `part` limits what is read, as start
/// and length in seconds.
pub fn still(
    input: &str,
    stream: u32,
    part: Option<(f64, f64)>,
    filters: &str,
    output: &str,
) -> Vec<String> {
    let mut args = Args::new();
    match part {
        Some((start_sec, length_sec)) => args.open_part(input, start_sec, length_sec),
        None => args.set("-i", input),
    }
    args.map(stream);
    args.set("-vf", filters);
    args.add(&["-frames:v", "1", "-update", "1"]);
    args.push(output);
    args.0
}

/// Saves the frame at a certain time as a JPEG. With `rough`, the nearest earlier
/// keyframe is good enough, which is much faster in long videos.
pub fn thumbnail(
    source: &Source,
    at_sec: f64,
    rough: bool,
    filters: &str,
    output: &str,
) -> Vec<String> {
    let mut args = Args::new();
    if rough {
        args.push("-noaccurate_seek");
    }
    args.set("-ss", seconds(at_sec));
    args.set("-i", &source.info.path);
    args.map(source.video_index);
    args.set("-vf", filters);
    args.add(&["-frames:v", "1", "-update", "1", "-q:v", "3"]);
    args.push(output);
    args.0
}

/// What to check in the finished file.
pub fn expected(source: &Source, spec: &JobSpec) -> Expected {
    match spec.kind {
        JobKind::Video { .. } | JobKind::QuickTrim | JobKind::Remux { .. } => Expected {
            video: true,
            audio_tracks: source.info.audio.len(),
        },
        JobKind::Gif { .. } => Expected {
            video: true,
            audio_tracks: 0,
        },
        JobKind::Audio { .. } => Expected {
            video: false,
            audio_tracks: 1,
        },
    }
}

struct Args(Vec<String>);

impl Args {
    fn new() -> Self {
        let mut args = Self(Vec::new());
        args.add(&COMMON);
        args
    }

    fn push(&mut self, arg: impl Into<String>) {
        self.0.push(arg.into());
    }

    fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.push(name);
        self.push(value);
    }

    fn add(&mut self, args: &[&str]) {
        self.0.extend(args.iter().map(|arg| arg.to_string()));
    }

    /// Opens the source, limited to the trimmed part.
    fn open(&mut self, source: &Source, spec: &JobSpec) {
        if spec.trim.is_none() {
            self.set("-i", &source.info.path);
            return;
        }
        let (start_sec, length_sec) = spec.range(&source.info);
        self.set("-ss", seconds(start_sec));
        self.set("-i", &source.info.path);
        self.set("-t", seconds(length_sec));
    }

    /// Reads nothing outside this part.
    fn open_part(&mut self, input: &str, start_sec: f64, length_sec: f64) {
        self.set("-ss", seconds(start_sec));
        self.set("-t", seconds(length_sec));
        self.set("-i", input);
    }

    /// Streams are chosen by position, because `0:v:0` can be a cover image and
    /// `0:a` can include tracks that FFmpeg cannot read.
    fn map(&mut self, stream: u32) {
        self.set("-map", format!("0:{stream}"));
    }

    fn map_sound_and_subtitles(&mut self, source: &Source, subtitles: &[&SubtitleStream]) {
        for track in &source.info.audio {
            self.map(track.index);
        }
        for track in subtitles {
            self.map(track.index);
        }
    }

    fn picture(&mut self, source: &Source, spec: &JobSpec, settings: VideoSettings, rate: Rate) {
        let VideoSettings {
            container,
            codec,
            speed,
        } = settings;
        let is_hdr = source.info.video.hdr != Hdr::None;
        let to_sdr = codec == Codec::H264;

        self.set("-vf", video_filters(source, spec.resize, spec.fps, to_sdr));
        self.set("-fps_mode", "vfr");
        self.set("-c:v", encoder(codec));
        self.set("-preset", encoder_preset(codec, speed));
        match rate {
            Rate::Quality(preset) => self.set("-crf", crf(codec, preset).to_string()),
            Rate::Fixed(bitrates) | Rate::FirstPass(bitrates) | Rate::SecondPass(bitrates) => {
                self.set("-b:v", format!("{}k", bitrates.video_kbps));
            }
        }

        let ten_bit = codec == Codec::Av1 || (is_hdr && !to_sdr);
        self.set("-pix_fmt", if ten_bit { "yuv420p10le" } else { "yuv420p" });
        if is_hdr {
            self.colors(source, to_sdr);
        }
        if codec == Codec::H265 && container == Container::Mp4 {
            self.set("-tag:v", "hvc1");
        }

        let pass = match rate {
            Rate::FirstPass(_) => Some(1),
            Rate::SecondPass(_) => Some(2),
            _ => None,
        };
        match (codec, pass) {
            (Codec::H264, Some(pass)) => {
                self.set("-pass", pass.to_string());
                self.set("-passlogfile", X264_NOTES);
            }
            (Codec::H265, Some(pass)) => self.set(
                "-x265-params",
                format!("pass={pass}:stats={X265_NOTES}:log-level=error"),
            ),
            (Codec::H265, None) => self.set("-x265-params", "log-level=error"),
            _ => {}
        }

        let has_dolby_vision = source.info.warnings.contains(&MediaWarning::DolbyVision);
        if has_dolby_vision && codec != Codec::H264 {
            // By default the encoder tries to rebuild this data, and x265 then
            // stops because it wants a maximum bitrate as well.
            self.set("-dolbyvision", "0");
        }
    }

    fn colors(&mut self, source: &Source, to_sdr: bool) {
        if to_sdr {
            for option in ["-color_primaries", "-color_trc", "-colorspace"] {
                self.set(option, "bt709");
            }
            return;
        }
        let color = &source.color;
        for (option, value) in [
            ("-color_primaries", &color.primaries),
            ("-color_trc", &color.transfer),
            ("-colorspace", &color.matrix),
        ] {
            if let Some(value) = value {
                self.set(option, value);
            }
        }
    }

    /// Copies or converts each track. A fixed bitrate converts all of them, which
    /// makes the size of the sound predictable.
    fn audio(
        &mut self,
        source: &Source,
        container: Container,
        is_trimmed: bool,
        fixed_kbps: Option<u32>,
    ) {
        let tracks = &source.info.audio;
        let bitrates: Vec<Option<u32>> = tracks
            .iter()
            .map(|track| fixed_kbps.or_else(|| convert_kbps(container, track, is_trimmed)))
            .collect();
        if !tracks.is_empty() && bitrates.iter().all(Option::is_none) {
            self.set("-c:a", "copy");
            return;
        }
        let encoder = match container {
            Container::Webm => "libopus",
            _ => "aac",
        };
        for (number, (track, kbps)) in tracks.iter().zip(bitrates).enumerate() {
            let Some(kbps) = kbps else {
                self.set(format!("-c:a:{number}"), "copy");
                continue;
            };
            self.set(format!("-c:a:{number}"), encoder);
            self.set(format!("-b:a:{number}"), format!("{kbps}k"));
            if track.channels > 2 {
                if fixed_kbps.is_some() {
                    // Six channels would sound poor at this bitrate. Two sound fine.
                    self.set(format!("-ac:a:{number}"), "2");
                } else {
                    self.set(format!("-filter:a:{number}"), SURROUND);
                }
            }
        }
    }

    fn subtitles(&mut self, tracks: &[&SubtitleStream], container: Container) {
        for (number, track) in tracks.iter().enumerate() {
            let codec = match container {
                Container::Mp4 => "mov_text",
                Container::Webm => "webvtt",
                Container::Mkv if track.codec == "mov_text" => "srt",
                Container::Mkv => "copy",
            };
            self.set(format!("-c:s:{number}"), codec);
        }
    }

    /// Title, date, chapters and the like.
    fn details(&mut self, container: Container) {
        self.set("-map_metadata", "0");
        self.set("-map_chapters", "0");
        if container == Container::Mp4 {
            self.set("-movflags", "+faststart");
        }
    }
}

/// Only MKV can hold image subtitles.
fn kept_subtitles(source: &Source, container: Container) -> Vec<&SubtitleStream> {
    source
        .info
        .subtitles
        .iter()
        .filter(|track| track.is_text || container == Container::Mkv)
        .collect()
}

fn seconds(value: f64) -> String {
    format!("{value:.3}")
}

#[cfg(test)]
mod tests {
    use super::super::job::Trim;
    use super::super::media::samples;
    use super::*;

    const START: &str =
        "-hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats -i in.mp4";
    const EVEN: &str = "crop=trunc(iw/2)*2:trunc(ih/2)*2";
    const BITRATES: Bitrates = Bitrates {
        video_kbps: 900,
        audio_kbps: 96,
    };

    fn settings(container: Container, codec: Codec) -> VideoSettings {
        VideoSettings {
            container,
            codec,
            speed: Speed::Normal,
        }
    }

    fn spec(kind: JobKind) -> JobSpec {
        JobSpec {
            input: "in.mp4".into(),
            output: "out.mp4".into(),
            kind,
            trim: None,
            resize: None,
            fps: None,
        }
    }

    fn plain() -> JobSpec {
        spec(JobKind::Video {
            container: Container::Mp4,
            codec: Codec::H265,
            speed: Speed::Normal,
            rate: RateMode::Quality {
                preset: QualityPreset::Balanced,
            },
        })
    }

    fn trimmed() -> JobSpec {
        JobSpec {
            trim: Some(Trim {
                start_sec: 2.0,
                end_sec: 5.5,
            }),
            ..plain()
        }
    }

    fn balanced(source: &Source, spec: &JobSpec, container: Container, codec: Codec) -> String {
        let rate = Rate::Quality(QualityPreset::Balanced);
        video(source, spec, settings(container, codec), rate, "out").join(" ")
    }

    #[test]
    fn h265_in_mp4() {
        assert_eq!(
            balanced(&samples::source(), &plain(), Container::Mp4, Codec::H265),
            format!(
                "{START} -map 0:0 -map 0:1 -vf {EVEN} -fps_mode vfr -c:v libx265 \
                 -preset medium -crf 23 -pix_fmt yuv420p -tag:v hvc1 \
                 -x265-params log-level=error -c:a copy -map_metadata 0 -map_chapters 0 \
                 -movflags +faststart -metadata comment=Compressed with Quark out"
            )
        );
    }

    #[test]
    fn h264_in_mkv() {
        assert_eq!(
            balanced(&samples::source(), &plain(), Container::Mkv, Codec::H264),
            format!(
                "{START} -map 0:0 -map 0:1 -vf {EVEN} -fps_mode vfr -c:v libx264 \
                 -preset medium -crf 21 -pix_fmt yuv420p -c:a copy \
                 -map_metadata 0 -map_chapters 0 -metadata comment=Compressed with Quark out"
            )
        );
    }

    #[test]
    fn av1_in_webm() {
        assert_eq!(
            balanced(&samples::source(), &plain(), Container::Webm, Codec::Av1),
            format!(
                "{START} -map 0:0 -map 0:1 -vf {EVEN} -fps_mode vfr -c:v libsvtav1 \
                 -preset 8 -crf 32 -pix_fmt yuv420p10le -c:a:0 libopus -b:a:0 128k \
                 -map_metadata 0 -map_chapters 0 -metadata comment=Compressed with Quark out"
            )
        );
    }

    #[test]
    fn every_quality_and_speed_reaches_ffmpeg() {
        let source = samples::source();
        for (codec, name, presets, crfs) in [
            (Codec::H264, "libx264", ["fast", "medium", "slow"], [18, 21, 26]),
            (Codec::H265, "libx265", ["fast", "medium", "slow"], [20, 23, 28]),
            (Codec::Av1, "libsvtav1", ["10", "8", "5"], [26, 32, 40]),
        ] {
            let speeds = [Speed::Faster, Speed::Normal, Speed::Best];
            let qualities = [
                QualityPreset::High,
                QualityPreset::Balanced,
                QualityPreset::Smallest,
            ];
            for (speed, preset) in speeds.into_iter().zip(presets) {
                for (quality, crf) in qualities.into_iter().zip(crfs) {
                    let settings = VideoSettings {
                        container: Container::Mp4,
                        codec,
                        speed,
                    };
                    let args = video(&source, &plain(), settings, Rate::Quality(quality), "out");
                    let expected = format!("-c:v {name} -preset {preset} -crf {crf} ");
                    assert!(args.join(" ").contains(&expected), "missing: {expected}");
                }
            }
        }
    }

    #[test]
    fn a_target_size_counts_the_trim_and_the_resize() {
        let source = samples::source();
        let target = RateMode::TargetSize { megabytes: 2.0 };
        // Too small for a minute, but plenty for 3.5 seconds.
        assert!(plan_rate(&source, &plain(), Codec::H264, &target).is_err());
        let rate = plan_rate(&source, &trimmed(), Codec::H264, &target).unwrap();
        assert!(matches!(rate, Rate::Fixed(bitrates) if bitrates.video_kbps > 4000));

        let target = RateMode::TargetSize { megabytes: 12.0 };
        assert!(plan_rate(&source, &plain(), Codec::H264, &target).is_err());
        let smaller = JobSpec {
            resize: Some(720),
            ..plain()
        };
        assert!(plan_rate(&source, &smaller, Codec::H264, &target).is_ok());
    }

    #[test]
    fn h264_in_two_passes() {
        let source = samples::source();
        let settings = settings(Container::Mp4, Codec::H264);
        let first = video(
            &source,
            &plain(),
            settings,
            Rate::FirstPass(BITRATES),
            "out",
        );
        assert_eq!(
            first.join(" "),
            format!(
                "{START} -map 0:0 -vf {EVEN} -fps_mode vfr -c:v libx264 -preset medium \
                 -b:v 900k -pix_fmt yuv420p -pass 1 -passlogfile pass -an -f null -"
            )
        );
        let second = video(
            &source,
            &plain(),
            settings,
            Rate::SecondPass(BITRATES),
            "out",
        );
        assert_eq!(
            second.join(" "),
            format!(
                "{START} -map 0:0 -map 0:1 -vf {EVEN} -fps_mode vfr -c:v libx264 \
                 -preset medium -b:v 900k -pix_fmt yuv420p -pass 2 -passlogfile pass \
                 -c:a:0 aac -b:a:0 96k -map_metadata 0 -map_chapters 0 -movflags +faststart \
                 -metadata comment=Compressed with Quark out"
            )
        );
    }

    #[test]
    fn h265_in_two_passes() {
        let source = samples::source();
        let settings = settings(Container::Mp4, Codec::H265);
        for (rate, pass) in [
            (Rate::FirstPass(BITRATES), 1),
            (Rate::SecondPass(BITRATES), 2),
        ] {
            let args = video(&source, &plain(), settings, rate, "out").join(" ");
            assert!(args.contains(&format!(
                "-b:v 900k -pix_fmt yuv420p -tag:v hvc1 \
                 -x265-params pass={pass}:stats=x265.log:log-level=error"
            )));
        }
    }

    #[test]
    fn exact_trim_converts_the_sound() {
        let args = balanced(&samples::source(), &trimmed(), Container::Mp4, Codec::H265);
        assert!(args.contains("-ss 2.000 -i in.mp4 -t 3.500 -map 0:0 -map 0:1"));
        assert!(args.contains("-c:a:0 aac -b:a:0 128k"));
    }

    #[test]
    fn trim_resize_and_frame_rate_share_one_run() {
        let spec = JobSpec {
            resize: Some(720),
            fps: Some(24),
            ..trimmed()
        };
        let args = balanced(&samples::source(), &spec, Container::Mp4, Codec::H265);
        assert!(args.contains("-ss 2.000"));
        assert!(args.contains("-vf fps=24,scale=w="));
        assert_eq!(args.matches("-c:v").count(), 1);
    }

    #[test]
    fn each_audio_track_is_judged_on_its_own() {
        let mut source = samples::source();
        source.info.audio = vec![
            samples::audio(1, "aac", 2),
            samples::audio(3, "dts", 6),
            samples::audio(4, "ac3", 6),
        ];
        let args = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(args.contains("-map 0:0 -map 0:1 -map 0:3 -map 0:4"));
        assert!(args.contains(&format!(
            "-c:a:0 copy -c:a:1 aac -b:a:1 384k -filter:a:1 {SURROUND} -c:a:2 copy"
        )));
        let args = balanced(&source, &plain(), Container::Mkv, Codec::H265);
        assert!(args.contains("-c:a copy"));
    }

    #[test]
    fn a_target_size_turns_surround_into_stereo() {
        let mut source = samples::source();
        source.info.audio = vec![samples::audio(1, "ac3", 6)];
        let settings = settings(Container::Mp4, Codec::H264);
        let rate = Rate::SecondPass(BITRATES);
        let args = video(&source, &plain(), settings, rate, "out").join(" ");
        assert!(args.contains("-c:a:0 aac -b:a:0 96k -ac:a:0 2"));
    }

    #[test]
    fn silent_videos_get_no_audio_options() {
        let mut source = samples::source();
        source.info.audio.clear();
        let args = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(!args.contains("-c:a"));
        assert!(args.contains("-map 0:0 -vf"));
    }

    #[test]
    fn subtitles_follow_the_container() {
        let mut source = samples::source();
        source.info.subtitles = vec![
            samples::subtitle(2, "subrip", true),
            samples::subtitle(3, "hdmv_pgs_subtitle", false),
            samples::subtitle(4, "mov_text", true),
        ];
        let mp4 = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(mp4.contains("-map 0:2 -map 0:4 -vf"));
        assert!(mp4.contains("-c:s:0 mov_text -c:s:1 mov_text"));
        let mkv = balanced(&source, &plain(), Container::Mkv, Codec::H265);
        assert!(mkv.contains("-map 0:2 -map 0:3 -map 0:4 -vf"));
        assert!(mkv.contains("-c:s:0 copy -c:s:1 copy -c:s:2 srt"));
        let webm = balanced(&source, &plain(), Container::Webm, Codec::Av1);
        assert!(webm.contains("-c:s:0 webvtt -c:s:1 webvtt"));
    }

    #[test]
    fn hdr_is_kept_or_converted() {
        let source = samples::hdr_source();
        let kept = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(kept.contains(
            "-pix_fmt yuv420p10le -color_primaries bt2020 -color_trc smpte2084 \
             -colorspace bt2020nc"
        ));
        assert!(!kept.contains("tonemap"));
        let converted = balanced(&source, &plain(), Container::Mp4, Codec::H264);
        assert!(converted.contains("tonemap"));
        assert!(converted.contains(
            "-pix_fmt yuv420p -color_primaries bt709 -color_trc bt709 -colorspace bt709"
        ));
    }

    #[test]
    fn dolby_vision_data_is_left_out() {
        let mut source = samples::hdr_source();
        assert!(!balanced(&source, &plain(), Container::Mp4, Codec::H265).contains("dolby"));
        source.info.warnings.push(MediaWarning::DolbyVision);
        for (codec, expected) in [
            (Codec::H265, true),
            (Codec::Av1, true),
            (Codec::H264, false),
        ] {
            let args = balanced(&source, &plain(), Container::Mp4, codec);
            assert_eq!(args.contains("-dolbyvision 0"), expected);
        }
    }

    #[test]
    fn an_existing_comment_is_respected() {
        let mut source = samples::source();
        source.comment = Some("Filmed in Kandy".into());
        let args = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(!args.contains("comment="));
    }

    #[test]
    fn skips_a_cover_image_in_front_of_the_video() {
        let mut source = samples::source();
        source.video_index = 2;
        let args = balanced(&source, &plain(), Container::Mp4, Codec::H265);
        assert!(args.contains("-map 0:2 -map 0:1"));
    }

    #[test]
    fn quick_trim_copies_everything() {
        let spec = JobSpec {
            kind: JobKind::QuickTrim,
            ..trimmed()
        };
        assert_eq!(
            quick_trim(&samples::source(), &spec, "out.mov").join(" "),
            "-hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats \
             -ss 2.000 -i in.mp4 -t 3.500 -map 0:0 -map 0:1 -c copy \
             -avoid_negative_ts make_zero out.mov"
        );
        let mp4 = quick_trim(&samples::source(), &spec, "out.mp4").join(" ");
        assert!(mp4.ends_with("-movflags +faststart out.mp4"));
    }

    #[test]
    fn remux_copies_the_streams() {
        let mut source = samples::source();
        assert_eq!(
            remux(&source, Container::Mkv, "out.mkv").join(" "),
            format!("{START} -map 0:0 -map 0:1 -c copy -map_metadata 0 -map_chapters 0 out.mkv")
        );
        source.info.video.codec = "hevc".into();
        source.info.subtitles = vec![samples::subtitle(2, "subrip", true)];
        assert_eq!(
            remux(&source, Container::Mp4, "out.mp4").join(" "),
            format!(
                "{START} -map 0:0 -map 0:1 -map 0:2 -c copy -tag:v hvc1 -c:s:0 mov_text \
                 -map_metadata 0 -map_chapters 0 -movflags +faststart out.mp4"
            )
        );
    }

    #[test]
    fn gif_limits_what_is_read() {
        assert_eq!(
            gif(&samples::source(), 2.0, 3.0, 480, 12, "out.gif").join(" "),
            "-hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats \
             -ss 2.000 -t 3.000 -i in.mp4 -map 0:0 \
             -vf fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen[p];\
             [b][p]paletteuse out.gif"
        );
    }

    #[test]
    fn audio_formats() {
        let source = samples::source();
        let run = |spec: &JobSpec, format| audio(&source, spec, format, "out").join(" ");
        assert_eq!(
            run(&plain(), AudioFormat::Mp3),
            format!("{START} -map 0:1 -vn -c:a libmp3lame -q:a 2 out")
        );
        assert_eq!(
            run(&plain(), AudioFormat::M4a),
            format!("{START} -map 0:1 -vn -c:a copy out")
        );
        assert!(run(&trimmed(), AudioFormat::M4a).ends_with("-c:a aac -b:a 192k out"));
        assert_eq!(
            run(&plain(), AudioFormat::Wav),
            format!("{START} -map 0:1 -vn -c:a pcm_s16le out")
        );
    }

    #[test]
    fn samples_are_short_and_silent() {
        let settings = settings(Container::Mp4, Codec::H265);
        let args = sample(
            &samples::source(),
            &plain(),
            settings,
            Rate::Quality(QualityPreset::Balanced),
            10.0,
            2.0,
            "sample.mkv",
        );
        assert_eq!(
            args.join(" "),
            format!(
                "-hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats \
                 -ss 10.000 -t 2.000 -i in.mp4 -map 0:0 -vf {EVEN} -fps_mode vfr \
                 -c:v libx265 -preset medium -crf 23 -pix_fmt yuv420p \
                 -x265-params log-level=error -an sample.mkv"
            )
        );
    }

    #[test]
    fn stills_keep_one_frame() {
        let filters = "select=eq(n\\,24)";
        assert_eq!(
            still("in.mp4", 0, Some((10.0, 2.0)), filters, "a.png").join(" "),
            "-hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats \
             -ss 10.000 -t 2.000 -i in.mp4 -map 0:0 -vf select=eq(n\\,24) \
             -frames:v 1 -update 1 a.png"
        );
        assert!(still("sample.mkv", 0, None, filters, "b.png")
            .join(" ")
            .contains("-nostats -i sample.mkv -map 0:0"));
        let rough = thumbnail(&samples::source(), 30.0, true, "scale=10:10", "c.jpg");
        assert!(rough
            .join(" ")
            .contains("-noaccurate_seek -ss 30.000 -i in.mp4"));
    }

    #[test]
    fn knows_which_streams_to_expect() {
        let source = samples::source();
        let count = |kind| {
            let expected = expected(&source, &spec(kind));
            (expected.video, expected.audio_tracks)
        };
        assert_eq!(count(plain().kind), (true, 1));
        assert_eq!(
            count(JobKind::Gif {
                width: 480,
                fps: 12
            }),
            (true, 0)
        );
        assert_eq!(
            count(JobKind::Audio {
                format: AudioFormat::Mp3
            }),
            (false, 1)
        );
    }
}
