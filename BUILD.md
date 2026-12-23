# Quark: complete build file (write-only edition)

Quark is a free, open-source Windows desktop app that makes videos smaller while keeping them looking good. It also trims, resizes and converts. Everything runs on the user's computer: no upload, no account, no file size limit.

This file contains everything needed to write the app: rules, decisions, architecture, reference code, FFmpeg commands, UI design, config files, GitHub builds and test lists.

---

## 1. Rules for the AI tool. Read this first

### STRICT RULE: WRITE FILES ONLY

This laptop is only for writing code. Running or installing things on it breaks its security rules.

- **Do not run any commands.** No npm, npx, node, cargo, rustup, tauri, winget, PowerShell, scripts, tests, dev servers, builds or git.
- **Do not install or download anything.**
- **Only create, read and edit files inside this folder.**
- If a command seems necessary, put it in a GitHub workflow instead.
- If a command tool is blocked, that is intentional. Do not look for a way around it and do not ask for permission.
- Commands shown in this file are run by GitHub Actions or by the owner, never by you.

All building and testing happens on GitHub Actions and on another Windows laptop.

### Write the whole app in one go

1. Read this file to the end before creating anything.
2. Write every file in the order given in section 13. Do not stop for approval between steps.
3. Write complete code. No TODOs, placeholders, empty functions, "coming soon" text or fake data.
4. Copy the reference code in section 5 and the config files in section 10 as they are. Their structure has been compiled.
5. If you reach your output limit, stop after a complete file. When told to continue, compare the folder with the tree in section 4 and write what is missing.
6. If two instructions conflict, this section wins.

### Check by reading, because you cannot compile

After each step in section 13, re-read the files you wrote and check that:

- every import points to a file and name that exist
- every Rust module is declared with `mod`
- every package used is listed in `package.json` or the right `Cargo.toml`
- every Tauri command is registered in `generate_handler!`, and its name and argument names match `src/lib/api.ts` (Rust `job_id` is `jobId` in TypeScript)
- Rust and TypeScript types have the same fields
- every plugin or window call has its permission in `capabilities/default.json`
- no `MutexGuard`, `watch::Ref` or similar guard is held across an `.await`

Use only library functions you are certain exist in the listed versions. If unsure, use the Rust or browser standard library instead.

### When finished, report

1. The files created.
2. Every place you are unsure will compile.
3. Anything in this file that you could not do.

Do not run git, and do not say the app was tested or works.

---

## 2. Decisions

| Topic | Choice | Why |
|---|---|---|
| Platform | Windows 10 and 11, 64-bit | The requested target |
| App framework | Tauri 2 | Small app shell, native Windows webview, good fit for a custom glass UI |
| Core language | **Rust** | Fast, safe process and file handling; one small program with no runtime to install |
| UI | **React + TypeScript + Tailwind CSS 4** | Easiest way to build this style of interface |
| Video engine | **FFmpeg 9.1**, run as a separate process | Free, and includes all the encoders needed |
| Installer | NSIS `.exe`, installs for the current user | No administrator rights needed |
| Builds | GitHub Actions only | GitHub builds the installer on every push. Nothing is built on the laptop where the code is written |
| Licence | GPL-3.0-or-later | Matches the bundled GPL build of FFmpeg |

Do not use Tauri 3. It is still in alpha at the time of writing.

---

## 3. Features

### In version 1

**Compress**
- Drag and drop a video, or browse for one.
- Three quality presets: High quality, Balanced (default), Smallest.
- Target size mode, for example "make this fit in 25 MB".
- Estimated final size before starting.
- Before/after preview with a draggable slider.
- Codec choice in plain words: "Plays everywhere", "Smaller file", "Smallest file".
- Speed choice: Faster, Normal, Best compression.
- Warning when a video is already heavily compressed.

**Trim**
- Filmstrip with draggable start and end handles, plus typed times.
- Exact trim (re-encodes) or Quick trim (instant, no quality loss, less precise start).

**Resize and convert**
- Resize to 2160p, 1440p, 1080p, 720p or 480p. Never enlarges a video.
- Change frame rate: keep, 60, 30 or 24.
- Convert to MP4, MKV, WebM or GIF.
- Extract audio to MP3, M4A or WAV.
- Changes the container without re-encoding whenever possible.

**Everywhere**
- Live progress: percent, time left, speed, current size.
- Cancel at any time. Unfinished files are removed.
- Result screen with before/after size and "Show in folder".
- The original file is never changed, overwritten or deleted.
- HDR, rotation, subtitles and multiple audio tracks are handled.

Trim, resize, frame rate and compression can be combined. They always run as **one** encode from the original, because every extra encode loses quality.

### Not in version 1

Batch queue, automatic quality search (VMAF), graphics card encoding, automatic updates, dark theme, macOS and Linux. The architecture leaves room for each one.

---

## 4. Architecture

```text
┌──────────────────────────── React UI (src/) ───────────────────────────┐
│ screens → components → stores (Zustand) → lib/api.ts (typed calls)     │
└───────────────────────────────┬────────────────────────────────────────┘
              Tauri commands (request) + Channel (progress events)
┌───────────────────────────────▼──── quark (src-tauri/src/) ────────────┐
│ commands/   thin entry points: call quark-core, send events to the UI  │
└───────────────────────────────┬────────────────────────────────────────┘
┌───────────────────────────────▼──── quark-core (src-tauri/core/) ──────┐
│ services/   use cases: probe, estimate, preview, run job               │
│ domain/     pure rules: types, presets, bitrate maths, argument lists  │
│ infra/      outside world: FFmpeg process, files, settings             │
└───────────────────────────────┬────────────────────────────────────────┘
                     ffmpeg.exe / ffprobe.exe (bundled)
```

**Rules**

1. There are two Rust packages. `quark-core` holds all logic and **must not depend on Tauri**. `quark` is the thin Tauri app. This keeps tests fast, and avoids a known problem where test programs linked to Tauri can fail to start on Windows.
2. **All Rust tests go in `quark-core`.** Do not write tests in the `quark` package.
3. `domain/` is pure. It does not start processes or touch files.
4. Dependencies point inward: `commands → services → domain`. `services` may use `infra`. `domain` uses neither.
5. The UI never builds FFmpeg arguments. It sends a `JobSpec`, and Rust validates it and builds the arguments.
6. Never build a command as one string and never use a shell. Pass each argument separately.
7. Only `lib/api.ts` may call `invoke`.
8. One encode runs at a time. A second `start_job` returns the error `Busy`. Starting a job cancels any running preview or estimate.
9. No `unwrap()` or `expect()` outside tests and app start-up. Return `AppError`.
10. `quark-core` receives folder and tool paths as parameters. Only the `quark` package asks Tauri for them.

### Folder structure

