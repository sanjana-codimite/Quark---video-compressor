use super::job::{Codec, Container, QualityPreset, Speed};
use super::media::{AudioStream, MediaInfo};

/// The encoder's name in FFmpeg.
pub fn encoder(codec: Codec) -> &'static str {
    match codec {
        Codec::H264 => "libx264",
        Codec::H265 => "libx265",
        Codec::Av1 => "libsvtav1",
    }
}

/// A lower number means better quality and a bigger file. The numbers of
/// different codecs cannot be compared with each other.
pub fn crf(codec: Codec, preset: QualityPreset) -> u32 {
    match (codec, preset) {
        (Codec::H264, QualityPreset::High) => 18,
        (Codec::H264, QualityPreset::Balanced) => 21,
        (Codec::H264, QualityPreset::Smallest) => 26,
        (Codec::H265, QualityPreset::High) => 20,
        (Codec::H265, QualityPreset::Balanced) => 23,
        (Codec::H265, QualityPreset::Smallest) => 28,
        (Codec::Av1, QualityPreset::High) => 26,
        (Codec::Av1, QualityPreset::Balanced) => 32,
        (Codec::Av1, QualityPreset::Smallest) => 40,
    }
}

/// The value of FFmpeg's `-preset` option.
pub fn encoder_preset(codec: Codec, speed: Speed) -> &'static str {
    match (codec, speed) {
        (Codec::Av1, Speed::Faster) => "10",
        (Codec::Av1, Speed::Normal) => "8",
        (Codec::Av1, Speed::Best) => "5",
        (_, Speed::Faster) => "fast",
        (_, Speed::Normal) => "medium",
        (_, Speed::Best) => "slow",
    }
}

/// Bitrate for converting a track to AAC or Opus, or `None` when it can be copied.
/// Trimmed sound is always converted, so that it starts together with the picture.
pub fn convert_kbps(container: Container, track: &AudioStream, is_trimmed: bool) -> Option<u32> {
    if !is_trimmed && can_copy_audio(container, &track.codec) {
        None
    } else if track.channels > 2 {
        Some(384)
    } else {
        Some(128)
    }
}

/// `codec` is the name that ffprobe reports.
fn can_hold_video(container: Container, codec: &str) -> bool {
    match container {
        Container::Mp4 | Container::Mkv => matches!(codec, "h264" | "hevc" | "av1"),
        Container::Webm => codec == "av1",
    }
}

/// `codec` is the name that ffprobe reports.
fn can_copy_audio(container: Container, codec: &str) -> bool {
    match container {
        Container::Mp4 => matches!(codec, "aac" | "mp3" | "ac3"),
        Container::Mkv => true,
        Container::Webm => codec == "opus",
    }
}

/// True when the container can change without encoding anything again.
pub fn can_remux(info: &MediaInfo, container: Container) -> bool {
    can_hold_video(container, &info.video.codec)
        && info
            .audio
            .iter()
            .all(|track| can_copy_audio(container, &track.codec))
}

#[cfg(test)]
mod tests {
    use super::super::media::samples;
    use super::*;

    #[test]
    fn better_quality_always_has_a_lower_number() {
        for codec in [Codec::H264, Codec::H265, Codec::Av1] {
            let high = crf(codec, QualityPreset::High);
            let balanced = crf(codec, QualityPreset::Balanced);
            let smallest = crf(codec, QualityPreset::Smallest);
            assert!(high < balanced && balanced < smallest);
        }
        assert_eq!(crf(Codec::H264, QualityPreset::Balanced), 21);
        assert_eq!(crf(Codec::H265, QualityPreset::Balanced), 23);
        assert_eq!(crf(Codec::Av1, QualityPreset::Balanced), 32);
    }

    #[test]
    fn av1_presets_are_numbers() {
        assert_eq!(encoder_preset(Codec::H264, Speed::Faster), "fast");
        assert_eq!(encoder_preset(Codec::H265, Speed::Normal), "medium");
        assert_eq!(encoder_preset(Codec::H265, Speed::Best), "slow");
        assert_eq!(encoder_preset(Codec::Av1, Speed::Faster), "10");
        assert_eq!(encoder_preset(Codec::Av1, Speed::Normal), "8");
        assert_eq!(encoder_preset(Codec::Av1, Speed::Best), "5");
    }

    #[test]
    fn sound_is_copied_when_the_container_allows_it() {
        let stereo = samples::audio(1, "aac", 2);
        assert_eq!(convert_kbps(Container::Mp4, &stereo, false), None);
        assert_eq!(convert_kbps(Container::Mp4, &stereo, true), Some(128));
        assert_eq!(convert_kbps(Container::Webm, &stereo, false), Some(128));

        let surround = samples::audio(1, "dts", 6);
        assert_eq!(convert_kbps(Container::Mp4, &surround, false), Some(384));
        assert_eq!(convert_kbps(Container::Mkv, &surround, false), None);
        assert_eq!(convert_kbps(Container::Mkv, &surround, true), Some(384));
    }

    #[test]
    fn remux_needs_every_track_to_fit() {
        let mut info = samples::source().info;
        assert!(can_remux(&info, Container::Mp4));
        assert!(can_remux(&info, Container::Mkv));
        assert!(!can_remux(&info, Container::Webm));

        info.audio.push(samples::audio(2, "dts", 6));
        assert!(!can_remux(&info, Container::Mp4));
        assert!(can_remux(&info, Container::Mkv));

        info.video.codec = "av1".into();
        info.audio = vec![samples::audio(1, "opus", 2)];
        assert!(can_remux(&info, Container::Webm));

        info.video.codec = "vp9".into();
        assert!(!can_remux(&info, Container::Mkv));
    }
}
