use clap::Args;

use crate::commands::history;
use crate::download;
use crate::escalate;
use crate::ui::transaction;

#[derive(Args)]
pub struct ReinstallArgs {
    /// Packages to reinstall.
    #[arg(required = true)]
    pub packages: Vec<String>,

    /// Simulate the reinstall without making changes.
    #[arg(long, short = 's')]
    pub simulate: bool,

    /// Assume yes to all prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,
}

pub fn run(args: ReinstallArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.simulate {
        escalate::ensure_root()?;
    }

    let mut cache = aptx::Cache::new()?;

    // Validate all packages exist and are installed
    let mut errors = Vec::new();
    for name in &args.packages {
        match cache.get(name) {
            None => errors.push(format!("Package '{}' not found", name)),
            Some(pkg) if !pkg.is_installed() => {
                errors.push(format!("Package '{}' is not installed", name))
            }
            _ => {}
        }
    }
    if !errors.is_empty() {
        return Err(errors.join(", ").into());
    }

    // Mark packages for reinstall
    for name in &args.packages {
        let pkg = cache.get(name).unwrap();
        pkg.mark_install(true, true);
        pkg.mark_reinstall(true);
    }

    // Resolve dependencies
    let mut op_progress = aptx::OperationProgress::quiet();
    cache.resolve(true, &mut op_progress)?;

    // Scan and display
    let summary = transaction::scan_transaction(&cache);

    if !transaction::print_transaction_summary(&cache, &summary) {
        // Even if scan_transaction shows nothing new, reinstalls re-download
        // Show a minimal summary
        println!("Reinstalling: {}", args.packages.join(", "));
    }

    if args.simulate {
        println!("\nSimulation complete. No changes made.");
        return Ok(());
    }

    if !args.yes && !transaction::confirm("Do you want to continue?") {
        cache.clear_marked()?;
        println!("Abort.");
        return Ok(());
    }

    // Download
    let uris = cache.get_download_uris()?;
    tracing::debug!(count = uris.len(), "extracted download URIs from apt");
    if !uris.is_empty() {
        download::download_packages(&uris)?;
    }

    // Install (dpkg phase)
    tracing::info!("starting dpkg reinstall phase");
    let _signal_guard = crate::DpkgSignalGuard::new();

    let inst_progress = aptx::InstallProgress::new(
        aptx::AptInstallProgress::new().with_sigint_handler(crate::sigint_handler_ptr()),
    );
    let result = cache.install_only(inst_progress);

    drop(_signal_guard);
    tracing::info!(success = result.is_ok(), "dpkg reinstall phase complete");

    let _ = history::log_transaction(&history::HistoryEntry {
        id: history::next_id().unwrap_or(1),
        timestamp: chrono::Utc::now(),
        operation: "reinstall".to_string(),
        packages: summary.actions,
        user: history::current_user(),
        success: result.is_ok(),
        error: result.as_ref().err().map(|e| e.to_string()),
    });

    result?;
    println!("\nDone.");
    Ok(())
}
