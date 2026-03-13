use std::fs;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};

use crate::escalate;

const SYSTEM_BIN: &str = "/usr/local/bin/aptx";

#[derive(Args)]
pub struct SelfArgs {
    #[command(subcommand)]
    pub command: SelfCommand,
}

#[derive(Subcommand)]
pub enum SelfCommand {
    /// Install aptx to /usr/local/bin.
    Install,
    /// Update aptx in-place from the current binary.
    Update,
}

pub fn run(args: SelfArgs) -> Result<(), Box<dyn std::error::Error>> {
    match args.command {
        SelfCommand::Install => install(),
        SelfCommand::Update => update(),
    }
}

fn source_exe() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    // Resolve symlinks so we copy the real binary
    let resolved = fs::canonicalize(&exe)?;

    // If we're already running from the system install path, we can't
    // update ourselves from ourselves — the user needs to run from
    // a dev build or a downloaded binary.
    if resolved == Path::new(SYSTEM_BIN) {
        return Err("Already running from the system install. \
            Run this command from a new build or downloaded binary."
            .into());
    }

    Ok(resolved)
}

fn install() -> Result<(), Box<dyn std::error::Error>> {
    escalate::ensure_root()?;

    let src = source_exe()?;
    let dest = PathBuf::from(SYSTEM_BIN);

    if dest.exists() {
        println!("aptx is already installed at {SYSTEM_BIN}.");
        println!("Use 'aptx self update' to replace it.");
        return Ok(());
    }

    fs::copy(&src, &dest)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))?;
    }

    println!("Installed aptx to {SYSTEM_BIN} (from {})", src.display());
    Ok(())
}

fn update() -> Result<(), Box<dyn std::error::Error>> {
    escalate::ensure_root()?;

    let src = source_exe()?;
    let dest = PathBuf::from(SYSTEM_BIN);

    if !dest.exists() {
        println!("aptx is not installed at {SYSTEM_BIN}.");
        println!("Use 'aptx self install' first.");
        return Ok(());
    }

    // Atomic-ish update: write to temp, then rename
    let tmp = PathBuf::from(format!("{SYSTEM_BIN}.tmp"));
    fs::copy(&src, &tmp)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
    }

    fs::rename(&tmp, &dest)?;
    println!("Updated aptx at {SYSTEM_BIN} (from {})", src.display());
    Ok(())
}
