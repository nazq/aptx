//! Throwaway sampler — run with: cargo run --bin table_sampler
//!
//! Shows every tabled style variation we might want, with color,
//! for each aptx use case. Pick the ones you like.

use owo_colors::OwoColorize;
use tabled::{
    settings::{
        object::{Columns, Rows},
        style::{HorizontalLine, Style},
        Alignment, Color, Modify, Padding,
    },
    Table, Tabled,
};

// ═══════════════════════════════════════════════════════════════
// Fake data structs
// ═══════════════════════════════════════════════════════════════

#[derive(Tabled, Clone)]
struct InstallRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
    #[tabled(rename = "Size")]
    size: String,
}

#[derive(Tabled, Clone)]
struct UpgradeRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
    #[tabled(rename = "Size")]
    size: String,
}

#[derive(Tabled, Clone)]
struct RemoveRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
}

#[derive(Tabled, Clone)]
struct ListRow {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
    #[tabled(rename = "Arch")]
    arch: String,
    #[tabled(rename = "Status")]
    status: String,
}

#[derive(Tabled, Clone)]
struct HistoryRow {
    #[tabled(rename = "ID")]
    id: String,
    #[tabled(rename = "Date")]
    date: String,
    #[tabled(rename = "Operation")]
    operation: String,
    #[tabled(rename = "Packages")]
    packages: String,
    #[tabled(rename = "Status")]
    status: String,
}

#[derive(Tabled, Clone)]
struct MirrorRow {
    #[tabled(rename = "Mirror")]
    mirror: String,
    #[tabled(rename = "Latency")]
    latency: String,
    #[tabled(rename = "Status")]
    status: String,
}

// ═══════════════════════════════════════════════════════════════
// Sample data
// ═══════════════════════════════════════════════════════════════

fn install_data() -> Vec<InstallRow> {
    vec![
        InstallRow {
            name: "libart-2.0-2".into(),
            version: "2.3.21-4".into(),
            size: "52 KB".into(),
        },
        InstallRow {
            name: "libgnomecanvas2-0".into(),
            version: "2.30.3-4.1build3".into(),
            size: "85 KB".into(),
        },
        InstallRow {
            name: "libgnomecanvas2-common".into(),
            version: "2.30.3-4.1build3".into(),
            size: "114 KB".into(),
        },
        InstallRow {
            name: "xournal".into(),
            version: "1:0.4.8.2016-9".into(),
            size: "318 KB".into(),
        },
    ]
}

fn upgrade_data() -> Vec<UpgradeRow> {
    vec![
        UpgradeRow {
            name: "libssl3t64".into(),
            version: format!(
                "{} → {}",
                "3.3.1-2ubuntu1.1".red(),
                "3.3.1-2ubuntu1.2".green()
            ),
            size: "2.1 MB".into(),
        },
        UpgradeRow {
            name: "openssl".into(),
            version: format!("{} → {}", "3.3.1-2ubuntu1".red(), "3.3.1-2ubuntu2".green()),
            size: "1.1 MB".into(),
        },
        UpgradeRow {
            name: "curl".into(),
            version: format!(
                "{} → {}",
                "8.5.0-2ubuntu10.6".red(),
                "8.5.0-2ubuntu10.7".green()
            ),
            size: "227 KB".into(),
        },
    ]
}

fn remove_data() -> Vec<RemoveRow> {
    vec![
        RemoveRow {
            name: "firefox".into(),
            version: "128.0-1".into(),
        },
        RemoveRow {
            name: "firefox-locale-en".into(),
            version: "128.0-1".into(),
        },
    ]
}

fn list_data() -> Vec<ListRow> {
    vec![
        ListRow {
            name: "vim".into(),
            version: "2:9.1.0-1ubuntu2".into(),
            arch: "amd64".into(),
            status: format!("{}", "installed".green()),
        },
        ListRow {
            name: "vim-common".into(),
            version: "2:9.1.0-1ubuntu2".into(),
            arch: "all".into(),
            status: format!("{}", "installed".green()),
        },
        ListRow {
            name: "vim-runtime".into(),
            version: "2:9.1.0-1ubuntu2".into(),
            arch: "all".into(),
            status: format!("{}", "installed".green()),
        },
        ListRow {
            name: "vim-tiny".into(),
            version: "2:9.1.0-1ubuntu2".into(),
            arch: "amd64".into(),
            status: format!("{}", "available".yellow()),
        },
    ]
}

