use clap::Args;

use crate::commands::history;
use crate::escalate;
use crate::ui::transaction;

#[derive(Args)]
pub struct RemoveArgs {
    /// Packages to remove.
    #[arg(required = true)]
    pub packages: Vec<String>,

    /// Purge package configuration files.
    #[arg(long)]
    pub purge: bool,

    /// Simulate the removal without making changes.
    #[arg(long, short = 's')]
    pub simulate: bool,

    /// Assume yes to all prompts.
    #[arg(long, short = 'y')]
    pub yes: bool,
}

pub fn run(args: RemoveArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.simulate {
        escalate::ensure_root()?;
    }

    let mut cache = aptx::Cache::new()?;

    // Validate all packages exist and none are essential before marking any
    let mut not_found = Vec::new();
    for name in &args.packages {
        match cache.get(name) {
            None => not_found.push(name.as_str()),
            Some(pkg) if pkg.is_installed() && pkg.is_essential() => {
                return Err(format!(
                    "Refusing to remove essential package '{}'. This would break your system.",
                    name
                )
                .into());
            }
            _ => {}
        }
    }
    if !not_found.is_empty() {
        return Err(format!("Package(s) not found: {}", not_found.join(", ")).into());
    }

    // Mark packages for removal
    let mut marked = 0u32;
    for name in &args.packages {
        let pkg = cache.get(name).unwrap();

        if !pkg.is_installed() {
            println!("{} is not installed.", name);
            continue;
        }

        if !pkg.mark_delete(args.purge) {
            return Err(format!("Unable to mark '{}' for removal", name).into());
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

    // Removals don't download — go straight to dpkg with signal watchdog
    let _signal_guard = crate::DpkgSignalGuard::new();

    let inst_progress = aptx::InstallProgress::new(
        aptx::AptInstallProgress::new().with_sigint_handler(crate::sigint_handler_ptr()),
    );
    let op = if args.purge { "purge" } else { "remove" };
    let result = cache.install_only(inst_progress);

    drop(_signal_guard);

    // Log to history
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
