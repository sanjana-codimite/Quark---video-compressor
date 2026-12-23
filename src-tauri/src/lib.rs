mod commands;
mod state;

use quark_core::infra::ffmpeg::ProcessGuard;
use quark_core::infra::files::empty_folder;
use state::{cache_dir, AppState};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            for name in ["previews", "jobs"] {
                empty_folder(&cache_dir(app.handle(), name)?);
            }
            app.manage(AppState {
                guard: ProcessGuard::new()?,
                active: Mutex::new(None),
                preview: Mutex::new(None),
                estimate: Mutex::new(None),
                source: Mutex::new(None),
                estimates: Mutex::new(HashMap::new()),
                result: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::media::probe_video,
            commands::media::get_filmstrip,
            commands::media::get_frame,
            commands::media::make_preview,
            commands::media::estimate_size,
            commands::media::suggest_output,
            commands::jobs::start_job,
            commands::jobs::cancel_job,
            commands::jobs::discard_result,
            commands::settings::load_settings,
            commands::settings::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Quark");
}
