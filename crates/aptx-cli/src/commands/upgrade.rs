use clap::Args;

use crate::commands::history;
use crate::download;
use crate::escalate;
use crate::ui::transaction;

#[derive(Args)]
pub struct UpgradeArgs {
    /// Perform a full upgrade (may remove packages).
    #[arg(long)]
    pub full: bool,

    /// Simulate the upgrade without making changes.
    #[arg(long, short = 's')]
    pub simulate: bool,

    /// Assume yes to all prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Download packages without installing.
    #[arg(long, short = 'd')]
    pub download_only: bool,
}

pub fn run(args: UpgradeArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.simulate {
        escalate::ensure_root()?;
    }

    let mut cache = aptx::Cache::new()?;
    let mut op_progress = aptx::OperationProgress::quiet();

    if args.full {
        cache.upgrade(&mut op_progress)?;
    } else {
        cache.safe_upgrade(&mut op_progress)?;
    }

    if cache.broken_count() > 0 {
        return Err(format!(
            "Unable to resolve dependencies: {} broken package(s)",
            cache.broken_count()
        )
        .into());
    }

    let summary = transaction::scan_transaction(&cache);

    if !transaction::print_transaction_summary(&cache, &summary) {
        return Ok(());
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
    let op = if args.full { "full-upgrade" } else { "upgrade" };
    let result = cache.install_only(inst_progress);

    drop(_signal_guard);
    tracing::info!(success = result.is_ok(), "dpkg install phase complete");

    let _ = history::log_transaction(&history::HistoryEntry {
        id: history::next_id().unwrap_or(1),
        timestamp: chrono::Utc::now(),
        operation: op.to_string(),
        packages: summary.actions,
        user: history::current_user(),
        success: result.is_ok(),
        error: result.as_ref().err().map(|e| e.to_string()),
    });

    result?;
    println!("\nDone.");
    Ok(())
}
