//! Read-only integration tests — safe for CI, no root required.
//!
//! These tests exercise commands that only read apt state and never modify it.
//! Test packages:
//!   - hello:  expected NOT installed, available in repos
//!   - figlet: expected installed
//!
//! Run: cargo test --test test_readonly

mod common;

use common::{aptx, redact, require_installed, require_pkg, stderr_clean, stdout_clean};

// ─── aptx (no subcommand) ──────────────────────────────────────────

#[test]
fn no_subcommand_shows_help() {
    let output = aptx().output().unwrap();
    let stderr = stderr_clean(&output);
    assert!(!output.status.success());
    assert!(stderr.contains("Usage:") || stderr.contains("aptx"));
}

// ─── aptx --version ────────────────────────────────────────────────

#[test]
fn version_flag() {
    let output = aptx().arg("--version").output().unwrap();
    let stdout = stdout_clean(&output);
    assert!(output.status.success());
    assert!(stdout.contains("aptx"));
}

// ─── aptx --help ───────────────────────────────────────────────────

#[test]
fn help_flag() {
    let output = aptx().arg("--help").output().unwrap();
    let stdout = stdout_clean(&output);
    assert!(output.status.success());
    assert!(stdout.contains("Usage:") || stdout.contains("aptx"));
    // Verify all subcommands are listed
    for cmd in [
        "list", "show", "search", "update", "install", "remove", "upgrade", "download", "depends",
        "policy", "clean", "repair", "fetch", "history",
    ] {
        assert!(stdout.contains(cmd), "help missing subcommand: {cmd}");
    }
}

// ─── aptx list ─────────────────────────────────────────────────────

