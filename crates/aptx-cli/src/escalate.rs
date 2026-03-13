use std::process::Command;

/// Re-exec the current process under sudo if not already root.
/// Returns Ok(()) if already root; otherwise execs sudo and exits.
///
/// Uses the absolute path of the current executable so that sudo
/// can find the binary even when it's not in sudo's secure PATH.
pub fn ensure_root() -> Result<(), Box<dyn std::error::Error>> {
    // SAFETY: geteuid is a standard POSIX call with no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        return Ok(());
    }

    let exe = std::env::current_exe()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = Command::new("sudo").arg(exe).args(&args).status()?;
    std::process::exit(status.code().unwrap_or(1));
}

/// Returns true if the current process is running as root.
#[allow(dead_code)]
pub fn is_root() -> bool {
    (unsafe { libc::geteuid() }) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_root_returns_bool() {
        // In CI/dev, we're typically not root
        let root = is_root();
        assert_eq!(root, (unsafe { libc::geteuid() }) == 0);
    }
}
