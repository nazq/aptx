use clap::Args;
use owo_colors::OwoColorize;

use aptx::DepType;

#[derive(Args)]
pub struct DependsArgs {
    /// Package(s) to show dependencies for.
    #[arg(required = true)]
    pub packages: Vec<String>,

    /// Show reverse dependencies instead.
    #[arg(long, short = 'r')]
    pub reverse: bool,
}

pub fn run(args: DependsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;

    for (i, name) in args.packages.iter().enumerate() {
        if i > 0 {
            println!();
        }

        let Some(pkg) = cache.get(name) else {
            return Err(format!("Package '{}' not found", name).into());
        };

        if args.reverse {
            print_rdepends(&pkg);
        } else {
            print_depends(&pkg);
        }
    }

    Ok(())
}

fn print_depends(pkg: &aptx::Package<'_>) {
    let Some(ver) = pkg.candidate() else {
        println!("{}: no candidate version", pkg.name());
        return;
    };

    println!("{}", pkg.name().bold());

    let dep_order = [
        DepType::PreDepends,
        DepType::Depends,
        DepType::Recommends,
        DepType::Suggests,
        DepType::Conflicts,
        DepType::DpkgBreaks,
        DepType::Replaces,
        DepType::Enhances,
    ];

    let map = ver.depends_map();

    for dep_type in &dep_order {
        let Some(deps) = map.get(dep_type) else {
            continue;
        };

        for dep in deps {
            let label = format!("  {}:", dep_type);
            if dep.is_or() {
                let alternatives: Vec<String> = dep.iter().map(format_base_dep).collect();
                println!("{} {}", label.dimmed(), alternatives.join(" | "));
            } else {
                println!("{} {}", label.dimmed(), format_base_dep(dep.first()));
            }
        }
    }
}

fn print_rdepends(pkg: &aptx::Package<'_>) {
    println!("{}", pkg.name().bold());
    println!("  {}", "Reverse Depends:".dimmed());

    let map = pkg.rdepends();

    let dep_order = [
        DepType::PreDepends,
        DepType::Depends,
        DepType::Recommends,
        DepType::Suggests,
        DepType::Conflicts,
        DepType::DpkgBreaks,
        DepType::Replaces,
        DepType::Enhances,
    ];

    let mut any = false;
    for dep_type in &dep_order {
        let Some(deps) = map.get(dep_type) else {
            continue;
        };

        for dep in deps {
            any = true;
            let base = dep.first();
            let name = base.name();
            let constraint = if let (Some(comp), Some(ver)) = (base.comp_type(), base.version()) {
                format!(" ({comp} {ver})")
            } else {
                String::new()
            };
            println!(
                "    {} {}{}",
                format!("{}:", dep_type).dimmed(),
                name,
                constraint.dimmed()
            );
        }
    }

    if !any {
        println!("    (none)");
    }
}

fn format_base_dep(dep: &aptx::BaseDep<'_>) -> String {
    let name = dep.name();
    if let (Some(comp), Some(ver)) = (dep.comp_type(), dep.version()) {
        format!("{name} ({comp} {ver})")
    } else {
        name.to_string()
    }
}
