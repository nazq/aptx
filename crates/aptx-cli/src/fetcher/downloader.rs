use std::fs::File;
use std::io::{self, Write};
use std::os::unix::io::AsRawFd;
use std::sync::Arc;

use tokio::sync::Semaphore;
use tracing::{debug, info, warn};

use super::allocate::preallocate;
use super::config::FetchConfig;
use super::error::FetchError;
use super::hash::sha256_file;
use super::progress::{FetchEvent, ProgressReporter};
use super::retry::with_retry;
use super::{FetchJob, FetchResult};

/// Represents a byte range for a chunk download.
#[derive(Debug, Clone)]
pub struct ChunkRange {
    pub start: u64,
    pub end: u64, // inclusive
}

/// Split a file size into chunk ranges.
pub fn split_ranges(file_size: u64, chunk_size: u64) -> Vec<ChunkRange> {
    if file_size == 0 || chunk_size == 0 {
        return vec![];
    }

    let mut ranges = Vec::new();
    let mut offset = 0u64;

    while offset < file_size {
        let end = (offset + chunk_size - 1).min(file_size - 1);
        ranges.push(ChunkRange { start: offset, end });
        offset = end + 1;
    }

    ranges
}

/// Write all bytes at a specific offset using pwrite, handling short writes.
fn pwrite_all(file: &File, buf: &[u8], offset: u64) -> io::Result<()> {
    let fd = file.as_raw_fd();
    let mut written = 0usize;

    while written < buf.len() {
        let ptr = unsafe { buf.as_ptr().add(written) };
        let remaining = buf.len() - written;
        let off = offset + written as u64;

        let off_t_val = libc::off_t::try_from(off).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "offset exceeds off_t range")
        })?;

        let ret = unsafe { libc::pwrite(fd, ptr as *const libc::c_void, remaining, off_t_val) };

        if ret < 0 {
            return Err(io::Error::last_os_error());
        }
        if ret == 0 {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "pwrite returned 0",
            ));
        }

        written += ret as usize;
    }

    Ok(())
}

/// Download a single chunk via HTTP range request and write it to the file.
async fn download_chunk(
    client: &reqwest::Client,
    uri: &str,
    file: &Arc<File>,
    range: &ChunkRange,
    config: &FetchConfig,
) -> Result<u64, FetchError> {
    use futures_util::StreamExt;

    let range_header = format!("bytes={}-{}", range.start, range.end);

    let response = with_retry(config.max_retries, config.retry_base_delay_ms, || {
        let client = client.clone();
        let uri = uri.to_string();
        let range_header = range_header.clone();
        async move {
            let resp = client
                .get(&uri)
                .header("Range", &range_header)
                .send()
                .await?;

            let status = resp.status();
            if !(status.is_success() || status.as_u16() == 206) {
                return Err(FetchError::Http(resp.error_for_status().unwrap_err()));
            }

            Ok(resp)
        }
    })
    .await?;

    let mut stream = response.bytes_stream();
    let mut offset = range.start;
    let mut total_written = 0u64;

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result?;
        let bytes = chunk.as_ref();

        pwrite_all(file, bytes, offset)?;
        offset += bytes.len() as u64;
        total_written += bytes.len() as u64;
    }

    Ok(total_written)
}

/// Download a single file, optionally using range requests for parallel chunks.
///
/// When called via `download_many`, pass a shared semaphore to control total
/// concurrent connections across all files. When called standalone, pass `None`
/// and a per-file semaphore will be created.
#[allow(dead_code)]
pub async fn download_file(
    client: &reqwest::Client,
    job: &FetchJob,
    config: &FetchConfig,
    progress: Option<&ProgressReporter>,
) -> Result<FetchResult, FetchError> {
    download_file_inner(client, job, config, progress, None).await
}

