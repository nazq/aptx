//! File-based logging for aptx.
//!
//! All log output goes to a file (default `/var/log/aptx.log`) so it never
//! interferes with the TUI. The guard returned by `init()` must be held
//! alive for the duration of the program to ensure buffered writes are flushed.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

/// Initialise file-based logging. Returns a guard that flushes on drop.
///
/// If the log level is "off" or the file cannot be opened, logging is
/// silently disabled and a no-op guard is returned.
pub fn init(level: &str, path: &Path) -> Option<WorkerGuard> {
    if level.eq_ignore_ascii_case("off") {
        return None;
    }

    let dir = path.parent().unwrap_or(Path::new("/tmp"));
    let filename = path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("aptx.log"));

    let file_appender = tracing_appender::rolling::never(dir, filename);
    let (writer, guard) = tracing_appender::non_blocking(file_appender);

    // Scope the requested level to our crates; keep third-party crates at WARN
    // to avoid hyper/reqwest/tokio noise flooding the log.
    let filter_str = format!("warn,aptx={level},aptx_fetch={level},aptx_cli={level}");
    let filter = EnvFilter::try_new(&filter_str).unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .with_target(true)
        .with_thread_ids(false)
        .with_file(true)
        .with_line_number(true)
        .init();

    Some(guard)
}
