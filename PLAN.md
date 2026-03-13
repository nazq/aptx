# aptx — Pure Rust apt package manager

## Vision

A pure Rust reimplementation of the apt package management stack. Not bindings —
a complete CLI tool. We own the downloader, the progress UX, the terminal
rendering, and the full transaction pipeline.

Replaces `nala`, `python3-apt`, and `rust-apt`. Ships as a single static binary.
`cargo install aptx-cli` or download the binary. No Python, no pip, no uv.

Three crates in one workspace:
- `aptx` — library (cache, config, dependency resolution via libapt-pkg FFI)
- `aptx-fetch` — library (parallel HTTP range downloader, independent of apt)
- `aptx-cli` — binary (the CLI, terminal UX via ratatui/indicatif)

## What we're forking from rust-apt

rust-apt (volitank, GPL-3.0) provides the C++ bridge layer to libapt-pkg.
We take the `apt-pkg-c/` headers as-is and rewrite all Rust code.

### Keep (C++ headers)
- `apt-pkg-c/*.h` — thin C++ wrappers around libapt-pkg classes
- `apt-pkg-c/error.cc` — error extraction from libapt's global `_error`
- Mechanical wrappers, not creative work. They stay.

### Rewrite (all Rust)
Everything in `src/` is new. rust-apt has fundamental design issues that
can't be fixed incrementally (see below).

## Problems with rust-apt we're fixing

### 1. `update(self)` and `commit(self)` consume the Cache

```rust
// rust-apt: can only call once, cache is destroyed
pub fn update(self, progress: &mut AcquireProgress) -> Result<(), AptErrors>
```

**Our fix:** `&mut self`. Cache is reusable. The underlying `PkgCacheFile` supports
re-opening — rust-apt just chose the wrong ownership model.

### 2. Raw pointer callback pattern

rust-apt stores `*mut AcquireProgress` in C++ and calls back through it.
Move the Rust struct and you segfault.

**Our fix:** Callback registration returns a guard that deregisters on drop.
C++ side indexes into a thread-local registry, no raw pointers crossing the boundary.

### 3. Error handling via sentinel strings

rust-apt throws `std::runtime_error("convert to AptErrors")` from C++ and
matches on that exact string in Rust. Fragile.

**Our fix:** Typed error enum via `thiserror`.

```rust
#[derive(Debug, thiserror::Error)]
pub enum AptError {
    #[error("cache error: {0}")]
    Cache(String),
    #[error("fetch failed: {uri}: {message}")]
    Fetch { uri: String, message: String },
    #[error("dpkg error on {package}: {message}")]
    Dpkg { package: String, message: String },
    #[error("dependency resolution failed")]
    Resolve(Vec<String>),
    #[error("lock held: {0}")]
    Locked(String),
    #[error("download failed: {0}")]
    Download(String),
}
```

### 4. !Send/!Sync with no path forward

rust-apt author: "development will not be focused on making this crate thread safe."
libapt-pkg is thread-hostile (global `_error`, `_config`, `_system`), but the Rust
API doesn't have to be.

**Our fix:** `Send` but not `Sync`. Single global `Mutex<()>` guards all libapt FFI
calls. Every FFI call goes through `with_apt(|| { ... })`. Even "reads" can mutate
`_error`, so no `RwLock` — a plain mutex is the only correct choice.

The `Send` benefit is concrete: move the Cache to a `tokio::task::spawn_blocking`
closure so cache operations don't block the async runtime. All real parallelism
lives in `aptx-fetch` (pure Rust, no libapt). The serialized libapt path is
I/O-bound on disk anyway — no performance left on the table.

```rust
static APT_LOCK: Mutex<()> = Mutex::new(());

fn with_apt<T>(f: impl FnOnce() -> T) -> T {
    let _guard = APT_LOCK.lock().unwrap();
    f()
}
```

### 5. Eager package materialization

`cache.packages()` builds a full `Vec<Package>` (60k+ entries). Wasteful.

**Our fix:** True lazy iterator.

### 6. No download parallelism

rust-apt delegates all downloading to libapt's single-threaded `pkgAcquire`.
nala works around this with its own async Python downloader using httpx.

**Our fix:** Purpose-built parallel downloader in Rust (see aptx-fetch below).

## Parallel downloader: aptx-fetch

