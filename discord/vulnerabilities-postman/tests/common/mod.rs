#![allow(dead_code, unused_imports)]

pub use rusqlite::Connection;
pub use serde_json::json;
pub use std::{fs, path::PathBuf};
pub use vulnerabilities_postman::{
    advisory::{Advisory, SourceKind},
    config::Config,
    db::{Database, EventActivity},
    decision::{
        gates::{DecisionAction, decide_event},
        scoring::event_to_features,
        watchlist::{event_matches_major_surface, event_matches_watchlist},
    },
    discord::{
        auth::discord_bot_authorization,
        commands::{
            ScanCommandReport, command_definitions, command_response_content, parse_slash_command,
            slash_command_requires_defer,
        },
        components_v2::{
            build_advisories_channel_event_message,
            build_advisories_channel_event_message_with_sender,
            build_advisories_channel_event_message_with_sender_and_role_ping,
            build_advisories_channel_message, build_advisories_channel_message_with_role_ping,
            build_internal_review_event_message, build_internal_review_event_message_with_activity,
            build_internal_review_message, build_internal_review_message_with_feedback,
        },
        gateway::{
            discord_gateway_connect_url, discord_identify_payload, discord_idle_log_message,
            duplicate_send_confirmation_message, gateway_reconnect_delay_seconds,
            operator_log_message, post_delay_seconds_after, ready_advisory_post_limit,
            should_register_slash_commands,
        },
        interactions::{FeedbackCustomId, SendToAdvisoriesCustomId},
    },
    event::{
        EventEvidence, EventImpact, EventLane, SecurityEvent, SourceTrust, advisory_to_evidence,
        evidence_to_event,
    },
    ingest::{ingest_advisory, ingest_event_evidence_with_exploration},
    scoring::{
        features::{advisory_to_features, tokenize},
        model::Model,
        rules::rule_score,
    },
    sources::rss::{IncidentFeed, parse_incident_feed},
    sources::{cisa_kev, github_advisories, nvd, osv},
    util::now_unix,
};

pub fn sample_advisory() -> Advisory {
    Advisory {
        advisory_id: "CVE-2026-12345".to_string(),
        canonical_id: Some("CVE-2026-12345".to_string()),
        source: SourceKind::CisaKev,
        title: "Critical RCE in Example Server".to_string(),
        summary: Some("Remote code execution affects Example Server.".to_string()),
        description: Some("An actively exploited remote code execution issue.".to_string()),
        cve_id: Some("CVE-2026-12345".to_string()),
        ghsa_id: None,
        osv_id: None,
        vendor: Some("Microsoft".to_string()),
        product: Some("Example Server".to_string()),
        ecosystem: None,
        package_name: None,
        severity: Some("Critical".to_string()),
        cvss_score: Some(9.8),
        cwe: Some("CWE-787".to_string()),
        known_exploited: true,
        source_url: Some("https://example.com/advisory".to_string()),
        published_at: Some(1_780_000_000),
        modified_at: Some(1_780_000_100),
        normalized_json: json!({"id": "CVE-2026-12345"}),
    }
}

pub fn sample_event() -> SecurityEvent {
    let evidence = EventEvidence {
        evidence_id: "evidence:socket:tanstack-start-compromise".to_string(),
        source: SourceKind::VendorRss,
        source_trust: SourceTrust::TrustedIncidentReport,
        source_url: Some("https://socket.dev/blog/tanstack-start-package-compromise".to_string()),
        external_id: Some("tanstack-start-package-compromise".to_string()),
        title: "TanStack Start package compromise".to_string(),
        summary: Some(
            "A compromised npm package release attempted to steal developer credentials."
                .to_string(),
        ),
        cve_id: None,
        ghsa_id: None,
        osv_id: None,
        packages: vec!["@tanstack/start".to_string()],
        products: vec!["TanStack Start".to_string()],
        ecosystems: vec!["npm".to_string()],
        affected_versions: vec!["@tanstack/start compromised release".to_string()],
        patched_versions: vec!["@tanstack/start patched release".to_string()],
        published_at: Some(1_780_000_000),
        raw_json: json!({"source": "socket"}),
    };
    evidence_to_event(&evidence)
}

pub fn timestamp_rfc3339(unix: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(unix)
        .unwrap()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}
