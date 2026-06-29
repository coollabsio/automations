use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanCommandReport {
    pub scanned_source_items: usize,
    pub posted_to_internal_review: usize,
    pub remaining_eligible: usize,
}

pub fn command_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "ping",
            "description": "Show Discord API latency and bot uptime",
            "type": 1
        }),
        json!({
            "name": "scan",
            "description": "Run an immediate vulnerability source scan",
            "type": 1
        }),
    ]
}

pub fn parse_slash_command(interaction: &Value) -> Option<&str> {
    if interaction["data"]["type"].as_i64() != Some(1) {
        return None;
    }
    interaction["data"]["name"].as_str()
}

pub fn slash_command_requires_defer(command: &str) -> bool {
    matches!(command, "scan")
}

pub fn command_response_content(
    command: &str,
    discord_api_ping_ms: Option<u128>,
    uptime_seconds: u64,
    scan_report: Option<ScanCommandReport>,
) -> String {
    match command {
        "ping" => format!(
            "Pong.\nDiscord API ping: {}\nUptime: {}",
            discord_api_ping_ms
                .map(|ms| format!("{ms} ms"))
                .unwrap_or_else(|| "Unavailable".to_string()),
            format_uptime(uptime_seconds)
        ),
        "scan" => scan_response_content(scan_report.unwrap_or(ScanCommandReport {
            scanned_source_items: 0,
            posted_to_internal_review: 0,
            remaining_eligible: 0,
        })),
        _ => "Unknown command.".to_string(),
    }
}

fn scan_response_content(report: ScanCommandReport) -> String {
    let mut lines = vec![
        "Scan complete.".to_string(),
        format!("Scanned source items: {}", report.scanned_source_items),
        format!(
            "Posted to internal review: {}",
            report.posted_to_internal_review
        ),
        format!(
            "Still eligible after this run: {}",
            report.remaining_eligible
        ),
    ];
    if report.remaining_eligible > 0 {
        lines.push("They will be picked up by later scans.".to_string());
    }
    lines.join("\n")
}

fn format_uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}
