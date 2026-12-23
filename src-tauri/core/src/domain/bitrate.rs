use super::job::{Codec, RESIZE_STEPS};
use crate::error::{AppError, AppResult};

pub const BYTES_PER_MB: f64 = 1_000_000.0;

/// Length of one sample for the preview and the size estimate.
pub const SAMPLE_SEC: f64 = 2.0;

/// Part of the target size that is left after the container's own data.
const USABLE_SHARE: f64 = 0.98;
const AUDIO_KBPS: u32 = 128;
const TIGHT_AUDIO_KBPS: u32 = 96;

/// A shorter selection is estimated from one sample instead of three.
const SHORT_RANGE_SEC: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bitrates {
    pub video_kbps: u32,
    /// For each audio track.
    pub audio_kbps: u32,
}

/// Size and frame rate of the encoded picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

impl Picture {
    fn pixels_per_sec(&self) -> f64 {
        f64::from(self.width) * f64::from(self.height) * self.fps
    }

    fn short_side(&self) -> u32 {
        self.width.min(self.height)
    }

    /// The same picture with a smaller short side. Never makes it bigger.
    pub fn resized(&self, short_side: u32) -> Picture {
        let scale = f64::from(short_side) / f64::from(self.short_side());
        if scale >= 1.0 {
            return *self;
        }
        let even = |side: u32| (f64::from(side) * scale / 2.0).round() as u32 * 2;
        Picture {
            width: even(self.width),
            height: even(self.height),
            fps: self.fps,
        }
    }
}

/// How many bits describe one pixel of one frame. A low value means the video
/// is, or would be, heavily compressed.
pub fn bits_per_pixel(bits_per_sec: f64, picture: &Picture) -> f64 {
    bits_per_sec / picture.pixels_per_sec()
}

/// Below this, the picture falls apart visibly.
fn min_bits_per_pixel(codec: Codec) -> f64 {
    match codec {
        Codec::H264 => 0.05,
        Codec::H265 | Codec::Av1 => 0.03,
    }
}

/// True when compressing the video again would gain little and cost quality.
/// `codec` is the name that ffprobe reports.
pub fn is_already_compressed(codec: &str, bitrate: Option<u64>, picture: &Picture) -> bool {
    let limit = match codec {
        "h264" => 0.05,
        "hevc" | "vp9" | "av1" => 0.03,
        _ => return false,
    };
    bitrate.is_some_and(|bits| bits_per_pixel(bits as f64, picture) < limit)
}

fn total_kbps(target_mb: f64, duration_sec: f64) -> f64 {
    target_mb * 8000.0 * USABLE_SHARE / duration_sec
}

/// Divides the target size between picture and sound, or explains what would
/// make the target possible.
pub fn plan_target(
    target_mb: f64,
    duration_sec: f64,
    audio_tracks: usize,
    codec: Codec,
    picture: &Picture,
) -> AppResult<Bitrates> {
    let total = total_kbps(target_mb, duration_sec);
    let fit = |picture: &Picture| {
        // Sound gives up some quality first, because the picture needs it more.
        [AUDIO_KBPS, TIGHT_AUDIO_KBPS]
            .into_iter()
            .find_map(|audio_kbps| {
                let video = total - f64::from(audio_kbps) * audio_tracks as f64;
                let enough =
                    bits_per_pixel(video * 1000.0, picture) >= min_bits_per_pixel(codec) - 1e-9;
                enough.then_some(Bitrates {
                    video_kbps: video.max(1.0) as u32,
                    audio_kbps,
                })
            })
    };
    if let Some(bitrates) = fit(picture) {
        return Ok(bitrates);
    }

    let mut smaller = RESIZE_STEPS
        .into_iter()
        .filter(|side| *side < picture.short_side());
    let suggested_resize = smaller.find(|side| fit(&picture.resized(*side)).is_some());
    let smallest_picture = match suggested_resize {
        Some(_) => *picture,
        None => picture.resized(RESIZE_STEPS[RESIZE_STEPS.len() - 1]),
    };
    Err(AppError::TargetTooSmall {
        target_mb,
        min_mb: min_target_mb(duration_sec, audio_tracks, codec, &smallest_picture),
        suggested_resize,
    })
}

/// The smallest target that `plan_target` accepts, rounded up to 0.1 MB.
fn min_target_mb(duration_sec: f64, audio_tracks: usize, codec: Codec, picture: &Picture) -> f64 {
    let video_kbps = min_bits_per_pixel(codec) * picture.pixels_per_sec() / 1000.0;
    let total_kbps = video_kbps + f64::from(TIGHT_AUDIO_KBPS) * audio_tracks as f64;
    let megabytes = total_kbps * duration_sec / (8000.0 * USABLE_SHARE);
    (megabytes * 10.0).ceil() / 10.0
}

/// A lower bitrate for another try after the file came out too big.
pub fn retry_kbps(old_kbps: u32, target_bytes: u64, actual_bytes: u64) -> u32 {
    let ratio = target_bytes as f64 / actual_bytes.max(1) as f64;
    (f64::from(old_kbps) * ratio * 0.98).max(1.0) as u32
}

/// Where to take the samples that predict the size of the finished file.
pub fn sample_starts(start_sec: f64, length_sec: f64) -> Vec<f64> {
    let room = (length_sec - SAMPLE_SEC).max(0.0);
    if length_sec < SHORT_RANGE_SEC {
        return vec![start_sec + room / 2.0];
    }
    [0.1, 0.5, 0.9]
        .into_iter()
        .map(|part| start_sec + (length_sec * part).min(room))
        .collect()
}

