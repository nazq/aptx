use std::time::{Duration, Instant};

use clap::Args;
use owo_colors::OwoColorize;
use tabled::{Table, Tabled};

use crate::ui::style::{self, BarColor};

/// Default mirror list for Ubuntu/Debian testing.
const UBUNTU_MIRRORS: &[&str] = &[
    "http://archive.ubuntu.com/ubuntu/",
    "http://us.archive.ubuntu.com/ubuntu/",
    "http://mirror.math.princeton.edu/pub/ubuntu/",
    "http://mirrors.mit.edu/ubuntu/",
    "http://mirror.cs.uchicago.edu/ubuntu/",
];

const DEBIAN_MIRRORS: &[&str] = &[
    "http://deb.debian.org/debian/",
    "http://ftp.us.debian.org/debian/",
    "http://mirror.math.princeton.edu/pub/debian/",
    "http://mirrors.mit.edu/debian/",
    "http://mirror.cs.uchicago.edu/debian/",
];

#[derive(Args)]
pub struct FetchArgs {
    /// Number of fastest mirrors to select.
    #[arg(long, default_value = "3")]
    pub count: usize,

    /// Test with Debian mirrors instead of Ubuntu.
    #[arg(long)]
    pub debian: bool,
}

#[derive(Tabled)]
struct MirrorResult {
    #[tabled(rename = "Mirror")]
    url: String,
    #[tabled(rename = "Latency")]
    latency: String,
    #[tabled(rename = "Status")]
    status: String,
}

pub fn run(args: FetchArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mirrors = if args.debian {
        DEBIAN_MIRRORS
    } else {
        UBUNTU_MIRRORS
    };

    println!("Testing {} mirrors...\n", mirrors.len());

    let rt = tokio::runtime::Runtime::new()?;
    let mut results: Vec<(Option<u64>, String)> = rt.block_on(test_mirrors(mirrors));

    // Sort by latency (fastest first), put failures at the end
    results.sort_by(|a, b| a.0.cmp(&b.0));

    let rows: Vec<MirrorResult> = results
        .iter()
        .map(|(latency, url)| {
            if let Some(ms) = latency {
                MirrorResult {
                    url: url.clone(),
                    latency: format!("{ms} ms"),
                    status: "OK".green().to_string(),
                }
            } else {
                MirrorResult {
                    url: url.clone(),
                    latency: "-".to_string(),
                    status: "FAILED".red().to_string(),
                }
            }
        })
        .collect();

    style::section_header("Mirror Speed Test", BarColor::Blue);
    let mut table = Table::new(&rows);
    style::apply(&mut table, false);
    println!("{table}");

    let fastest: Vec<&str> = results
        .iter()
        .filter(|(latency, _)| latency.is_some())
        .take(args.count)
        .map(|(_, url)| url.as_str())
        .collect();

    if fastest.is_empty() {
        println!("\nNo mirrors responded. Check your network connection.");
        return Ok(());
    }

    println!(
        "\n{} fastest mirror(s):",
        fastest.len().to_string().green().bold()
    );
    for url in &fastest {
        println!("  {url}");
    }

    println!("\nTo apply, add these to /etc/apt/sources.list");

    Ok(())
}

async fn test_mirrors(mirrors: &[&str]) -> Vec<(Option<u64>, String)> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("failed to build HTTP client")
        });

    let mut handles = Vec::new();

    for &url in mirrors {
        let client = client.clone();
        let url_owned = url.to_string();
        let handle = tokio::spawn(async move {
            let start = Instant::now();
            let result = client.head(&url_owned).send().await;
            let elapsed = start.elapsed().as_millis() as u64;

            match result {
                Ok(resp) if resp.status().is_success() || resp.status().is_redirection() => {
                    (Some(elapsed), url_owned)
                }
                _ => (None, url_owned),
            }
        });
        handles.push(handle);
    }

    let mut results = Vec::new();
    for handle in handles {
        if let Ok(result) = handle.await {
            results.push(result);
        }
    }

    results
}