fn history_data() -> Vec<HistoryRow> {
    vec![
        HistoryRow {
            id: "42".into(),
            date: "2026-03-13 08:45".into(),
            operation: "install".into(),
            packages: "4".into(),
            status: format!("{}", "success".green()),
        },
        HistoryRow {
            id: "41".into(),
            date: "2026-03-12 14:22".into(),
            operation: "upgrade".into(),
            packages: "16".into(),
            status: format!("{}", "success".green()),
        },
        HistoryRow {
            id: "40".into(),
            date: "2026-03-11 09:10".into(),
            operation: "remove".into(),
            packages: "2".into(),
            status: format!("{}", "success".green()),
        },
    ]
}

fn mirror_data() -> Vec<MirrorRow> {
    vec![
        MirrorRow {
            mirror: "http://us.archive.ubuntu.com/ubuntu".into(),
            latency: format!("{}", "12 ms".green()),
            status: format!("{}", "OK".green()),
        },
        MirrorRow {
            mirror: "http://mirror.pit.teraswitch.com/ubuntu".into(),
            latency: format!("{}", "18 ms".cyan()),
            status: format!("{}", "OK".green()),
        },
        MirrorRow {
            mirror: "http://mirror.cs.uchicago.edu/ubuntu".into(),
            latency: format!("{}", "45 ms".yellow()),
            status: format!("{}", "OK".green()),
        },
        MirrorRow {
            mirror: "http://mirror.example.broken/ubuntu".into(),
            latency: format!("{}", "timeout".red()),
            status: format!("{}", "FAIL".red()),
        },
    ]
}

// ═══════════════════════════════════════════════════════════════
// Helpers
// ═══════════════════════════════════════════════════════════════

fn bold_dim() -> Color {
    Color::new("\x1b[1;2m", "\x1b[0m")
}
fn bold_white() -> Color {
    Color::new("\x1b[1;37m", "\x1b[0m")
}
fn dim_border() -> Color {
    Color::new("\x1b[2m", "\x1b[0m")
}

fn heading(label: &str) {
    let width = 80;
    println!();
    println!("{}", "═".repeat(width).dimmed());
    println!("  {}", label.bold());
    println!("{}", "═".repeat(width).dimmed());
    println!();
}

fn sub(label: &str) {
    println!("  {}", label.dimmed());
    println!();
}

fn section(label: &str, color: &str) {
    match color {
        "green" => println!("\n {}", label.green().bold()),
        "cyan" => println!("\n {}", label.cyan().bold()),
        "red" => println!("\n {}", label.red().bold()),
        _ => println!("\n {}", label.bold()),
    }
}

fn summary(installs: usize, upgrades: usize, removals: usize) {
    println!(
        "\n Summary: {} installed, {} upgraded, {} removed",
        installs.to_string().green().bold(),
        upgrades.to_string().cyan().bold(),
        removals.to_string().red().bold(),
    );
    println!(" Download size: {}", "569 KB".bold());
    println!(" Disk space: {}", "+2.4 MB".green());
    println!();
    println!(" Do you want to continue? [Y/n] ");
}

fn color_names_green(data: &[InstallRow]) -> Vec<InstallRow> {
    data.iter()
        .map(|r| InstallRow {
            name: format!("{}", r.name.green()),
            ..r.clone()
        })
        .collect()
}

fn color_names_cyan(data: &[UpgradeRow]) -> Vec<UpgradeRow> {
    data.iter()
        .map(|r| UpgradeRow {
            name: format!("{}", r.name.cyan()),
            ..r.clone()
        })
        .collect()
}

fn color_names_red(data: &[RemoveRow]) -> Vec<RemoveRow> {
    data.iter()
        .map(|r| RemoveRow {
            name: format!("{}", r.name.red()),
            ..r.clone()
        })
        .collect()
}

