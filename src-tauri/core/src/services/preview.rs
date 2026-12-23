use super::Context;
use crate::domain::args::{self, plan_rate, VideoSettings};
use crate::domain::bitrate::SAMPLE_SEC;
use crate::domain::filters::{changes_fps, output_picture, pick_frame, thumbnail, Pick};
use crate::domain::job::{Codec, JobKind, JobSpec};
use crate::domain::media::{Hdr, Source};
use crate::domain::progress::ProgressParser;
use crate::error::{AppError, AppResult};
use crate::infra::ffmpeg::{self, RunEnd};
use crate::infra::files;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tokio::sync::watch;
use uuid::Uuid;

/// The first frame of a clip is a keyframe, which looks better than the rest of
/// the video. This one is typical.
const COMPARED_FRAME: u64 = 24;

const FILMSTRIP_FRAMES: usize = 12;
const FILMSTRIP_SIDE: u32 = 240;
const FRAME_SIDE: u32 = 1280;

/// With pictures further apart than this, the nearest keyframe is close enough.
const ROUGH_STEP_SEC: f64 = 10.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImages {
    pub original: String,
    pub compressed: String,
}

/// Compresses two seconds and saves the same frame before and after.
/// `None` means it was cancelled.
pub async fn compare(
    context: &Context<'_>,
    source: &Source,
    spec: &JobSpec,
    at_sec: f64,
    cancel: watch::Receiver<bool>,
) -> AppResult<Option<PreviewImages>> {
    spec.validate(&source.info)?;
    let folder = new_folder(context, "compare")?;
    let result = compare_in(&folder, context, source, spec, at_sec, cancel).await;
    if !matches!(result, Ok(Some(_))) {
        files::remove_folder(&folder).await;
    }
    files::keep_newest(&context.previews_dir, "compare-", 3);
    result
}

async fn compare_in(
    folder: &Path,
    context: &Context<'_>,
    source: &Source,
    spec: &JobSpec,
    at_sec: f64,
    cancel: watch::Receiver<bool>,
) -> AppResult<Option<PreviewImages>> {
    let JobKind::Video {
        container,
        codec,
        speed,
        rate,
    } = &spec.kind
    else {
        return Err(AppError::InvalidJob {
            reason: "Only a video can be compared.".to_string(),
        });
    };
    let settings = VideoSettings {
        container: *container,
        codec: *codec,
        speed: *speed,
    };
    let rate = plan_rate(source, spec, *codec, rate)?;
    let video = &source.info.video;
    let length_sec = source.info.duration_sec.min(SAMPLE_SEC);
    let start_sec = at_sec.clamp(0.0, source.info.duration_sec - length_sec);

    let sample = folder.join("sample.mkv");
    let sample_path = files::text(&sample);
    let mut parser = ProgressParser::default();
    let mut frames = 0;
    let end = ffmpeg::run(
        context.guard,
        context.ffmpeg.clone(),
        args::sample(
            source,
            spec,
            settings,
            rate,
            start_sec,
            length_sec,
            &sample_path,
        ),
        folder.to_path_buf(),
        cancel.clone(),
        |line| {
            if let Some(snapshot) = parser.push(line) {
                frames = snapshot.frames;
            }
        },
    )
    .await?;
    if matches!(end, RunEnd::Cancelled) {
        return Ok(None);
    }

    let number = if frames > COMPARED_FRAME {
        COMPARED_FRAME
    } else {
        frames / 2
    };
    let original_pick = if changes_fps(video, spec.fps) {
        let fps = output_picture(video, spec.resize, spec.fps).fps;
        // Half a frame early, so that rounding cannot skip to the next frame.
        Pick::At((number as f64 / fps - 0.5 / video.fps).max(0.0))
    } else {
        Pick::Number(number)
    };
    let is_hdr = video.hdr != Hdr::None;
    let sample_is_hdr = is_hdr && *codec != Codec::H264;

    let original = folder.join("original.png");
    let compressed = folder.join("compressed.png");
    let original_args = args::still(
        &source.info.path,
        source.video_index,
        Some((start_sec, length_sec)),
        &pick_frame(original_pick, is_hdr.then_some(&source.color)),
        &files::text(&original),
    );
    let compressed_args = args::still(
        &sample_path,
        0,
        None,
        &pick_frame(
            Pick::Number(number),
            sample_is_hdr.then_some(&source.color),
        ),
        &files::text(&compressed),
    );
    let (first, second) = tokio::join!(
        save_image(context, original_args, cancel.clone()),
        save_image(context, compressed_args, cancel),
    );
    if !first? || !second? {
        return Ok(None);
    }
    files::remove_file(&sample).await;
    if !original.is_file() || !compressed.is_file() {
        return Err(AppError::EncodeFailed {
            details: "There is no frame at this time.".to_string(),
        });
    }
    Ok(Some(PreviewImages {
        original: files::text(&original),
        compressed: files::text(&compressed),
    }))
}

