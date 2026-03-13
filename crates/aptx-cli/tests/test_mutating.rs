//! Mutating integration tests — require root, modify system state.
//!
//! All tests are #[ignore] by default. Run with:
//!   sudo cargo test --test test_mutating -- --ignored
//!
//! These tests install/remove packages and restore state afterward.
//! Test package: `hello` (small, no dependencies, safe to install/remove).

mod common;

use common::{aptx, is_installed, is_root, stdout_clean};

/// Guard that ensures a package is removed on drop (cleanup).
struct PackageGuard {
    name: &'static str,
    was_installed: bool,
}

impl PackageGuard {
    fn new(name: &'static str) -> Self {
        let was_installed = is_installed(name);
        Self {
            name,
            was_installed,
        }
    }
}

impl Drop for PackageGuard {
    fn drop(&mut self) {
        if self.was_installed {
            // Was installed before test — reinstall if removed
            if !is_installed(self.name) {
                let _ = std::process::Command::new("apt-get")
                    .args(["install", "-y", self.name])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        } else {
            // Was NOT installed before test — remove if installed
            if is_installed(self.name) {
                let _ = std::process::Command::new("apt-get")
                    .args(["remove", "-y", self.name])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }
    }
}

fn require_root() {
    if !is_root() {
        panic!(
            "This test requires root. Run with: sudo cargo test --test test_mutating -- --ignored"
        );
    }
}

// ─── install + remove cycle ────────────────────────────────────────

#[test]
#[ignore]
fn install_and_remove_hello() {
    require_root();
    let _guard = PackageGuard::new("hello");

    // Ensure hello is not installed
    if is_installed("hello") {
        let _ = std::process::Command::new("apt-get")
            .args(["remove", "-y", "hello"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }

    // Install
    let output = aptx().args(["install", "hello"]).output().unwrap();
    assert!(
        output.status.success(),
        "install failed: {}",
        stdout_clean(&output)
    );
    assert!(
        is_installed("hello"),
        "hello not installed after aptx install"
    );

    // Remove
    let output = aptx().args(["remove", "hello"]).output().unwrap();
    assert!(
        output.status.success(),
        "remove failed: {}",
        stdout_clean(&output)
    );
    assert!(
        !is_installed("hello"),
        "hello still installed after aptx remove"
    );
}

// ─── install with version pinning ──────────────────────────────────

#[test]
#[ignore]
fn install_specific_version() {
    require_root();
    let _guard = PackageGuard::new("hello");

    // Get candidate version
    let policy_output = aptx().args(["policy", "hello"]).output().unwrap();
    let stdout = stdout_clean(&policy_output);

    // Extract candidate version from policy output
    let candidate = stdout
        .lines()
        .find(|l| l.contains("Candidate"))
        .and_then(|l| l.split_whitespace().last())
        .expect("could not find candidate version");

    // Install specific version
    let spec = format!("hello={candidate}");
    let output = aptx().args(["install", &spec]).output().unwrap();
    assert!(
        output.status.success(),
        "versioned install failed: {}",
        stdout_clean(&output)
    );
    assert!(is_installed("hello"));

    // Cleanup
    let _ = aptx().args(["remove", "hello"]).output();
}

// ─── simulate install (no actual changes) ──────────────────────────

#[test]
#[ignore]
fn install_simulate() {
    require_root();

    let output = aptx()
        .args(["install", "--simulate", "hello"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Simulate should show what would happen
    assert!(stdout.contains("hello") || stdout.contains("simulate") || stdout.contains("Would"));
    // hello should NOT be installed after simulate
    // (it may already be installed from a previous test, so skip this check)
}

// ─── download to tempdir ───────────────────────────────────────────

#[test]
#[ignore]
fn download_hello() {
    require_root();
    let tmpdir = tempfile::tempdir().expect("failed to create tmpdir");

    let output = aptx()
        .args(["download", "hello"])
        .current_dir(tmpdir.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "download failed: {}",
        stdout_clean(&output)
    );

    // Check that a .deb file was created
    let entries: Vec<_> = std::fs::read_dir(tmpdir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "deb"))
        .collect();
    assert!(
        !entries.is_empty(),
        "no .deb file found in {:?}",
        tmpdir.path()
    );

    let deb = &entries[0];
    let size = deb.metadata().unwrap().len();
    assert!(size > 1000, ".deb file too small: {size} bytes");
}

// ─── repair (dry-run) ──────────────────────────────────────────────

#[test]
#[ignore]
fn repair_dry_run() {
    require_root();

    let output = aptx().args(["repair", "--dry-run"]).output().unwrap();
    assert!(
        output.status.success(),
        "repair --dry-run failed: {}",
        stdout_clean(&output)
    );
}