```text
quark/
├─ .github/workflows/        test-build.yml, release.yml
├─ icon.png                  square app icon
├─ scripts/fetch-ffmpeg.ps1
├─ src/
│  ├─ main.tsx, App.tsx
│  ├─ styles/theme.css
│  ├─ lib/                   api.ts, types.ts, format.ts, errors.ts,
│  │                         format.test.ts, errors.test.ts
│  ├─ stores/                videoStore.ts, jobStore.ts, settingsStore.ts,
│  │                         jobStore.test.ts
│  ├─ components/            TitleBar, SideRail, PresetBar, GlassPanel, Card,
│  │                         Segmented, Toggle, Slider, DropZone,
│  │                         CompareSlider, Filmstrip, ProgressCard,
│  │                         ResultCard, ErrorCard (.tsx)
│  └─ screens/               Compress.tsx, Trim.tsx, Convert.tsx, Settings.tsx
├─ src-tauri/
│  ├─ Cargo.toml             package "quark" and the workspace
│  ├─ build.rs, tauri.conf.json
│  ├─ capabilities/default.json
│  ├─ src/
│  │  ├─ main.rs, lib.rs, state.rs
│  │  └─ commands/           mod.rs, media.rs, jobs.rs, settings.rs
│  └─ core/
│     ├─ Cargo.toml          package "quark-core"
│     ├─ src/
│     │  ├─ lib.rs, error.rs
│     │  ├─ domain/          mod.rs, media.rs, job.rs, presets.rs, bitrate.rs,
│     │  │                   filters.rs, args.rs, naming.rs, progress.rs
│     │  ├─ services/        mod.rs, probe.rs, preview.rs, estimate.rs, runner.rs
│     │  └─ infra/           mod.rs, ffmpeg.rs, awake.rs, files.rs, settings.rs
│     └─ tests/encode.rs     tests with the real FFmpeg
├─ .gitignore, THIRD_PARTY.md, README.md, BUILD.md
└─ package.json, tsconfig.json, vite.config.ts, biome.json, index.html
```

**Created by GitHub, so do not write them:** `src-tauri/icons/`, `src-tauri/vendor/ffmpeg/`, `src-tauri/gen/`, `dist/`, `node_modules/`, `package-lock.json` and `Cargo.lock`.

---

## 5. Types, commands and reference code

The structure of the code in this section has been compiled, and the FFmpeg runner and JSON format have been tested. Copy it as it is, then write the rest around it.

### 5.1 `src-tauri/core/src/error.rs`

```rust
use serde::Serialize;

#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[serde(
    tag = "code",
    rename_all = "PascalCase",
    rename_all_fields = "camelCase"
)]
pub enum AppError {
    #[error("file not found")]
    FileNotFound,
    #[error("no video stream")]
    NotAVideo,
    #[error("unreadable media")]
    Unreadable,
    #[error("not enough space on {drive}")]
    NoSpace { drive: String, needed_bytes: u64 },
    #[error("no permission to write")]
    NoPermission,
    #[error("target size too small")]
    TargetTooSmall {
        target_mb: f64,
        min_mb: f64,
        suggested_resize: Option<u32>,
    },
    #[error("another job is running")]
    Busy,
    #[error("invalid job: {reason}")]
    InvalidJob { reason: String },
    #[error("encode failed")]
    EncodeFailed { details: String },
}

pub type AppResult<T> = Result<T, AppError>;
```

### 5.2 `src-tauri/core/src/domain/job.rs`

Every enum with data needs `tag`, `rename_all` **and** `rename_all_fields`. Without the last one, fields such as `job_id` reach the UI with the wrong name.

```rust
use crate::error::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trim {
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub input: String,
    pub output: String,
    pub kind: JobKind,
    pub trim: Option<Trim>,
    pub resize: Option<u32>,
    pub fps: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobKind {
    Video {
        container: Container,
        codec: Codec,
        speed: Speed,
        rate: RateMode,
    },
    QuickTrim,
    Remux {
        container: Container,
    },
    Gif {
        width: u32,
        fps: u32,
    },
    Audio {
        format: AudioFormat,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Codec {
    H264,
    H265,
    Av1,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Speed {
    Faster,
    Normal,
    Best,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AudioFormat {
    Mp3,
    M4a,
    Wav,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum QualityPreset {
    High,
    Balanced,
    Smallest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RateMode {
    Quality { preset: QualityPreset },
    TargetSize { megabytes: f64 },
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobEvent {
    Started {
        job_id: String,
    },
    Progress {
        percent: f32,
        eta_sec: Option<u64>,
        speed: Option<f32>,
        size_bytes: u64,
        pass: u8,
        passes: u8,
    },
    Verifying,
    Done {
        output: String,
        size_bytes: u64,
        original_bytes: u64,
    },
    Failed {
        error: AppError,
    },
    Cancelled,
}
```

### 5.3 `src-tauri/core/src/domain/media.rs`

Add `#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]` and `#[serde(rename_all = "camelCase")]` to every type here.

```rust
pub struct MediaInfo {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub duration_sec: f64,
    pub container: String,
    pub video: VideoStream,
    pub audio: Vec<AudioStream>,
    pub subtitles: Vec<SubtitleStream>,
    pub warnings: Vec<MediaWarning>, // AlreadyCompressed, DolbyVision, ImageSubtitles, Interlaced
}

pub struct VideoStream {
    pub codec: String,
    pub width: u32,          // as displayed, after rotation
    pub height: u32,
    pub fps: f64,
    pub bitrate: Option<u64>,
    pub pix_fmt: String,
    pub hdr: Hdr,            // None, Hdr10, Hlg
    pub interlaced: bool,
}

pub struct AudioStream { pub index: u32, pub codec: String, pub channels: u32, pub bitrate: Option<u64>, pub language: Option<String> }
pub struct SubtitleStream { pub index: u32, pub codec: String, pub is_text: bool, pub language: Option<String> }

pub enum Hdr { None, Hdr10, Hlg }
pub enum MediaWarning { AlreadyCompressed, DolbyVision, ImageSubtitles, Interlaced }
```

### 5.4 `src-tauri/core/src/infra/ffmpeg.rs`

Use `run` for every FFmpeg call: jobs, previews, estimates and frames. For `ffprobe`, use `command(...)` with `.output().await`.