// ═══════════════════════════════════════════════════════════════
// TRANSACTION STYLES
// ═══════════════════════════════════════════════════════════════

fn main() {
    println!();
    println!("{}", " APTX TABLE STYLE SAMPLER ".on_blue().white().bold());

    // ─── TRANSACTION ─────────────────────────────────────────────

    heading("USE CASE 1: TRANSACTION — install/upgrade/remove");

    // ── Style A: Blank (no borders at all) ───────────────────────
    sub("Style A: Blank — no borders, just padding");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::blank())
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style B: Modern ──────────────────────────────────────────
    sub("Style B: Modern — thin Unicode box");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style C: Rounded ─────────────────────────────────────────
    sub("Style C: Rounded");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style D: Sharp ───────────────────────────────────────────
    sub("Style D: Sharp — thick borders");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::sharp())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style E: Markdown ────────────────────────────────────────
    sub("Style E: Markdown — pipe-separated");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::markdown())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style F: Dots ────────────────────────────────────────────
    sub("Style F: Dots");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::dots())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style G: ASCII Rounded ───────────────────────────────────
    sub("Style G: ASCII Rounded");
    {
        section("Installing:", "green");
        let mut t = Table::new(install_data());
        t.with(Style::ascii_rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style H: Blank + manual underline ────────────────────────
    sub("Style H: Blank + header underline (thin ─ line)");
    {
        section("Installing:", "green");
        let data = install_data();
        let mut t = Table::new(data);
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style I: Nala-like colored separator bars ────────────────
    sub("Style I: Colored separator bars (nala-like)");
    {
        println!(" {}", "═".repeat(70).green());
        println!("  {}", "Installing".green().bold());
        println!(" {}", "═".repeat(70).green());
        let data = install_data();
        let mut t = Table::new(data);
        t.with(Style::blank())
            .with(Padding::new(2, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        println!(" {}", "═".repeat(70).green());
        summary(4, 0, 0);
    }

    // ── Style J: Rounded + green names ───────────────────────────
    sub("Style J: Rounded + green package names");
    {
        section("Installing:", "green");
        let data = color_names_green(&install_data());
        let mut t = Table::new(data);
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");
        summary(4, 0, 0);
    }

    // ── Style K: Modern + colored names, all 3 sections ──────────
    sub("Style K: Modern + colored names per section");
    {
        section("Installing:", "green");
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Upgrading:", "cyan");
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Removing:", "red");
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()));
        println!("{t}");

        summary(4, 3, 2);
    }

    // ── Style L: Rounded + colored names, all 3 sections ─────────
    sub("Style L: Rounded + colored names per section");
    {
        section("Installing:", "green");
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Upgrading:", "cyan");
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Removing:", "red");
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()));
        println!("{t}");

        summary(4, 3, 2);
    }

    // ── Style M: Blank + underline + colored names ───────────────
    sub("Style M: Blank + header underline + colored names");
    {
        section("Installing:", "green");
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Upgrading:", "cyan");
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        section("Removing:", "red");
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()));
        println!("{t}");

        summary(4, 3, 2);
    }

    // ── Style N: Modern + dim borders + colored names ────────────
    sub("Style N: Modern + dim/faint borders + colored names");
    {
        section("Installing:", "green");
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        section("Upgrading:", "cyan");
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        section("Removing:", "red");
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        summary(4, 3, 2);
    }

    // ── Style O: Rounded + dim borders + colored names ───────────
    sub("Style O: Rounded + dim borders + colored names");
    {
        section("Installing:", "green");
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        section("Upgrading:", "cyan");
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(Modify::new(Columns::last()).with(Alignment::right()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        section("Removing:", "red");
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");

        summary(4, 3, 2);
    }

    // ── Style P: Nala bars + blank + colored names ───────────────
    sub("Style P: Nala separator bars + blank table + colored names");
    {
        let bar = "═".repeat(70);
        println!(" {}", bar.green());
        println!("  {}", "Installing".green().bold());
        println!(" {}", bar.green());
        let mut t = Table::new(color_names_green(&install_data()));
        t.with(Style::blank())
            .with(Padding::new(2, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        println!(" {}", bar.cyan());
        println!("  {}", "Upgrading".cyan().bold());
        println!(" {}", bar.cyan());
        let mut t = Table::new(color_names_cyan(&upgrade_data()));
        t.with(Style::blank())
            .with(Padding::new(2, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()))
            .with(Modify::new(Columns::last()).with(Alignment::right()));
        println!("{t}");

        println!(" {}", bar.red());
        println!("  {}", "Removing".red().bold());
        println!(" {}", bar.red());
        let mut t = Table::new(color_names_red(&remove_data()));
        t.with(Style::blank())
            .with(Padding::new(2, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()));
        println!("{t}");

        println!(" {}", bar.dimmed());
        println!("  {}", "Summary".bold());
        println!(" {}", bar.dimmed());
        summary(4, 3, 2);
    }

    // ─── USE CASE 2: PACKAGE LIST ────────────────────────────────

    heading("USE CASE 2: PACKAGE LIST — aptx list vim*");

    sub("Style A: Blank + header underline");
    {
        let mut t = Table::new(list_data());
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()));
        println!("{t}");
    }

    sub("Style B: Rounded");
    {
        let mut t = Table::new(list_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()));
        println!("{t}");
    }

    sub("Style C: Modern + dim borders");
    {
        let mut t = Table::new(list_data());
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    sub("Style D: Rounded + dim borders");
    {
        let mut t = Table::new(list_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    // ─── USE CASE 3: HISTORY ─────────────────────────────────────

    heading("USE CASE 3: HISTORY — aptx history");

    sub("Style A: Blank + header underline");
    {
        let mut t = Table::new(history_data());
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()));
        println!("{t}");
    }

    sub("Style B: Rounded");
    {
        let mut t = Table::new(history_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()));
        println!("{t}");
    }

    sub("Style C: Modern + dim borders");
    {
        let mut t = Table::new(history_data());
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    sub("Style D: Rounded + dim borders");
    {
        let mut t = Table::new(history_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    // ─── USE CASE 4: FETCH MIRRORS ──────────────────────────────

    heading("USE CASE 4: FETCH — aptx fetch");

    sub("Style A: Blank + header underline");
    {
        let mut t = Table::new(mirror_data());
        t.with(Style::blank().horizontals([(1, HorizontalLine::new('─').intersection('─'))]))
            .with(Padding::new(1, 2, 0, 0))
            .with(Modify::new(Rows::first()).with(bold_dim()));
        println!("{t}");
    }

    sub("Style B: Rounded");
    {
        let mut t = Table::new(mirror_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()));
        println!("{t}");
    }

    sub("Style C: Modern + dim borders");
    {
        let mut t = Table::new(mirror_data());
        t.with(Style::modern())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    sub("Style D: Rounded + dim borders");
    {
        let mut t = Table::new(mirror_data());
        t.with(Style::rounded())
            .with(Modify::new(Rows::first()).with(bold_white()))
            .with(tabled::settings::style::BorderColor::filled(dim_border()));
        println!("{t}");
    }

    // ─── LEGEND ──────────────────────────────────────────────────

    heading("STYLE LEGEND");
    println!("  Transaction styles (A–P):");
    println!("    A = Blank, no borders");
    println!("    B = Modern (thin Unicode box)");
    println!("    C = Rounded (soft corners)");
    println!("    D = Sharp (thick borders)");
    println!("    E = Markdown (pipes)");
    println!("    F = Dots");
    println!("    G = ASCII Rounded");
    println!("    H = Blank + header underline");
    println!("    I = Colored separator bars (nala-like)");
    println!("    J = Rounded + green names");
    println!("    K = Modern + colored names per section");
    println!("    L = Rounded + colored names per section");
    println!("    M = Blank + underline + colored names");
    println!("    N = Modern + dim borders + colored names");
    println!("    O = Rounded + dim borders + colored names");
    println!("    P = Nala bars + blank + colored names");
    println!();
    println!("  Secondary use cases (A–D each):");
    println!("    A = Blank + header underline");
    println!("    B = Rounded");
    println!("    C = Modern + dim borders");
    println!("    D = Rounded + dim borders");
    println!();
}
