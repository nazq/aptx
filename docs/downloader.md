# Parallel Downloader (aptx-fetch)

`aptx-fetch` is a standalone parallel HTTP downloader with no apt dependency.
It can be used independently for any HTTP range-download workload.

## Design

Each file is downloaded using HTTP range requests with multiple concurrent
connections. Chunks are written directly to the final file at their correct
offset using `pwrite` — no temp files, no stitching.

```
HEAD → determine size
  → fallocate(size)
  → split into chunk ranges
  → spawn N tasks (semaphore-limited)
    → each: GET Range → pwrite_all(chunk, offset)
  → await all
  → verify size + SHA256
```

## Key components

### `FetchConfig`

Controls parallelism and retry behavior:

| Field | Default | Purpose |
|-------|---------|---------|
| `max_concurrent` | 4 | Global connection limit (semaphore) |
| `chunk_size` | 2 MiB | Size of each range request |
| `max_retries` | 3 | Retry attempts per chunk |
| `retry_base_delay_ms` | 500 | Base delay for exponential backoff |
| `connect_timeout_secs` | 30 | TCP connection timeout |
| `read_timeout_secs` | 60 | Per-request read timeout |

### `FetchManager`

High-level orchestrator wrapping `FetchConfig`:

- `fetch(jobs, progress)` — download multiple files concurrently
- `fetch_one(job, progress)` — download a single file

Both accept an optional `ProgressReporter` for event streaming.

### `FetchJob` / `FetchResult`

- `FetchJob` — download specification: uri, dest path, optional expected_size, optional expected_sha256
- `FetchResult` — completed download: dest path, bytes written

### `pwrite_all`

`pwrite` can return short writes. `pwrite_all` retries in a loop until all
bytes are written, returning `WriteZero` if `pwrite` returns 0. Uses safe
`off_t` conversion via `try_from` to prevent silent truncation on 32-bit.

### File pre-allocation (`allocate.rs`)

1. Try `fallocate` — instant space reservation on ext4/XFS/Btrfs
2. Fall back to `ftruncate` (`File::set_len`) on ZFS/NFS/older filesystems
3. Safe `off_t` conversion via `try_from` — no silent truncation on 32-bit

### SHA256 verification

Post-download: compare file hash against expected value. The hash is computed
over the entire file after all chunks complete.

### Retry with backoff

Per-chunk exponential backoff: `base_ms + n² * base_ms + jitter`.
Jitter prevents thundering herd on mirrors under load.

### Progress reporting

`ProgressReporter` sends `FetchEvent` variants over an unbounded mpsc channel:

| Event | Fields | When |
|-------|--------|------|
| `Started` | uri, dest, total_bytes | Download begins |
| `Progress` | uri, bytes_downloaded, total_bytes | Chunk data received |
| `Completed` | uri, dest | File finished and verified |
| `Failed` | uri, error | Unrecoverable error |
| `Retry` | uri, attempt, max_retries, error | Retrying a failed chunk |

Create a channel pair with `progress_channel()`. The reporter is `Clone`-safe
for sharing across tokio tasks. Receiver drops are silently ignored.

## Integration with aptx-cli

The CLI's `download.rs` module bridges `aptx::DownloadUri` (from the core
library's FFI layer) to `aptx_fetch::FetchJob`:

```
cache.get_download_uris()     → Vec<DownloadUri>   (aptx core, via C++ bridge)
  → map to Vec<FetchJob>                            (download.rs)
  → aptx_fetch::download_many()                     (aptx-fetch)
  → indicatif ProgressBar driven by FetchEvents     (download.rs)
cache.install_only()          → dpkg                (aptx core)
```

The progress bar uses indicatif with per-file tracking:
- Global bar shows total bytes across all files
- Completion counter `[3/10]` with current filename
- Style: `━━╸ ` characters, green bar, speed + percentage display

## Integration with apt

```
update()  → libapt pkgAcquire (GPG-verified metadata, must use apt's own)
install/upgrade → aptx-fetch (parallel .deb downloads, our replacement)
            → libapt dpkg (package installation via dpkg)
```

We only replace the `.deb` download step. Metadata fetching (with GPG
verification) and dpkg installation remain in libapt-pkg.