```rust
use crate::error::{AppError, AppResult};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

pub enum RunEnd {
    Finished,
    Cancelled,
}

/// Keeps child processes tied to this app: when the app ends, they end too.
pub struct ProcessGuard {
    #[cfg(windows)]
    job: win32job::Job,
}

impl ProcessGuard {
    #[cfg(windows)]
    pub fn new() -> AppResult<Self> {
        let mut info = win32job::ExtendedLimitInfo::new();
        info.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&info).map_err(failed)?;
        Ok(Self { job })
    }

    #[cfg(not(windows))]
    pub fn new() -> AppResult<Self> {
        Ok(Self {})
    }

    #[cfg(windows)]
    fn attach(&self, child: &tokio::process::Child) -> AppResult<()> {
        match child.raw_handle() {
            Some(handle) => self.job.assign_process(handle as isize).map_err(failed),
            None => Ok(()), // already finished
        }
    }

    #[cfg(not(windows))]
    fn attach(&self, _child: &tokio::process::Child) -> AppResult<()> {
        Ok(())
    }
}

fn failed(error: impl std::fmt::Display) -> AppError {
    AppError::EncodeFailed {
        details: error.to_string(),
    }
}

pub fn command(program: &Path, args: &[String], work_dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000 | 0x0000_4000);
    command
}

/// Runs FFmpeg and sends every stdout line to `on_line`.
pub async fn run(
    guard: &ProcessGuard,
    program: PathBuf,
    args: Vec<String>,
    work_dir: PathBuf,
    mut cancel: watch::Receiver<bool>,
    mut on_line: impl FnMut(&str) + Send,
) -> AppResult<RunEnd> {
    let mut child = command(&program, &args, &work_dir)
        .spawn()
        .map_err(failed)?;
    if let Err(error) = guard.attach(&child) {
        let _ = child.kill().await;
        return Err(error);
    }

    let stdout = child.stdout.take().ok_or_else(|| failed("no stdout"))?;
    let stderr = child.stderr.take().ok_or_else(|| failed("no stderr"))?;

    let errors = tokio::spawn(async move {
        let mut tail: VecDeque<String> = VecDeque::new();
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if tail.len() == 50 {
                tail.pop_front();
            }
            tail.push_back(line);
        }
        Vec::from(tail).join("\n")
    });

    let mut lines = BufReader::new(stdout).lines();
    loop {
        tokio::select! {
            // Turn the result into a bool here: holding it over an await is not Send.
            _ = async { cancel.wait_for(|stop| *stop).await.is_ok() } => {
                let _ = child.kill().await; // also waits, so the file is released
                return Ok(RunEnd::Cancelled);
            }
            line = lines.next_line() => match line {
                Ok(Some(line)) => on_line(&line),
                _ => break,
            }
        }
    }

    let status = child.wait().await.map_err(failed)?;
    let details = errors.await.unwrap_or_default();
    if status.success() {
        Ok(RunEnd::Finished)
    } else {
        Err(AppError::EncodeFailed { details })
    }
}
```

### 5.5 `src-tauri/core/src/infra/awake.rs`

```rust
use std::sync::mpsc;

/// Keeps the PC awake until dropped.
///
/// Windows ties this setting to one thread, and async tasks can move between
/// threads, so a dedicated thread owns it.
pub struct StayAwake {
    _stop: mpsc::Sender<()>,
}

impl StayAwake {
    pub fn start() -> Self {
        let (stop, wait) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _awake = keepawake::Builder::default()
                .idle(true)
                .reason("Processing a video")
                .app_name("Quark")
                .app_reverse_domain("io.github.sanjana-codimite.quark")
                .create();
            let _ = wait.recv(); // returns when StayAwake is dropped
        });
        Self { _stop: stop }
    }
}
```

### 5.6 `src-tauri/src/state.rs`

```rust
use quark_core::error::{AppError, AppResult};
use quark_core::infra::ffmpeg::ProcessGuard;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

pub struct ActiveJob {
    pub id: String,
    pub cancel: watch::Sender<bool>,
}

pub struct AppState {
    pub guard: ProcessGuard,
    pub active: Mutex<Option<ActiveJob>>,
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
```

### 5.7 `src-tauri/src/commands/jobs.rs`

```rust
use crate::state::{ActiveJob, AppState};
use quark_core::domain::job::{JobEvent, JobSpec};
use quark_core::error::{AppError, AppResult};
use quark_core::infra::awake::StayAwake;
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

/// Validates, encodes, verifies and renames. Returns the last event:
/// `Done`, `Failed` or `Cancelled`.
async fn run_job(
    app: &AppHandle,
    spec: JobSpec,
    cancelled: watch::Receiver<bool>,
    events: &Channel<JobEvent>,
) -> JobEvent {
    // Write this in full.
}
```

### 5.8 `src-tauri/src/lib.rs`, `main.rs` and `build.rs`

Register the other commands from the table in 5.10 in the same way.

```rust
// lib.rs
mod commands;
mod state;

use quark_core::infra::ffmpeg::ProcessGuard;
use state::AppState;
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
            app.manage(AppState {
                guard: ProcessGuard::new()?,
                active: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::jobs::start_job,
            commands::jobs::cancel_job,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Quark");
}
```

```rust
// main.rs
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    quark_lib::run();
}
```

```rust
// build.rs
fn main() {
    tauri_build::build()
}
```

### 5.9 TypeScript

`src/lib/types.ts`. Add `MediaInfo` and `Settings` to match Rust.

```ts
export type Container = "mp4" | "mkv" | "webm";
export type Codec = "h264" | "h265" | "av1";
export type Speed = "faster" | "normal" | "best";
export type QualityPreset = "high" | "balanced" | "smallest";
export type AudioFormat = "mp3" | "m4a" | "wav";

export type RateMode =
  | { type: "quality"; preset: QualityPreset }
  | { type: "targetSize"; megabytes: number };

export type JobKind =
  | { type: "video"; container: Container; codec: Codec; speed: Speed; rate: RateMode }
  | { type: "quickTrim" }
  | { type: "remux"; container: Container }
  | { type: "gif"; width: number; fps: number }
  | { type: "audio"; format: AudioFormat };

export interface JobSpec {
  input: string;
  output: string;
  kind: JobKind;
  trim: { startSec: number; endSec: number } | null;
  resize: number | null;
  fps: number | null;
}

export type AppError =
  | { code: "FileNotFound" | "NotAVideo" | "Unreadable" | "NoPermission" | "Busy" }
  | { code: "NoSpace"; drive: string; neededBytes: number }
  | { code: "TargetTooSmall"; targetMb: number; minMb: number; suggestedResize: number | null }
  | { code: "InvalidJob"; reason: string }
  | { code: "EncodeFailed"; details: string };

export type JobEvent =
  | { type: "started"; jobId: string }
  | {
      type: "progress";
      percent: number;
      etaSec: number | null;
      speed: number | null;
      sizeBytes: number;
      pass: number;
      passes: number;
    }
  | { type: "verifying" }
  | { type: "done"; output: string; sizeBytes: number; originalBytes: number }
  | { type: "failed"; error: AppError }
  | { type: "cancelled" };
```

`src/lib/api.ts`. Add the other commands in the same style.

```ts
import { Channel, invoke } from "@tauri-apps/api/core";
import type { JobEvent, JobSpec } from "./types";

export function startJob(spec: JobSpec, onEvent: (event: JobEvent) => void): Promise<string> {
  const channel = new Channel<JobEvent>();
  channel.onmessage = onEvent;
  return invoke<string>("start_job", { spec, onEvent: channel });
}
```

A rejected `invoke` returns an `AppError` object, not a JavaScript `Error`.

Show image files returned by Rust with `convertFileSrc(path)` from `@tauri-apps/api/core`. Receive dropped files with `getCurrentWebview().onDragDropEvent(...)` from `@tauri-apps/api/webview`, because normal browser drop events do not give file paths.

### 5.10 Commands

| Command | Input | Returns |
|---|---|---|
| `probe_video` | path | `MediaInfo` |
| `get_filmstrip` | path | 12 image paths |
| `get_frame` | path, seconds | image path |
| `make_preview` | `JobSpec`, seconds | original image, compressed image |
| `estimate_size` | `JobSpec` | low and high bytes |
| `suggest_output` | input path, `JobKind` | free output path |
| `start_job` | `JobSpec`, `Channel<JobEvent>` | job id |
| `cancel_job` | job id | nothing |
| `load_settings` / `save_settings` | `Settings` | `Settings` |

