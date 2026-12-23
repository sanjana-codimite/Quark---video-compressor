use crate::state::{context, lock, settings_path, tool_path, AppState, StopSlot};
use quark_core::domain::job::{JobKind, JobSpec};
use quark_core::domain::media::{MediaInfo, Source};
use quark_core::domain::naming::{self, Purpose};
use quark_core::error::AppResult;
use quark_core::infra::{files, settings};
use quark_core::services::estimate::{self, SizeEstimate};
use quark_core::services::preview::{self, PreviewImages};
use quark_core::services::probe::probe;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tokio::sync::watch;

#[tauri::command]
pub async fn probe_video(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<MediaInfo> {
    let ffprobe = tool_path(&app, "ffprobe")?;
    let source = probe(&ffprobe, &path).await?;
    let info = source.info.clone();
    lock(&state.estimates).clear();
    *lock(&state.source) = Some(source);
    Ok(info)
}

#[tauri::command]
pub async fn get_filmstrip(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Vec<String>> {
    let source = source_for(&app, &state, &path).await?;
    let context = context(&app, &state)?;
    preview::filmstrip(&context, &source).await
}

#[tauri::command]
pub async fn get_frame(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    seconds: f64,
) -> AppResult<String> {
    let source = source_for(&app, &state, &path).await?;
    let context = context(&app, &state)?;
    preview::frame(&context, &source, seconds).await
}

/// `None` means that a newer request or a job took over.
#[tauri::command]
pub async fn make_preview(
    app: AppHandle,
    state: State<'_, AppState>,
    spec: JobSpec,
    seconds: f64,
) -> AppResult<Option<PreviewImages>> {
    let Some(stopped) = replace_request(&state, &state.preview) else {
        return Ok(None);
    };
    let source = source_for(&app, &state, &spec.input).await?;
    let context = context(&app, &state)?;
    preview::compare(&context, &source, &spec, seconds, stopped).await
}

/// `None` means that a newer request or a job took over.
#[tauri::command]
pub async fn estimate_size(
    app: AppHandle,
    state: State<'_, AppState>,
    spec: JobSpec,
) -> AppResult<Option<SizeEstimate>> {
    let Some(stopped) = replace_request(&state, &state.estimate) else {
        return Ok(None);
    };
    let key = estimate_key(&spec);
    let known = lock(&state.estimates).get(&key).copied();
    if known.is_some() {
        return Ok(known);
    }
    let source = source_for(&app, &state, &spec.input).await?;
    let context = context(&app, &state)?;
    let result = estimate::estimate(&context, &source, &spec, stopped).await?;
    if let Some(size) = result {
        lock(&state.estimates).insert(key, size);
    }
    Ok(result)
}

#[tauri::command]
pub async fn suggest_output(
    app: AppHandle,
    path: String,
    kind: JobKind,
    purpose: Purpose,
) -> AppResult<String> {
    // A chosen folder can disappear, for example with a USB drive.
    let folder = settings::load(&settings_path(&app)?)
        .output_folder
        .map(PathBuf::from)
        .filter(|folder| folder.is_dir());
    let input = Path::new(&path);
    let output = naming::suggest(input, folder.as_deref(), &kind, purpose, Path::exists);
    Ok(files::text(&output))
}

/// The settings that change the size of the finished file.
pub fn estimate_key(spec: &JobSpec) -> String {
    let spec = JobSpec {
        output: String::new(),
        ..spec.clone()
    };
    serde_json::to_string(&spec).unwrap_or_default()
}

/// Ends the previous request of the same kind and returns the stop signal for
/// the new one. `None` while a job is running, because the job comes first.
fn replace_request(state: &AppState, slot: &StopSlot) -> Option<watch::Receiver<bool>> {
    // Keep this lock until the end, so that no job can start in between.
    let active = lock(&state.active);
    if active.is_some() {
        return None;
    }
    let (stop, stopped) = watch::channel(false);
    *lock(slot) = Some(stop);
    Some(stopped)
}

/// Remembers the video that is open, and reads any other one.
async fn source_for(app: &AppHandle, state: &AppState, path: &str) -> AppResult<Source> {
    let known = lock(&state.source).clone();
    if let Some(source) = known {
        if source.info.path == path && Path::new(path).is_file() {
            return Ok(source);
        }
    }
    let ffprobe = tool_path(app, "ffprobe")?;
    probe(&ffprobe, path).await
}
