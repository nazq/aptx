use clap::Args;
use owo_colors::OwoColorize;

use crate::download;

#[derive(Args)]
pub struct DownloadArgs {
    /// Package(s) to download. Supports pkg=version syntax.
    #[arg(required = true)]
    pub packages: Vec<String>,
}

pub fn run(args: DownloadArgs) -> Result<(), Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;
    let cwd = std::env::current_dir()?;

    let mut uris = Vec::new();

    for spec in &args.packages {
        let (pkg_name, pkg_version) = if spec.contains('=') {
            let mut parts = spec.splitn(2, '=');
            (parts.next().unwrap(), Some(parts.next().unwrap()))
        } else {
            (spec.as_str(), None)
        };

        let Some(pkg) = cache.get(pkg_name) else {
            return Err(format!("Package '{}' not found", pkg_name).into());
        };

        let ver = if let Some(ver_str) = pkg_version {
            match pkg.get_version(ver_str) {
                Some(v) => v,
                None => {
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
        } else {
            match pkg.candidate() {
                Some(v) => v,
                None => return Err(format!("No candidate version for '{}'", pkg_name).into()),
            }
        };

        // Get download URI
        let uri = ver
            .uris()
            .next()
            .ok_or_else(|| format!("No downloadable URI for '{}' {}", pkg_name, ver.version()))?;

        let filename = format!(
            "{}_{}_{}.deb",
            pkg_name,
            ver.version().replace(':', "%3a"),
            ver.arch()
        );

        uris.push(aptx::DownloadUri {
            uri,
            dest: cwd.join(&filename),
            size: ver.size(),
            sha256: ver.sha256(),
        });

        println!(
            "  {} {} {} {}",
            "Get".blue().bold(),
            pkg_name,
            ver.version().dimmed(),
            format!(
                "[{}]",
                aptx::util::unit_str(ver.size(), aptx::util::NumSys::Decimal)
            )
            .dimmed()
        );
    }

    if uris.is_empty() {
        println!("Nothing to download.");
        return Ok(());
    }

    download::download_packages(&uris)?;

    // Print where files were saved
    println!();
    for uri in &uris {
        println!("  {} {}", "Saved".green().bold(), uri.dest.display());
    }

    Ok(())
}