**Job states:** `Idle → Encoding → Verifying → Done`, with `Failed` and `Cancelled` reachable from `Encoding` and `Verifying`.

---

## 6. Compression settings

### Quality (CRF)

A lower CRF means better quality and a bigger file. The numbers are not comparable between codecs.

| Preset | H.264 | H.265 | AV1 |
|---|---|---|---|
| High quality | 18 | 20 | 26 |
| **Balanced** | 21 | 23 | 32 |
| Smallest | 26 | 28 | 40 |

### Speed

| Speed | H.264 `-preset` | H.265 `-preset` | AV1 `-preset` |
|---|---|---|---|
| Faster | `fast` | `fast` | `10` |
| **Normal** | `medium` | `medium` | `8` |
| Best compression | `slow` | `slow` | `5` |

Defaults: H.265, Balanced, Normal. "Best compression" makes smaller files but can take several times longer.

### Codec names in the UI

| Label | Codec | Note shown to the user |
|---|---|---|
| Plays everywhere | H.264 | Largest files. Best for sharing with anyone. |
| Smaller file | H.265 | Good default. Some older devices and Windows PCs need an extra codec to play it. |
| Smallest file | AV1 | Best for newer devices. Not available with a target size. |

### Container rules

| Container | Video | Audio |
|---|---|---|
| MP4 | H.264, H.265, AV1 | Copy AAC, MP3 and AC-3. Convert anything else to AAC. |
| MKV | H.264, H.265, AV1 | Copy |
| WebM | AV1 only | Copy Opus. Convert anything else to Opus. |

AAC and Opus bitrate when converting: 128 kbit/s for mono and stereo, 384 kbit/s for surround.

---

## 7. FFmpeg rules

Every command starts with:

```text
ffmpeg -hide_banner -loglevel error -nostdin -y -progress pipe:1 -nostats
```

`-y` is safe here only because the app always writes to its own new `.partial` file.

### 7.1 Compress by quality

```text
-i INPUT -map 0:v:0 -map 0:a? -map 0:s?
-vf FILTERS -fps_mode vfr
-c:v libx265 -preset medium -crf 23 -pix_fmt yuv420p -tag:v hvc1 -x265-params log-level=error
-c:a copy -c:s mov_text
-map_metadata 0 -map_chapters 0 -movflags +faststart
OUTPUT.partial.mp4
```

- H.264: `-c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p`
- AV1: `-c:v libsvtav1 -preset 8 -crf 32 -pix_fmt yuv420p10le`
- Use `-tag:v hvc1` only for H.265 in MP4. It is needed for playback on Apple devices.
- Use `-movflags +faststart` only for MP4.
- Map the first real video stream. Skip streams marked `attached_pic`, which are cover images.

### 7.2 Filter order

Add only the filters that are needed, in this order:

1. **Deinterlace** if the source is interlaced: `bwdif`
2. **HDR to SDR** if needed (7.7)
3. **Frame rate** if lower than the source: `fps=30`
4. **Resize**, which works for landscape and portrait and never enlarges:
   ```text
   scale=w='if(gte(iw,ih),-2,min(iw,720))':h='if(gte(iw,ih),min(ih,720),-2)':flags=lanczos
   ```
5. **Even dimensions**, always added last: `crop=trunc(iw/2)*2:trunc(ih/2)*2`

FFmpeg applies phone rotation automatically when re-encoding. Do not rotate again.

### 7.3 Target size

Only for H.264 and H.265. One MB is 1,000,000 bytes.

```text
total_kbps = target_MB × 8000 × 0.98 / duration_sec
video_kbps = total_kbps − total audio_kbps
```

Convert audio to AAC (96 kbit/s if the target is tight, otherwise 128) so its size is known.

**Check if the target is realistic** using bits per pixel:

```text
bpp = video_kbps × 1000 / (width × height × fps)
```

Below 0.05 for H.264 or 0.03 for H.265, suggest the largest resolution that passes. If even 480p fails, tell the user the target is too small.

**H.264, two passes**

```text
Pass 1: -i INPUT -map 0:v:0 -vf FILTERS -fps_mode vfr -c:v libx264 -preset medium -b:v 900k -pass 1 -passlogfile pass -an -f null -
Pass 2: -i INPUT ...same video settings... -b:v 900k -pass 2 -passlogfile pass -c:a aac -b:a 96k OUTPUT
```

**H.265, two passes**

```text
Pass 1: ... -c:v libx265 -preset medium -b:v 900k -x265-params pass=1:stats=x265.log:log-level=error -an -f null -
Pass 2: ... -c:v libx265 -preset medium -b:v 900k -x265-params pass=2:stats=x265.log:log-level=error -tag:v hvc1 ... OUTPUT
```

- **Windows trap:** x265 uses `:` to separate options, so `stats=C:\...` breaks. Set the process working directory to the job's temporary folder and use the short name `x265.log`. Use full paths for input and output.
- Both passes must use the same trim, filters and `-fps_mode vfr`.
- If the result is above the target, repeat **pass 2 from the original** with `new_kbps = old_kbps × target / actual × 0.98`. Stop after two retries.

### 7.4 Trim

**Exact trim** is combined with any other video job:

```text
-ss START -i INPUT -t LENGTH ...normal encode options...
```

With exact trim, always re-encode audio instead of copying it, so sound and picture start together.

**Quick trim** copies the data:

```text
-ss START -i INPUT -t LENGTH -map 0:v:0 -map 0:a? -c copy -avoid_negative_ts make_zero OUTPUT
```

Quick trim can only cut at a keyframe, so the clip may start a few seconds early. Show this note: "Starts at the nearest earlier cut point, so you may get a few extra seconds."

### 7.5 Convert

| Output | Command after the input |
|---|---|
| Container change only | `-map 0:v:0 -map 0:a? -c copy` when both codecs are allowed by the table in section 6 |
| WebM | `-c:v libsvtav1 -preset 8 -crf 32 -pix_fmt yuv420p10le -c:a libopus -b:a 128k` |
| GIF | `-vf "fps=12,scale=480:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"` |
| MP3 | `-vn -c:a libmp3lame -q:a 2` |
| M4A | `-vn -c:a copy` if the source is AAC, otherwise `-c:a aac -b:a 192k` |
| WAV | `-vn -c:a pcm_s16le` |

Limit GIFs to 15 seconds, because longer ones are often larger than the video. Turn off audio extraction when the video has no sound.

### 7.6 Subtitles

- MP4: convert text subtitles with `-c:s mov_text`. MP4 cannot hold image subtitles (`hdmv_pgs_subtitle`, `dvd_subtitle`), so map only the text streams and offer MKV to keep the rest.
- MKV: `-c:s copy`, except convert `mov_text` to `srt`.
- WebM: convert text subtitles to `webvtt` and skip image subtitles.

### 7.7 HDR

