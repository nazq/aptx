use assert_cmd::Command;
use regex::Regex;
use std::process::Output;

/// Build an `aptx` command ready for execution.
#[allow(dead_code)]
pub fn aptx() -> Command {
    Command::cargo_bin("aptx").expect("binary aptx not found")
}

/// Strip ANSI escape sequences from output bytes.
#[allow(dead_code)]
pub fn strip_ansi(raw: &[u8]) -> String {
    let stripped = strip_ansi_escapes::strip(raw);
    String::from_utf8_lossy(&stripped).to_string()
}

/// Extract stdout as a clean, ANSI-free string.
#[allow(dead_code)]
pub fn stdout_clean(output: &Output) -> String {
    strip_ansi(&output.stdout)
}

/// Extract stderr as a clean, ANSI-free string.
#[allow(dead_code)]
pub fn stderr_clean(output: &Output) -> String {
    strip_ansi(&output.stderr)
}

/// Redact volatile content (versions, timestamps, sizes, paths) for stable snapshots.
#[allow(dead_code)]
pub fn redact(input: &str) -> String {
    let replacements: &[(&str, &str)] = &[
        // Sizes MUST come before versions to prevent "734.00 KiB" matching as a version.
        // Bracketed sizes like [1.2 kB]
        (r"\[[\d.]+ [kKMG]i?B\]", "[SIZE]"),
        // Inline sizes like "734.00 KiB", "133 kB"
        (r"\b[\d.]+ [kKMG]i?B\b", "[SIZE]"),
        // URIs (before paths, since URIs contain paths)
        (r"https?://\S+", "[URI]"),
        // User-specific paths (home dirs, temp dirs). System paths like
        // /var/lib/dpkg/status are stable and should appear literally.
        (r"/(?:home|tmp)/\S+", "[PATH]"),
        // Mirror hostnames in policy output (e.g. us.archive.ubuntu.com)
        (r"\b\w+\.archive\.ubuntu\.com\b", "[MIRROR]"),
        (r"\b\w+\.ubuntu\.com\b", "[MIRROR]"),
        // Ubuntu release codenames in archive paths (e.g. questing, noble, jammy)
        (
            r"\b(?:questing|plucky|noble|jammy|focal|mantic|lunar|kinetic|impish|hirsute|groovy|bionic|xenial|trusty)\b",
            "[RELEASE]",
        ),
        // RFC 2822 timestamps (before dates)
        (
            r"(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun),\s+\d{2}\s+\w+\s+\d{4}\s+[\d:]+\s+[+-]\d{4}",
            "[TIMESTAMP]",
        ),
        // ISO dates
        (r"\d{4}-\d{2}-\d{2}", "[DATE]"),
        // Epoch versions like 2:3.46-1ubuntu2
        (r"\b\d+:\d+[\w.+~-]+", "[VERSION]"),
        // Package versions: must contain a hyphen (to distinguish from bare decimals).
        // Matches patterns like 2.10-5, 0.2.1-3build1, 2.2.5-3
        (r"\b\d+\.\d+[\w.+~]*-[\w.+~-]+", "[VERSION]"),
        // Simple versions without hyphen but with 3+ dot-separated parts: 2.14.0
        (r"\b\d+\.\d+\.\d+[\w.+~-]*", "[VERSION]"),
    ];

    let mut s = input.to_string();
    for (pattern, replacement) in replacements {
        let re = Regex::new(pattern).unwrap();
        s = re.replace_all(&s, *replacement).to_string();
    }
    s
}

/// Check if we're running as root (uid 0).
#[allow(dead_code)]
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Check if a package is installed via dpkg.
#[allow(dead_code)]
pub fn is_installed(pkg: &str) -> bool {
    std::process::Command::new("dpkg")
        .args(["-s", pkg])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Check if a package is available in the apt cache (installed or in repos).
#[allow(dead_code)]
pub fn is_available(pkg: &str) -> bool {
    std::process::Command::new("apt-cache")
        .args(["show", pkg])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Skip the current test if a required package is not available.
/// Use at the top of tests that depend on specific packages.
#[allow(dead_code, unused_macros)]
macro_rules! require_pkg {
    ($pkg:expr) => {
        if !$crate::common::is_available($pkg) {
            eprintln!("SKIPPED: package '{}' not available", $pkg);
            return;
        }
    };
}

/// Skip the current test if a required package is not installed.
#[allow(dead_code, unused_macros)]
macro_rules! require_installed {
    ($pkg:expr) => {
        if !$crate::common::is_installed($pkg) {
            eprintln!("SKIPPED: package '{}' not installed", $pkg);
            return;
        }
    };
}

#[allow(unused_imports)]
pub(crate) use require_installed;
#[allow(unused_imports)]
pub(crate) use require_pkg;
