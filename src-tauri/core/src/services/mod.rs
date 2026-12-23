//! The use cases. Each one combines the pure rules with FFmpeg and files.

pub mod estimate;
pub mod preview;
pub mod probe;
pub mod runner;

use crate::infra::ffmpeg::ProcessGuard;
use std::path::PathBuf;

/// What the use cases need from the app that calls them.
pub struct Context<'a> {
    pub guard: &'a ProcessGuard,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    /// Images for the interface, and short samples while they are measured.
    pub previews_dir: PathBuf,
    /// One subfolder for each job.
    pub jobs_dir: PathBuf,
}
