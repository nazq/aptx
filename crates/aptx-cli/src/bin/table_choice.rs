//! Style choices — run with: cargo run --bin table_choice
//!
//! Shows the chosen style (P: nala bars + blank + colored names)
//! applied consistently across all use cases.

use owo_colors::OwoColorize;
use tabled::{
    settings::{
        object::{Columns, Rows},
        style::Style,
        Alignment, Color, Modify, Padding,
    },
    Table, Tabled,
};

// ═══════════════════════════════════════════════════════════════
// Data structs
// ═══════════════════════════════════════════════════════════════

#[derive(Tabled, Clone)]
struct ThreeCol {
    #[tabled(rename = "Package")]
    name: String,
    #[tabled(rename = "Version")]
    version: String,
    #[tabled(rename = "Size")]
    size: String,
}

#[derive(Tabled, Clone)]
struct TwoCol {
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
// Shared style helpers — this is what we'd extract into ui/
// ═══════════════════════════════════════════════════════════════

fn bold_dim() -> Color {
    Color::new("\x1b[1;2m", "\x1b[0m")
}

fn bar(color: &str) -> String {
    let ch = "═";
    let w = term_width().min(80);
    let line = ch.repeat(w);
    match color {
        "green" => format!("{}", line.green()),
        "cyan" => format!("{}", line.cyan()),
        "red" => format!("{}", line.red()),
        "yellow" => format!("{}", line.yellow()),
        "blue" => format!("{}", line.blue()),
        _ => format!("{}", line.dimmed()),
    }
}

fn section_header(label: &str, color: &str) {
    println!("{}", bar(color));
    match color {
        "green" => println!(" {}", label.green().bold()),
        "cyan" => println!(" {}", label.cyan().bold()),
        "red" => println!(" {}", label.red().bold()),
        "yellow" => println!(" {}", label.yellow().bold()),
        "blue" => println!(" {}", label.blue().bold()),
        _ => println!(" {}", label.bold()),
    }
    println!("{}", bar(color));
}

fn section_footer() {
    // no-op for now — the next section_header or summary provides visual break
}

fn apply_table_style(table: &mut Table, right_align_last: bool) {
    table
        .with(Style::blank())
        .with(Padding::new(1, 2, 0, 0))
        .with(Modify::new(Rows::first()).with(bold_dim()));
    if right_align_last {
        table.with(Modify::new(Columns::last()).with(Alignment::right()));
    }
}

fn term_width() -> usize {
    #[repr(C)]
    struct Winsize {
        ws_row: u16,
        ws_col: u16,
        ws_xpixel: u16,
        ws_ypixel: u16,
    }
    let mut ws = Winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let ret = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
    if ret == 0 && ws.ws_col > 0 {
        ws.ws_col as usize
    } else {
        80
    }
}

// ═══════════════════════════════════════════════════════════════
// Sample data
// ═══════════════════════════════════════════════════════════════

fn install_data() -> Vec<ThreeCol> {
    vec![
        ThreeCol {
            name: format!("{}", "libart-2.0-2".green()),
            version: "2.3.21-4".into(),
            size: "52 KB".into(),
        },
        ThreeCol {
            name: format!("{}", "libgnomecanvas2-0".green()),
            version: "2.30.3-4.1build3".into(),
            size: "85 KB".into(),
        },
        ThreeCol {
            name: format!("{}", "libgnomecanvas2-common".green()),
            version: "2.30.3-4.1build3".into(),
            size: "114 KB".into(),
        },
        ThreeCol {
            name: format!("{}", "xournal".green()),
            version: "1:0.4.8.2016-9".into(),
            size: "318 KB".into(),
        },
    ]
}

fn upgrade_data() -> Vec<ThreeCol> {
    vec![
        ThreeCol {
            name: format!("{}", "libssl3t64".cyan()),
            version: format!(
                "{} → {}",
                "3.3.1-2ubuntu1.1".red(),
                "3.3.1-2ubuntu1.2".green()
            ),
            size: "2.1 MB".into(),
        },
        ThreeCol {
            name: format!("{}", "openssl".cyan()),
            version: format!("{} → {}", "3.3.1-2ubuntu1".red(), "3.3.1-2ubuntu2".green()),
            size: "1.1 MB".into(),
        },
        ThreeCol {
            name: format!("{}", "curl".cyan()),
            version: format!(
                "{} → {}",
                "8.5.0-2ubuntu10.6".red(),
                "8.5.0-2ubuntu10.7".green()
            ),
            size: "227 KB".into(),
        },
    ]
}

fn remove_data() -> Vec<TwoCol> {
    vec![
        TwoCol {
            name: format!("{}", "firefox".red()),
            version: "128.0-1".into(),
        },
        TwoCol {
            name: format!("{}", "firefox-locale-en".red()),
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
            operation: format!("{}", "install".green()),
            packages: "4".into(),
            status: format!("{}", "success".green()),
        },
        HistoryRow {
            id: "41".into(),
            date: "2026-03-12 14:22".into(),
            operation: format!("{}", "upgrade".cyan()),
            packages: "16".into(),
            status: format!("{}", "success".green()),
        },
        HistoryRow {
            id: "40".into(),
            date: "2026-03-11 09:10".into(),
            operation: format!("{}", "remove".red()),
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
// CHOSEN STYLES
// ═══════════════════════════════════════════════════════════════

fn main() {
    println!();

    // ─── TRANSACTION: install + upgrade + remove ─────────────────

    println!(
        "{}",
        " TRANSACTION: sudo aptx install xournal "
            .on_blue()
            .white()
            .bold()
    );
    println!();

    section_header("Installing", "green");
    let mut t = Table::new(install_data());
    apply_table_style(&mut t, true);
    println!("{t}");
    section_footer();

    section_header("Upgrading", "cyan");
    let mut t = Table::new(upgrade_data());
    apply_table_style(&mut t, true);
    println!("{t}");
    section_footer();

    section_header("Removing", "red");
    let mut t = Table::new(remove_data());
    apply_table_style(&mut t, false);
    println!("{t}");
    section_footer();

    // Summary
    println!("{}", bar("dim"));
    println!(" {}", "Summary".bold());
    println!("{}", bar("dim"));
    println!(
        "  {} installed, {} upgraded, {} removed",
        "4".green().bold(),
        "3".cyan().bold(),
        "2".red().bold(),
    );
    println!("  Download size: {}", "569 KB".bold());
    println!("  Disk space: {}", "+2.4 MB".green());
    println!();
    println!("  Do you want to continue? [Y/n] ");
    println!();

    // ─── LIST ────────────────────────────────────────────────────

    println!("{}", " LIST: aptx list vim* ".on_blue().white().bold());
    println!();

    section_header("Packages", "blue");
    let mut t = Table::new(list_data());
    apply_table_style(&mut t, false);
    println!("{t}");
    println!();

    // ─── HISTORY ─────────────────────────────────────────────────

    println!("{}", " HISTORY: aptx history ".on_blue().white().bold());
    println!();

    section_header("Transaction History", "blue");
    let mut t = Table::new(history_data());
    apply_table_style(&mut t, false);
    println!("{t}");
    println!();

    // ─── HISTORY DETAIL ──────────────────────────────────────────

    println!(
        "{}",
        " HISTORY DETAIL: aptx history 42 ".on_blue().white().bold()
    );
    println!();

    section_header("Transaction #42 — install", "green");
    let mut t = Table::new(install_data());
    apply_table_style(&mut t, true);
    println!("{t}");
    println!();

    // ─── FETCH ───────────────────────────────────────────────────

    println!("{}", " FETCH: aptx fetch ".on_blue().white().bold());
    println!();

    section_header("Mirror Speed Test", "blue");
    let mut t = Table::new(mirror_data());
    apply_table_style(&mut t, false);
    println!("{t}");
    println!();

    // ─── SEARCH ──────────────────────────────────────────────────

    println!(
        "{}",
        " SEARCH: aptx search editor ".on_blue().white().bold()
    );
    println!();

    section_header("Search Results", "blue");
    {
        #[derive(Tabled)]
        struct SearchRow {
            #[tabled(rename = "Package")]
            name: String,
            #[tabled(rename = "Version")]
            version: String,
            #[tabled(rename = "Description")]
            description: String,
            #[tabled(rename = "Status")]
            status: String,
        }
        let data = vec![
            SearchRow {
                name: "vim".into(),
                version: "2:9.1.0-1ubuntu2".into(),
                description: "Vi IMproved - enhanced vi editor".into(),
                status: format!("{}", "installed".green()),
            },
            SearchRow {
                name: "nano".into(),
                version: "8.3-1".into(),
                description: "small, friendly text editor".into(),
                status: format!("{}", "installed".green()),
            },
            SearchRow {
                name: "gedit".into(),
                version: "48.2-1".into(),
                description: "GNOME text editor".into(),
                status: format!("{}", "available".yellow()),
            },
            SearchRow {
                name: "micro".into(),
                version: "2.0.14-1".into(),
                description: "modern terminal-based text editor".into(),
                status: format!("{}", "available".yellow()),
            },
        ];
        let mut t = Table::new(data);
        apply_table_style(&mut t, false);
        println!("{t}");
    }
    println!();

    // ─── SHOW ────────────────────────────────────────────────────

    println!("{}", " SHOW: aptx show vim ".on_blue().white().bold());
    println!();

    section_header("vim", "blue");
    println!("  {}  2:9.1.0-1ubuntu2", "Version:".bold());
    println!("  {}  Bram Moolenaar <bram@vim.org>", "Maintainer:".bold());
    println!("  {}  15.3 MB", "Installed-Size:".bold());
    println!(
        "  {}  libacl1, libc6, libgpm2, libselinux1, libtinfo6",
        "Depends:".bold()
    );
    println!(
        "  {}  Vi IMproved - enhanced vi editor",
        "Description:".bold()
    );
    println!("  {}  {}", "Status:".bold(), "installed".green());
    println!();
}
