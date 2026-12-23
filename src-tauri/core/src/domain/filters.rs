use super::bitrate::Picture;
use super::media::{ColorTags, Hdr, Source, VideoStream};

const DEINTERLACE: &str = "bwdif";
/// Encoders need even sides. This cuts off at most one row and one column.
const EVEN_SIDES: &str = "crop=trunc(iw/2)*2:trunc(ih/2)*2";

/// Which frame of a short clip to keep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Number(u64),
    /// Seconds from the start of the clip.
    At(f64),
}

/// All filters for an encoded video, in the only order that works.
/// FFmpeg has already applied the rotation when these run.
pub fn video_filters(
    source: &Source,
    resize: Option<u32>,
    fps: Option<u32>,
    to_sdr: bool,
) -> String {
    let video = &source.info.video;
    let mut filters = clean_up(source, to_sdr);
    if let Some(fps) = lower_fps(video, fps) {
        filters.push(format!("fps={fps}"));
    }
    if let Some(side) = resize.filter(|side| *side < video.short_side()) {
        filters.push(format!(
            "scale=w='if(gte(iw,ih),-2,min(iw,{side}))':h='if(gte(iw,ih),min(ih,{side}),-2)':flags=lanczos"
        ));
    }
    filters.push(EVEN_SIDES.to_string());
    filters.join(",")
}

/// A GIF holds 256 colours, so each one gets a palette made from its own frames.
pub fn gif_filters(source: &Source, width: u32, fps: u32) -> String {
    let video = &source.info.video;
    let mut filters = clean_up(source, true);
    if let Some(fps) = lower_fps(video, Some(fps)) {
        filters.push(format!("fps={fps}"));
    }
    let width = width.min(video.width);
    filters.push(format!("scale={width}:-2:flags=lanczos"));
    format!(
        "{},split[a][b];[a]palettegen[p];[b][p]paletteuse",
        filters.join(",")
    )
}

/// Picks one frame. Pass the colours of an HDR clip to show it on a normal screen.
pub fn pick_frame(pick: Pick, hdr: Option<&ColorTags>) -> String {
    let select = match pick {
        Pick::Number(number) => format!("select=eq(n\\,{number})"),
        Pick::At(sec) => format!("select=gte(t\\,{sec:.3})"),
    };
    match hdr {
        Some(color) => format!("{select},{}", hdr_to_sdr(color)),
        None => select,
    }
}

/// Filters for a small still image that fits in a square of `max_side` pixels.
pub fn thumbnail(source: &Source, max_side: u32) -> String {
    let scale = format!(
        "scale=w='min(iw,{max_side})':h='min(ih,{max_side})':force_original_aspect_ratio=decrease"
    );
    if source.info.video.hdr == Hdr::None {
        scale
    } else {
        format!("{},{scale}", hdr_to_sdr(&source.color))
    }
}

/// Size and frame rate after `video_filters`.
pub fn output_picture(video: &VideoStream, resize: Option<u32>, fps: Option<u32>) -> Picture {
    let picture = Picture {
        width: video.width,
        height: video.height,
        fps: lower_fps(video, fps).map_or(video.playback_fps(), f64::from),
    };
    match resize {
        Some(side) => picture.resized(side),
        None => picture,
    }
}

/// True when the filters add or remove frames, so frame numbers no longer match.
pub fn changes_fps(video: &VideoStream, fps: Option<u32>) -> bool {
    video.interlaced || lower_fps(video, fps).is_some()
}

/// The requested frame rate, if it is really lower than the source's.
/// The margin ignores tiny differences, such as an average of 30.02 against 30.
fn lower_fps(video: &VideoStream, requested: Option<u32>) -> Option<u32> {
    requested.filter(|fps| f64::from(*fps) < video.playback_fps() - 0.1)
}

/// Filters that every kind of output needs first.
fn clean_up(source: &Source, to_sdr: bool) -> Vec<String> {
    let video = &source.info.video;
    let mut filters = Vec::new();
    if video.interlaced {
        filters.push(DEINTERLACE.to_string());
    }
    if to_sdr && video.hdr != Hdr::None {
        filters.push(hdr_to_sdr(&source.color));
    }
    filters
}

