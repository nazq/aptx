# aptx — Execution Plan

## How we execute

Phase by phase, sequential. Each phase follows this loop:

1. **Implement** — Goose builds out the full phase
2. **Review agent** — Spawn a review agent to critique the implementation
3. **Remediate** — Fix everything the reviewer found
4. **Repeat review 3x** — Three total review/remediate cycles per phase
5. **Commit** — Single commit for the entire phase, full suite must pass
6. **Next phase** — Proceed only when current phase is locked down

No phase is started until the previous one is committed and green.

---

## Phase 1: Foundation (read-only cache + CLI skeleton)

**Goal:** `aptx list --installed` works.

**Deliverables:**
1. Workspace setup: `Cargo.toml`, `crates/aptx/`, `crates/aptx-fetch/`, `crates/aptx-cli/`
2. Copy C++ bridge headers from rust-apt into `crates/aptx/apt-pkg-c/`
3. `crates/aptx/build.rs` — cxx-build compilation of C++ bridge
4. `crates/aptx/src/error.rs` — typed `AptError` enum via thiserror
5. `crates/aptx/src/lock.rs` — `APT_LOCK` mutex, `with_apt()`, `unsafe impl Send`
6. `crates/aptx/src/config.rs` — Config wrapper around libapt `_config`
7. `crates/aptx/src/cache.rs` — `Cache::new()`, `Cache::get()`, read-only operations
8. `crates/aptx/src/iterators/` — lazy `PackageIter`, `VersionIter`, `DependencyIter`
9. `crates/aptx/src/util.rs` — `cmp_versions`, `unit_str`
10. `crates/aptx-cli/src/main.rs` — clap skeleton
11. `crates/aptx-cli/src/commands/` — `list`, `show`, `search` subcommands
12. `crates/aptx-cli/src/ui/summary.rs` — package table formatting via tabled
13. `crates/aptx-cli/src/ui/theme.rs` — color definitions via owo-colors

**Tests:**
- Cache opens and reads packages
- Lazy iterator yields correct count vs `dpkg --list | wc -l`
- `aptx list --installed` output matches expected format
- `aptx show apt` returns valid package info
- `aptx search linux` returns results

**Commit message:** `feat: phase 1 — read-only cache, lazy iterators, CLI skeleton`

---

## Phase 2: Parallel downloader (aptx-fetch)

**Goal:** Standalone crate that downloads files in parallel via HTTP range
requests. No apt dependency — reusable for any large file download.

**Deliverables:**
1. `crates/aptx-fetch/src/config.rs` — `FetchConfig` with sane defaults
2. `crates/aptx-fetch/src/allocate.rs` — `fallocate` with `ftruncate` fallback
3. `crates/aptx-fetch/src/downloader.rs` — tokio runtime, semaphore, range requests, pwrite
4. `crates/aptx-fetch/src/hash.rs` — streaming SHA256 via sha2 crate
5. `crates/aptx-fetch/src/retry.rs` — exponential backoff with jitter
6. `crates/aptx-fetch/src/progress.rs` — `FetchEvent` enum, mpsc channel
7. `crates/aptx-fetch/src/lib.rs` — `FetchManager` public API

**Tests:**
- Download a known file from a public HTTP server, verify SHA256
- Range request splitting: correct byte ranges for various file/chunk sizes
- Retry logic: mock server returning 503, verify backoff + success
- Fallback: `fallocate` failure triggers `set_len` path
- Progress events: correct sequence (Started → Progress → Completed)
- Concurrent downloads: semaphore limits respected

**Commit message:** `feat: phase 2 — parallel HTTP range downloader`

---

## Phase 3: Mutations + transactions

**Goal:** `aptx install <pkg>` works end-to-end.

**Deliverables:**
1. `crates/aptx/src/depcache.rs` — mark_install, mark_delete, mark_keep
2. `Cache::upgrade()`, `Cache::resolve()`, `Cache::fix_broken()`
3. `crates/aptx/src/progress.rs` — guard-based callback registration
4. `Cache::update(&mut self, ...)` — metadata fetch via libapt pkgAcquire
5. `Cache::commit(&mut self, ...)` — download via aptx-fetch + dpkg install
6. `crates/aptx/src/records.rs`, `tagfile.rs`, `pkgmanager.rs`
7. `crates/aptx-cli/src/commands/` — `update`, `upgrade`, `install`, `remove`
8. `crates/aptx-cli/src/escalate.rs` — sudo re-exec for mutation commands
9. `crates/aptx-cli/src/ui/progress.rs` — indicatif multi-bar for downloads
10. `crates/aptx-cli/src/ui/dpkg.rs` — ratatui inline viewport for dpkg output

**Tests:**
- mark_install/mark_delete round-trip on depcache
- Cache survives update() + commit() (not consumed)
- Progress guard registers and deregisters correctly
- sudo re-exec detection (euid check)
- Full update + install cycle (root-gated, CI skip unless `APTX_ROOT_TESTS=1`)

**Commit message:** `feat: phase 3 — mutations, transactions, dpkg integration`

---

## Phase 4: Polish

**Goal:** Feature-complete nala replacement.

**Deliverables:**
1. `crates/aptx-cli/src/commands/fetch.rs` — mirror speed testing + cliclack wizard
2. `crates/aptx-cli/src/commands/history.rs` — JSON transaction log, table display
3. `crates/aptx-cli/src/commands/clean.rs` — cache cleanup
4. `crates/aptx-cli/src/ui/version_diff.rs` — highlighted version diffs
5. `crates/aptx-cli/src/ui/summary.rs` — full transaction summary with version diffs
6. Smart terminal degradation via anstream (auto NO_COLOR, pipe detection)
7. tracing-indicatif integration for unified logging + progress
8. `/etc/aptx.conf` + `~/.config/aptx/config.toml` parsing for aptx-specific settings

**Tests:**
- Version diff: "1.87.192" vs "1.88.127" highlights correct segments
- History JSON round-trip (write + read + display)
- Terminal degradation: NO_COLOR strips ANSI, pipe mode strips bars
- Mirror speed test with mock HTTP servers

**Commit message:** `feat: phase 4 — mirror wizard, history, version diffs, terminal polish`

---

## Phase 5: Ship

**Goal:** CI, packaging, release.

**Deliverables:**
1. GitHub Actions: build, test, clippy, rustfmt on PR
2. Release workflow: `cargo-dist` or `cross` for amd64/arm64 binaries
3. `.deb` package build (via `cargo-deb`)
4. Publish `aptx` + `aptx-fetch` to crates.io
5. Shell completions via `clap_complete` (bash, zsh, fish)
6. Man page generation

**Tests:**
- CI green on clean checkout
- Cross-compile succeeds for arm64
- `.deb` installs and `aptx list --installed` works

**Commit message:** `feat: phase 5 — CI, packaging, release pipeline`