async fn download_file_inner(
    client: &reqwest::Client,
    job: &FetchJob,
    config: &FetchConfig,
    progress: Option<&ProgressReporter>,
    shared_sem: Option<Arc<Semaphore>>,
) -> Result<FetchResult, FetchError> {
    let dest = &job.dest;
    let filename = dest
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();

    // Create parent directory if needed
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let file = Arc::new(File::create(dest)?);

    // Determine file size
    let total_bytes = if let Some(size) = job.expected_size {
        size
    } else {
        // HEAD request to get content length
        let resp = client.head(&job.uri).send().await?;
        resp.content_length().unwrap_or(0)
    };

    debug!(
        file = %filename,
        size = total_bytes,
        "starting download"
    );

    if let Some(reporter) = progress {
        reporter.send(FetchEvent::Started {
            uri: job.uri.clone(),
            dest: dest.clone(),
            total_bytes,
        });
    }

    let actual_bytes = if total_bytes == 0 {
        // Empty file or unknown size — simple GET
        let bytes = client.get(&job.uri).send().await?.bytes().await?;
        let mut f = file.as_ref();
        f.write_all(&bytes)?;
        bytes.len() as u64
    } else {
        // Pre-allocate disk space
        preallocate(&file, total_bytes)?;

        // Split into chunks
        let ranges = split_ranges(total_bytes, config.chunk_size);

        if ranges.len() <= 1 {
            // Single chunk — no range request needed, simple download
            debug!(file = %filename, "single chunk download");
            let bytes_downloaded =
                download_chunk(client, &job.uri, &file, &ranges[0], config).await?;
            if let Some(reporter) = progress {
                reporter.send(FetchEvent::Progress {
                    uri: job.uri.clone(),
                    bytes_downloaded,
                    total_bytes,
                });
            }
        } else {
            // Multiple chunks — download in parallel using tokio tasks
            debug!(file = %filename, chunks = ranges.len(), chunk_size = config.chunk_size, "parallel chunked download");
            let chunk_sem =
                shared_sem.unwrap_or_else(|| Arc::new(Semaphore::new(config.max_concurrent)));
            let mut handles = Vec::with_capacity(ranges.len());

            for range in ranges {
                let permit = chunk_sem
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|_| FetchError::Io(io::Error::other("chunk semaphore closed")))?;
                let client = client.clone();
                let uri = job.uri.clone();
                let file = Arc::clone(&file);
                let config = config.clone();

                let handle = tokio::spawn(async move {
                    let result = download_chunk(&client, &uri, &file, &range, &config).await;
                    drop(permit);
                    result
                });

                handles.push(handle);
            }

            let mut downloaded = 0u64;
            for handle in handles {
                let chunk_bytes = handle
                    .await
                    .map_err(|e| FetchError::Io(io::Error::other(e.to_string())))??;
                downloaded += chunk_bytes;

                if let Some(reporter) = progress {
                    reporter.send(FetchEvent::Progress {
                        uri: job.uri.clone(),
                        bytes_downloaded: downloaded,
                        total_bytes,
                    });
                }
            }
        }

        total_bytes
    };

    // Drop all Arc references so the file is fully closed before verification
    drop(file);

    // Verify size if we knew the expected size
    if total_bytes > 0 {
        let on_disk = std::fs::metadata(dest)?.len();
        if on_disk != total_bytes {
            warn!(file = %filename, expected = total_bytes, actual = on_disk, "size mismatch");
            return Err(FetchError::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "size mismatch for {}: expected {} bytes, got {}",
                    dest.display(),
                    total_bytes,
                    on_disk
                ),
            )));
        }
    }

    // Verify hash if expected
    if let Some(ref expected_hash) = job.expected_sha256 {
        let actual_hash = sha256_file(dest).await?;
        if &actual_hash != expected_hash {
            warn!(file = %filename, expected = %expected_hash, actual = %actual_hash, "hash mismatch");
            return Err(FetchError::HashMismatch {
                path: dest.clone(),
                expected: expected_hash.clone(),
                actual: actual_hash,
            });
        }
    }

    debug!(file = %filename, bytes = actual_bytes, "download complete");

    if let Some(reporter) = progress {
        reporter.send(FetchEvent::Completed {
            uri: job.uri.clone(),
            dest: dest.clone(),
        });
    }

    Ok(FetchResult {
        dest: dest.clone(),
        bytes: actual_bytes,
    })
}

