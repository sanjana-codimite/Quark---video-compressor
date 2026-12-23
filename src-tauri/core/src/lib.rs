//! Everything Quark does, without any user interface code.
//!
//! `services` holds the use cases, `domain` the pure rules, and `infra` the
//! contact with FFmpeg and the file system. This crate never depends on Tauri.

pub mod domain;
pub mod error;
pub mod infra;
pub mod services;
