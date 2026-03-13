use clap::Args;

use crate::ui::theme;

#[derive(Args)]
pub struct SearchArgs {
    /// Search term (matches package name and description).
    #[arg(required = true)]
    pub query: String,
}

/// Case-insensitive substring search without allocating.
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let needle_bytes = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(needle_bytes.len())
        .any(|window| window.eq_ignore_ascii_case(needle_bytes))
}

pub fn run(args: SearchArgs) -> Result<(), Box<dyn std::error::Error>> {
    let cache = aptx::Cache::new()?;
    let mut found = 0u32;

    for pkg in cache.packages() {
        if !pkg.has_versions() {
            continue;
        }

        let name = pkg.name();
        let name_match = contains_ignore_ascii_case(name, &args.query);

        let ver = pkg.candidate().or_else(|| pkg.installed());
        let summary = ver.as_ref().and_then(|v| v.summary());
        let desc_match = summary
            .as_ref()
            .is_some_and(|s| contains_ignore_ascii_case(s, &args.query));

        if !name_match && !desc_match {
            continue;
        }

        found += 1;

        let status = if pkg.is_installed() {
            theme::installed_marker()
        } else {
            " "
        };

        let ver_str = ver
            .as_ref()
            .map(|v| v.version().to_string())
            .unwrap_or_default();
        let sum_str = summary.unwrap_or_default();

        println!("{status} {name}/{ver_str} - {sum_str}");
    }

    if found == 0 {
        println!("No packages found matching '{}'.", args.query);
    } else {
        println!("\n{found} packages found.");
    }

    Ok(())
}
