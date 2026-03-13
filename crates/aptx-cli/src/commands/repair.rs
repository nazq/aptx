use std::process::Command;

use clap::Args;
use owo_colors::OwoColorize;

use crate::escalate;

#[derive(Args)]
pub struct RepairArgs {
    /// Show what would be done without making changes.
    #[arg(long, short = 'n')]
    pub dry_run: bool,
}

/// A package in a broken dpkg state.
struct BrokenPackage {
    name: String,
    current_state: aptx::PkgCurrentState,
    inst_state: aptx::PkgInstState,
}

impl BrokenPackage {
    fn state_description(&self) -> &'static str {
        use aptx::PkgCurrentState::*;
        use aptx::PkgInstState::*;

        match (&self.inst_state, &self.current_state) {
            (ReInstReq | HoldReInstReq, _) => "needs reinstall",
            (_, HalfInstalled) => "half-installed",
            (_, HalfConfigured) => "half-configured",
            (_, UnPacked) => "unpacked but not configured",
            (_, TriggersPending) => "triggers pending",
            (_, TriggersAwaited) => "triggers awaited",
            (_, ConfigFiles) => "removed, config files remain",
            (_, UnInstalled) => "removed",
            _ => "broken",
        }
    }
}

pub fn run(args: RepairArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.dry_run {
        escalate::ensure_root()?;
    }

    eprintln!("{}", "Diagnosing package system…".bold());

    // Step 1: Wait for dpkg lock (stale locks are common after Ctrl+C)
    if !args.dry_run {
        wait_for_dpkg_lock()?;
    }

    // Step 2: Scan for broken packages using apt cache
    let broken = scan_broken_packages()?;

    if broken.is_empty() {
        eprintln!("  {} No broken packages found.", "✓".green().bold());
        return Ok(());
    }

    eprintln!(
        "  {} Found {} broken package(s):\n",
        "!".yellow().bold(),
        broken.len()
    );

    for pkg in &broken {
        eprintln!(
            "    {} {} ({})",
            "•".dimmed(),
            pkg.name.bold(),
            pkg.state_description().yellow()
        );
    }
    eprintln!();

    if args.dry_run {
        eprintln!(
            "{}",
            "Dry run — no changes made. Recovery steps that would run:".dimmed()
        );
        eprintln!("  1. dpkg --configure -a");
        eprintln!("  2. apt-get install --fix-broken -y");

        let reinst: Vec<_> = broken
            .iter()
            .filter(|p| {
                p.inst_state == aptx::PkgInstState::ReInstReq
                    || p.inst_state == aptx::PkgInstState::HoldReInstReq
            })
            .collect();
        if !reinst.is_empty() {
            let names: Vec<_> = reinst.iter().map(|p| p.name.as_str()).collect();
            eprintln!("  3. apt-get install --reinstall -y {}", names.join(" "));
        }

        let stuck: Vec<_> = broken
            .iter()
            .filter(|p| {
                p.current_state == aptx::PkgCurrentState::HalfInstalled
                    && (p.inst_state == aptx::PkgInstState::ReInstReq
                        || p.inst_state == aptx::PkgInstState::HoldReInstReq)
            })
            .collect();
        if !stuck.is_empty() {
            let names: Vec<_> = stuck.iter().map(|p| p.name.as_str()).collect();
            eprintln!(
                "  4. dpkg --force-remove-reinstreq --remove {} (last resort)",
                names.join(" ")
            );
        }

        return Ok(());
    }

    // Step 3: dpkg --configure -a
    eprintln!(
        "  {} Running {}…",
        "→".blue().bold(),
        "dpkg --configure -a".bold()
    );
    let configure_ok = run_cmd("dpkg", &["--configure", "-a"]);

    // Step 4: apt-get install --fix-broken
    eprintln!(
        "  {} Running {}…",
        "→".blue().bold(),
        "apt-get install --fix-broken".bold()
    );
    let fix_ok = run_cmd("apt-get", &["install", "--fix-broken", "-y"]);

    // Step 5: Re-scan to see what's still broken
    let still_broken = scan_broken_packages()?;

    if still_broken.is_empty() {
        eprintln!("\n  {} All packages repaired.", "✓".green().bold());
        return Ok(());
    }

    // Step 6: Try reinstalling packages that need it
    let reinst_names: Vec<String> = still_broken
        .iter()
        .filter(|p| {
            p.inst_state == aptx::PkgInstState::ReInstReq
                || p.inst_state == aptx::PkgInstState::HoldReInstReq
        })
        .map(|p| p.name.clone())
        .collect();

    if !reinst_names.is_empty() {
        eprintln!(
            "  {} Attempting reinstall of {}…",
            "→".blue().bold(),
            reinst_names.join(", ").bold()
        );
        let mut reinstall_args = vec!["install", "--reinstall", "-y"];
        let name_refs: Vec<&str> = reinst_names.iter().map(|s| s.as_str()).collect();
        reinstall_args.extend(name_refs);
        run_cmd("apt-get", &reinstall_args);
    }

    // Step 7: Final scan
    let final_broken = scan_broken_packages()?;

    if final_broken.is_empty() {
        eprintln!("\n  {} All packages repaired.", "✓".green().bold());
        return Ok(());
    }

    // Step 8: Last resort — force-remove stuck packages
    let force_names: Vec<String> = final_broken
        .iter()
        .filter(|p| {
            p.current_state == aptx::PkgCurrentState::HalfInstalled
                && (p.inst_state == aptx::PkgInstState::ReInstReq
                    || p.inst_state == aptx::PkgInstState::HoldReInstReq)
        })
        .map(|p| p.name.clone())
        .collect();

    if !force_names.is_empty() {
        eprintln!(
            "\n  {} Last resort: force-removing {} stuck package(s)…",
            "!".yellow().bold(),
            force_names.len()
        );
        for name in &force_names {
            eprintln!(
                "  {} {}",
                "→".blue().bold(),
                format!("dpkg --force-remove-reinstreq --remove {name}").bold()
            );
            run_cmd("dpkg", &["--force-remove-reinstreq", "--remove", name]);
        }

        // Re-run configure after force removal
        run_cmd("dpkg", &["--configure", "-a"]);
    }

    // Final report
    let remaining = scan_broken_packages()?;
    if remaining.is_empty() {
        eprintln!("\n  {} All packages repaired.", "✓".green().bold());
    } else {
        eprintln!(
            "\n  {} {} package(s) could not be repaired automatically:",
            "✗".red().bold(),
            remaining.len()
        );
        for pkg in &remaining {
            eprintln!(
                "    {} {} ({})",
                "•".dimmed(),
                pkg.name.bold(),
                pkg.state_description().red()
            );
        }
        eprintln!(
            "\nYou may need to manually resolve these with:\n  \
             sudo dpkg --force-remove-reinstreq --remove <package>\n  \
             sudo apt-get install --fix-broken"
        );

        if !configure_ok || !fix_ok {
            return Err("Some packages could not be repaired".into());
        }
    }

    Ok(())
}

