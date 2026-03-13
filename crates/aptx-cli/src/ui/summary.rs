use tabled::{Table, Tabled};

use crate::ui::style::{self, BarColor};

#[derive(Tabled)]
pub struct PackageRow {
    #[tabled(rename = "Package")]
    pub name: String,
    #[tabled(rename = "Version")]
    pub version: String,
    #[tabled(rename = "Architecture")]
    pub arch: String,
    #[tabled(rename = "Status")]
    pub status: &'static str,
}

pub fn print_package_table(rows: &[PackageRow]) {
    style::section_header("Packages", BarColor::Blue);
    let mut table = Table::new(rows);
    style::apply(&mut table, false);
    println!("{table}");
}