Inspired by [hf_transfer](https://github.com/huggingface/hf_transfer) — Hugging Face's
high-performance parallel downloader.

### Design

Each `.deb` file is downloaded using **HTTP range requests** with multiple
concurrent connections per file. Chunks are written directly to the final file
at their correct offset — no temp files, no stitching.

```rust
pub struct FetchConfig {
    /// Max concurrent connections across all downloads
    pub max_concurrent: usize,          // default: 16
    /// Max connections per single file
    pub connections_per_file: usize,    // default: 4
    /// Chunk size for range requests
    pub chunk_size: usize,             // default: 10 MiB
    /// Max retries per chunk
    pub max_retries: usize,            // default: 3
    /// Retry backoff: base + n² + jitter (ms)
    pub retry_base_ms: u64,            // default: 250
}
```

### Architecture

```
FetchManager
├── tokio runtime (multi-threaded)
├── global semaphore (max_concurrent)
├── per-file tasks:
│   ├── HEAD request → Content-Length
│   ├── pre-allocate file (fallocate with fallback)
│   ├── spawn chunk tasks:
│   │   ├── GET Range: bytes={start}-{end}
│   │   ├── stream response → pwrite at offset
│   │   ├── SHA256 chunk hash (incremental)
│   │   └── retry with exponential backoff
│   ├── verify final SHA256
│   └── emit progress events
└── progress channel (mpsc)
    └── events: Started, Progress, Completed, Failed
```

### File pre-allocation

Try `fallocate` first for instant allocation. Fall back to `ftruncate` (via
`File::set_len`) when the filesystem doesn't support it (NFS, older ext3).

```rust
fn preallocate(file: &File, size: u64) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::io::AsRawFd;
        let ret = unsafe { libc::fallocate(file.as_raw_fd(), 0, 0, size as i64) };
        if ret == 0 { return Ok(()); }
        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(libc::EOPNOTSUPP | libc::ENOSYS) => {} // fall through
            _ => return Err(err),
        }
    }
    file.set_len(size)
}
```

### Key differences from libapt's downloader

| Feature | libapt pkgAcquire | aptx-fetch |
|---------|-------------------|------------|
| Connections per file | 1 | N (range requests) |
| Concurrency model | fork/exec workers | tokio async |
| I/O model | sequential write | pwrite at offset |
| File allocation | grow on write | fallocate w/ fallback |
| Retry | per-file restart | per-chunk retry |
| Hash verification | after full download | streaming + final |

### Progress events

```rust
pub enum FetchEvent {
    Started { uri: String, filename: String, total_size: u64 },
    Progress { uri: String, bytes_done: u64, total_size: u64, speed_bps: u64 },
    Completed { uri: String, filename: String, size: u64, hash: String },
    Failed { uri: String, error: String },
}
```

### Mirror racing (deferred)

Speculative multi-mirror downloads. Deferred to post-v1 — the bandwidth
tradeoff on metered connections needs careful design. Core downloading
must work first.

### Integration with apt

```
update()  → libapt pkgAcquire (GPG-verified metadata)
commit()  → aptx-fetch (parallel .deb downloads)
          → libapt dpkg (package installation)
```

## CLI: aptx-cli

The interface. Replaces nala's Python CLI with a native Rust binary.

### Commands

```
aptx update                         # fetch package lists
aptx upgrade                        # upgrade all packages
aptx install <pkg> [pkg...]         # install packages
aptx remove <pkg> [pkg...]          # remove packages
aptx search <query>                 # search packages
aptx show <pkg>                     # show package details
aptx list --installed               # list installed packages
aptx list --upgradable              # list upgradable packages
aptx history                        # show transaction history
aptx fetch                          # test and select fastest mirrors
aptx clean                          # clean package cache
```

### Terminal UX stack

Split approach — use the right tool for each pattern:

```
┌──────────────────────────────────────────────────────────────────────┐
│ Layer              Crate                Purpose                      │
│ ──────────────────────────────────────────────────────────────────── │
│ CLI parsing        clap                 Args, subcommands            │
│ Live panels        ratatui (inline)     Bounded scroll + progress    │
│ Progress bars      indicatif            Simple bars, spinners        │
│ Tables             tabled               Package summary tables       │
│ Prompts            inquire              Confirm, select, fuzzy       │
│ Mirror wizard      cliclack             Beautiful multi-step flow    │
│ Colors             owo-colors           All text styling             │
│ Stream handling    anstream             Auto NO_COLOR/pipe detection │
│ Terminal backend   crossterm            Cursor, raw mode, resize     │
│ Terminal utils     console              Term width, truncation       │
│ Logging + bars     tracing-indicatif    Spans → progress bars        │
└──────────────────────────────────────────────────────────────────────┘
```

**Why this split:**
- `ratatui` with `Viewport::Inline(height)` for the hard pattern — bounded
  scrolling output panel with progress bars pinned below. This is nala's
  `DpkgLive` done properly. Use `terminal.insert_before()` to emit completed
  lines that scroll above the viewport. Widgets: `List` for scroll buffer,
  `Gauge` for progress, `Block` for the bordered panel.
- `indicatif` for simple progress — single spinners during dep resolution,
  a quick bar during metadata fetch. No need for ratatui overhead here.
- `tracing-indicatif` bridges the two — tracing spans automatically become
  indicatif progress bars, so structured logging and progress display unify.
- Never run ratatui and indicatif simultaneously on the same terminal region.

**Why `inquire`:** Fuzzy select for mirror picking, autocomplete for package
names, help messages, page sizing. Best feature set for a package manager.

**Why `cliclack`:** Port of @clack/prompts — stunning visual design with
connected prompt flows. Used specifically for `aptx fetch` mirror wizard
where the multi-step UX benefits from its aesthetic.

**Why `owo-colors`:** Zero allocations, no global state, extension trait API
(`"text".red().bold()`). Modern standard per Rain's Rust CLI Recommendations.

**Why `anstream`:** Wraps stdout/stderr to auto-strip ANSI when piped or
`NO_COLOR` is set. Works with `colorchoice` for `CLICOLOR`/`FORCE_COLOR`.
No manual terminal detection needed.

**Why `tabled`:** `#[derive(Tabled)]` on our package structs, colored borders
via `BorderColor`, ANSI support. More flexible than `comfy-table` for our
column customization needs.

### UX features (matching/exceeding nala)

1. **Parallel download panel** — ratatui inline viewport showing:
   ```
   ╭─ Downloading 3 packages ──────────────────────────────────╮
   │ brave-browser     ████████████░░░░░░░░░  58.2%  12.3 MB/s │
   │ google-chrome     ██████░░░░░░░░░░░░░░░  31.7%   8.1 MB/s │
   │ grub-pc-bin       ████████████████████░  95.1%   2.4 MB/s │
   │─────────────────────────────────────────────────────────── │
   │ Total: 187.2/263.5 MB   Overall: 22.8 MB/s   ETA: 0:03   │
   ╰───────────────────────────────────────────────────────────╯
   ```
   Each file gets its own `Gauge` widget. Overall stats in a footer row.
   Completed files scroll out above the viewport via `insert_before()`.

2. **dpkg live panel** — ratatui inline viewport replacing nala's `DpkgLive`:
   ```
   ╭─ Installing ──────────────────────────────────────────────╮
   │ Unpacking:    brave-browser (1.88.127)                    │
   │ Setting up:   brave-browser (1.88.127)                    │
   │ Processing:   triggers for desktop-file-utils (0.27-2)    │
   │ Processing:   triggers for hicolor-icon-theme (0.18-1)    │
   │──────────────────────────────────────────────────────────  │
   │ ████████████████████░░░░░░░░░░  66.7%  4/6 packages      │
   ╰───────────────────────────────────────────────────────────╯
   ```
   Bounded `List` widget (last N lines) with dpkg output reformatted and
   colored. Regex-based parsing of dpkg status lines:
   - `Unpacking:` → green
   - `Setting up:` → blue
   - `Removing:` → red
   - `Processing:` → dim
   - Version numbers → blue within colored parentheses

3. **Transaction summary table** — tabled with colored columns:
   ```
   ╭─ Summary ─────────────────────────────────────────────────╮
   │                                                           │
   │  Upgrade 2 Packages                                       │
   │                                                           │
   │  Package              Old Version      New Version   Size │
   │  ─────────────────────────────────────────────────────── │
   │  brave-browser        1.87.192    →    1.88.127    130 MB │
   │  google-chrome-stable 145.0.7632  →    146.0.7680  122 MB │
   │                                                           │
   │  Autoremove 1 Package                                     │
   │                                                           │
   │  Package              Version                        Size │
   │  ─────────────────────────────────────────────────────── │
   │  grub-pc-bin          2.12-5ubuntu11                3.1 MB│
   │                                                           │
   │  Total download: 263.5 MB                                 │
   ╰───────────────────────────────────────────────────────────╯

   Do you want to continue? [Y/n]
   ```

4. **Version diff highlighting** — only the changed segments are colored:
   ```
   1.87.192  →  1.88.127
        ^^^          ^^^   ← yellow on changed segments
   ```
   Walk both version strings section-by-section (split on `.`, `-`, `~`, `+`).
   First divergent section and everything after gets highlighted.

5. **Mirror speed testing** — async HTTP latency probes with indicatif:
   ```
   Testing mirrors ━━━━━━━━━━━━━━━━━━━  72.5%  29/40  ETA: 3s
   ```
   Then interactive selection via `inquire::MultiSelect`:
   ```
   ? Select mirrors (ranked by speed):
   > [x]  1.  http://mirror.hetzner.com/ubuntu     12ms
     [x]  2.  http://de.archive.ubuntu.com/ubuntu   18ms
     [ ]  3.  http://archive.ubuntu.com/ubuntu       45ms
     [ ]  4.  http://mirror.nl.leaseweb.net/ubuntu   52ms
   ```

6. **Smart terminal detection** — degrade gracefully:
   - Full color + unicode on modern terminals
   - ASCII box drawing + 16 colors on dumb terminals
   - Plain text (no bars, no panels) when piped or `NO_COLOR` set
   - Automatic via `anstream` — no manual detection code

7. **Transaction history** — JSON log at `/var/lib/aptx/history.json`:
   ```json
   {"timestamp": "2026-03-12T20:45:00Z", "operation": "upgrade",
    "packages": [{"name": "brave-browser", "old": "1.87.192", "new": "1.88.127"}],
    "user": "root", "duration_secs": 42}
   ```
   `aptx history` renders it as a table. Undo is deferred — full apt operation
   coverage is the goal but requires careful design (package availability,
   dependency tree drift, version no longer in repo).

## Configuration

aptx reads apt's native config — it is a drop-in replacement, not a parallel
tool:
- `/etc/apt/sources.list` + `/etc/apt/sources.list.d/`
- `/etc/apt/apt.conf` + `/etc/apt/apt.conf.d/`
- `/etc/apt/preferences` + `/etc/apt/preferences.d/`

All of this comes free through the libapt-pkg FFI layer.

For aptx-specific settings (download parallelism, UI preferences):
- `/etc/aptx.conf` — system-wide
- `~/.config/aptx/config.toml` — per-user overrides

## Privilege escalation

Split-privilege model with sudo re-exec:

- **Read-only commands** (`list`, `show`, `search`, `history`) run as any user
- **Mutation commands** (`update`, `install`, `remove`, `upgrade`) check
  `geteuid() == 0` and re-exec with `sudo` if needed

```rust
fn ensure_root() -> Result<()> {
    if unsafe { libc::geteuid() } != 0 {
        let args: Vec<_> = std::env::args().collect();
        let status = Command::new("sudo").args(&args).status()?;
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
```

No PolicyKit dependency. User controls escalation. Matches apt's own behavior.

## Architecture

```
aptx (workspace root)
├── Cargo.toml                  (workspace definition)
├── crates/
│   ├── aptx/                   (core library: cache, config, deps)
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   ├── apt-pkg-c/          (C++ bridge headers from rust-apt)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── cache.rs        (&mut self for update/commit)
│   │       ├── config.rs
│   │       ├── depcache.rs
│   │       ├── error.rs        (thiserror enum)
│   │       ├── lock.rs         (APT_LOCK mutex, Send impl)
│   │       ├── iterators/
│   │       │   ├── mod.rs
│   │       │   ├── package.rs  (lazy PackageIter)
│   │       │   ├── version.rs
│   │       │   └── dependency.rs
│   │       ├── progress.rs     (guard-based callbacks)
│   │       ├── pkgmanager.rs
│   │       ├── records.rs
│   │       ├── tagfile.rs
│   │       └── util.rs
│   │
│   ├── aptx-fetch/             (parallel HTTP range downloader)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── config.rs       (FetchConfig)
│   │       ├── downloader.rs   (range-based parallel fetch)
│   │       ├── allocate.rs     (fallocate with fallback)
│   │       ├── hash.rs         (streaming SHA256 verification)
│   │       ├── progress.rs     (FetchEvent channel)
│   │       └── retry.rs        (exponential backoff + jitter)
│   │
│   └── aptx-cli/               (the binary)
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs
│           ├── commands/
│           │   ├── mod.rs
│           │   ├── update.rs
│           │   ├── upgrade.rs
│           │   ├── install.rs
│           │   ├── remove.rs
│           │   ├── search.rs
│           │   ├── show.rs
│           │   ├── list.rs
│           │   ├── history.rs
│           │   ├── fetch.rs    (mirror testing + selection)
│           │   └── clean.rs
│           ├── ui/
│           │   ├── mod.rs
│           │   ├── progress.rs (download + dpkg progress bars)
│           │   ├── summary.rs  (transaction summary table)
│           │   ├── dpkg.rs     (dpkg output reformatting + scroll panel)
│           │   ├── version_diff.rs (highlighted version changes)
│           │   └── theme.rs    (colors, styles)
│           ├── escalate.rs     (sudo re-exec)
│           └── history.rs      (JSON transaction log)
│
├── PLAN.md
└── EXEC_PLAN.md
```

## API surface (library)

### aptx (core)

```rust
use aptx::{Cache, Config, AptError};

let config = Config::new();
let mut cache = Cache::new()?;

let pkg = cache.get("apt").unwrap();
for ver in pkg.versions() {
    println!("{} ({})", ver.version(), ver.size());
}

for pkg in cache.packages().filter(|p| p.is_upgradable()) {
    println!("{}: {} -> {}", pkg.name(), pkg.installed_version(), pkg.candidate_version());
}

cache.upgrade()?;
cache.resolve()?;
cache.update(&mut AcquireProgress::terminal())?;
cache.commit(&mut AcquireProgress::terminal(), &mut InstallProgress::terminal())?;
// cache is still usable
```

### aptx-fetch (downloader)

```rust
use aptx_fetch::{FetchConfig, FetchManager, FetchEvent};

let config = FetchConfig {
    max_concurrent: 16,
    connections_per_file: 4,
    chunk_size: 10 * 1024 * 1024,
    ..Default::default()
};

let (manager, mut events) = FetchManager::new(config);
manager.enqueue(url, dest_path, expected_sha256);
manager.start().await?;

while let Some(event) = events.recv().await {
    match event {
        FetchEvent::Progress { uri, bytes_done, total_size, speed_bps } => { ... }
        FetchEvent::Completed { filename, size, .. } => { ... }
        FetchEvent::Failed { uri, error } => { ... }
        _ => {}
    }
}
```

## Dependencies

### aptx (core)
- `cxx` + `cxx-build` (C++ FFI)
- `thiserror` (error types)
- `libapt-pkg-dev` (build time, system)

### aptx-fetch (downloader)
- `tokio` (async runtime)
- `reqwest` (HTTP client)
- `sha2` (hash verification)
- `libc` (fallocate)

### aptx-cli (binary)
- `clap` (CLI parsing)
- `ratatui` + `crossterm` (inline TUI panels)
- `indicatif` (progress bars)
- `tracing` + `tracing-indicatif` (logging + progress unification)
- `tabled` (summary tables)
- `inquire` (interactive prompts)
- `cliclack` (mirror wizard flow)
- `owo-colors` (text styling)
- `anstream` + `colorchoice` (automatic NO_COLOR/pipe handling)
- `console` (terminal utilities)
- `serde` + `serde_json` (history)

## Deferred (post-v1)

- **Mirror racing** — speculative multi-mirror downloads. Bandwidth tradeoff
  on metered connections needs careful design.
- **History undo** — `aptx history undo <id>`. Must handle: package no longer
  available, version gone from repo, dependency tree drift. Intent is full
  coverage of all apt operations.
- **Shell completions** — `clap_complete` for bash/zsh/fish
- **Man page generation**

## License

GPL-3.0-or-later (required by libapt-pkg linking).