/// Scales the samples up to the full length and adds the sound.
pub fn estimate_bytes(
    sample_bytes: u64,
    sample_sec: f64,
    duration_sec: f64,
    audio_bytes: u64,
) -> u64 {
    if sample_sec <= 0.0 {
        return audio_bytes;
    }
    (sample_bytes as f64 / sample_sec * duration_sec) as u64 + audio_bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Picture = Picture {
        width: 1920,
        height: 1080,
        fps: 30.0,
    };

    #[test]
    fn splits_the_target_between_picture_and_sound() {
        // 25 MB in 60 s is 3266 kbit/s in total.
        let bitrates = plan_target(25.0, 60.0, 1, Codec::H264, &FULL_HD).unwrap();
        assert_eq!(
            bitrates,
            Bitrates {
                video_kbps: 3138,
                audio_kbps: 128
            }
        );
        let silent = plan_target(25.0, 60.0, 0, Codec::H264, &FULL_HD).unwrap();
        assert_eq!(silent.video_kbps, 3266);
        let two_tracks = plan_target(25.0, 60.0, 2, Codec::H265, &FULL_HD).unwrap();
        assert_eq!(two_tracks.video_kbps, 3010);
    }

    #[test]
    fn a_tight_target_lowers_the_sound_first() {
        let bitrates = plan_target(24.64, 60.0, 1, Codec::H264, &FULL_HD).unwrap();
        assert_eq!(bitrates.audio_kbps, 96);
        assert_eq!(bitrates.video_kbps, 3123);
    }

    #[test]
    fn suggests_the_largest_size_that_works() {
        match plan_target(12.0, 60.0, 1, Codec::H264, &FULL_HD) {
            Err(AppError::TargetTooSmall {
                target_mb,
                min_mb,
                suggested_resize,
            }) => {
                assert_eq!(target_mb, 12.0);
                assert_eq!(min_mb, 24.6);
                assert_eq!(suggested_resize, Some(720));
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[test]
    fn reports_a_target_that_no_size_can_reach() {
        match plan_target(2.0, 60.0, 1, Codec::H264, &FULL_HD) {
            Err(AppError::TargetTooSmall {
                min_mb,
                suggested_resize,
                ..
            }) => {
                assert_eq!(min_mb, 5.5);
                assert_eq!(suggested_resize, None);
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[test]
    fn the_reported_minimum_is_accepted() {
        for codec in [Codec::H264, Codec::H265] {
            for tracks in 0..3 {
                let min_mb = min_target_mb(95.3, tracks, codec, &FULL_HD);
                assert!(plan_target(min_mb, 95.3, tracks, codec, &FULL_HD).is_ok());
            }
        }
    }

    #[test]
    fn h265_accepts_smaller_targets_than_h264() {
        assert!(plan_target(16.0, 60.0, 1, Codec::H264, &FULL_HD).is_err());
        assert!(plan_target(16.0, 60.0, 1, Codec::H265, &FULL_HD).is_ok());
    }

    #[test]
    fn retrying_aims_a_little_below_the_target() {
        assert_eq!(retry_kbps(900, 1_000_000, 1_100_000), 801);
        assert_eq!(retry_kbps(900, 1_000_000, 1_000_000), 882);
        assert_eq!(retry_kbps(1, 1, 1_000_000), 1);
    }

    #[test]
    fn resizing_keeps_the_shape_and_even_sides() {
        let small = FULL_HD.resized(480);
        assert_eq!((small.width, small.height), (854, 480));
        let portrait = Picture {
            width: 1080,
            height: 1920,
            fps: 30.0,
        };
        let small = portrait.resized(720);
        assert_eq!((small.width, small.height), (720, 1280));
        assert_eq!(FULL_HD.resized(2160), FULL_HD);
    }

    #[test]
    fn recognises_heavily_compressed_videos() {
        // 1080p30 is 62.2 million pixels per second.
        assert!(is_already_compressed("h264", Some(3_000_000), &FULL_HD));
        assert!(!is_already_compressed("h264", Some(3_200_000), &FULL_HD));
        assert!(is_already_compressed("hevc", Some(1_800_000), &FULL_HD));
        assert!(!is_already_compressed("hevc", Some(1_900_000), &FULL_HD));
        assert!(is_already_compressed("vp9", Some(1_800_000), &FULL_HD));
        assert!(!is_already_compressed("prores", Some(1), &FULL_HD));
        assert!(!is_already_compressed("h264", None, &FULL_HD));
    }

    #[test]
    fn samples_stay_inside_the_selected_range() {
        assert_eq!(sample_starts(0.0, 100.0), vec![10.0, 50.0, 90.0]);
        assert_eq!(sample_starts(20.0, 10.0), vec![21.0, 25.0, 28.0]);
        assert_eq!(sample_starts(5.0, 4.0), vec![6.0]);
        assert_eq!(sample_starts(3.0, 1.0), vec![3.0]);
    }

    #[test]
    fn scales_samples_to_the_full_length() {
        assert_eq!(estimate_bytes(600_000, 6.0, 60.0, 1_000), 6_001_000);
        assert_eq!(estimate_bytes(0, 0.0, 60.0, 1_000), 1_000);
    }
}