/// Download multiple files concurrently, respecting the semaphore limit.
pub async fn download_many(
    jobs: Vec<FetchJob>,
    config: &FetchConfig,
    progress: Option<&ProgressReporter>,
) -> Vec<Result<FetchResult, FetchError>> {
    info!(
        files = jobs.len(),
        max_concurrent = config.max_concurrent,
        chunk_size = config.chunk_size,
        "starting parallel download batch"
    );
    let semaphore = Arc::new(Semaphore::new(config.max_concurrent));
    let client = match reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(config.connect_timeout_secs))
        .timeout(std::time::Duration::from_secs(config.read_timeout_secs))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            let msg = e.to_string();
            return jobs
                .iter()
                .map(|_| Err(FetchError::Io(io::Error::other(msg.clone()))))
                .collect();
        }
    };

    // Wrap the progress reporter in an Arc so spawned tasks can reference it
    let progress = progress.map(|p| Arc::new(p.clone()));

    let mut handles = Vec::with_capacity(jobs.len());

    for job in jobs {
        let permit = match semaphore.clone().acquire_owned().await {
            Ok(p) => p,
            Err(_) => {
                handles.push(tokio::spawn(async {
                    Err(FetchError::Io(io::Error::other(
                        "download semaphore closed",
                    )))
                }));
                continue;
            }
        };
        let client = client.clone();
        let config = config.clone();
        let progress = progress.clone();

        let sem_clone = semaphore.clone();
        let handle = tokio::spawn(async move {
            let progress_ref = progress.as_deref();
            let result =
                download_file_inner(&client, &job, &config, progress_ref, Some(sem_clone)).await;
            drop(permit);
            result
        });

        handles.push(handle);
    }

    let mut results = Vec::with_capacity(handles.len());
    for handle in handles {
        match handle.await {
            Ok(result) => results.push(result),
            Err(e) => results.push(Err(FetchError::Io(io::Error::other(e.to_string())))),
        }
    }

    let ok_count = results.iter().filter(|r| r.is_ok()).count();
    let err_count = results.iter().filter(|r| r.is_err()).count();
    let total_downloaded: u64 = results
        .iter()
        .filter_map(|r| r.as_ref().ok())
        .map(|r| r.bytes)
        .sum();
    if err_count > 0 {
        warn!(
            ok = ok_count,
            failed = err_count,
            "download batch finished with errors"
        );
    } else {
        info!(
            files = ok_count,
            bytes = total_downloaded,
            "download batch complete"
        );
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_ranges_exact() {
        let ranges = split_ranges(100, 50);
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0].start, 0);
        assert_eq!(ranges[0].end, 49);
        assert_eq!(ranges[1].start, 50);
        assert_eq!(ranges[1].end, 99);
    }

    #[test]
    fn test_split_ranges_remainder() {
        let ranges = split_ranges(100, 30);
        assert_eq!(ranges.len(), 4);
        assert_eq!(ranges[0].start, 0);
        assert_eq!(ranges[0].end, 29);
        assert_eq!(ranges[1].start, 30);
        assert_eq!(ranges[1].end, 59);
        assert_eq!(ranges[2].start, 60);
        assert_eq!(ranges[2].end, 89);
        assert_eq!(ranges[3].start, 90);
        assert_eq!(ranges[3].end, 99);
    }

    #[test]
    fn test_split_ranges_single_chunk() {
        let ranges = split_ranges(100, 200);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0].start, 0);
        assert_eq!(ranges[0].end, 99);
    }

    #[test]
    fn test_split_ranges_zero() {
        assert!(split_ranges(0, 100).is_empty());
        assert!(split_ranges(100, 0).is_empty());
    }

    #[test]
    fn test_split_ranges_one_byte() {
        let ranges = split_ranges(1, 1);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0].start, 0);
        assert_eq!(ranges[0].end, 0);
    }

    #[test]
    fn test_pwrite_all_writes_data() {
        let dir = std::env::temp_dir().join("aptx-fetch-test-pwrite");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pwrite_test.bin");

        let file = File::create(&path).unwrap();
        file.set_len(20).unwrap();

        pwrite_all(&file, b"hello", 0).unwrap();
        pwrite_all(&file, b"world", 10).unwrap();
        drop(file);

        let data = std::fs::read(&path).unwrap();
        assert_eq!(&data[0..5], b"hello");
        assert_eq!(&data[10..15], b"world");

        std::fs::remove_file(&path).unwrap();
        let _ = std::fs::remove_dir(&dir);
    }
}
