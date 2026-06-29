use serde_json::Value;

use crate::{advisory::Advisory, event::SecurityEvent, sources::versions::readable_version_line};

use super::formatting::sanitize;

const MAX_VERSION_LINES: usize = 3;

pub(super) fn event_version_lines(event: &SecurityEvent) -> Vec<String> {
    let mut lines = Vec::new();
    for line in &event.affected_versions {
        push_clean_line(line, &mut lines);
    }
    for line in &event.patched_versions {
        push_clean_line(line, &mut lines);
    }
    limit_version_lines(lines)
}

pub(super) fn affected_patched_version_lines(advisory: &Advisory) -> Vec<String> {
    let mut lines = Vec::new();
    for key in [
        "affected_versions",
        "affectedVersions",
        "vulnerable_versions",
        "vulnerableVersions",
    ] {
        append_json_lines(&advisory.normalized_json[key], &mut lines);
    }
    for key in [
        "patched_versions",
        "patchedVersions",
        "fixed_versions",
        "fixedVersions",
    ] {
        append_json_lines(&advisory.normalized_json[key], &mut lines);
    }
    limit_version_lines(lines)
}

fn append_json_lines(value: &Value, lines: &mut Vec<String>) {
    if let Some(items) = value.as_array() {
        for item in items {
            if let Some(line) = item.as_str() {
                push_clean_line(line, lines);
            }
        }
    } else if let Some(line) = value.as_str() {
        push_clean_line(line, lines);
    }
}

fn push_clean_line(line: &str, lines: &mut Vec<String>) {
    let cleaned = format_version_code_spans(&sanitize(&readable_version_line(line), 180));
    if !cleaned.is_empty() && !lines.contains(&cleaned) {
        lines.push(cleaned);
    }
}

fn format_version_code_spans(value: &str) -> String {
    value
        .split_whitespace()
        .map(format_version_token)
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_version_token(token: &str) -> String {
    if token.contains('`') {
        return token.to_string();
    }
    let trimmed = token.trim_matches([',', ';', ':', ')', ']', '}']);
    if looks_like_version_number(trimmed) {
        token.replacen(trimmed, &format!("`{trimmed}`"), 1)
    } else {
        token.to_string()
    }
}

fn looks_like_version_number(token: &str) -> bool {
    let token = token.strip_prefix('v').unwrap_or(token);
    let mut has_digit = false;
    let mut dot_count = 0;
    for ch in token.chars() {
        if ch.is_ascii_digit() {
            has_digit = true;
        } else if ch == '.' {
            dot_count += 1;
        } else if !matches!(ch, '-' | '_' | '+') && !ch.is_ascii_alphabetic() {
            return false;
        }
    }
    has_digit && dot_count > 0
}

fn limit_version_lines(mut lines: Vec<String>) -> Vec<String> {
    if lines.len() <= MAX_VERSION_LINES {
        return lines;
    }
    let remaining = lines.len() - MAX_VERSION_LINES;
    lines.truncate(MAX_VERSION_LINES);
    let noun = if remaining == 1 { "range" } else { "ranges" };
    lines.push(format!(
        "+{remaining} more affected/patched {noun} in source"
    ));
    lines
}
