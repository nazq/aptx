use owo_colors::OwoColorize;

pub fn installed_tag() -> &'static str {
    "installed"
}

pub fn available_tag() -> &'static str {
    "available"
}

pub fn installed_marker() -> &'static str {
    "i"
}

pub fn field(name: &str) -> String {
    name.bold().to_string()
}

pub fn error_prefix(name: &str) -> String {
    format!("{} {name}", "E:".red().bold())
}