fn hdr_to_sdr(color: &ColorTags) -> String {
    let mut first = String::from("zscale=t=linear:npl=100");
    // zscale refuses to guess what it converts from, so name what the file leaves out.
    if color.primaries.is_none() {
        first.push_str(":pin=bt2020");
    }
    if color.matrix.is_none() {
        first.push_str(":min=bt2020nc");
    }
    format!(
        "{first},format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,\
         zscale=t=bt709:m=bt709:r=tv,format=yuv420p"
    )
}

#[cfg(test)]
mod tests {
    use super::super::media::samples;
    use super::*;

    const TO_SDR: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,\
        tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";
    const TO_720: &str = "scale=w='if(gte(iw,ih),-2,min(iw,720))':\
        h='if(gte(iw,ih),min(ih,720),-2)':flags=lanczos";

    #[test]
    fn adds_only_what_is_needed() {
        let source = samples::source();
        assert_eq!(video_filters(&source, None, None, true), EVEN_SIDES);
        // Not smaller and not slower than the source.
        assert_eq!(
            video_filters(&source, Some(1080), Some(30), true),
            EVEN_SIDES
        );
        assert_eq!(
            video_filters(&source, Some(2160), Some(60), true),
            EVEN_SIDES
        );
    }

    #[test]
    fn keeps_the_filters_in_order() {
        let mut source = samples::hdr_source();
        source.info.video.interlaced = true;
        assert_eq!(
            video_filters(&source, Some(720), Some(24), true),
            format!("bwdif,{TO_SDR},fps=24,{TO_720},{EVEN_SIDES}")
        );
    }

    #[test]
    fn hdr_stays_hdr_unless_asked() {
        let source = samples::hdr_source();
        assert_eq!(video_filters(&source, None, None, false), EVEN_SIDES);
        assert_eq!(
            video_filters(&source, None, None, true),
            format!("{TO_SDR},{EVEN_SIDES}")
        );
    }

    #[test]
    fn names_missing_hdr_colours() {
        let color = ColorTags {
            transfer: Some("smpte2084".into()),
            ..ColorTags::default()
        };
        assert!(hdr_to_sdr(&color).starts_with("zscale=t=linear:npl=100:pin=bt2020:min=bt2020nc,"));
    }

    #[test]
    fn a_near_equal_frame_rate_is_left_alone() {
        let mut video = samples::source().info.video;
        video.fps = 30000.0 / 1001.0;
        assert_eq!(lower_fps(&video, Some(30)), None);
        assert_eq!(lower_fps(&video, Some(24)), Some(24));
        assert!(!changes_fps(&video, Some(30)));
        assert!(changes_fps(&video, Some(24)));
        video.interlaced = true;
        assert!(changes_fps(&video, None));
        assert_eq!(lower_fps(&video, Some(30)), Some(30));
    }

    #[test]
    fn describes_the_finished_picture() {
        let video = samples::source().info.video;
        let picture = output_picture(&video, Some(720), Some(24));
        assert_eq!((picture.width, picture.height), (1280, 720));
        assert_eq!(picture.fps, 24.0);
        assert_eq!(output_picture(&video, None, None).fps, 30.0);
    }

    #[test]
    fn makes_a_palette_for_gifs() {
        let source = samples::source();
        assert_eq!(
            gif_filters(&source, 480, 12),
            "fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"
        );
        let mut small = samples::source();
        small.info.video.width = 320;
        small.info.video.height = 180;
        assert!(gif_filters(&small, 480, 12).contains("scale=320:-2"));
    }

    #[test]
    fn picks_a_frame_by_number_or_time() {
        assert_eq!(pick_frame(Pick::Number(24), None), "select=eq(n\\,24)");
        assert_eq!(pick_frame(Pick::At(0.8), None), "select=gte(t\\,0.800)");
        let color = samples::hdr_source().color;
        assert_eq!(
            pick_frame(Pick::Number(24), Some(&color)),
            format!("select=eq(n\\,24),{TO_SDR}")
        );
    }
}
