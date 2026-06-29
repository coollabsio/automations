use crate::{
    advisory::Advisory,
    db::EventActivity,
    event::{EventLane, SecurityEvent, event_source_links},
};

use super::{
    formatting::{
        description, event_description_summary, message_title, sanitize, split_sentences,
        technical_title,
    },
    versions::{affected_patched_version_lines, event_version_lines},
};

pub(super) fn advisory_text(advisory: &Advisory) -> String {
    let mut lines = vec![
        format!("### {}", message_title(advisory)),
        String::new(),
        description(advisory),
    ];

    let version_lines = affected_patched_version_lines(advisory);
    if !version_lines.is_empty() {
        lines.push(String::new());
        lines.push("**Affected / Patched Versions:**".to_string());
    }
    for line in version_lines {
        lines.push(format!("- {line}"));
    }

    lines.join("\n")
}

pub(super) fn event_text(event: &SecurityEvent, _internal_review: bool) -> String {
    let mut lines = vec![format!("### {}", event_message_title(event)), String::new()];
    lines.push(event_description(event));

    let version_lines = event_version_lines(event);
    if !version_lines.is_empty() {
        lines.push(String::new());
        lines.push("**Affected / Patched Versions:**".to_string());
        for line in version_lines {
            lines.push(format!("- {line}"));
        }
    }

    lines.join("\n")
}

pub(super) fn sources_text(event: &SecurityEvent) -> String {
    let mut lines = vec!["**Sources:**".to_string()];
    for url in event_detail_links(event).into_iter().take(6) {
        lines.push(format!("- {url}"));
    }
    lines.join("\n")
}

pub(super) fn sender_text(display_name: &str, user_id: &str) -> String {
    format!("-# Sent by {} (<@{}>)", sanitize(display_name, 80), user_id)
}

pub(super) fn activity_text(activity: &[EventActivity]) -> String {
    let mut lines = vec!["**Activity:**".to_string()];
    for item in activity.iter().take(10) {
        lines.push(format!("- {} {}", item.display_name, item.action));
    }
    lines.join("\n")
}

fn event_message_title(event: &SecurityEvent) -> String {
    match event.lane {
        EventLane::SupplyChainIncident => {
            if event.title.to_lowercase().contains("supply chain") {
                sanitize(&event.title, 120)
            } else {
                sanitize(&format!("Supply Chain Attack - {}", event.title), 120)
            }
        }
        EventLane::CriticalVulnerability => {
            let title = technical_title(&event.title);
            if is_cve_title(&title)
                && let Some(subject) = event_title_subject(event)
            {
                return sanitize(&format!("{subject} - {title}"), 120);
            }
            sanitize(&title, 120)
        }
    }
}

fn event_title_subject(event: &SecurityEvent) -> Option<String> {
    event
        .products
        .first()
        .or(event.packages.first())
        .cloned()
        .or_else(|| infer_subject_from_summary(event.summary.as_deref()))
}

fn infer_subject_from_summary(summary: Option<&str>) -> Option<String> {
    let summary = summary?.trim();
    for marker in [" was found in ", " affects ", " in "] {
        if let Some((_, rest)) = summary.split_once(marker)
            && let Some(subject) = rest
                .split(|ch: char| ch == '.' || ch == ',' || ch == ';' || ch.is_whitespace())
                .find(|part| !part.is_empty())
        {
            return Some(subject.trim_matches(['`', '\'', '"']).to_string());
        }
    }
    let first_sentence = split_sentences(summary)
        .into_iter()
        .next()
        .unwrap_or_else(|| summary.to_string());
    for marker in [
        " is ",
        " are ",
        " contains ",
        " contain ",
        " has ",
        " have ",
        " allows ",
        " allow ",
    ] {
        if let Some((subject, _)) = first_sentence.split_once(marker)
            && let Some(subject) = clean_summary_subject(subject)
        {
            return Some(subject);
        }
    }
    None
}

fn clean_summary_subject(subject: &str) -> Option<String> {
    let subject = subject
        .trim()
        .trim_start_matches("The ")
        .trim_matches(['`', '\'', '"']);
    let lower = subject.to_lowercase();
    if subject.is_empty()
        || subject.split_whitespace().count() > 4
        || matches!(
            lower.as_str(),
            "a flaw" | "a vulnerability" | "this vulnerability" | "the vulnerability"
        )
    {
        return None;
    }
    Some(subject.to_string())
}

fn is_cve_title(title: &str) -> bool {
    let parts = title.split('-').collect::<Vec<_>>();
    parts.len() == 3
        && parts[0].eq_ignore_ascii_case("CVE")
        && parts[1].len() == 4
        && parts[1].chars().all(|ch| ch.is_ascii_digit())
        && parts[2].chars().all(|ch| ch.is_ascii_digit())
}

fn event_description(event: &SecurityEvent) -> String {
    if let Some(summary) = &event.summary
        && !summary.trim().is_empty()
        && let Some(description) = event_description_summary(summary)
    {
        return description;
    }
    let subject = event
        .products
        .first()
        .or(event.packages.first())
        .map(String::as_str)
        .unwrap_or("the affected project");
    match event.lane {
        EventLane::SupplyChainIncident => format!(
            "A high-risk supply-chain incident was reported for {subject}. Review the linked source before sending publicly."
        ),
        EventLane::CriticalVulnerability => format!(
            "A high-impact vulnerability was reported for {subject}. Review the linked source before sending publicly."
        ),
    }
}

fn event_detail_links(event: &SecurityEvent) -> Vec<String> {
    event_source_links(event)
}
