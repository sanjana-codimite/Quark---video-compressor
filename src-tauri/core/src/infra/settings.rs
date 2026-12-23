use crate::domain::job::{Codec, QualityPreset, Speed};
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What a new video starts with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub codec: Codec,
    pub preset: QualityPreset,
    pub speed: Speed,
    /// `None` saves next to the original video.
    pub output_folder: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            codec: Codec::H265,
            preset: QualityPreset::Balanced,
            speed: Speed::Normal,
            output_folder: None,
        }
    }
}

/// Reads the settings. A missing or damaged file gives the defaults.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes a second file first, so that a crash cannot damage the settings.
pub fn save(path: &Path, settings: &Settings) -> AppResult<()> {
    let text = serde_json::to_string_pretty(settings).map_err(|_| AppError::NoPermission)?;
    let draft = path.with_extension("json.new");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|_| AppError::NoPermission)?;
    }
    std::fs::write(&draft, text).map_err(|_| AppError::NoPermission)?;
    std::fs::rename(&draft, path).map_err(|_| AppError::NoPermission)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_loading() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("config").join("settings.json");
        let settings = Settings {
            codec: Codec::Av1,
            preset: QualityPreset::High,
            speed: Speed::Best,
            output_folder: Some("D:\\Videos".into()),
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        // Saving again replaces the old file.
        save(&path, &Settings::default()).unwrap();
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn a_damaged_file_gives_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        assert_eq!(load(&path), Settings::default());
        std::fs::write(&path, "{ \"codec\": \"h2").unwrap();
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn missing_fields_get_their_default() {
        let settings: Settings = serde_json::from_str(r#"{ "codec": "h264" }"#).unwrap();
        assert_eq!(settings.codec, Codec::H264);
        assert_eq!(settings.preset, QualityPreset::Balanced);
        let json = serde_json::to_value(&settings).unwrap();
        assert!(json["outputFolder"].is_null());
    }
}
