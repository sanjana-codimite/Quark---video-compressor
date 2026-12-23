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
