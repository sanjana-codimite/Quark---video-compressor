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