/// Scan the apt cache for packages in broken dpkg states.
fn scan_broken_packages() -> Result<Vec<BrokenPackage>, Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;
    let mut broken = Vec::new();

    for pkg in cache.packages() {
        let cs = pkg.current_state();
        let is = pkg.inst_state();

        let is_broken = matches!(
            cs,
            aptx::PkgCurrentState::HalfInstalled
                | aptx::PkgCurrentState::HalfConfigured
                | aptx::PkgCurrentState::UnPacked
                | aptx::PkgCurrentState::TriggersPending
                | aptx::PkgCurrentState::TriggersAwaited
        ) || matches!(
            is,
            aptx::PkgInstState::ReInstReq | aptx::PkgInstState::HoldReInstReq
        );

        if is_broken {
            broken.push(BrokenPackage {
                name: pkg.name().to_string(),
                current_state: cs,
                inst_state: is,
            });
        }
    }

    Ok(broken)
}

/// Wait for the dpkg lock to become available.
///
/// After a Ctrl+C kill, dpkg's child process may still be doing I/O
/// (D state / uninterruptible sleep). We wait, reporting status.
fn wait_for_dpkg_lock() -> Result<(), Box<dyn std::error::Error>> {
    use std::fs::File;
    use std::io::Write;
    use std::os::unix::io::AsRawFd;

    let lock_paths = ["/var/lib/dpkg/lock-frontend", "/var/lib/dpkg/lock"];

    let mut holder_pid: i32 = 0;
    let mut printed_header = false;
    let start = std::time::Instant::now();

    loop {
        let mut any_locked = false;

        for lock_path in &lock_paths {
            let Ok(file) = File::open(lock_path) else {
                continue;
            };

            let fd = file.as_raw_fd();
            let mut flock = libc::flock {
                l_type: libc::F_WRLCK as i16,
                l_whence: libc::SEEK_SET as i16,
                l_start: 0,
                l_len: 0,
                l_pid: 0,
            };

            let ret = unsafe { libc::fcntl(fd, libc::F_GETLK, &mut flock) };
            if ret == -1 {
                continue;
            }

            if flock.l_type != libc::F_UNLCK as i16 {
                any_locked = true;
                holder_pid = flock.l_pid;
                break;
            }
        }

        if !any_locked {
            if printed_header {
                eprintln!("  {} Lock released.", "✓".green().bold());
            }
            return Ok(());
        }

        if !printed_header {
            printed_header = true;
            let pid_info = if holder_pid > 0 {
                let state = process_state(holder_pid);
                match state.as_deref() {
                    Some("D") => format!(
                        " (PID {} — stuck in disk I/O, waiting for it to finish)",
                        holder_pid
                    ),
                    _ => format!(" (held by PID {})", holder_pid),
                }
            } else {
                String::new()
            };
            eprint!(
                "  {} Waiting for dpkg lock{}",
                "…".yellow().bold(),
                pid_info
            );
            std::io::stderr().flush().ok();
        }

        // Check if the holding process is still alive
        if holder_pid > 0 {
            let alive = unsafe { libc::kill(holder_pid, 0) } == 0;
            if !alive {
                // Process died but lock file persists — stale lock
                eprintln!(
                    "\n  {} PID {} is gone — stale lock. Proceeding.",
                    "!".yellow().bold(),
                    holder_pid
                );
                return Ok(());
            }
        }

        // Print a dot every 5 seconds as a heartbeat
        let elapsed = start.elapsed().as_secs();
        if elapsed > 0 && elapsed.is_multiple_of(5) {
            eprint!(".");
            std::io::stderr().flush().ok();
        }

        // Give up after 5 minutes
        if elapsed > 300 {
            eprintln!(
                "\n  {} dpkg lock held for over 5 minutes. Another package manager may be running.",
                "✗".red().bold()
            );
            return Err("dpkg is locked by another process".into());
        }

        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// Read the process state character (R, S, D, Z, T, etc.) from /proc.
fn process_state(pid: i32) -> Option<String> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("State:") {
            // "State:\tD (disk sleep)" → extract "D"
            return rest.split_whitespace().next().map(|s| s.to_string());
        }
    }
    None
}

