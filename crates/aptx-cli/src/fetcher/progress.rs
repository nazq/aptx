use std::path::PathBuf;

use tokio::sync::mpsc;

/// Events emitted during download operations.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum FetchEvent {
    /// A download has started.
    Started {
        uri: String,
        dest: PathBuf,
        total_bytes: u64,
    },
    /// Progress update for a download.
    Progress {
        uri: String,
        bytes_downloaded: u64,
        total_bytes: u64,
    },
    /// A download completed successfully.
    Completed { uri: String, dest: PathBuf },
    /// A download failed.
    Failed { uri: String, error: String },
    /// A retry attempt is being made.
    Retry {
        uri: String,
        attempt: u32,
        max_retries: u32,
        error: String,
    },
}

/// Channel-based progress reporter.
#[derive(Clone)]
pub struct ProgressReporter {
    tx: mpsc::UnboundedSender<FetchEvent>,
}

impl ProgressReporter {
    pub fn new(tx: mpsc::UnboundedSender<FetchEvent>) -> Self {
        Self { tx }
    }

    pub fn send(&self, event: FetchEvent) {
        // Ignore send errors — receiver may have been dropped
        let _ = self.tx.send(event);
    }
}

/// Create a progress channel pair.
pub fn progress_channel() -> (ProgressReporter, mpsc::UnboundedReceiver<FetchEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    (ProgressReporter::new(tx), rx)
}