/// Saves small pictures spread evenly over the whole video.
pub async fn filmstrip(context: &Context<'_>, source: &Source) -> AppResult<Vec<String>> {
    let folder = new_folder(context, "strip")?;
    files::keep_newest(&context.previews_dir, "strip-", 2);
    let step_sec = source.info.duration_sec / FILMSTRIP_FRAMES as f64;
    let filters = thumbnail(source, FILMSTRIP_SIDE);
    let save = |number: usize| {
        let path = folder.join(format!("{number:02}.jpg"));
        let args = args::thumbnail(
            source,
            step_sec * (number as f64 + 0.5),
            step_sec > ROUGH_STEP_SEC,
            &filters,
            &files::text(&path),
        );
        save_thumbnail(context, args, path)
    };

    let mut pictures: Vec<Option<String>> = Vec::new();
    for first in (0..FILMSTRIP_FRAMES).step_by(4) {
        let (a, b, c, d) = tokio::join!(
            save(first),
            save(first + 1),
            save(first + 2),
            save(first + 3),
        );
        pictures.extend([a, b, c, d]);
    }

    // A damaged spot shows its neighbour instead of a hole.
    let mut last = pictures
        .iter()
        .flatten()
        .next()
        .cloned()
        .ok_or(AppError::Unreadable)?;
    let mut paths = Vec::new();
    for picture in pictures {
        if let Some(picture) = picture {
            last = picture;
        }
        paths.push(last.clone());
    }
    Ok(paths)
}

/// Saves the frame at a certain time.
pub async fn frame(context: &Context<'_>, source: &Source, at_sec: f64) -> AppResult<String> {
    let folder = new_folder(context, "frame")?;
    files::keep_newest(&context.previews_dir, "frame-", 8);
    let filters = thumbnail(source, FRAME_SIDE);
    let last_frame_sec = (source.info.duration_sec - 1.5 / source.info.video.fps).max(0.0);
    // Sound can run on after the picture ends, so the last seconds may be empty.
    for back_sec in [0.0, 0.5, 2.0] {
        let at_sec = (at_sec.min(last_frame_sec) - back_sec).max(0.0);
        let path = folder.join("frame.jpg");
        let output = files::text(&path);
        let args = args::thumbnail(source, at_sec, false, &filters, &output);
        if let Some(path) = save_thumbnail(context, args, path).await {
            return Ok(path);
        }
    }
    files::remove_folder(&folder).await;
    Err(AppError::Unreadable)
}

fn new_folder(context: &Context<'_>, prefix: &str) -> AppResult<PathBuf> {
    let name = format!("{prefix}-{}", Uuid::new_v4());
    let folder = context.previews_dir.join(name);
    files::create_folder(&folder)?;
    Ok(folder)
}

/// Returns the path if FFmpeg really wrote a picture. It also reports success
/// when there was no frame at that time.
async fn save_thumbnail(
    context: &Context<'_>,
    args: Vec<String>,
    path: PathBuf,
) -> Option<String> {
    let (_stop, never) = watch::channel(false);
    let is_done = save_image(context, args, never).await.is_ok();
    (is_done && path.is_file()).then(|| files::text(&path))
}

/// Returns false when cancelled.
async fn save_image(
    context: &Context<'_>,
    args: Vec<String>,
    cancel: watch::Receiver<bool>,
) -> AppResult<bool> {
    let end = ffmpeg::run(
        context.guard,
        context.ffmpeg.clone(),
        args,
        context.previews_dir.clone(),
        cancel,
        |_| {},
    )
    .await?;
    Ok(matches!(end, RunEnd::Finished))
}
