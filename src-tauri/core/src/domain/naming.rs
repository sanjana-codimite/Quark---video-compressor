use super::job::{AudioFormat, Container, JobKind};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Endings that Quark writes itself, and may therefore replace.
const KNOWN_EXTENSIONS: [&str; 8] = ["mp4", "mkv", "webm", "mov", "gif", "mp3", "m4a", "wav"];

/// What the user came to do. It decides the last word of the new file name.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Purpose {
    Compress,
    Trim,
    Convert,
}

impl Purpose {
    fn suffix(self) -> &'static str {
        match self {
            Purpose::Compress => "compressed",
            Purpose::Trim => "trimmed",
            Purpose::Convert => "converted",
        }
    }
}

/// The file ending for a job, without the dot.
pub fn extension(kind: &JobKind, input: &Path) -> &'static str {
    match kind {
        JobKind::Video { container, .. } | JobKind::Remux { container } => match container {
            Container::Mp4 => "mp4",
            Container::Mkv => "mkv",
            Container::Webm => "webm",
        },
        JobKind::Gif { .. } => "gif",
        JobKind::Audio { format } => match format {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Wav => "wav",
        },
        // Quick trim copies the streams, so it keeps the file type if it can.
        // MKV holds nearly everything else.
        JobKind::QuickTrim => {
            let own = input.extension().unwrap_or_default().to_string_lossy();
            match own.to_lowercase().as_str() {
                "mp4" | "m4v" => "mp4",
                "mov" => "mov",
                "webm" => "webm",
                _ => "mkv",
            }
        }
    }
}

/// Suggests a free path such as `holiday_compressed.mp4`.
pub fn suggest(
    input: &Path,
    folder: Option<&Path>,
    kind: &JobKind,
    purpose: Purpose,
    exists: impl Fn(&Path) -> bool,
) -> PathBuf {
    let folder = folder.or(input.parent()).unwrap_or(Path::new(""));
    let name = format!(
        "{}_{}.{}",
        stem(input),
        purpose.suffix(),
        extension(kind, input)
    );
    free_path(&folder.join(name), exists)
}

/// Adds " (1)", " (2)" and so on until no file has that name.
pub fn free_path(wanted: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let ending = match wanted.extension() {
        Some(extension) => format!(".{}", extension.to_string_lossy()),
        None => String::new(),
    };
    first_free(wanted, &ending, exists)
}

/// The name used while the file is being written, such as `holiday.partial.mp4`.
/// The real ending stays last, because FFmpeg reads the file type from it.
pub fn partial_path(output: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let extension = output.extension().unwrap_or_default().to_string_lossy();
    first_free(output, &format!(".partial.{extension}"), exists)
}

/// Makes sure the path ends in `extension`.
pub fn with_extension(path: &Path, extension: &str) -> PathBuf {
    let current = path.extension().unwrap_or_default().to_string_lossy();
    if current.eq_ignore_ascii_case(extension) {
        return path.to_path_buf();
    }
    let is_known = KNOWN_EXTENSIONS
        .iter()
        .any(|known| current.eq_ignore_ascii_case(known));
    if is_known {
        return path.with_extension(extension);
    }
    // "Trip 1.2" has no file type. The part after the dot belongs to the name.
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.{extension}"))
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn first_free(path: &Path, ending: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = stem(path);
    let mut candidate = path.with_file_name(format!("{stem}{ending}"));
    let mut number = 1;
    while exists(&candidate) {
        candidate = path.with_file_name(format!("{stem} ({number}){ending}"));
        number += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::super::job::{Codec, QualityPreset, RateMode, Speed};
    use super::*;

    fn video(container: Container) -> JobKind {
        JobKind::Video {
            container,
            codec: Codec::Av1,
            speed: Speed::Normal,
            rate: RateMode::Quality {
                preset: QualityPreset::Balanced,
            },
        }
    }

    fn suggest_free(input: &str, kind: &JobKind, purpose: Purpose) -> PathBuf {
        suggest(Path::new(input), None, kind, purpose, |_| false)
    }

    #[test]
    fn names_say_what_happened() {
        assert_eq!(
            suggest_free("videos/holiday.mov", &video(Container::Mp4), Purpose::Compress),
            Path::new("videos/holiday_compressed.mp4")
        );
        assert_eq!(
            suggest_free("videos/holiday.mp4", &JobKind::QuickTrim, Purpose::Trim),
            Path::new("videos/holiday_trimmed.mp4")
        );
        assert_eq!(
            suggest_free("videos/holiday.mp4", &video(Container::Webm), Purpose::Convert),
            Path::new("videos/holiday_converted.webm")
        );
        let audio = JobKind::Audio {
            format: AudioFormat::Mp3,
        };
        assert_eq!(
            suggest_free("videos/holiday.mp4", &audio, Purpose::Convert),
            Path::new("videos/holiday_converted.mp3")
        );
    }

    #[test]
    fn uses_the_chosen_folder() {
        let path = suggest(
            Path::new("videos/holiday.mp4"),
            Some(Path::new("small")),
            &video(Container::Mp4),
            Purpose::Compress,
            |_| false,
        );
        assert_eq!(path, Path::new("small/holiday_compressed.mp4"));
    }

    #[test]
    fn never_reuses_an_existing_name() {
        let taken = ["videos/a_compressed.mp4", "videos/a_compressed (1).mp4"];
        let path = suggest(
            Path::new("videos/a.mp4"),
            None,
            &video(Container::Mp4),
            Purpose::Compress,
            |path| taken.iter().any(|name| path == Path::new(name)),
        );
        assert_eq!(path, Path::new("videos/a_compressed (2).mp4"));
    }

    #[test]
    fn keeps_unusual_names_intact() {
        for name in [
            "my summer trip",
            "Tom & Anna's day",
            "Ünïcödé 日本語 සිංහල",
            "clip.final.v2",
            "100% done",
        ] {
            let path = suggest_free(
                &format!("videos/{name}.mp4"),
                &video(Container::Mkv),
                Purpose::Compress,
            );
            let expected = format!("videos/{name}_compressed.mkv");
            assert_eq!(path, Path::new(&expected));
        }
    }

    #[test]
    fn quick_trim_keeps_the_file_type_when_it_can() {
        for (input, expected) in [
            ("a.MP4", "mp4"),
            ("a.m4v", "mp4"),
            ("a.mov", "mov"),
            ("a.webm", "webm"),
            ("a.mkv", "mkv"),
            ("a.avi", "mkv"),
            ("a", "mkv"),
        ] {
            assert_eq!(extension(&JobKind::QuickTrim, Path::new(input)), expected);
        }
    }

    #[test]
    fn unfinished_files_never_replace_anything() {
        assert_eq!(
            partial_path(Path::new("videos/a.mp4"), |_| false),
            Path::new("videos/a.partial.mp4")
        );
        // The original itself could be called "a.partial.mp4".
        assert_eq!(
            partial_path(Path::new("videos/a.mp4"), |path| {
                path == Path::new("videos/a.partial.mp4")
            }),
            Path::new("videos/a (1).partial.mp4")
        );
    }

    #[test]
    fn corrects_the_file_ending() {
        let fix = |path: &str| with_extension(Path::new(path), "mkv");
        assert_eq!(fix("videos/a.mkv"), Path::new("videos/a.mkv"));
        assert_eq!(fix("videos/a.MP4"), Path::new("videos/a.mkv"));
        assert_eq!(fix("videos/Trip 1.2"), Path::new("videos/Trip 1.2.mkv"));
        assert_eq!(fix("videos/a"), Path::new("videos/a.mkv"));
    }
}
