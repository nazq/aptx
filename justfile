# aptx — A beautiful apt package manager
# Usage: just <recipe>

# Host-global build lock. Compile-heavy recipes serialize on it so
# concurrent agents, CI runners, and interactive shells cannot thrash a
# shared machine. It is a directory provisioned outside this repo; flock
# creates it on hosts that lack one, so the prefix is a no-op elsewhere.
BUILD_LOCK := env('HOST_BUILD_LOCK', '/run/lock/host-build')

# Default: list recipes
default:
    @just --list

# ─── Build ─────────────────────────────────────────────────────────

# Build (debug)
build:
    flock {{BUILD_LOCK}} cargo build --workspace

# Build (release)
release:
    flock {{BUILD_LOCK}} cargo build --release

# Install to ~/.local/bin
install: release
    cp target/release/aptx ~/.local/bin/aptx
    @echo "aptx installed to ~/.local/bin/aptx"

# ─── Quality ───────────────────────────────────────────────────────

# Run all checks (clippy + fmt check + tests)
check: clippy fmt-check test

# Type-check the workspace without producing binaries
cargo-check:
    flock {{BUILD_LOCK}} cargo check --workspace

# Run tests
test *args:
    flock {{BUILD_LOCK}} cargo test --workspace {{ args }}

# Run tests with coverage (requires cargo-llvm-cov)
cov:
    flock {{BUILD_LOCK}} cargo llvm-cov --workspace --lcov --output-path lcov.info

# Run tests with coverage and open HTML report
cov-html:
    flock {{BUILD_LOCK}} cargo llvm-cov --workspace --html
    @echo "Report at target/llvm-cov/html/index.html"

# Lint with clippy
clippy:
    flock {{BUILD_LOCK}} cargo clippy --workspace -- -D warnings

# Check formatting
fmt-check:
    cargo fmt -- --check

# Format code
fmt:
    cargo fmt

# ─── Run ───────────────────────────────────────────────────────────

# List installed packages
list-installed:
    cargo run -- list --installed

# Show package info
show pkg:
    cargo run -- show {{ pkg }}

# Search packages
search query:
    cargo run -- search {{ query }}

# Simulate install
sim-install *pkgs:
    cargo run -- install --simulate {{ pkgs }}

# Simulate upgrade
sim-upgrade:
    cargo run -- upgrade --simulate

# ─── Dev ───────────────────────────────────────────────────────────

# Check dependencies
doctor:
    @echo "Checking dependencies..."
    @which cargo >/dev/null 2>&1 && echo "  cargo: $(cargo --version)" || echo "  cargo: MISSING"
    @which just >/dev/null 2>&1 && echo "  just: $(just --version)" || echo "  just: MISSING"
    @dpkg -s libapt-pkg-dev >/dev/null 2>&1 && echo "  libapt-pkg-dev: ok" || echo "  libapt-pkg-dev: MISSING (sudo apt install libapt-pkg-dev)"
    @which cargo-llvm-cov >/dev/null 2>&1 && echo "  cargo-llvm-cov: ok" || echo "  cargo-llvm-cov: MISSING (cargo install cargo-llvm-cov)"
    @echo "Done."

# Clean build artifacts
clean:
    cargo clean
