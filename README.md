# aptx

[![CI](https://github.com/nazq/aptx/actions/workflows/ci.yml/badge.svg)](https://github.com/nazq/aptx/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/nazq/aptx/graph/badge.svg)](https://codecov.io/gh/nazq/aptx)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)

A fast, beautiful apt package manager written in Rust. Drop-in replacement for `apt` with the UX polish of [nala](https://gitlab.com/volian/nala).

## Install

### Quick install (Linux amd64)

```bash
curl -fsSL https://raw.githubusercontent.com/nazq/aptx/main/install.sh | sudo bash
```

Installs to `/usr/local/bin/aptx`, ready for `sudo aptx install ...`.

### Without piping to sudo

```bash
curl -fsSL https://raw.githubusercontent.com/nazq/aptx/main/install.sh | bash
```

Installs to `~/.local/bin/aptx`. The script prints a single `sudo cp` command to copy it into place when you're ready:

```bash
sudo cp ~/.local/bin/aptx /usr/local/bin/
```

### Cargo (build from source)

```bash
sudo apt install libapt-pkg-dev pkg-config
cargo install aptx-cli
sudo cp ~/.cargo/bin/aptx /usr/local/bin/
```

### Manual download

Grab the binary from the [latest release](https://github.com/nazq/aptx/releases/latest) and:

```bash
chmod +x aptx-amd64
sudo mv aptx-amd64 /usr/local/bin/aptx
```

## Usage

```bash
# Read-only (no root needed)
aptx list --installed
aptx list --upgradable
aptx search vim
aptx show apt

# Mutations (auto-escalates to root)
aptx update
aptx install curl wget
aptx remove firefox
aptx upgrade
aptx upgrade --full

# Simulate without making changes
aptx install --simulate curl
aptx upgrade --simulate

# Utilities
aptx clean              # Remove all cached .deb files
aptx clean --auto       # Remove only obsolete cached .debs
aptx fetch              # Test mirror speeds
aptx fetch --debian     # Test Debian mirrors
aptx fetch --count 5    # Recommend top 5 mirrors
aptx history            # View transaction history
aptx history 42         # View details of transaction #42

# Shell completions
aptx completions bash   # Generate bash completions
aptx completions zsh    # Generate zsh completions
aptx completions fish   # Generate fish completions
```

## How aptx differs from apt

| Feature | apt | nala | aptx |
|---------|-----|------|------|
| Language | C++ | Python | Rust |
| Parallel downloads | No | Yes (via aria2) | Yes (native, pwrite) |
| Transaction history | Via /var/log/apt | Yes | Yes (JSONL) |
| Version diff highlighting | No | Yes | Yes |
| Mirror speed testing | No | Yes | Yes |
| Colored output | Minimal | Yes | Yes |
| Disk pre-allocation | No | No | Yes (fallocate) |
| Memory safety | Manual | GC | Borrow checker |

### Key differences from nala

- **No Python dependency** — single static binary, starts instantly
- **Native parallel downloads** — no aria2 subprocess, uses HTTP range requests with `pwrite` for concurrent chunk writing to the same file
- **Same libapt-pkg backend** — identical dependency resolution, identical package database, fully compatible with apt/dpkg
- **Disk pre-allocation** — uses `fallocate` (with `ftruncate` fallback for ZFS/NFS) to pre-allocate download space before writing

### Key differences from apt

- **Beautiful output** — colored tables, version diff highlighting, progress bars
- **Transaction history** — JSON log of every install/remove/upgrade
- **Mirror wizard** — `aptx fetch` tests mirror latency and recommends the fastest
- **Simulate mode** — `--simulate` flag on all mutation commands
- **Auto-escalation** — automatically re-execs with sudo when root is needed

## Architecture

See [docs/architecture.md](docs/architecture.md) for the full architecture overview.

```
crates/
  aptx/        — Core library: libapt-pkg FFI bridge (cxx)
  aptx-cli/    — CLI binary: clap + tabled + owo-colors + parallel downloader
```

## Requirements

- Debian/Ubuntu (or any distro with libapt-pkg)
- `libapt-pkg-dev` (build-time)
- Rust 1.75+

## License

GPL-3.0-or-later — required by linking against libapt-pkg.
