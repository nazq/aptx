pub mod autoremove;
pub mod clean;
pub mod depends;
pub mod download_cmd;
pub mod fetch;
pub mod history;
pub mod install;
pub mod list;
pub mod policy;
pub mod reinstall;
pub mod remove;
pub mod repair;
pub mod search;
pub mod self_cmd;
pub mod show;
pub mod update;
pub mod upgrade;

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(name = "aptx", about = "A beautiful apt package manager", version)]
pub struct Cli {
    /// Log verbosity level (off, error, warn, info, debug, trace).
    #[arg(long, global = true, default_value = "off")]
    pub log_level: String,

    /// Log file path.
    #[arg(long, global = true, default_value = "/var/log/aptx.log")]
    pub log_file: PathBuf,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// List packages based on package names.
    List(list::ListArgs),
    /// Show package details.
    Show(show::ShowArgs),
    /// Search in package descriptions.
    Search(search::SearchArgs),
    /// Update package lists.
    Update(update::UpdateArgs),
    /// Install packages.
    Install(install::InstallArgs),
    /// Reinstall packages.
    Reinstall(reinstall::ReinstallArgs),
    /// Remove packages.
    Remove(remove::RemoveArgs),
    /// Remove packages that were automatically installed and are no longer needed.
    Autoremove(autoremove::AutoremoveArgs),
    /// Upgrade installed packages.
    Upgrade(upgrade::UpgradeArgs),
    /// Download package files without installing.
    Download(download_cmd::DownloadArgs),
    /// Show package dependencies.
    Depends(depends::DependsArgs),
    /// Show version, priority, and origin of packages.
    Policy(policy::PolicyArgs),
    /// Clean the package cache.
    Clean(clean::CleanArgs),
    /// Diagnose and repair broken packages.
    Repair(repair::RepairArgs),
    /// Test mirror speeds and find the fastest.
    Fetch(fetch::FetchArgs),
    /// Show transaction history.
    History(history::HistoryArgs),
    /// Generate shell completions.
    Completions(CompletionsArgs),
    /// Manage the aptx installation.
    #[command(name = "self")]
    Self_(self_cmd::SelfArgs),
}

#[derive(Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for.
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