Detect it with `color_transfer`: `smpte2084` is HDR10 and `arib-std-b67` is HLG.

- **H.265 or AV1:** keep HDR. Use `-pix_fmt yuv420p10le` and pass on the source's `-color_primaries`, `-color_trc` and `-colorspace`.
- **H.264, GIF and all preview images:** convert to SDR, and tell the user:
  ```text
  zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p
  ```
  For H.264, also set the output colour flags to `bt709`, not the source values.
- **Dolby Vision:** its extra data is lost when re-encoding. Warn the user before starting.

### 7.8 Progress

FFmpeg writes `key=value` lines to stdout. Each block ends with `progress=continue` or `progress=end`.

- `percent = out_time_us / (output duration × 1,000,000)`, limited to 0–100.
- `out_time_us` can be `N/A` at the start. Treat it as 0.
- With two passes, pass 1 covers 0–40% and pass 2 covers 40–100%.
- Send at most 5 updates per second to the UI.
- Read stderr at the same time as stdout, otherwise FFmpeg can freeze. Keep the last 50 lines for error details.

### 7.9 Before/after preview

1. Encode 2 seconds from the chosen time with the current settings, without audio, to a temporary MKV.
2. Take frame number 24 from the same 2 seconds of the original and from the sample:
   ```text
   ffmpeg -ss T -t 2 -i INPUT      -vf "select=eq(n\,24)" -frames:v 1 -update 1 original.png
   ffmpeg              -i SAMPLE   -vf "select=eq(n\,24)" -frames:v 1 -update 1 compressed.png
   ```
3. Show both at the same display size in `CompareSlider`.

Do not use the first frame. It is a keyframe, so it looks better than the rest of the video. If the frame rate changes, choose the original frame by time instead of by number. If fewer than 25 frames exist, use the middle one.

For target size mode, encode the sample with the calculated bitrate and label the preview "approximate".

### 7.10 Size estimate

Encode 2-second samples at 10%, 50% and 90% of the selected range. Use a single sample if the range is under 8 seconds.

```text
estimate = (sample bytes / sample seconds) × duration + audio bytes
```

Show a range of ±15%, for example "About 120–160 MB". Start 600 ms after the last change, cancel the previous estimate, and cache results by settings. In target size mode, show the target and skip the samples.

---

## 8. Files and processes

**Output**
- Default name: `name_compressed.mp4`, `name_trimmed.mp4` or `name_converted.webm`, in the same folder as the original.
- If the name exists, use `name_compressed (1).mp4`. Never overwrite.
- Reject an output path equal to the input path, including different letter case.
- Write to `name.partial.mp4`, verify, then rename. Delete the partial file on failure or cancel.
- Before starting, use `fs4::available_space` to check that the drive has free space for the estimate plus 10%.

**Verify before showing success**
1. FFmpeg exited with code 0.
2. `ffprobe` can read the file.
3. The expected streams exist.
4. The duration is within 1 second or 1% of what was expected, whichever is larger. Skip this for Quick trim, which can run longer.

**If the result is not at least 10% smaller** in a Compress job, say: "This video was already well compressed. The new file saves only 4%." Offer "Keep new file" and "Discard new file".

**Already compressed warning.** Show it when any of these is true:
- the `comment` tag contains `Compressed with Quark`
- H.264 below 0.05 bits per pixel
- H.265, VP9 or AV1 below 0.03 bits per pixel

Write that `comment` tag to output files only when the source has no comment of its own.

**Processes on Windows**
- The code in 5.4 hides the console window, lowers FFmpeg's priority and stops FFmpeg if the app closes or crashes.
- The code in 5.5 keeps the PC awake. Hold `StayAwake` for the whole job.
- The code in 5.6 cleans resource paths starting with `\\?\`, which FFmpeg may not accept.
- Closing the window during an encode asks for confirmation, using `getCurrentWindow().onCloseRequested(...)` and an in-app dialog.

**Temporary files** go in the app cache folder under `previews/` and `jobs/<id>/`. Empty both at start-up.

**Settings** are saved as `settings.json` in the app config folder: default codec, preset, speed, and output folder. If the file is damaged, use the defaults.

### Errors

| Code | Message shown |
|---|---|
| `FileNotFound` | This file has been moved or deleted. Choose it again. |
| `NotAVideo` | This file has no video in it. |
| `Unreadable` | This video is damaged or uses an unsupported format. |
| `NoSpace` | Not enough space on drive {drive}. About {size} is needed. |
| `NoPermission` | Quark can't save to this folder. Choose another one. |
| `TargetTooSmall` | {size} MB is too small for this video. Try at least {min} MB, or trim it. |
| `Busy` | Another video is being processed. |
| `InvalidJob` | These settings can't be used together. {reason} |
| `EncodeFailed` | The video could not be processed. Your original is unchanged. |

`EncodeFailed` has a "Copy details" button containing the last FFmpeg lines.

---

## 9. UI design

Light theme only. The look is frosted glass panels floating over a soft, warm background, inspired by the reference image. **Use the layout ideas, not its photo, logos or brand icons.** The background is drawn with CSS gradients.

### Layout

Window: 1200 × 800, minimum 980 × 680, no system title bar.

```text
        ╭──────────────────────────────────────────────────────────╮
        │ ◉ Quark      ( holiday.mp4 · 1.2 GB · 4K )     –  □  × │   floating top bar
        ╰──────────────────────────────────────────────────────────╯
 ╭───╮  ╭──────────────────────────────────────────────────────────╮
 │ ● │  │ ╭────────────────────────────╮  ╭──────────────────────╮ │
 │   │  │ │                            │  │ Estimated size       │ │
 │ ✂ │  │ │   Before    │    After     │  │ 310–420 MB           │ │
 │   │  │ │             ◂▸             │  │ from 1.2 GB          │ │
 │ ⇄ │  │ │                            │  ╰──────────────────────╯ │
 │   │  │ ╰────────────────────────────╯  ╭──────────────────────╮ │
 │   │  │ ╭─────────────╮╭─────────────╮  │ Resize      Original │ │
 │   │  │ │ File type   ││ Speed       │  │ Frame rate  Keep     │ │
 │ ⚙ │  │ │ Smaller file││ Normal      │  │ Save to     Videos   │ │
 ╰───╯  │ ╰─────────────╯╰─────────────╯  │ [ Compress video   ] │ │
 side   │                                 ╰──────────────────────╯ │
 rail   ╰──────────────────────────────────────────────────────────╯
              ╭──────────────────────────────────────────────╮
              │ High quality  (Balanced)  Smallest  Target size│        bottom preset bar
              ╰──────────────────────────────────────────────╯
```

- **Top bar:** app name, a pill with the current file, and window buttons. Empty areas drag the window.
- **Side rail:** Compress, Trim, Convert, and Settings at the bottom. The active item is a white circle. Every icon has a tooltip and an accessible name.
- **Main panel:** a grid of rounded cards.
- **Bottom bar:** quality presets on Compress. On Convert it holds MP4, MKV, WebM, GIF and Audio. On Trim it holds Exact and Quick. Hidden on Settings.

### Theme (`src/styles/theme.css`)

```css
@import "tailwindcss";

