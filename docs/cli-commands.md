# CLI Commands

aptx provides a 1:1 command mapping with `apt`. Every common `apt` subcommand
has an `aptx` equivalent with identical semantics. Additional commands extend
beyond apt with history tracking, mirror testing, and self-management.

## Command reference

### Read-only (no root required)

| Command | Description |
|---------|-------------|
| `aptx list` | List packages (supports `--installed`, `--upgradable`, glob pattern) |
| `aptx show <pkg>...` | Show detailed package information |
| `aptx search <query>` | Search package names and descriptions |
| `aptx history [id]` | Show transaction history (or detail for specific ID) |

### Mutations (auto-escalates to root)

| Command | Description |
|---------|-------------|
| `aptx update` | Refresh package lists from repositories (colored progress) |
| `aptx install <pkg>...` | Install one or more packages (parallel downloads) |
| `aptx remove <pkg>...` | Remove packages (`--purge` for config files too) |
| `aptx upgrade` | Upgrade all packages (`--full` for dist-upgrade behavior) |
| `aptx clean` | Remove cached .deb files (`--auto` for only obsolete ones) |

### Utilities

| Command | Description |
|---------|-------------|
| `aptx fetch` | Test mirror speeds, recommend fastest (`--debian` for Debian mirrors, `--count N`) |
| `aptx completions <shell>` | Generate shell completions (`bash`, `zsh`, `fish`) |
| `aptx self install` | Install aptx binary to `/usr/local/bin/aptx` |
| `aptx self update` | Update the system install from the current binary |

## Shared flags

- `--simulate` / `-s` — Available on `install`, `remove`, `upgrade`. Shows what
  would happen without making changes.

## Global flags

- `--log-level <level>` — Log verbosity: off, error, warn, info, debug, trace (default: off)
- `--log-file <path>` — Log file path (default: `/var/log/aptx.log`)

## apt equivalence

| apt command | aptx equivalent | Notes |
|-------------|-----------------|-------|
| `apt list --installed` | `aptx list --installed` | Identical |
| `apt list --upgradable` | `aptx list --upgradable` | Identical |
| `apt show vim` | `aptx show vim` | Richer formatting |
| `apt search vim` | `aptx search vim` | Identical |
| `apt update` | `aptx update` | Colored Hit/Get/Err output |
| `apt install vim` | `aptx install vim` | Parallel chunked downloads |
| `apt remove vim` | `aptx remove vim` | Identical |
| `apt remove --purge vim` | `aptx remove --purge vim` | Identical |
| `apt upgrade` | `aptx upgrade` | Parallel chunked downloads |
| `apt full-upgrade` | `aptx upgrade --full` | Flag instead of subcommand |
| `apt autoremove` | (included in upgrade/remove) | Automatic |
| `apt clean` | `aptx clean` | Identical |
| `apt autoclean` | `aptx clean --auto` | Flag instead of subcommand |
| (none) | `aptx history` | Transaction log viewer |
| (none) | `aptx self install/update` | Self-management |

## Privilege escalation

Mutation commands check `geteuid() == 0`. If not root, they re-exec the
current command with `sudo` prepended. This matches apt's behavior but is
automatic — no need to remember to type `sudo`.

## Transaction history

All mutation commands (`install`, `remove`, `upgrade`) log a JSONL entry to
`/var/lib/aptx/history.jsonl` after completion. Each entry records:

- Auto-incrementing ID
- UTC timestamp
- Operation type (install, remove, purge, upgrade, full-upgrade)
- List of package actions (name, action, version, old_version)
- Username (from `$SUDO_USER` or `$USER`)
- Success/failure status and error message

Use `aptx history` to list recent transactions or `aptx history <id>` for
per-package detail with colored action markers (`+` install, `^` upgrade,
`-` remove).

## Adding a new command

1. Create `crates/aptx-cli/src/commands/<name>.rs`
2. Define an `Args` struct with `#[derive(clap::Args)]`
3. Implement `pub fn run(args: <Name>Args) -> Result<...>`
4. Add the variant to `Commands` enum in `commands/mod.rs`
5. Add the dispatch arm in `main.rs`
