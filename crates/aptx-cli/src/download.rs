//! Parallel package downloader — bridges aptx's download URIs to aptx-fetch.

use std::collections::HashMap;
use std::io::Write;
use std::time::Instant;

use crossterm::{cursor, execute, terminal};
use owo_colors::OwoColorize;

/// Format bytes using decimal units (MB/KB) consistent with the rest of aptx.
fn fmt_bytes(bytes: u64) -> String {
    aptx::util::unit_str(bytes, aptx::util::NumSys::Decimal)
}

/// Format bytes/sec as a speed string.
fn fmt_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1_000_000_000.0 {
        format!("{:.1} GB/s", bytes_per_sec / 1_000_000_000.0)
    } else if bytes_per_sec >= 1_000_000.0 {
        format!("{:.1} MB/s", bytes_per_sec / 1_000_000.0)
    } else if bytes_per_sec >= 1_000.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1_000.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

/// Write a line inside the box: "│" + content padded to `inner` visible chars + "│".
/// Uses `console::measure_text_width` to correctly ignore ANSI escapes when measuring.
fn write_box_line(out: &mut std::io::Stderr, content: &str, inner: usize) {
    let visible = console::measure_text_width(content);
    let pad = inner.saturating_sub(visible);
    let _ = write!(out, "│{}{:pad$}│\r\n", content, "", pad = pad);
}

/// Draw the 4-line progress box on stderr at the current cursor position.
/// Lines: top border, status line, bar line, bottom border.
fn draw_box(out: &mut std::io::Stderr, width: usize, status: &str, fraction: f64, percent: u64) {
    // inner = visible chars between the two │ borders
    let inner = width.saturating_sub(2);
    let horiz = "─".repeat(inner);

    // Bar: the bar area + " nnn%" must fit in (inner - 2) visible chars
    // Layout: " ━━━━━━━━━━━ nnn% " — 1 leading space, bar, 1 space, up to 4 pct chars, 1 trailing
    let pct_str = format!("{}%", percent);
    // bar_width = inner - 2 (spaces) - 1 (space before pct) - pct_str.len()
    let bar_width = inner.saturating_sub(3 + pct_str.len());
    let filled = (bar_width as f64 * fraction).round() as usize;
    let empty = bar_width.saturating_sub(filled);
    let bar_content = format!(
        " {}{} {} ",
        "━".repeat(filled).green(),
        "━".repeat(empty).dimmed(),
        pct_str,
    );

    // Top border
    let _ = write!(out, "╭{}╮\r\n", horiz);
    // Status line
    write_box_line(out, status, inner);
    // Bar line
    write_box_line(out, &bar_content, inner);
    // Bottom border
    let _ = write!(out, "╰{}╯", horiz);
    let _ = out.flush();
}