@theme {
  --font-sans: "Inter Variable", "Segoe UI", sans-serif;

  --color-ink: #1f2226;
  --color-muted: #50555c;
  --color-accent: #17703c;
  --color-warning: #8a5200;
  --color-danger: #b3261e;

  --radius-panel: 28px;
  --radius-card: 20px;
}

@layer base {
  body {
    color: var(--color-ink);
    background:
      radial-gradient(60% 70% at 15% 10%, #f4f0ea 0%, transparent 70%),
      radial-gradient(50% 60% at 90% 85%, #b9b0a4 0%, transparent 70%),
      linear-gradient(135deg, #e9e4dd, #cfc7bc);
    overflow: hidden;
    user-select: none;
  }
  :focus-visible { outline: 2px solid var(--color-accent); outline-offset: 2px; }
}

@layer components {
  .glass {
    background: rgb(255 255 255 / 0.62);
    border: 1px solid rgb(255 255 255 / 0.75);
    box-shadow: 0 18px 50px rgb(60 50 38 / 0.18);
    backdrop-filter: blur(24px) saturate(1.2);
  }
  .card {
    background: rgb(255 255 255 / 0.55);
    border: 1px solid rgb(255 255 255 / 0.7);
    border-radius: var(--radius-card);
    padding: 20px;
  }
}

@media (prefers-reduced-motion: reduce) {
  * { animation: none !important; transition: none !important; }
}
```

These colours keep text contrast above 4.5:1 on the glass, so do not make the glass more transparent or the text lighter.

### Rules

- Use `.glass` only on the top bar, side rail, main panel and bottom bar. Cards use `.card`, which has no blur. Too many blurred layers slow the app while encoding.
- Type sizes: 13 px labels, 15 px body, 18 px card titles, 32 px key numbers. Use tabular numbers for sizes, times and percentages.
- Selected pill: white background with ink text. Main button: accent background with white text. One main button per screen.
- Animations: 150–200 ms, only for state changes.
- Icons: `lucide-react`. Bundle Inter in the app and load nothing from the internet.
- All controls work with a keyboard. `CompareSlider` and `Filmstrip` handles move with the arrow keys.

### Screen states

| State | What the user sees |
|---|---|
| Empty | Large drop area: "Drop a video here", with a "Choose video" button |
| Dragging over | Drop area border turns accent colour |
| Reading file | Skeleton cards, no spinner over the whole screen |
| Ready | Settings, preview and estimate |
| Encoding | Settings locked. Large percent, progress bar, time left, speed, "Cancel" |
| Done | "1.2 GB → 340 MB", "72% smaller", "Show in folder", "Compress another" |
| Failed | Message from the error table, "Try again", "Copy details" |

On Trim, show still frames from `get_frame`, not a video player. The Windows webview cannot play every format, but FFmpeg can read a frame from nearly all of them.

---

## 10. Project files

Copy these files as they are. No lock files exist yet, so package versions are exact. Do not add `^` and do not change versions.

### `package.json`

```json
{
  "name": "quark",
  "private": true,
  "version": "1.0.0",
  "type": "module",
  "license": "GPL-3.0-or-later",
  "scripts": {
    "dev": "vite",
    "build": "tsc --noEmit && vite build",
    "check": "biome check src",
    "test": "vitest run",
    "tauri": "tauri",
    "setup": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-ffmpeg.ps1"
  },
  "dependencies": {
    "@fontsource-variable/inter": "5.3.2",
    "@tauri-apps/api": "2.13.0",
    "@tauri-apps/plugin-dialog": "2.9.0",
    "@tauri-apps/plugin-opener": "2.7.3",
    "lucide-react": "1.96.0",
    "react": "19.3.1",
    "react-dom": "19.3.1",
    "zustand": "5.1.1"
  },
  "devDependencies": {
    "@biomejs/biome": "2.6.12",
    "@tailwindcss/vite": "4.3.5",
    "@tauri-apps/cli": "2.13.1",
    "@types/react": "19.3.4",
    "@types/react-dom": "19.3.0",
    "@vitejs/plugin-react": "6.4.0",
    "tailwindcss": "4.3.5",
    "typescript": "7.1.2",
    "vite": "8.4.5",
    "vitest": "5.1.2"
  }
}
```

### `tsconfig.json`

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "jsx": "react-jsx",
    "strict": true,
    "noEmit": true,
    "skipLibCheck": true,
    "types": ["vite/client"]
  },
  "include": ["src"]
}
```

### `vite.config.ts`

```ts
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "es2022" },
  test: { include: ["src/**/*.test.ts"] },
});
```

### `biome.json`

```json
{
  "formatter": { "indentStyle": "space", "indentWidth": 2, "lineWidth": 100 }
}
```

### `src-tauri/Cargo.toml`

```toml
[workspace]
members = ["core"]

[package]
name = "quark"
version = "1.0.0"
edition = "2021"
license = "GPL-3.0-or-later"
description = "Make videos smaller while keeping them looking good"

[lib]
name = "quark_lib"
crate-type = ["rlib"]

[build-dependencies]
tauri-build = { version = "=2.8.1", features = [] }

[dependencies]
quark-core = { path = "core" }
tauri = { version = "=2.13.1", features = ["protocol-asset"] }
tauri-plugin-dialog = "=2.9.0"
tauri-plugin-opener = "=2.7.3"
tauri-plugin-single-instance = "=2.5.5"
tauri-plugin-window-state = "=2.5.1"
serde = { version = "=1.0.230", features = ["derive"] }
serde_json = "=1.0.157"
tokio = { version = "=1.55.0", features = ["sync"] }
uuid = { version = "=1.30.0", features = ["v4"] }
dunce = "=1.0.5"
```

### `src-tauri/core/Cargo.toml`

```toml
[package]
name = "quark-core"
version = "1.0.0"
edition = "2021"
license = "GPL-3.0-or-later"

[dependencies]
serde = { version = "=1.0.230", features = ["derive"] }
serde_json = "=1.0.157"
tokio = { version = "=1.55.0", features = ["process", "io-util", "sync", "time", "rt", "macros", "fs"] }
thiserror = "=2.0.23"
uuid = { version = "=1.30.0", features = ["v4"] }
fs4 = "=1.1.1"
keepawake = "=0.6.1"

[target.'cfg(windows)'.dependencies]
win32job = "=2.1.0"

[dev-dependencies]
tempfile = "=3.27.0"
tokio = { version = "=1.55.0", features = ["rt-multi-thread"] }
```

### `src-tauri/tauri.conf.json`

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Quark",
  "version": "1.0.0",
  "identifier": "io.github.sanjana-codimite.quark",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "Quark",
        "width": 1200,
        "height": 800,
        "minWidth": 980,
        "minHeight": 680,
        "center": true,
        "decorations": false
      }
    ],
    "security": {
      "csp": "default-src 'self'; img-src 'self' asset: http://asset.localhost data:; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self' ipc: http://ipc.localhost",
      "assetProtocol": {
        "enable": true,
        "scope": [
          "$APPCACHE/previews/**"
        ]
      }
    }
  },
  "bundle": {
    "active": true,
    "targets": [
      "nsis"
    ],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/icon.ico"
    ],
    "licenseFile": "vendor/ffmpeg/LICENSE.txt",
    "resources": {
      "vendor/ffmpeg/": "ffmpeg/",
      "../THIRD_PARTY.md": "THIRD_PARTY.md"
    },
    "windows": {
      "webviewInstallMode": {
        "type": "downloadBootstrapper"
      },
      "nsis": {
        "installMode": "currentUser",
        "installerIcon": "icons/icon.ico"
      }
    }
  }
}
```

The same name is used in `identifier` and in `awake.rs`. It should not change after the first release, because Windows keeps the app's settings under it.

The installer shows the GPL text that comes with FFmpeg, so no licence file has to be written by hand.

### `src-tauri/capabilities/default.json`

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:allow-start-dragging",
    "core:window:allow-minimize",
    "core:window:allow-toggle-maximize",
    "core:window:allow-close",
    "core:window:allow-destroy",
    "dialog:allow-open",
    "dialog:allow-save",
    "opener:allow-reveal-item-in-dir"
  ]
}
```

