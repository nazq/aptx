use std::fs;
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use chrono::{DateTime, Utc};
use clap::Args;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use tabled::{Table, Tabled};

use crate::ui::style::{self, BarColor};

const HISTORY_DIR: &str = "/var/lib/aptx";
const HISTORY_FILE: &str = "/var/lib/aptx/history.jsonl";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub operation: String,
    pub packages: Vec<PackageAction>,
    pub user: String,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageAction {
    pub name: String,
    pub action: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_version: Option<String>,
}

#[derive(Args)]
pub struct HistoryArgs {
    /// Show details for a specific history entry ID.
    pub id: Option<u64>,
}

pub fn run(args: HistoryArgs) -> Result<(), Box<dyn std::error::Error>> {
    let entries = read_history()?;

    if entries.is_empty() {
        println!("No transaction history found.");
        return Ok(());
    }

    if let Some(id) = args.id {
        let entry = entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("History entry {} not found", id))?;
        print_detail(entry);
    } else {
        print_summary(&entries);
    }

    Ok(())
}

fn print_summary(entries: &[HistoryEntry]) {
    #[derive(Tabled)]
    struct Row {
        #[tabled(rename = "ID")]
        id: u64,
        #[tabled(rename = "Date")]
        date: String,
        #[tabled(rename = "Operation")]
        operation: String,
        #[tabled(rename = "Packages")]
        count: usize,
        #[tabled(rename = "Status")]
        status: String,
    }

    let rows: Vec<Row> = entries
        .iter()
        .rev()
        .take(20)
        .map(|e| Row {
            id: e.id,
            date: e.timestamp.format("%Y-%m-%d %H:%M").to_string(),
            operation: e.operation.clone(),
            count: e.packages.len(),
            status: if e.success {
                "OK".green().to_string()
            } else {
                "FAILED".red().to_string()
            },
        })
        .collect();

    style::section_header("Transaction History", BarColor::Blue);
    let mut table = Table::new(&rows);
    style::apply(&mut table, false);
    println!("{table}");
}

fn print_detail(entry: &HistoryEntry) {
    let color = match entry.operation.as_str() {
        "install" => BarColor::Green,
        "upgrade" => BarColor::Cyan,
        "remove" | "purge" => BarColor::Red,
        _ => BarColor::Blue,
    };
    style::section_header(
        &format!("Transaction #{} — {}", entry.id, entry.operation),
        color,
    );
    println!(
        "  {}  {}",
        "Date:".bold(),
        entry.timestamp.format("%Y-%m-%d %H:%M:%S UTC")
    );
    println!("  {}  {}", "User:".bold(), entry.user);
    println!(
        "  {}  {}",
        "Status:".bold(),
        if entry.success {
            "Success".green().to_string()
        } else {
            "Failed".red().to_string()
        }
    );

    if let Some(ref err) = entry.error {
        println!("  {}  {}", "Error:".bold(), err.red());
    }

    if !entry.packages.is_empty() {
        println!();
        for pkg in &entry.packages {
            let action_str = match pkg.action.as_str() {
                "install" => "+".green().to_string(),
                "remove" | "purge" => "-".red().to_string(),
                "upgrade" => "^".cyan().to_string(),
                _ => " ".to_string(),
            };

            if let Some(ref old) = pkg.old_version {
                println!("  {} {} {} → {}", action_str, pkg.name, old, pkg.version);
            } else {
                println!("  {} {} {}", action_str, pkg.name, pkg.version);
            }
        }
    }
}

/// Read all history entries from the JSONL file.
pub fn read_history() -> Result<Vec<HistoryEntry>, Box<dyn std::error::Error>> {
    let path = Path::new(HISTORY_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut entries = Vec::new();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<HistoryEntry>(&line) {
            Ok(entry) => entries.push(entry),
            Err(_) => continue, // Skip malformed lines
        }
    }

    Ok(entries)
}

/// Append a history entry to the JSONL file.
pub fn log_transaction(entry: &HistoryEntry) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(HISTORY_DIR)?;
    // Restrict directory permissions to root only
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(HISTORY_DIR, fs::Permissions::from_mode(0o700))?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(HISTORY_FILE)?;

    let json = serde_json::to_string(entry)?;
    writeln!(file, "{json}")?;
    Ok(())
}

/// Get the next history ID.
pub fn next_id() -> Result<u64, Box<dyn std::error::Error>> {
    let entries = read_history()?;
    Ok(entries.last().map(|e| e.id + 1).unwrap_or(1))
}

/// Get the current username.
pub fn current_user() -> String {
    std::env::var("SUDO_USER")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_history_entry_roundtrip() {
        let entry = HistoryEntry {
            id: 1,
            timestamp: Utc::now(),
            operation: "install".to_string(),
            packages: vec![PackageAction {
                name: "vim".to_string(),
                action: "install".to_string(),
                version: "9.0.123".to_string(),
                old_version: None,
            }],
            user: "testuser".to_string(),
            success: true,
            error: None,
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: HistoryEntry = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.id, entry.id);
        assert_eq!(parsed.operation, entry.operation);
        assert_eq!(parsed.packages.len(), 1);
        assert_eq!(parsed.packages[0].name, "vim");
        assert_eq!(parsed.success, true);
    }

    #[test]
    fn test_history_entry_with_error() {
        let entry = HistoryEntry {
            id: 2,
            timestamp: Utc::now(),
            operation: "upgrade".to_string(),
            packages: vec![],
            user: "root".to_string(),
            success: false,
            error: Some("dependency conflict".to_string()),
        };

        let json = serde_json::to_string(&entry).unwrap();
        let parsed: HistoryEntry = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.success, false);
        assert_eq!(parsed.error.as_deref(), Some("dependency conflict"));
    }
}
