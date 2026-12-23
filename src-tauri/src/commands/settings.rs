use crate::state::settings_path;
use quark_core::error::AppResult;
use quark_core::infra::settings::{self, Settings};
use tauri::AppHandle;

#[tauri::command]
pub async fn load_settings(app: AppHandle) -> AppResult<Settings> {
    Ok(settings::load(&settings_path(&app)?))
}

/// Returns the settings as they were saved.
#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> AppResult<Settings> {
    settings::save(&settings_path(&app)?, &settings)?;
    Ok(settings)
}
