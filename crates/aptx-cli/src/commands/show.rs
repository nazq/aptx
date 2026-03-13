use clap::Args;

use aptx::DepType;

use crate::ui::theme;

#[derive(Args)]
pub struct ShowArgs {
    /// Package name(s) to show.
    #[arg(required = true)]
    pub packages: Vec<String>,
}

pub fn run(args: ShowArgs) -> Result<(), Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;

    for (i, name) in args.packages.iter().enumerate() {
        if i > 0 {
            println!();
        }

        let Some(pkg) = cache.get(name) else {
            eprintln!("{}: package not found", theme::error_prefix(name));
            continue;
        };

        let Some(ver) = pkg.candidate().or_else(|| pkg.installed()) else {
            eprintln!(
                "{}: no version information available",
                theme::error_prefix(name)
            );
            continue;
        };

        println!("{}: {}", theme::field("Package"), pkg.name());
        println!("{}: {}", theme::field("Version"), ver.version());
        println!("{}: {}", theme::field("Architecture"), ver.arch());

        if let Ok(section) = ver.section() {
            println!("{}: {section}", theme::field("Section"));
        }

        if let Ok(priority) = ver.priority_str() {
            println!("{}: {priority}", theme::field("Priority"));
        }

        println!(
            "{}: {}",
            theme::field("Installed-Size"),
            aptx::unit_str(ver.installed_size(), aptx::NumSys::Binary)
        );
        println!(
            "{}: {}",
            theme::field("Download-Size"),
            aptx::unit_str(ver.size(), aptx::NumSys::Binary)
        );

        println!("{}: {}", theme::field("Source"), ver.source_name());

        // Show dependency fields separately, matching apt show output
        let dep_map = ver.depends_map();
        for (dep_type, label) in [
            (DepType::PreDepends, "Pre-Depends"),
            (DepType::Depends, "Depends"),
            (DepType::Recommends, "Recommends"),
            (DepType::Suggests, "Suggests"),
            (DepType::Conflicts, "Conflicts"),
            (DepType::Replaces, "Replaces"),
            (DepType::DpkgBreaks, "Breaks"),
            (DepType::Enhances, "Enhances"),
        ] {
            if let Some(deps) = dep_map.get(&dep_type) {
                let formatted: Vec<String> =
                    deps.iter().map(|dep| format_dependency(dep)).collect();
                println!("{}: {}", theme::field(label), formatted.join(", "));
            }
        }

        if let Some(desc) = ver.description() {
            println!("{}: {desc}", theme::field("Description"));
        } else if let Some(summary) = ver.summary() {
            // Only show Summary if there's no full Description (which already
            // includes the summary as its first line).
            println!("{}: {summary}", theme::field("Summary"));
        }
    }

    Ok(())
}

/// Format a Dependency (possibly an OR group) for display, e.g. "pkg (>= 1.0) | alt-pkg"
fn format_dependency(dep: &aptx::Dependency<'_>) -> String {
    dep.iter()
        .map(|base| {
            if let (Some(comp), Some(ver)) = (base.comp_type(), base.version()) {
                format!("{} ({comp} {ver})", base.name())
            } else {
                base.name().to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}
