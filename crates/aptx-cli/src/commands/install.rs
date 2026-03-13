use clap::Args;

use crate::commands::history;
use crate::download;
use crate::escalate;
use crate::ui::transaction;

#[derive(Args)]
pub struct InstallArgs {
    /// Packages to install.
    #[arg(required = true)]
    pub packages: Vec<String>,

    /// Simulate the install without making changes.
    #[arg(long, short = 's')]
    pub simulate: bool,

    /// Assume yes to all prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Do not install recommended packages.
    #[arg(long)]
    pub no_install_recommends: bool,

    /// Download packages without installing.
    #[arg(long, short = 'd')]
    pub download_only: bool,
}

pub fn run(args: InstallArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.simulate {
        escalate::ensure_root()?;
    }

    if args.no_install_recommends {
        aptx::Config::new().set("APT::Install-Recommends", "false");
    }

    let mut cache = aptx::Cache::new()?;

    // Parse package specs: support both "pkg" and "pkg=version" syntax
    let specs: Vec<(&str, Option<&str>)> = args
        .packages
        .iter()
        .map(|spec| {
            if spec.contains('=') {
                let mut parts = spec.splitn(2, '=');
                (parts.next().unwrap(), Some(parts.next().unwrap()))
            } else {
                (spec.as_str(), None)
            }
        })
        .collect();

    // Validate all packages exist before marking any
    let mut not_found = Vec::new();
    for &(pkg_name, pkg_version) in &specs {
        match cache.get(pkg_name) {
            None => not_found.push(pkg_name),
            Some(pkg) => {
                if let Some(ver_str) = pkg_version {
                    if pkg.get_version(ver_str).is_none() {
                        let available: Vec<String> =
                            pkg.versions().map(|v| v.version().to_string()).collect();
                        return Err(format!(
                            "Version '{}' not found for '{}'. Available: {}",
                            ver_str,
                            pkg_name,
                            available.join(", ")
                        )
                        .into());
                    }
                }
            }
        }
    }
    if !not_found.is_empty() {
        return Err(format!("Package(s) not found: {}", not_found.join(", ")).into());
    }

    // Mark packages for installation
    let mut marked = 0u32;
    for &(pkg_name, pkg_version) in &specs {
        let pkg = cache.get(pkg_name).unwrap();

        if pkg.is_installed() && !pkg.is_upgradable() && pkg_version.is_none() {
            println!("{} is already the newest version.", pkg_name);
            continue;
        }

        if let Some(ver_str) = pkg_version {
            let ver = pkg.get_version(ver_str).unwrap(); // validated above
            ver.set_candidate();
        }

        if !pkg.mark_install(true, true) {
            return Err(format!("Unable to mark '{}' for installation", pkg_name).into());
        }
        marked += 1;
    }

    if marked == 0 {
        return Ok(());
    }

    // Resolve dependencies
    let mut op_progress = aptx::OperationProgress::quiet();
    cache.resolve(true, &mut op_progress)?;

    if cache.broken_count() > 0 {
        return Err(format!(
            "Unable to resolve dependencies: {} broken package(s)",
            cache.broken_count()
        )
        .into());
    }

    // Single-pass: collect display rows + history actions together
    let summary = transaction::scan_transaction(&cache);

    // Show summary
    if !transaction::print_transaction_summary(&cache, &summary) {
        return Ok(());
    }

    if args.simulate {
        println!("\nSimulation complete. No changes made.");
        return Ok(());
    }

    // Confirm
    if !args.yes && !transaction::confirm("Do you want to continue?") {
        cache.clear_marked()?;
        println!("Abort.");
        return Ok(());
    }

    // Download packages with our parallel downloader
    let uris = cache.get_download_uris()?;
    tracing::debug!(count = uris.len(), "extracted download URIs from apt");
    if !uris.is_empty() {
        download::download_packages(&uris)?;
    }

    if args.download_only {
        println!("\nDownload complete.");
        return Ok(());
    }

    // Install (dpkg phase) — watchdog keeps our SIGINT handler alive
    tracing::info!("starting dpkg install phase");
    let _signal_guard = crate::DpkgSignalGuard::new();

    let inst_progress = aptx::InstallProgress::new(
        aptx::AptInstallProgress::new().with_sigint_handler(crate::sigint_handler_ptr()),
    );
    let result = cache.install_only(inst_progress);

    drop(_signal_guard);
    tracing::info!(success = result.is_ok(), "dpkg install phase complete");

    let _ = history::log_transaction(&history::HistoryEntry {
        id: history::next_id().unwrap_or(1),
        timestamp: chrono::Utc::now(),
        operation: "install".to_string(),
        packages: summary.actions,
        user: history::current_user(),
        success: result.is_ok(),
        error: result.as_ref().err().map(|e| e.to_string()),
    });

    result?;
    println!("\nDone.");
    Ok(())
}