#[cfg(test)]
mod cli_equivalence {
    use super::*;
    use clap::Parser;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(args)
    }

    fn parse_help(args: &[&str]) -> bool {
        match Cli::try_parse_from(args) {
            Ok(_) => true,
            Err(e) => e.kind() == clap::error::ErrorKind::DisplayHelp,
        }
    }

    // ─── All apt subcommands are recognized ──────────────────────

    #[test]
    fn all_apt_subcommands_exist() {
        for cmd in [
            "list",
            "show",
            "search",
            "update",
            "install",
            "reinstall",
            "remove",
            "autoremove",
            "upgrade",
            "download",
            "depends",
            "policy",
            "clean",
            "repair",
        ] {
            assert!(
                parse_help(&["aptx", cmd, "--help"]),
                "missing subcommand: {cmd}"
            );
        }
    }

    // ─── apt list ────────────────────────────────────────────────

    #[test]
    fn list_installed() {
        parse(&["aptx", "list", "--installed"]).unwrap();
    }

    #[test]
    fn list_upgradable() {
        parse(&["aptx", "list", "--upgradable"]).unwrap();
    }

    #[test]
    fn list_with_glob() {
        parse(&["aptx", "list", "vim*"]).unwrap();
    }

    #[test]
    fn list_bare() {
        parse(&["aptx", "list"]).unwrap();
    }

    // ─── apt show ────────────────────────────────────────────────

    #[test]
    fn show_single() {
        parse(&["aptx", "show", "vim"]).unwrap();
    }

    #[test]
    fn show_multiple() {
        parse(&["aptx", "show", "vim", "curl"]).unwrap();
    }

    #[test]
    fn show_requires_package() {
        assert!(parse(&["aptx", "show"]).is_err());
    }

    // ─── apt search ──────────────────────────────────────────────

    #[test]
    fn search_query() {
        parse(&["aptx", "search", "editor"]).unwrap();
    }

    #[test]
    fn search_requires_query() {
        assert!(parse(&["aptx", "search"]).is_err());
    }

    // ─── apt update ──────────────────────────────────────────────

    #[test]
    fn update_bare() {
        parse(&["aptx", "update"]).unwrap();
    }

    // ─── apt install ─────────────────────────────────────────────

    #[test]
    fn install_packages() {
        parse(&["aptx", "install", "vim", "curl"]).unwrap();
    }

    #[test]
    fn install_simulate_long() {
        parse(&["aptx", "install", "--simulate", "vim"]).unwrap();
    }

    #[test]
    fn install_simulate_short() {
        parse(&["aptx", "install", "-s", "vim"]).unwrap();
    }

    #[test]
    fn install_requires_packages() {
        assert!(parse(&["aptx", "install"]).is_err());
    }

    #[test]
    fn install_no_install_recommends() {
        parse(&["aptx", "install", "--no-install-recommends", "vim"]).unwrap();
    }

    #[test]
    fn install_download_only() {
        parse(&["aptx", "install", "-d", "vim"]).unwrap();
    }

    #[test]
    fn install_version_pinning() {
        parse(&["aptx", "install", "vim=1.0"]).unwrap();
    }

    // ─── apt reinstall ───────────────────────────────────────────

    #[test]
    fn reinstall_packages() {
        parse(&["aptx", "reinstall", "vim"]).unwrap();
    }

    #[test]
    fn reinstall_simulate() {
        parse(&["aptx", "reinstall", "--simulate", "vim"]).unwrap();
    }

    #[test]
    fn reinstall_requires_packages() {
        assert!(parse(&["aptx", "reinstall"]).is_err());
    }

    // ─── apt remove ──────────────────────────────────────────────

    #[test]
    fn remove_packages() {
        parse(&["aptx", "remove", "vim"]).unwrap();
    }

    #[test]
    fn remove_purge() {
        parse(&["aptx", "remove", "--purge", "vim"]).unwrap();
    }

    #[test]
    fn remove_simulate() {
        parse(&["aptx", "remove", "--simulate", "vim"]).unwrap();
    }

    #[test]
    fn remove_requires_packages() {
        assert!(parse(&["aptx", "remove"]).is_err());
    }

    // ─── apt autoremove ────────────────────────────────────────────

    #[test]
    fn autoremove_bare() {
        parse(&["aptx", "autoremove"]).unwrap();
    }

    #[test]
    fn autoremove_purge() {
        parse(&["aptx", "autoremove", "--purge"]).unwrap();
    }

    #[test]
    fn autoremove_simulate() {
        parse(&["aptx", "autoremove", "--simulate"]).unwrap();
    }

    // ─── apt upgrade / full-upgrade ──────────────────────────────

    #[test]
    fn upgrade_bare() {
        parse(&["aptx", "upgrade"]).unwrap();
    }

    #[test]
    fn upgrade_full() {
        parse(&["aptx", "upgrade", "--full"]).unwrap();
    }

    #[test]
    fn upgrade_simulate() {
        parse(&["aptx", "upgrade", "--simulate"]).unwrap();
    }

    #[test]
    fn upgrade_download_only() {
        parse(&["aptx", "upgrade", "-d"]).unwrap();
    }

    // ─── apt download ────────────────────────────────────────────

    #[test]
    fn download_package() {
        parse(&["aptx", "download", "vim"]).unwrap();
    }

    #[test]
    fn download_version_pinning() {
        parse(&["aptx", "download", "vim=1.0"]).unwrap();
    }

    #[test]
    fn download_requires_packages() {
        assert!(parse(&["aptx", "download"]).is_err());
    }

    // ─── apt depends / rdepends ──────────────────────────────────

    #[test]
    fn depends_package() {
        parse(&["aptx", "depends", "vim"]).unwrap();
    }

    #[test]
    fn depends_reverse() {
        parse(&["aptx", "depends", "--reverse", "vim"]).unwrap();
    }

    #[test]
    fn depends_requires_packages() {
        assert!(parse(&["aptx", "depends"]).is_err());
    }

    // ─── apt policy ──────────────────────────────────────────────

    #[test]
    fn policy_package() {
        parse(&["aptx", "policy", "vim"]).unwrap();
    }

    #[test]
    fn policy_multiple() {
        parse(&["aptx", "policy", "vim", "curl"]).unwrap();
    }

    // ─── apt clean / autoclean ───────────────────────────────────

    #[test]
    fn clean_bare() {
        parse(&["aptx", "clean"]).unwrap();
    }

    #[test]
    fn clean_auto() {
        parse(&["aptx", "clean", "--auto"]).unwrap();
    }

    // ─── aptx-specific: fetch ────────────────────────────────────

    #[test]
    fn fetch_bare() {
        parse(&["aptx", "fetch"]).unwrap();
    }

    #[test]
    fn fetch_debian() {
        parse(&["aptx", "fetch", "--debian"]).unwrap();
    }

    #[test]
    fn fetch_count() {
        parse(&["aptx", "fetch", "--count", "5"]).unwrap();
    }

    // ─── aptx-specific: history ──────────────────────────────────

    #[test]
    fn history_bare() {
        parse(&["aptx", "history"]).unwrap();
    }

    #[test]
    fn history_with_id() {
        parse(&["aptx", "history", "42"]).unwrap();
    }

    // ─── aptx-specific: completions ────────────────────────────────

    #[test]
    fn completions_bash() {
        parse(&["aptx", "completions", "bash"]).unwrap();
    }

    #[test]
    fn completions_zsh() {
        parse(&["aptx", "completions", "zsh"]).unwrap();
    }

    #[test]
    fn completions_fish() {
        parse(&["aptx", "completions", "fish"]).unwrap();
    }

    #[test]
    fn completions_requires_shell() {
        assert!(parse(&["aptx", "completions"]).is_err());
    }

    // ─── aptx-specific: self ──────────────────────────────────────

    #[test]
    fn self_install() {
        parse(&["aptx", "self", "install"]).unwrap();
    }

    #[test]
    fn self_update() {
        parse(&["aptx", "self", "update"]).unwrap();
    }

    #[test]
    fn self_requires_subcommand() {
        assert!(parse(&["aptx", "self"]).is_err());
    }
}
