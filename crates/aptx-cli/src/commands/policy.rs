use clap::Args;
use owo_colors::OwoColorize;

#[derive(Args)]
pub struct PolicyArgs {
    /// Package(s) to show policy for. If omitted, shows repository priorities.
    pub packages: Vec<String>,
}

pub fn run(args: PolicyArgs) -> Result<(), Box<dyn std::error::Error>> {
    if args.packages.is_empty() {
        return Err("Usage: aptx policy <package>...".into());
    }

    let cache = aptx::Cache::new()?;

    for (i, name) in args.packages.iter().enumerate() {
        if i > 0 {
            println!();
        }

        let Some(pkg) = cache.get(name) else {
            return Err(format!("Package '{}' not found", name).into());
        };

        print_package_policy(&cache, &pkg);
    }

    Ok(())
}

fn print_package_policy(cache: &aptx::Cache, pkg: &aptx::Package<'_>) {
    println!("{}:", pkg.name().bold());

    // Installed version
    let installed_str = pkg
        .installed()
        .map(|v| v.version().to_string())
        .unwrap_or_else(|| "(none)".to_string());
    println!("  {}: {}", "Installed".dimmed(), installed_str);

    // Candidate version
    let candidate_str = pkg
        .candidate()
        .map(|v| v.version().to_string())
        .unwrap_or_else(|| "(none)".to_string());
    println!("  {}: {}", "Candidate".dimmed(), candidate_str);

    // Version table
    println!("  {}:", "Version table".dimmed());

    let installed_ver = pkg.installed().map(|v| v.version().to_string());

    // Collect versions with priorities, sorted by priority descending
    let mut versions: Vec<_> = pkg
        .versions()
        .map(|ver| {
            let priority = cache.priority(&ver);
            let ver_str = ver.version().to_string();
            let origins: Vec<String> = ver
                .package_files()
                .map(|pf| {
                    let site = pf.site().unwrap_or("");
                    let archive = pf.archive().unwrap_or("");
                    let component = pf.component().unwrap_or("");
                    let arch = ver.arch();

                    // The dpkg/status "file" has no site and archive "now"
                    if site.is_empty() || archive == "now" {
                        "/var/lib/dpkg/status".to_string()
                    } else if component.is_empty() {
                        format!("{site} {archive} {arch}")
                    } else {
                        format!("{site} {archive}/{component} {arch} Packages")
                    }
                })
                .collect();
            (ver_str, priority, origins)
        })
        .collect();

    versions.sort_by(|a, b| b.1.cmp(&a.1));

    for (ver_str, priority, origins) in &versions {
        let marker = if installed_ver.as_deref() == Some(ver_str.as_str()) {
            " ***"
        } else {
            "    "
        };
        println!(
            "  {} {} {}",
            marker.green().bold(),
            ver_str,
            priority.bold()
        );
        for origin in origins {
            println!("        {}", origin.dimmed());
        }
    }
}
