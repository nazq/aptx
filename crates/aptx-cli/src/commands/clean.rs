use std::collections::HashSet;
use std::fs;
use std::path::Path;

use clap::Args;

use crate::escalate;

const APT_CACHE_DIR: &str = "/var/cache/apt/archives";

#[derive(Args)]
pub struct CleanArgs {
    /// Only remove .deb files that can no longer be downloaded (autoclean).
    #[arg(long)]
    pub auto: bool,
}

pub fn run(args: CleanArgs) -> Result<(), Box<dyn std::error::Error>> {
    escalate::ensure_root()?;

    let cache_dir = Path::new(APT_CACHE_DIR);
    if !cache_dir.exists() {
        println!("Cache directory does not exist.");
        return Ok(());
    }

    // For autoclean, build a set of downloadable package filenames
    let keep_set = if args.auto {
        build_candidate_set()?
    } else {
        HashSet::new()
    };

    let mut removed = 0u64;
    let mut freed = 0u64;

    for entry in fs::read_dir(cache_dir)? {
        let entry = entry?;
        let path = entry.path();

        // Use entry.file_type() (lstat) to avoid following symlinks
        let ft = entry.file_type()?;
        if !ft.is_file() {
            continue;
        }

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

        if !name.ends_with(".deb") {
            continue;
        }

        // In autoclean mode, keep .deb files whose package+version is still a candidate
        if args.auto && keep_set.contains(name) {
            continue;
        }

        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        fs::remove_file(&path)?;
        removed += 1;
        freed += size;
    }

    // Also clean partial downloads
    let partial_dir = cache_dir.join("partial");
    if partial_dir.exists() {
        for entry in fs::read_dir(&partial_dir)? {
            let entry = entry?;
            let path = entry.path();
            let ft = entry.file_type()?;
            if ft.is_file() {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                fs::remove_file(&path)?;
                removed += 1;
                freed += size;
            }
        }
    }

    if removed == 0 {
        println!("Cache is already clean.");
    } else {
        println!(
            "Removed {} file(s), freed {}.",
            removed,
            aptx::util::unit_str(freed, aptx::util::NumSys::Decimal)
        );
    }

    Ok(())
}

/// Build a set of .deb filenames that are still downloadable candidates.
///
/// Instead of iterating all 60k+ packages, we scan the cache dir first
/// (typically <100 .deb files) and then check each against the apt cache.
fn build_candidate_set() -> Result<HashSet<String>, Box<dyn std::error::Error>> {
    let cache_dir = Path::new(APT_CACHE_DIR);
    let cache = aptx::Cache::new()?;
    let mut set = HashSet::new();

    // Only look up packages that have .deb files on disk
    for entry in fs::read_dir(cache_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_str().unwrap_or_default().to_string();
        if !name.ends_with(".deb") {
            continue;
        }

        // Parse "name_version_arch.deb" — extract package name (before first '_')
        if let Some(pkg_name) = name.split('_').next() {
            if let Some(pkg) = cache.get(pkg_name) {
                if let Some(cand) = pkg.candidate() {
                    let expected = format!(
                        "{}_{}_{}.deb",
                        pkg_name,
                        cand.version().replace(':', "%3a"),
                        cand.arch()
                    );
                    if expected == name {
                        set.insert(name);
                    }
                }
            }
        }
    }

    Ok(set)
}
