pub mod allocate;
pub mod config;
pub mod downloader;
pub mod error;
pub mod hash;
pub mod progress;
pub mod retry;

pub use config::FetchConfig;
pub use progress::{progress_channel, FetchEvent};

use std::path::PathBuf;

/// A download job specification.
#[derive(Debug, Clone)]
pub struct FetchJob {
    pub uri: String,
    pub dest: PathBuf,
    pub expected_size: Option<u64>,
    pub expected_sha256: Option<String>,
}

/// Result of a completed download.
#[derive(Debug)]
#[allow(dead_code)]
pub struct FetchResult {
    pub dest: PathBuf,
    pub bytes: u64,
}
