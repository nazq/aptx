use owo_colors::OwoColorize;

/// Highlight the differing segments between two version strings.
///
/// Splits on `.`, `-`, `+`, `~`, `:` and colors changed segments.
pub fn format_version_diff(old: &str, new: &str) -> (String, String) {
    let old_parts = split_version(old);
    let new_parts = split_version(new);

    let mut old_out = String::new();
    let mut new_out = String::new();

    let max = old_parts.len().max(new_parts.len());

    for i in 0..max {
        let old_part = old_parts.get(i).map(|s| s.as_str()).unwrap_or("");
        let new_part = new_parts.get(i).map(|s| s.as_str()).unwrap_or("");

        if old_part == new_part {
            old_out.push_str(old_part);
            new_out.push_str(new_part);
        } else {
            old_out.push_str(&old_part.red().to_string());
            new_out.push_str(&new_part.green().to_string());
        }
    }

    (old_out, new_out)
}

/// Split a version string preserving delimiters as part of each segment.
fn split_version(version: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();

    for ch in version.chars() {
        if matches!(ch, '.' | '-' | '+' | '~' | ':') {
            current.push(ch);
            parts.push(current.clone());
            current.clear();
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        parts.push(current);
    }

    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_version() {
        let parts = split_version("1.87.192-1ubuntu1");
        assert_eq!(parts, vec!["1.", "87.", "192-", "1ubuntu1"]);
    }

    #[test]
    fn test_split_version_with_epoch() {
        let parts = split_version("2:1.88.127-0ubuntu2");
        assert_eq!(parts, vec!["2:", "1.", "88.", "127-", "0ubuntu2"]);
    }

    #[test]
    fn test_format_version_diff_identifies_changes() {
        // Strip ANSI for comparison — just verify both strings are non-empty
        let (old, new) = format_version_diff("1.87.192", "1.88.127");
        assert!(!old.is_empty());
        assert!(!new.is_empty());
        // The "1." prefix should be identical (no ANSI), but "87." and "88." differ
        assert!(old.contains("1."));
        assert!(new.contains("1."));
    }

    #[test]
    fn test_format_version_diff_identical() {
        let (old, new) = format_version_diff("1.0.0", "1.0.0");
        assert_eq!(old, "1.0.0");
        assert_eq!(new, "1.0.0");
    }
}