The UI gets no shell or file system permission. All of that stays in Rust.

### `icon.png`

The owner's app icon. It has to be exactly square, with a transparent background. GitHub turns it into the PNG and ICO files in `src-tauri/icons/`. Do not create those yourself.

### `scripts/fetch-ffmpeg.ps1`

Use the **full shared** build. The smaller "essentials" build has no fast AV1 encoder (SVT-AV1), and in the shared build `ffmpeg.exe` and `ffprobe.exe` use the same DLLs instead of duplicating them.

```powershell
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

# When PowerShell 7 starts this script in Windows PowerShell, as GitHub does, the
# module folders of version 7 come along and hide commands such as Get-FileHash.
$env:PSModulePath = Join-Path $PSHOME "Modules"

$version = "9.1"
$sha256  = "d010a19b78d5eae62dca8d4c7f195acd56dae8ed6fb85f72821edd9437da2898"
$name    = "ffmpeg-$version-full_build-shared"
$url     = "https://github.com/GyanD/codexffmpeg/releases/download/$version/$name.zip"

$root   = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root "src-tauri/vendor/ffmpeg"
$marker = Join-Path $target "VERSION"

if ((Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq $version)) {
  Write-Host "FFmpeg $version is already installed."
  exit 0
}

$temp = Join-Path ([IO.Path]::GetTempPath()) ("Quark-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $temp | Out-Null
try {
  $zip = Join-Path $temp "ffmpeg.zip"
  Write-Host "Downloading FFmpeg $version..."
  Invoke-WebRequest $url -OutFile $zip -UseBasicParsing

  $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($actual -ne $sha256) { throw "Checksum does not match: $actual" }

  Expand-Archive $zip -DestinationPath $temp
  if (Test-Path $target) { Remove-Item $target -Recurse -Force }
  New-Item -ItemType Directory -Force $target | Out-Null

  $source = Join-Path $temp $name
  Copy-Item (Join-Path $source "bin/*.dll") $target
  Copy-Item (Join-Path $source "bin/ffmpeg.exe") $target
  Copy-Item (Join-Path $source "bin/ffprobe.exe") $target
  Copy-Item (Join-Path $source "LICENSE") (Join-Path $target "LICENSE.txt")
  Set-Content $marker $version
  Write-Host "FFmpeg $version is ready."
}
finally {
  Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
```

### `.gitignore`

```text
node_modules/
dist/
src-tauri/target/
src-tauri/gen/
src-tauri/icons/
src-tauri/vendor/
*.partial.*
*.exe
```

Never commit FFmpeg or an `.exe`. Two of the FFmpeg DLLs are about 100 MB each, which is GitHub's limit for a single file.

---

## 11. Tests

Write these tests, but do not run them. GitHub runs them.

**Rust unit tests (in `quark-core`, inside each `domain/` file)**
- The full argument list for each codec, preset, container and job kind.
- Target size maths, the minimum size rule and the retry formula.
- Output naming, including existing files and names with spaces, `&`, `'` and non-English letters.
- Progress parsing, including `N/A` and incomplete lines.
- `JobSpec` validation: end before start, output equal to input, AV1 with target size, WebM with H.264.

**Rust integration tests (`src-tauri/core/tests/encode.rs`)** use the real FFmpeg from `concat!(env!("CARGO_MANIFEST_DIR"), "/../vendor/ffmpeg")`. Each test creates its own small video in a `tempfile` folder:

```text
ffmpeg -f lavfi -i testsrc2=s=1280x720:r=30:d=8 -f lavfi -i sine=d=8 -c:v libx264 -crf 12 -c:a aac sample.mp4
```

| Case | Expected |
|---|---|
| Each codec, Balanced | Valid file, same duration |
| Target size 1 MB | 1,000,000 bytes or less |
| Exact trim from 2 s to 5 s | 3 s, within 0.1 s |
| Odd size, 641 × 361 | Works, output 640 × 360 |
| Portrait 1080 × 1920 to 720p | 720 × 1280 |
| 640 × 360 to 720p | Stays 640 × 360 |
| Phone video with rotation | Upright, no rotation tag left |
| HDR10 with H.265 | 10-bit, still `smpte2084`, HDR10 brightness data kept |
| HDR10 with H.264 | 8-bit `bt709` |
| No audio, two audio tracks, text subtitles | All expected streams kept |
| Cancel at 50% | No partial file, no FFmpeg process left |

**UI tests (Vitest):** size and time formatting, error messages, job state changes.

### Test list for the other laptop

- [ ] The installer runs, and Quark opens with its own title bar.
- [ ] The window moves, minimises, maximises and closes.
- [ ] A dropped video shows its name, size and resolution.
- [ ] A real phone video compresses, plays correctly and is upright.
- [ ] The original video is unchanged.
- [ ] The before/after slider shows the same moment on both sides.
- [ ] Target size gives a file at or below the chosen size.
- [ ] Trim, resize, MP4, MKV, WebM, GIF and audio all work.
- [ ] Cancel removes the unfinished file. Task Manager shows no `ffmpeg.exe`.
- [ ] Closing the app during an encode asks first, then stops FFmpeg.
- [ ] A file name with spaces and non-English letters works.
- [ ] The interface stays smooth while encoding.

---

## 12. GitHub: build, download and release

The AI tool writes the two workflow files. **The owner does everything else in this section.**

### `.github/workflows/test-build.yml`

Runs on every push to `main`, and from a "Run workflow" button. Failed tests are reported but do not stop the installer from being made.

