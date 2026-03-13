use owo_colors::OwoColorize;
use tabled::{Table, Tabled};

use aptx::Cache;

use crate::commands::history::PackageAction;
use crate::ui::style::{self, BarColor};

use super::version_diff::format_version_diff;

#[derive(Tabled)]
struct ChangeRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
    #[tabled(rename = "Download")]
    size: String,
}

#[derive(Tabled)]
struct RemoveRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
}

/// Result of scanning the cache for pending changes.
pub struct TransactionSummary {
    installs: Vec<ChangeRow>,
    upgrades: Vec<ChangeRow>,
    removals: Vec<RemoveRow>,
    pub actions: Vec<PackageAction>,
}

/// Single-pass scan of the cache: builds both display rows and history actions.
pub fn scan_transaction(cache: &Cache) -> TransactionSummary {
    let mut installs = Vec::new();
    let mut upgrades = Vec::new();
    let mut removals = Vec::new();
    let mut actions = Vec::new();

    for pkg in cache.packages() {
        if !pkg.has_versions() {
            continue;
        }

        if pkg.marked_new_install() {
            let ver = pkg
                .install_version()
                .or_else(|| pkg.candidate())
                .map(|v| v.version().to_string())
                .unwrap_or_default();
            let size = pkg
                .candidate()
                .map(|v| aptx::util::unit_str(v.size(), aptx::util::NumSys::Decimal))
                .unwrap_or_default();
            installs.push(ChangeRow {
                name: format!("{}", pkg.name().green()),
                version: ver.clone(),
                size,
            });
            actions.push(PackageAction {
                name: pkg.name().to_string(),
                action: "install".to_string(),
                version: ver,
                old_version: None,
            });
        } else if pkg.marked_upgrade() && pkg.is_installed() {
            let old = pkg
                .installed()
                .map(|v| v.version().to_string())
                .unwrap_or_default();
            let new = pkg
                .candidate()
                .map(|v| v.version().to_string())
                .unwrap_or_default();
            let size = pkg
                .candidate()
                .map(|v| aptx::util::unit_str(v.size(), aptx::util::NumSys::Decimal))
                .unwrap_or_default();
            let (old_diff, new_diff) = format_version_diff(&old, &new);
            upgrades.push(ChangeRow {
                name: format!("{}", pkg.name().cyan()),
                version: format!("{old_diff} → {new_diff}"),
                size,
            });
            actions.push(PackageAction {
                name: pkg.name().to_string(),
                action: "upgrade".to_string(),
                version: new,
                old_version: Some(old),
            });
        } else if pkg.marked_purge() {
            let ver = pkg
                .installed()
                .map(|v| v.version().to_string())
                .unwrap_or_default();
            removals.push(RemoveRow {
                name: format!("{}", pkg.name().red()),
                version: ver.clone(),
            });
            actions.push(PackageAction {
                name: pkg.name().to_string(),
                action: "purge".to_string(),
                version: ver,
                old_version: None,
            });
        } else if pkg.marked_delete() {
            let ver = pkg
                .installed()
                .map(|v| v.version().to_string())
                .unwrap_or_default();
            removals.push(RemoveRow {
                name: format!("{}", pkg.name().red()),
                version: ver.clone(),
            });
            actions.push(PackageAction {
                name: pkg.name().to_string(),
                action: "remove".to_string(),
                version: ver,
                old_version: None,
            });
        }
    }

    TransactionSummary {
        installs,
        upgrades,
        removals,
        actions,
    }
}

/// Print the transaction summary. Returns true if there are changes.
pub fn print_transaction_summary(cache: &Cache, summary: &TransactionSummary) -> bool {
    let install_count = cache.install_count();
    let delete_count = cache.delete_count();

    if install_count == 0 && delete_count == 0 {
        println!("No packages will be installed, upgraded, or removed.");
        return false;
    }

    if !summary.installs.is_empty() {
        let mut sorted: Vec<&ChangeRow> = summary.installs.iter().collect();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        style::section_header("Installing", BarColor::Green);
        let mut table = Table::new(sorted);
        style::apply(&mut table, true);
        println!("{table}");
    }

    if !summary.upgrades.is_empty() {
        let mut sorted: Vec<&ChangeRow> = summary.upgrades.iter().collect();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        style::section_header("Upgrading", BarColor::Cyan);
        let mut table = Table::new(sorted);
        style::apply(&mut table, true);
        println!("{table}");
    }

    if !summary.removals.is_empty() {
        let mut sorted: Vec<&RemoveRow> = summary.removals.iter().collect();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        style::section_header("Removing", BarColor::Red);
        let mut table = Table::new(sorted);
        style::apply(&mut table, false);
        println!("{table}");
    }

    let disk = cache.disk_size();
    let download = cache.download_size();

    style::separator();
    println!(" {}", "Summary".bold());
    style::separator();
    println!(
        "  {} installed, {} upgraded, {} removed",
        summary.installs.len().to_string().green().bold(),
        summary.upgrades.len().to_string().cyan().bold(),
        summary.removals.len().to_string().red().bold(),
    );
    println!(
        "  Download size: {}",
        aptx::util::unit_str(download, aptx::util::NumSys::Decimal)
    );
    println!("  Disk space: {disk}");

    true
}

/// Prompt for confirmation. Returns true if the user confirms.
pub fn confirm(prompt: &str) -> bool {
    use std::io::{self, Write};

    print!("\n  {prompt} [Y/n] ");
    let _ = io::stdout().flush();

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }

    let trimmed = input.trim().to_lowercase();
    trimmed.is_empty() || trimmed == "y" || trimmed == "yes"
}
