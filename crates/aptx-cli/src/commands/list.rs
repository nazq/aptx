use clap::Args;

use crate::ui::summary::PackageRow;
use crate::ui::theme;

#[derive(Args)]
pub struct ListArgs {
    /// Only show installed packages.
    #[arg(long)]
    pub installed: bool,

    /// Only show upgradable packages.
    #[arg(long)]
    pub upgradable: bool,

    /// Filter by package name (glob pattern).
    pub pattern: Option<String>,
}

pub fn run(args: ListArgs) -> Result<(), Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;
    let mut rows: Vec<PackageRow> = Vec::new();

    for pkg in cache.packages() {
        if !pkg.has_versions() {
            continue;
        }

        if args.installed && !pkg.is_installed() {
            continue;
        }

        if args.upgradable && !pkg.is_upgradable() {
            continue;
        }

        if let Some(ref pattern) = args.pattern {
            if !glob_match(&pattern.to_lowercase(), &pkg.name().to_lowercase()) {
                continue;
            }
        }

        let version = if args.installed {
            pkg.installed()
        } else {
            pkg.candidate()
        };

        let ver_str = version
            .as_ref()
            .map(|v| v.version().to_string())
            .unwrap_or_default();

        let status = if pkg.is_installed() {
            theme::installed_tag()
        } else {
            theme::available_tag()
        };

        rows.push(PackageRow {
            name: pkg.name().to_string(),
            version: ver_str,
            arch: pkg.arch().to_string(),
            status,
        });
    }

    rows.sort_by(|a, b| a.name.cmp(&b.name));

    if rows.is_empty() {
        println!("No packages found.");
        return Ok(());
    }

    crate::ui::summary::print_package_table(&rows);
    println!("\n{} packages listed.", rows.len());
    Ok(())
}

/// Simple glob matching supporting `*` and `?`.
fn glob_match(pattern: &str, name: &str) -> bool {
    let mut pat = pattern.chars().peekable();
    let mut text = name.chars().peekable();

    fn do_match(
        pat: &mut std::iter::Peekable<std::str::Chars>,
        text: &mut std::iter::Peekable<std::str::Chars>,
    ) -> bool {
        while let Some(&p) = pat.peek() {
            match p {
                '*' => {
                    pat.next();
                    if pat.peek().is_none() {
                        return true;
                    }
                    while text.peek().is_some() {
                        let mut pat_clone = pat.clone();
                        let mut text_clone = text.clone();
                        if do_match(&mut pat_clone, &mut text_clone) {
                            return true;
                        }
                        text.next();
                    }
                    return false;
                }
                '?' => {
                    pat.next();
                    if text.next().is_none() {
                        return false;
                    }
                }
                c => {
                    pat.next();
                    match text.next() {
                        Some(t) if t == c => {}
                        _ => return false,
                    }
                }
            }
        }
        text.peek().is_none()
    }

    do_match(&mut pat, &mut text)
}
