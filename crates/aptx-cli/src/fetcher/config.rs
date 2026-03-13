/// Configuration for the fetch manager.
#[derive(Debug, Clone)]
pub struct FetchConfig {
    /// Maximum concurrent downloads.
    pub max_concurrent: usize,
    /// Chunk size for HTTP range requests in bytes (default: 2 MiB).
    pub chunk_size: u64,
    /// Maximum retry attempts per chunk.
    pub max_retries: u32,
    /// Base delay for exponential backoff in milliseconds.
    pub retry_base_delay_ms: u64,
    /// Connection timeout in seconds.
    pub connect_timeout_secs: u64,
    /// Read timeout in seconds per chunk.
    pub read_timeout_secs: u64,
}

impl Default for FetchConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 16,
            chunk_size: 2 * 1024 * 1024, // 2 MiB
            max_retries: 3,
            retry_base_delay_ms: 500,
            connect_timeout_secs: 30,
            read_timeout_secs: 60,
        }
    }
}
