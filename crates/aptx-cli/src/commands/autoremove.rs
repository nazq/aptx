use clap::Args;

use crate::commands::history;
use crate::escalate;
use crate::ui::transaction;

#[derive(Args)]
pub struct AutoremoveArgs {
    /// Also purge configuration files.
    #[arg(long)]
    pub purge: bool,

    /// Simulate without making changes.
    #[arg(long, short = 's')]
    pub simulate: bool,

    /// Assume yes to all prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,
}

pub fn run(args: AutoremoveArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.simulate {
        escalate::ensure_root()?;
    }

    let mut cache = aptx::Cache::new()?;

    // Mark auto-removable packages
    let mut marked = 0u32;
    for pkg in cache.packages() {
        if pkg.is_auto_removable() {
            pkg.mark_delete(args.purge);
            marked += 1;
        }
    }

    if marked == 0 {
        println!("No packages to autoremove.");
        return Ok(());
    }

    // Resolve
    let mut op_progress = aptx::OperationProgress::quiet();
    cache.resolve(true, &mut op_progress)?;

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

    // Removals don't download — straight to dpkg
    let _signal_guard = crate::DpkgSignalGuard::new();

    let inst_progress = aptx::InstallProgress::new(
        aptx::AptInstallProgress::new().with_sigint_handler(crate::sigint_handler_ptr()),
    );
    let result = cache.install_only(inst_progress);

    drop(_signal_guard);

    let op = if args.purge {
        "autopurge"
    } else {
        "autoremove"
    };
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