/// Run a command, printing its output. Returns true if it succeeded.
fn run_cmd(program: &str, args: &[&str]) -> bool {
    match Command::new(program).args(args).status() {
        Ok(status) => {
            if status.success() {
                eprintln!("    {} done", "✓".green());
                true
            } else {
                eprintln!(
                    "    {} exited with code {}",
                    "✗".red(),
                    status.code().unwrap_or(-1)
                );
                false
            }
        }
        Err(e) => {
            eprintln!("    {} failed to run: {}", "✗".red(), e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct TestCli {
        #[command(subcommand)]
        command: TestCmd,
    }

    #[derive(clap::Subcommand)]
    enum TestCmd {
        Repair(RepairArgs),
    }

    #[test]
    fn repair_bare() {
        TestCli::try_parse_from(["test", "repair"]).unwrap();
    }

    #[test]
    fn repair_dry_run_long() {
        let cli = TestCli::try_parse_from(["test", "repair", "--dry-run"]).unwrap();
        match cli.command {
            TestCmd::Repair(args) => assert!(args.dry_run),
        }
    }

    #[test]
    fn repair_dry_run_short() {
        let cli = TestCli::try_parse_from(["test", "repair", "-n"]).unwrap();
        match cli.command {
            TestCmd::Repair(args) => assert!(args.dry_run),
        }
    }
}