/// Download packages using our parallel chunked downloader.
///
/// Takes the URIs from `cache.get_download_uris()`, downloads them all
/// concurrently, and returns the total bytes downloaded.
pub fn download_packages(uris: &[aptx::DownloadUri]) -> Result<u64, Box<dyn std::error::Error>> {
    let jobs: Vec<crate::fetcher::FetchJob> = uris
        .iter()
        .map(|u| {
            tracing::debug!(
                uri = %u.uri,
                dest = %u.dest.display(),
                size = u.size,
                sha256 = ?u.sha256,
                "queued download"
            );
            crate::fetcher::FetchJob {
                uri: u.uri.clone(),
                dest: u.dest.clone(),
                expected_size: if u.size > 0 { Some(u.size) } else { None },
                expected_sha256: u.sha256.clone(),
            }
        })
        .collect();

    let total_bytes: u64 = jobs.iter().filter_map(|j| j.expected_size).sum();
    let file_count = jobs.len();
    tracing::info!(file_count, total_bytes, "starting parallel download");

    // Build maps for the progress task
    let file_sizes: HashMap<String, u64> = jobs
        .iter()
        .map(|j| (j.uri.clone(), j.expected_size.unwrap_or(0)))
        .collect();

    let file_names: HashMap<String, String> = jobs
        .iter()
        .map(|j| {
            let name = j
                .dest
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| j.uri.clone());
            (j.uri.clone(), name)
        })
        .collect();

    let rt = tokio::runtime::Runtime::new()?;
    let config = crate::fetcher::FetchConfig::default();
    let (reporter, mut rx) = crate::fetcher::progress_channel();

    let start = Instant::now();

    let term_width = terminal::size().map(|(w, _)| w as usize).unwrap_or(80);

    let results = rt.block_on(async {
        let mut stderr = std::io::stderr();

        // Reserve 4 lines for our box
        let _ = write!(stderr, "\r\n\r\n\r\n\r\n");
        let _ = execute!(stderr, cursor::MoveUp(4));
        let _ = execute!(stderr, cursor::SavePosition);

        // Initial draw
        let status = format!(" {} waiting…", "Downloading".green().bold(),);
        draw_box(&mut stderr, term_width, &status, 0.0, 0);
        let _ = execute!(stderr, cursor::RestorePosition);

        let progress_task = tokio::spawn(async move {
            let mut per_file: HashMap<String, u64> = HashMap::new();
            let mut completed = 0usize;
            let mut last_name = String::new();
            let mut stderr = std::io::stderr();

            while let Some(event) = rx.recv().await {
                match event {
                    crate::fetcher::FetchEvent::Progress {
                        uri,
                        bytes_downloaded,
                        ..
                    } => {
                        per_file.insert(uri, bytes_downloaded);
                    }
                    crate::fetcher::FetchEvent::Completed { uri, .. } => {
                        if let Some(&size) = file_sizes.get(&uri) {
                            per_file.insert(uri.clone(), size);
                        }
                        completed += 1;
                        if let Some(name) = file_names.get(&uri) {
                            last_name = name.clone();
                        }
                    }
                    _ => {}
                }

                let global: u64 = per_file.values().sum();
                let fraction = if total_bytes > 0 {
                    global as f64 / total_bytes as f64
                } else {
                    0.0
                };
                let percent = (fraction * 100.0).min(100.0) as u64;

                let elapsed = start.elapsed().as_secs_f64();
                let speed = if elapsed > 0.1 {
                    global as f64 / elapsed
                } else {
                    0.0
                };

                let stats = format!(
                    "{} / {} {} {}",
                    fmt_bytes(global),
                    fmt_bytes(total_bytes),
                    "•".dimmed(),
                    fmt_speed(speed),
                );

                let counter = format!("[{}/{}]", completed, file_count);

                let inner = term_width.saturating_sub(2);
                // Layout: " Downloading [n/n]  filename  stats "
                let prefix = format!(" {} {}", "Downloading".green().bold(), counter.bold());
                let prefix_visible = console::measure_text_width(&prefix);
                let stats_visible = console::measure_text_width(&stats);
                // prefix + "  " + name + "  " + stats must fit in inner
                let fixed_visible = prefix_visible + 2 + 2 + stats_visible;
                let name_budget = inner.saturating_sub(fixed_visible + 1);

                let display_name = if last_name.is_empty() {
                    "waiting…".to_string()
                } else if last_name.len() > name_budget && name_budget > 4 {
                    format!("…{}", &last_name[last_name.len() - (name_budget - 1)..])
                } else if name_budget <= 4 {
                    String::new()
                } else {
                    last_name.clone()
                };

                let status = format!("{}  {}  {}", prefix, display_name.dimmed(), stats,);

                // Move cursor back to saved position and redraw
                let _ = execute!(stderr, cursor::RestorePosition);
                draw_box(&mut stderr, term_width, &status, fraction, percent);
                let _ = execute!(stderr, cursor::RestorePosition);
            }
            per_file.values().sum::<u64>()
        });

        let dl_results =
            crate::fetcher::downloader::download_many(jobs, &config, Some(&reporter)).await;
        drop(reporter);
        let downloaded = progress_task.await.unwrap_or(0);

        // Move past the box so the summary prints below it
        let _ = execute!(stderr, cursor::RestorePosition);
        let _ = execute!(stderr, cursor::MoveDown(4));
        let _ = write!(stderr, "\r\n");
        let _ = stderr.flush();

        (dl_results, downloaded)
    });

    let (dl_results, downloaded_bytes) = results;
    let elapsed = start.elapsed();
    let speed = if elapsed.as_secs_f64() > 0.0 {
        downloaded_bytes as f64 / elapsed.as_secs_f64()
    } else {
        0.0
    };

    eprintln!(
        "  {} {} ({} files) in {:.1}s at {}",
        "Downloaded".green().bold(),
        fmt_bytes(downloaded_bytes).green().bold(),
        file_count,
        elapsed.as_secs_f64(),
        fmt_speed(speed),
    );

    // Check for errors
    let mut errors = Vec::new();
    for result in &dl_results {
        if let Err(e) = result {
            errors.push(e.to_string());
        }
    }
    if !errors.is_empty() {
        return Err(format!("Download failed:\n  {}", errors.join("\n  ")).into());
    }

    Ok(downloaded_bytes)
}
