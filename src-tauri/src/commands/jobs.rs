use super::media::estimate_key;
use crate::state::{context, lock, ActiveJob, AppState};
use quark_core::domain::job::{JobEvent, JobSpec};
use quark_core::error::{AppError, AppResult};
use quark_core::infra::awake::StayAwake;
use quark_core::infra::files;
use quark_core::services::estimate::SizeEstimate;
use quark_core::services::runner;
use std::path::PathBuf;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;

#[tauri::command]
pub async fn start_job(
    app: AppHandle,
    state: State<'_, AppState>,
    spec: JobSpec,
    on_event: Channel<JobEvent>,
) -> AppResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let (cancel, cancelled) = watch::channel(false);
    {
        let mut active = state.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.is_some() {
            return Err(AppError::Busy);
        }
        *active = Some(ActiveJob {
            id: id.clone(),
            cancel,
        });
    }
    // The job gets the whole processor, so a running preview or estimate ends.
    *lock(&state.preview) = None;
    *lock(&state.estimate) = None;

    let job_id = id.clone();
    tauri::async_runtime::spawn(async move {
        let _awake = StayAwake::start();
        let _ = on_event.send(JobEvent::Started { job_id });
        let last_event = run_job(&app, spec, cancelled, &on_event).await;
        let state = app.state::<AppState>();
        *state.active.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = on_event.send(last_event);
    });
    Ok(id)
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>, job_id: String) {
    let active = state.active.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(job) = active.as_ref().filter(|job| job.id == job_id) {
        let _ = job.cancel.send(true);
    }
}

/// Deletes the file that the last job made. The path is not a parameter, so the
/// interface can never delete anything else. Returns false if the file is in use.
#[tauri::command]
pub async fn discard_result(state: State<'_, AppState>) -> AppResult<bool> {
    let result = lock(&state.result).take();
    let Some(path) = result else {
        return Ok(true);
    };
    files::remove_file(&path).await;
    if path.exists() {
        *lock(&state.result) = Some(path);
        return Ok(false);
    }
    Ok(true)
}

/// Validates, encodes, verifies and renames. Returns the last event:
/// `Done`, `Failed` or `Cancelled`. The work itself lives in
/// `quark_core::services::runner`; this only passes paths and forwards events.
async fn run_job(
    app: &AppHandle,
    spec: JobSpec,
    cancelled: watch::Receiver<bool>,
    events: &Channel<JobEvent>,
) -> JobEvent {
    let state = app.state::<AppState>();
    let job_id = lock(&state.active)
        .as_ref()
        .map(|job| job.id.clone())
        .unwrap_or_default();
    let estimated_bytes = lock(&state.estimates)
        .get(&estimate_key(&spec))
        .map(SizeEstimate::middle_bytes);
    let context = match context(app, &state) {
        Ok(context) => context,
        Err(error) => return JobEvent::Failed { error },
    };
    let last_event = runner::run(
        &context,
        &job_id,
        &spec,
        estimated_bytes,
        cancelled,
        |event| {
            let _ = events.send(event);
        },
    )
    .await;
    if let JobEvent::Done { output, .. } = &last_event {
        *lock(&state.result) = Some(PathBuf::from(output));
    }
    last_event
}