```yaml
name: Test build
on:
  push:
    branches: [main]
  workflow_dispatch:
permissions:
  contents: read
jobs:
  windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v7
      - uses: actions/setup-node@v7
        with:
          node-version: 22
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt
      - uses: swatinem/rust-cache@v2
        with:
          workspaces: src-tauri

      - name: Install packages
        run: npm install
      - name: Download FFmpeg
        run: npm run setup
      - name: Create icons
        run: npm run tauri icon icon.png

      - name: Check formatting (does not stop the build)
        continue-on-error: true
        run: npm run check
      - name: Check Rust formatting (does not stop the build)
        continue-on-error: true
        working-directory: src-tauri
        run: cargo fmt --all --check

      - name: Interface tests
        id: ui
        continue-on-error: true
        run: npm test
      - name: Core tests
        id: core
        continue-on-error: true
        working-directory: src-tauri
        run: cargo test -p quark-core

      - name: Build the installer
        run: npm run tauri build

      - name: Save the installer
        uses: actions/upload-artifact@v7
        with:
          name: Quark-setup
          path: src-tauri/target/release/bundle/nsis/*-setup.exe
          if-no-files-found: error
      - name: Save the lock files
        uses: actions/upload-artifact@v7
        with:
          name: lock-files
          path: |
            package-lock.json
            src-tauri/Cargo.lock

      - name: Report failed tests
        if: steps.ui.outcome == 'failure' || steps.core.outcome == 'failure'
        run: echo "::warning::The installer was built, but some tests failed. Open the test steps to see why."
```

### `.github/workflows/release.yml`

```yaml
name: Release
on:
  push:
    tags: ["v*"]
permissions:
  contents: write
jobs:
  windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v7
      - name: Check that the tag matches the app version
        shell: pwsh
        run: |
          $version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
          if ("v$version" -ne "${{ github.ref_name }}") {
            throw "Tag ${{ github.ref_name }} does not match app version $version"
          }
      - uses: actions/setup-node@v7
        with:
          node-version: 22
      - uses: dtolnay/rust-toolchain@stable
      - uses: swatinem/rust-cache@v2
        with:
          workspaces: src-tauri
      - run: npm install
      - run: npm run setup
      - run: npm run tauri icon icon.png
      - run: npm test
      - run: cargo test -p quark-core
        working-directory: src-tauri
      - uses: tauri-apps/tauri-action@v1
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        with:
          tagName: ${{ github.ref_name }}
          releaseName: "Quark ${{ github.ref_name }}"
          releaseBody: "Download the setup .exe file below and run it."
          releaseDraft: true
          prerelease: false
```

### Owner: first upload

Create an empty **public** repository called `quark` on GitHub, without a README. Then use GitHub Desktop, or run:

```powershell
git init
git add .
git commit -m "Quark 1.0.0"
git branch -M main
git remote add origin https://github.com/YOUR-NAME/quark.git
git push -u origin main
```

Then add the licence on the GitHub website: **Add file → Create new file**, type the name `LICENSE`, and choose the **GNU General Public License v3.0** template. Pull that change to the laptop before the next push.

### Owner: get the test `.exe`

1. Open the **Actions** tab and wait for **Test build** to finish.
2. On the other laptop, sign in to GitHub and open that build.
3. Under **Artifacts**, download **Quark-setup**. It is a ZIP with the setup `.exe` inside.
4. Run it and go through the test list in section 11.

### Owner: if the build fails

Open the failed step, copy the error, and give it to the AI tool with this message:

```text
The GitHub build failed with the error below. Follow section 1 of BUILD.md:
edit files only, and do not run or install anything. Find the cause, fix it,
and check the other files for the same mistake.

[paste the error here]
```

Expect a few rounds of this. The code has never been compiled before the first push.

### Owner: public release

1. Set the same version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/core/Cargo.toml` and `src-tauri/tauri.conf.json`, then push.
2. Create the tag, which starts the **Release** workflow:
   ```powershell
   git tag v1.0.0
   git push origin v1.0.0
   ```
3. Open **Releases**, check the draft and click **Publish release**. Anyone can now download it without signing in.

The app has no paid certificate, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**, but only for a file from your own repository.

Expect the installer to be roughly 65–80 MB and the installed app about 250 MB. Almost all of that is FFmpeg.

---

## 13. Writing order

Write everything in one go, in this order. After each step, do the reading checks from section 1, fix what you find, and continue without waiting.

1. **Project files:** everything in section 10, both workflows, `index.html`, `README.md`, `THIRD_PARTY.md`.
2. **Core rules:** `error.rs` and all of `domain/`, with unit tests.
3. **Core outside world:** all of `infra/`.
4. **Core services:** `probe.rs`, `runner.rs`, `estimate.rs`, `preview.rs`, then `tests/encode.rs`.
5. **Tauri app:** `state.rs`, all commands, `lib.rs`, `main.rs`, `build.rs`.
6. **UI base:** `theme.css`, `lib/`, `stores/` and their tests.
7. **UI components,** then the Compress, Trim, Convert and Settings screens, then `App.tsx` and `main.tsx`.
8. **Final review:**
   - Compare the folder with the tree in section 4.
   - Follow each feature in section 3 from its button to its FFmpeg arguments.
   - Check that every error in section 8 can reach the screen with its message.
   - Check that trim, resize and compress together run only one encode, apart from target size passes.
   - Check that no file contains "TODO", "Write this in full" or an empty function.

---

## 14. Licences

- `LICENSE`: the owner adds the GPL-3.0 text on GitHub (section 12). The AI tool does not write it.
- `THIRD_PARTY.md`: list FFmpeg 9.1 (GPL v3), built by gyan.dev, with links to the exact download, its source commit `https://github.com/FFmpeg/FFmpeg/commit/74e4393595`, and the main libraries (x264, x265, SVT-AV1, Opus, LAME, zimg). Also list Inter (SIL Open Font License) and Lucide (ISC).
- Settings has an "About" card showing the app version, FFmpeg version, licence and source link.
- Anyone who shares the app must also make the matching source code available, including FFmpeg's. If you ever publish it commercially, get legal advice first. H.264 and H.265 are also covered by patents in some countries.

---

## 15. README for the finished repository

Save this as `README.md`:

```markdown
# Quark

Make videos smaller without making them look worse. Free, open source and fully offline.

- Compress by quality or to an exact file size
- Compare before and after with a slider
- Trim, resize and convert to MP4, MKV, WebM or GIF
- Extract audio to MP3, M4A or WAV
- Your original video is never changed

## Install

1. Download the latest `-setup.exe` from [Releases](../../releases/latest).
2. Run it. If Windows shows "Windows protected your PC", choose **More info**, then **Run anyway**. The warning appears because the app has no paid certificate.

Works on 64-bit Windows 10 and 11.

## Which settings should I use?

| I want to | Choose |
|---|---|
| Keep it looking the same | High quality |
| Save space on most videos | Balanced |
| Fit an email or upload limit | Target size |
| Share with someone on an old device | "Plays everywhere" |

Always compress from the original video. Compressing the same video repeatedly makes it look worse each time.

## Build it yourself

You need Node.js 22.12+, Rust, and Visual Studio Build Tools with C++.

    npm install
    npm run setup
    npm run tauri icon icon.png
    npm run tauri dev

GitHub Actions also builds an installer on every push to `main`.

See [BUILD.md](BUILD.md) for the architecture and design.

## Licence

GPL-3.0-or-later. Uses [FFmpeg](https://ffmpeg.org). See [THIRD_PARTY.md](THIRD_PARTY.md).
```