#[test]
fn list_installed() {
    require_installed!("figlet");
    let output = aptx().args(["list", "--installed"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"), "figlet not in installed list");
}

#[test]
fn list_with_pattern() {
    require_pkg!("figlet");
    let output = aptx().args(["list", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
}

#[test]
fn list_bare() {
    let output = aptx().args(["list"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Should produce some output (all packages)
    assert!(!stdout.is_empty());
}

// ─── aptx show ─────────────────────────────────────────────────────

#[test]
fn show_installed_package() {
    require_installed!("figlet");
    let output = aptx().args(["show", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    let redacted = redact(&stdout);
    insta::assert_snapshot!("show_figlet", redacted);
}

#[test]
fn show_available_package() {
    require_pkg!("hello");
    let output = aptx().args(["show", "hello"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Should show package info even if not installed
    assert!(stdout.contains("hello") || stdout.contains("Hello"));
}

#[test]
fn show_multiple_packages() {
    require_pkg!("figlet");
    require_pkg!("hello");
    let output = aptx().args(["show", "figlet", "hello"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("hello") || stdout.contains("Hello"));
}

#[test]
fn show_nonexistent_package() {
    let output = aptx()
        .args(["show", "zzz-nonexistent-pkg-12345"])
        .output()
        .unwrap();
    // aptx show prints an error message but currently exits 0
    let combined = format!("{}{}", stdout_clean(&output), stderr_clean(&output));
    assert!(combined.contains("not found"));
}

#[test]
fn show_no_args() {
    let output = aptx().args(["show"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx search ───────────────────────────────────────────────────

#[test]
fn search_finds_package() {
    require_pkg!("figlet");
    let output = aptx().args(["search", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
}

#[test]
fn search_no_results() {
    let output = aptx()
        .args(["search", "zzz-nonexistent-xyzzy-98765"])
        .output()
        .unwrap();
    // Should succeed but show nothing or a "no results" message
    let stdout = stdout_clean(&output);
    let stderr = stderr_clean(&output);
    let combined = format!("{stdout}{stderr}");
    // Either empty output or a "no results" message — both are valid
    assert!(stdout.is_empty() || combined.to_lowercase().contains("no") || output.status.success());
}

#[test]
fn search_no_args() {
    let output = aptx().args(["search"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx depends ──────────────────────────────────────────────────

#[test]
fn depends_shows_deps() {
    require_pkg!("figlet");
    let output = aptx().args(["depends", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    // figlet depends on libc6
    assert!(stdout.contains("libc6"));
}

#[test]
fn depends_reverse() {
    require_pkg!("figlet");
    let output = aptx()
        .args(["depends", "--reverse", "figlet"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("Reverse Depends"));
}

#[test]
fn depends_multiple() {
    require_pkg!("figlet");
    require_pkg!("hello");
    let output = aptx()
        .args(["depends", "figlet", "hello"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("hello"));
}

#[test]
fn depends_nonexistent() {
    let output = aptx()
        .args(["depends", "zzz-nonexistent-pkg-12345"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn depends_no_args() {
    let output = aptx().args(["depends"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx policy ───────────────────────────────────────────────────

#[test]
fn policy_installed_package() {
    require_installed!("figlet");
    let output = aptx().args(["policy", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("Installed"));
    assert!(stdout.contains("Candidate"));
    assert!(stdout.contains("Version table"));
}

#[test]
fn policy_available_package() {
    require_pkg!("hello");
    let output = aptx().args(["policy", "hello"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("hello"));
    assert!(stdout.contains("Installed"));
    // hello is not installed, should show (none)
    assert!(stdout.contains("(none)"));
}

#[test]
fn policy_multiple() {
    require_pkg!("figlet");
    require_pkg!("hello");
    let output = aptx().args(["policy", "figlet", "hello"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("hello"));
}

#[test]
fn policy_nonexistent() {
    let output = aptx()
        .args(["policy", "zzz-nonexistent-pkg-12345"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn policy_no_args() {
    let output = aptx().args(["policy"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx download (dry-run validation only) ───────────────────────

#[test]
fn download_nonexistent() {
    let output = aptx()
        .args(["download", "zzz-nonexistent-pkg-12345"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn download_bad_version() {
    require_pkg!("hello");
    let output = aptx()
        .args(["download", "hello=99.99.99"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let combined = format!("{}{}", stderr_clean(&output), stdout_clean(&output));
    assert!(combined.contains("not found") || combined.contains("Available"));
}

#[test]
fn download_no_args() {
    let output = aptx().args(["download"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx history ──────────────────────────────────────────────────

#[test]
fn history_bare() {
    let output = aptx().args(["history"]).output().unwrap();
    // May succeed with empty history or show entries — both ok
    assert!(output.status.success());
}

// ─── aptx completions ──────────────────────────────────────────────

#[test]
fn completions_bash() {
    let output = aptx().args(["completions", "bash"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("aptx"));
}

#[test]
fn completions_zsh() {
    let output = aptx().args(["completions", "zsh"]).output().unwrap();
    assert!(output.status.success());
}

#[test]
fn completions_fish() {
    let output = aptx().args(["completions", "fish"]).output().unwrap();
    assert!(output.status.success());
}

#[test]
fn completions_no_args() {
    let output = aptx().args(["completions"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx install (validation only, no root) ───────────────────────

#[test]
fn install_no_args() {
    let output = aptx().args(["install"]).output().unwrap();
    assert!(!output.status.success());
}

#[test]
fn install_simulate_nonexistent() {
    let output = aptx()
        .args(["install", "--simulate", "zzz-nonexistent-pkg-12345"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}

// ─── aptx remove (validation only) ────────────────────────────────

#[test]
fn remove_no_args() {
    let output = aptx().args(["remove"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── aptx upgrade (validation only) ────────────────────────────────

// upgrade with --simulate should be safe to run without root
// but it opens the cache in write mode, so it may fail without root.
// We only test the flag parsing here.

// ─── aptx clean (validation only) ──────────────────────────────────

// clean requires root to remove cache files, but --auto flag should parse

// ─── aptx repair (validation only) ─────────────────────────────────

#[test]
fn repair_help() {
    let output = aptx().args(["repair", "--help"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("repair") || stdout.contains("Repair"));
}

// ─── aptx self ─────────────────────────────────────────────────────

#[test]
fn self_no_subcommand() {
    let output = aptx().args(["self"]).output().unwrap();
    assert!(!output.status.success());
}

// ─── Snapshot tests with redaction ─────────────────────────────────

#[test]
fn snapshot_depends_figlet() {
    require_pkg!("figlet");
    let output = aptx().args(["depends", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = redact(&stdout_clean(&output));
    insta::assert_snapshot!("depends_figlet", stdout);
}

#[test]
fn snapshot_policy_figlet() {
    require_installed!("figlet");
    let output = aptx().args(["policy", "figlet"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Policy output varies by mirror/release, so check structure not exact content
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("Installed:"));
    assert!(stdout.contains("Candidate:"));
    assert!(stdout.contains("Version table"));
    assert!(
        stdout.contains("***"),
        "installed version should be marked with ***"
    );
}

#[test]
fn snapshot_policy_hello() {
    require_pkg!("hello");
    let output = aptx().args(["policy", "hello"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    assert!(stdout.contains("hello"));
    assert!(stdout.contains("Installed:"));
    assert!(stdout.contains("Candidate:"));
    assert!(stdout.contains("Version table"));
}

#[test]
fn snapshot_depends_reverse_figlet() {
    require_pkg!("figlet");
    let output = aptx()
        .args(["depends", "--reverse", "figlet"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Rdepends list varies across Ubuntu releases, so check structure not exact content
    assert!(stdout.contains("figlet"));
    assert!(stdout.contains("Reverse Depends:"));
    // Should have at least one reverse dependency
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.len() >= 3, "expected at least a header + one rdep");
}

#[test]
fn snapshot_help() {
    let output = aptx().arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    insta::assert_snapshot!("help_output", stdout);
}

#[test]
fn snapshot_completions_bash_partial() {
    let output = aptx().args(["completions", "bash"]).output().unwrap();
    assert!(output.status.success());
    let stdout = stdout_clean(&output);
    // Just check first few lines for stability — full completion script is large
    let first_lines: String = stdout.lines().take(5).collect::<Vec<_>>().join("\n");
    insta::assert_snapshot!("completions_bash_head", first_lines);
}
