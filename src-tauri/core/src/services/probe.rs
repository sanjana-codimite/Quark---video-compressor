use crate::domain::args::COMMENT;
use crate::domain::bitrate::{is_already_compressed, Picture};
use crate::domain::media::{
    AudioStream, ColorTags, Hdr, MediaInfo, MediaWarning, Source, SubtitleStream, VideoStream,
};
use crate::error::{AppError, AppResult};
use crate::infra::ffmpeg::command;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

const TEXT_SUBTITLES: [&str; 17] = [
    "ass",
    "jacosub",
    "microdvd",
    "mov_text",
    "mpl2",
    "pjs",
    "realtext",
    "sami",
    "srt",
    "ssa",
    "stl",
    "subrip",
    "subviewer",
    "subviewer1",
    "text",
    "vplayer",
    "webvtt",
];
const IMAGE_SUBTITLES: [&str; 4] = ["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];

/// Used when a file does not say. Most videos have it.
const DEFAULT_FPS: f64 = 30.0;

/// What ffprobe says about a file.
#[derive(Debug, Deserialize)]
pub struct Report {
    #[serde(default)]
    streams: Vec<RawStream>,
    #[serde(default)]
    format: RawFormat,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawFormat {
    format_name: String,
    duration: Option<String>,
    tags: HashMap<String, String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawStream {
    index: u32,
    codec_type: String,
    codec_name: String,
    width: u32,
    height: u32,
    pix_fmt: String,
    field_order: String,
    color_primaries: Option<String>,
    color_transfer: Option<String>,
    color_space: Option<String>,
    avg_frame_rate: String,
    r_frame_rate: String,
    duration: Option<String>,
    bit_rate: Option<String>,
    channels: u32,
    disposition: RawDisposition,
    tags: HashMap<String, String>,
    side_data_list: Vec<RawSideData>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawDisposition {
    attached_pic: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawSideData {
    side_data_type: String,
    rotation: f64,
}

/// Reads everything Quark needs to know about a video.
pub async fn probe(ffprobe: &Path, input: &str) -> AppResult<Source> {
    let metadata = tokio::fs::metadata(input)
        .await
        .map_err(|_| AppError::FileNotFound)?;
    if !metadata.is_file() {
        return Err(AppError::NotAVideo);
    }
    let report = inspect(ffprobe, Path::new(input)).await?;
    let stream = report.playable_video()?;
    let duration_sec = match report.duration_sec() {
        Some(duration) => duration,
        None => measure_duration(ffprobe, input, stream.index).await?,
    };
    let size_bytes = metadata.len();
    Ok(describe(&report, stream, input, size_bytes, duration_sec))
}

/// Runs ffprobe on any media file.
pub async fn inspect(ffprobe: &Path, file: &Path) -> AppResult<Report> {
    let output = run_ffprobe(
        ffprobe,
        &["-print_format", "json", "-show_format", "-show_streams"],
        &file.to_string_lossy(),
    )
    .await?;
    serde_json::from_slice(&output).map_err(|_| AppError::Unreadable)
}

/// Browser recordings often leave out the length. The last packet reveals it.
async fn measure_duration(ffprobe: &Path, input: &str, stream: u32) -> AppResult<f64> {
    let stream = stream.to_string();
    let options = [
        "-select_streams",
        stream.as_str(),
        "-show_entries",
        "packet=pts_time",
        "-of",
        "csv=p=0",
    ];
    let output = run_ffprobe(ffprobe, &options, input).await?;
    last_time(&String::from_utf8_lossy(&output)).ok_or(AppError::Unreadable)
}

async fn run_ffprobe(ffprobe: &Path, options: &[&str], input: &str) -> AppResult<Vec<u8>> {
    let mut args = vec!["-v".to_string(), "error".to_string()];
    args.extend(options.iter().map(|option| option.to_string()));
    args.push(input.to_string());
    let work_dir = ffprobe.parent().unwrap_or(Path::new("."));
    let output = command(ffprobe, &args, work_dir)
        .output()
        .await
        .map_err(|error| AppError::EncodeFailed {
            details: format!("ffprobe did not start: {error}"),
        })?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(AppError::Unreadable)
    }
}

fn last_time(lines: &str) -> Option<f64> {
    lines
        .lines()
        .filter_map(|line| line.split(',').next()?.trim().parse::<f64>().ok())
        .fold(None, |last: Option<f64>, time| {
            Some(last.map_or(time, |last| last.max(time)))
        })
        .filter(|time| *time > 0.0)
}

impl Report {
    pub fn duration_sec(&self) -> Option<f64> {
        let video = self.main_video().and_then(|stream| stream.duration.as_ref());
        [self.format.duration.as_ref(), video]
            .into_iter()
            .flatten()
            .filter_map(|text| text.parse::<f64>().ok())
            .find(|duration| *duration > 0.0)
    }

    pub fn has_video(&self) -> bool {
        self.main_video().is_some()
    }

    pub fn audio_tracks(&self) -> usize {
        self.of_type("audio").count()
    }

    fn of_type(&self, codec_type: &'static str) -> impl Iterator<Item = &RawStream> {
        self.streams
            .iter()
            .filter(move |stream| stream.codec_type == codec_type)
    }

    /// The first real video stream. Cover images are stored as video too.
    fn main_video(&self) -> Option<&RawStream> {
        self.of_type("video")
            .find(|stream| stream.disposition.attached_pic == 0)
    }

    fn playable_video(&self) -> AppResult<&RawStream> {
        // FFmpeg opens a photo as a video with a single frame.
        let format = &self.format.format_name;
        if format.contains("image2") || format.ends_with("_pipe") {
            return Err(AppError::NotAVideo);
        }
        let stream = self.main_video().ok_or(AppError::NotAVideo)?;
        if stream.width == 0 || stream.height == 0 || !stream.is_known() {
            return Err(AppError::Unreadable);
        }
        Ok(stream)
    }
}

impl RawStream {
    /// FFmpeg cannot read some tracks, such as the spatial sound of new iPhones.
    fn is_known(&self) -> bool {
        !matches!(self.codec_name.as_str(), "" | "none" | "unknown")
    }

    fn tag(&self, name: &str) -> Option<&str> {
        find_tag(&self.tags, name)
    }

    fn language(&self) -> Option<String> {
        self.tag("language")
            .filter(|language| *language != "und")
            .map(str::to_string)
    }

    fn bitrate(&self) -> Option<u64> {
        // MKV files store the bitrate as a tag.
        let text = self
            .bit_rate
            .as_deref()
            .or_else(|| self.tag("BPS"))
            .or_else(|| self.tag("BPS-eng"))?;
        text.parse::<u64>().ok().filter(|bits| *bits > 0)
    }

    fn fps(&self) -> f64 {
        parse_ratio(&self.avg_frame_rate)
            .or_else(|| parse_ratio(&self.r_frame_rate))
            .unwrap_or(DEFAULT_FPS)
    }

    /// Phones store upright videos lying on their side, with a note to turn them.
    fn is_sideways(&self) -> bool {
        let quarter_turns = self
            .side_data_list
            .iter()
            .map(|data| (data.rotation / 90.0).round() as i64)
            .find(|turns| *turns != 0)
            .unwrap_or(0);
        quarter_turns % 2 != 0
    }

    fn hdr(&self) -> Hdr {
        match self.color_transfer.as_deref() {
            Some("smpte2084") => Hdr::Hdr10,
            Some("arib-std-b67") => Hdr::Hlg,
            _ => Hdr::None,
        }
    }

    fn has_dolby_vision(&self) -> bool {
        self.side_data_list
            .iter()
            .any(|data| data.side_data_type.starts_with("DOVI"))
    }
}

fn describe(
    report: &Report,
    stream: &RawStream,
    input: &str,
    size_bytes: u64,
    duration_sec: f64,
) -> Source {
    let audio: Vec<AudioStream> = report
        .of_type("audio")
        .filter(|track| track.is_known())
        .map(|track| AudioStream {
            index: track.index,
            codec: track.codec_name.clone(),
            channels: track.channels.max(1),
            bitrate: track.bitrate(),
            language: track.language(),
        })
        .collect();
    let subtitles: Vec<SubtitleStream> = report
        .of_type("subtitle")
        .filter_map(|track| {
            let codec = track.codec_name.as_str();
            let is_text = TEXT_SUBTITLES.contains(&codec);
            (is_text || IMAGE_SUBTITLES.contains(&codec)).then(|| SubtitleStream {
                index: track.index,
                codec: codec.to_string(),
                is_text,
                language: track.language(),
            })
        })
        .collect();

    let (width, height) = if stream.is_sideways() {
        (stream.height, stream.width)
    } else {
        (stream.width, stream.height)
    };
    let video = VideoStream {
        codec: stream.codec_name.clone(),
        width,
        height,
        fps: stream.fps(),
        bitrate: stream.bitrate().or_else(|| {
            // What the sound does not use belongs to the picture.
            let total = (size_bytes as f64 * 8.0 / duration_sec) as u64;
            let sound: u64 = audio.iter().filter_map(|track| track.bitrate).sum();
            total.checked_sub(sound).filter(|bits| *bits > 0)
        }),
        pix_fmt: stream.pix_fmt.clone(),
        hdr: stream.hdr(),
        interlaced: matches!(stream.field_order.as_str(), "tt" | "bb" | "tb" | "bt"),
    };

    let comment = find_tag(&report.format.tags, "comment")
        .filter(|comment| !comment.trim().is_empty())
        .map(str::to_string);
    let picture = Picture {
        width,
        height,
        fps: video.fps,
    };
    let was_made_by_quark = comment
        .as_ref()
        .is_some_and(|comment| comment.contains(COMMENT));
    let mut warnings = Vec::new();
    if was_made_by_quark || is_already_compressed(&video.codec, video.bitrate, &picture) {
        warnings.push(MediaWarning::AlreadyCompressed);
    }
    if stream.has_dolby_vision() {
        warnings.push(MediaWarning::DolbyVision);
    }
    if subtitles.iter().any(|track| !track.is_text) {
        warnings.push(MediaWarning::ImageSubtitles);
    }
    if video.interlaced {
        warnings.push(MediaWarning::Interlaced);
    }

    let path = Path::new(input);
    Source {
        info: MediaInfo {
            path: input.to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            size_bytes,
            duration_sec,
            container: container_name(&report.format.format_name, path),
            video,
            audio,
            subtitles,
            warnings,
        },
        video_index: stream.index,
        color: ColorTags {
            primaries: known_color(&stream.color_primaries),
            transfer: known_color(&stream.color_transfer),
            matrix: known_color(&stream.color_space),
        },
        comment,
    }
}

/// A short name to show to the user. FFmpeg lists every name of a format, such as
/// "mov,mp4,m4a,3gp,3g2,mj2", and the file ending picks the right one.
fn container_name(format_names: &str, path: &Path) -> String {
    let ending = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let is_match = |name: &str| format_names.split(',').any(|listed| listed == name);
    if is_match(&ending) {
        return ending;
    }
    if is_match("matroska") {
        return "mkv".to_string();
    }
    if is_match("mp4") {
        return "mp4".to_string();
    }
    let first = format_names.split(',').next().unwrap_or_default();
    first.to_string()
}

fn known_color(value: &Option<String>) -> Option<String> {
    value
        .clone()
        .filter(|name| !matches!(name.as_str(), "" | "unknown" | "unspecified" | "reserved"))
}

/// MP4 writes "comment" and MKV writes "COMMENT".
fn find_tag<'a>(tags: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    tags.iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// Reads "30000/1001". A file without a frame rate says "0/0".
fn parse_ratio(text: &str) -> Option<f64> {
    let (top, bottom) = text.split_once('/')?;
    let value = top.parse::<f64>().ok()? / bottom.parse::<f64>().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str, input: &str) -> AppResult<Source> {
        let report: Report = serde_json::from_str(json).unwrap();
        let stream = report.playable_video()?;
        let duration = report.duration_sec().unwrap_or(10.0);
        Ok(describe(&report, stream, input, 50_000_000, duration))
    }

    const PHONE: &str = r#"{
        "streams": [
            {
                "index": 0, "codec_name": "hevc", "codec_type": "video",
                "width": 1920, "height": 1080, "pix_fmt": "yuv420p10le",
                "field_order": "progressive", "color_range": "tv",
                "color_space": "bt2020nc", "color_transfer": "arib-std-b67",
                "color_primaries": "bt2020", "r_frame_rate": "30/1",
                "avg_frame_rate": "30000/1001", "bit_rate": "8000000",
                "disposition": { "default": 1, "attached_pic": 0 },
                "tags": { "language": "und" },
                "side_data_list": [
                    { "side_data_type": "DOVI configuration record", "dv_profile": 8 },
                    { "side_data_type": "Display Matrix", "displaymatrix": "", "rotation": -90 }
                ]
            },
            {
                "index": 1, "codec_name": "aac", "codec_type": "audio",
                "channels": 2, "bit_rate": "190000", "avg_frame_rate": "0/0",
                "tags": { "language": "eng" }
            },
            { "index": 2, "codec_type": "audio", "channels": 4 },
            { "index": 3, "codec_type": "data" }
        ],
        "format": {
            "format_name": "mov,mp4,m4a,3gp,3g2,mj2", "duration": "45.500000",
            "tags": { "major_brand": "qt  " }
        }
    }"#;

    #[test]
    fn reads_a_phone_video() {
        let source = read(PHONE, "videos/IMG_1.MOV").unwrap();
        let info = &source.info;
        assert_eq!((info.video.width, info.video.height), (1080, 1920));
        assert_eq!(info.file_name, "IMG_1.MOV");
        assert_eq!(info.container, "mov");
        assert_eq!(info.duration_sec, 45.5);
        assert_eq!(info.video.hdr, Hdr::Hlg);
        assert_eq!(info.video.bitrate, Some(8_000_000));
        assert!((info.video.fps - 29.97).abs() < 0.01);
        // The second audio track has no known codec.
        assert_eq!(info.audio.len(), 1);
        assert_eq!(info.audio[0].language.as_deref(), Some("eng"));
        assert_eq!(info.warnings, vec![MediaWarning::DolbyVision]);
        assert_eq!(source.color.primaries.as_deref(), Some("bt2020"));
    }

    #[test]
    fn skips_cover_images_and_reads_mkv_tags() {
        let json = r#"{
            "streams": [
                {
                    "index": 0, "codec_name": "mjpeg", "codec_type": "video",
                    "width": 600, "height": 600, "disposition": { "attached_pic": 1 }
                },
                {
                    "index": 1, "codec_name": "h264", "codec_type": "video",
                    "width": 1920, "height": 1080, "avg_frame_rate": "25/1",
                    "field_order": "tt", "tags": { "BPS": "2000000" }
                },
                { "index": 2, "codec_name": "subrip", "codec_type": "subtitle" },
                { "index": 3, "codec_name": "hdmv_pgs_subtitle", "codec_type": "subtitle" },
                { "index": 4, "codec_name": "ttml", "codec_type": "subtitle" }
            ],
            "format": {
                "format_name": "matroska,webm", "duration": "10.0",
                "tags": { "COMMENT": "Compressed with Quark" }
            }
        }"#;
        let source = read(json, "a.mkv").unwrap();
        assert_eq!(source.video_index, 1);
        assert_eq!(source.info.container, "mkv");
        assert_eq!(source.info.video.bitrate, Some(2_000_000));
        assert_eq!(source.info.subtitles.len(), 2);
        assert_eq!(source.comment.as_deref(), Some(COMMENT));
        assert_eq!(
            source.info.warnings,
            vec![
                MediaWarning::AlreadyCompressed,
                MediaWarning::ImageSubtitles,
                MediaWarning::Interlaced,
            ]
        );
    }

    #[test]
    fn works_out_a_missing_bitrate() {
        let json = r#"{
            "streams": [
                {
                    "index": 0, "codec_name": "h264", "codec_type": "video",
                    "width": 1920, "height": 1080, "avg_frame_rate": "30/1"
                },
                { "index": 1, "codec_name": "aac", "codec_type": "audio", "bit_rate": "1000000" }
            ],
            "format": { "format_name": "avi", "duration": "10.0" }
        }"#;
        // 50 MB in 10 s is 40 Mbit/s, and the sound uses 1 of them.
        let source = read(json, "a.avi").unwrap();
        assert_eq!(source.info.video.bitrate, Some(39_000_000));
        assert_eq!(source.info.audio[0].channels, 1);
        assert!(source.info.warnings.is_empty());
    }

    #[test]
    fn rejects_files_without_a_video() {
        let music = r#"{
            "streams": [{ "index": 0, "codec_name": "mp3", "codec_type": "audio" }],
            "format": { "format_name": "mp3", "duration": "10.0" }
        }"#;
        assert!(matches!(read(music, "a.mp3"), Err(AppError::NotAVideo)));

        let photo = r#"{
            "streams": [{
                "index": 0, "codec_name": "png", "codec_type": "video",
                "width": 100, "height": 100
            }],
            "format": { "format_name": "png_pipe" }
        }"#;
        assert!(matches!(read(photo, "a.png"), Err(AppError::NotAVideo)));

        let damaged = r#"{
            "streams": [{ "index": 0, "codec_name": "h264", "codec_type": "video" }],
            "format": { "format_name": "mov,mp4,m4a,3gp,3g2,mj2" }
        }"#;
        assert!(matches!(read(damaged, "a.mp4"), Err(AppError::Unreadable)));
    }

    #[test]
    fn reads_ratios() {
        assert_eq!(parse_ratio("30/1"), Some(30.0));
        assert_eq!(parse_ratio("0/0"), None);
        assert_eq!(parse_ratio("0/1"), None);
        assert_eq!(parse_ratio("30/0"), None);
        assert_eq!(parse_ratio(""), None);
    }

    #[test]
    fn finds_the_last_packet() {
        assert_eq!(last_time("0.000000\n0.066\n0.033\n"), Some(0.066));
        assert_eq!(last_time("0.000000,\n1.5,\nN/A\n"), Some(1.5));
        assert_eq!(last_time("N/A\n"), None);
        assert_eq!(last_time(""), None);
    }
}
