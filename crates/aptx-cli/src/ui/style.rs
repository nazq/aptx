use owo_colors::OwoColorize;
use tabled::{
    settings::{
        object::{Columns, Rows},
        style::Style,
        Alignment, Color, Modify, Padding,
    },
    Table,
};

fn bold_dim() -> Color {
    Color::new("\x1b[1;2m", "\x1b[0m")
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

fn bar_str(color: BarColor) -> String {
    let w = term_width().min(80);
    let line = "═".repeat(w);
    match color {
        BarColor::Green => format!("{}", line.green()),
        BarColor::Cyan => format!("{}", line.cyan()),
        BarColor::Red => format!("{}", line.red()),
        BarColor::Blue => format!("{}", line.blue()),
        BarColor::Dim => format!("{}", line.dimmed()),
    }
}

#[derive(Clone, Copy)]
pub enum BarColor {
    Green,
    Cyan,
    Red,
    Blue,
    Dim,
}

/// Print a colored section header with ═ bars.
pub fn section_header(label: &str, color: BarColor) {
    println!("{}", bar_str(color));
    match color {
        BarColor::Green => println!(" {}", label.green().bold()),
        BarColor::Cyan => println!(" {}", label.cyan().bold()),
        BarColor::Red => println!(" {}", label.red().bold()),
        BarColor::Blue => println!(" {}", label.blue().bold()),
        BarColor::Dim => println!(" {}", label.bold()),
    }
    println!("{}", bar_str(color));
}

/// Print a dim separator bar (for summary sections).
pub fn separator() {
    println!("{}", bar_str(BarColor::Dim));
}

/// Apply the standard aptx table style: blank borders, padded, dim header row.
pub fn apply(table: &mut Table, right_align_last: bool) {
    table
        .with(Style::blank())
        .with(Padding::new(1, 2, 0, 0))
        .with(Modify::new(Rows::first()).with(bold_dim()));
    if right_align_last {
        table.with(Modify::new(Columns::last()).with(Alignment::right()));
    }
}
