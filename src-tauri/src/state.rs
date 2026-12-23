use quark_core::domain::media::Source;
use quark_core::error::{AppError, AppResult};
use quark_core::infra::ffmpeg::ProcessGuard;
use quark_core::services::estimate::SizeEstimate;
use quark_core::services::Context;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

pub struct ActiveJob {
    pub id: String,
    pub cancel: watch::Sender<bool>,
}

/// Holds the stop signal of a preview or an estimate. The work ends as soon as
/// its signal is replaced or removed.
pub type StopSlot = Mutex<Option<watch::Sender<bool>>>;

pub struct AppState {
    pub guard: ProcessGuard,
    pub active: Mutex<Option<ActiveJob>>,
    pub preview: StopSlot,
    pub estimate: StopSlot,
    /// The video that was opened last, so that it is not read again every time.
    pub source: Mutex<Option<Source>>,
    /// Finished estimates for this video, by settings.
    pub estimates: Mutex<HashMap<String, SizeEstimate>>,
    /// The file that the last job made. It is the only one that may be discarded.
    pub result: Mutex<Option<PathBuf>>,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `name` is "ffmpeg" or "ffprobe".
pub fn tool_path(app: &AppHandle, name: &str) -> AppResult<PathBuf> {
    let path = app
        .path()
        .resolve(format!("ffmpeg/{name}.exe"), BaseDirectory::Resource)
        .map_err(|error| AppError::EncodeFailed {
            details: error.to_string(),
        })?;
    Ok(dunce::simplified(&path).to_path_buf())
}

/// Temporary files. Everything in here can be deleted at any time.
pub fn cache_dir(app: &AppHandle, name: &str) -> AppResult<PathBuf> {
    match app.path().app_cache_dir() {
        Ok(folder) => Ok(folder.join(name)),
        Err(_) => Err(AppError::NoPermission),
    }
}

pub fn settings_path(app: &AppHandle) -> AppResult<PathBuf> {
    match app.path().app_config_dir() {
        Ok(folder) => Ok(folder.join("settings.json")),
        Err(_) => Err(AppError::NoPermission),
    }
}

/// Everything that `quark-core` has to know about this app.
pub fn context<'a>(app: &AppHandle, state: &'a AppState) -> AppResult<Context<'a>> {
    Ok(Context {
        guard: &state.guard,
        ffmpeg: tool_path(app, "ffmpeg")?,
        ffprobe: tool_path(app, "ffprobe")?,
        previews_dir: cache_dir(app, "previews")?,
        jobs_dir: cache_dir(app, "jobs")?,
    })
}
