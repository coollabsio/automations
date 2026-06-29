mod common;
use common::*;

const REVIEW_PENDING_BLUE: u64 = 5_793_266;
const REVIEW_ACCEPTED_GREEN: u64 = 3_066_993;
const REVIEW_REJECTED_RED: u64 = 15_158_332;

fn message_accent_color(payload: &serde_json::Value) -> u64 {
    payload["components"][0]["accent_color"].as_u64().unwrap()
}

#[test]
fn discord_components_v2_payload_is_safe() {
    let advisory = sample_advisory();
    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    assert_eq!(payload["flags"], 32768);
    assert!(payload.get("content").is_none());
    assert!(payload.get("embeds").is_none());
    assert_eq!(
        payload["allowed_mentions"]["parse"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let id: FeedbackCustomId = "fb:v1:yes:abc123".parse().unwrap();
    assert_eq!(id.token, "abc123");
    assert_eq!(id.label, 1);
    assert!("fb:v1:no:abc123".parse::<FeedbackCustomId>().is_ok());
    assert!("fb:v2:no:abc123".parse::<FeedbackCustomId>().is_err());

    let send_id: SendToAdvisoriesCustomId = "send:v1:advisories:abc123".parse().unwrap();
    assert_eq!(send_id.token, "abc123");
    assert!(!send_id.force);
    let force_id: SendToAdvisoriesCustomId = "send:v1:advisories_force:abc123".parse().unwrap();
    assert_eq!(force_id.token, "abc123");
    assert!(force_id.force);
    assert!(
        "send:v1:elsewhere:abc123"
            .parse::<SendToAdvisoriesCustomId>()
            .is_err()
    );
}

#[test]
fn internal_review_accent_tracks_feedback_majority() {
    let event = sample_event();
    let event_pending = build_internal_review_event_message(&event, "evt123").unwrap();
    assert_eq!(message_accent_color(&event_pending), REVIEW_PENDING_BLUE);

    let positive_activity = vec![
        EventActivity {
            display_name: "Alex".to_string(),
            action: "clicked Belongs Here button".to_string(),
            created_at: 1,
        },
        EventActivity {
            display_name: "Belinda".to_string(),
            action: "clicked Doesn't Belong Here button".to_string(),
            created_at: 2,
        },
        EventActivity {
            display_name: "Casey".to_string(),
            action: "clicked Belongs Here button".to_string(),
            created_at: 3,
        },
        EventActivity {
            display_name: "Drew".to_string(),
            action: "sent this report to advisories channel".to_string(),
            created_at: 4,
        },
    ];
    let event_positive =
        build_internal_review_event_message_with_activity(&event, "evt123", &positive_activity)
            .unwrap();
    assert_eq!(message_accent_color(&event_positive), REVIEW_ACCEPTED_GREEN);

    let negative_activity = vec![EventActivity {
        display_name: "Belinda".to_string(),
        action: "clicked Doesn't Belong Here button".to_string(),
        created_at: 1,
    }];
    let event_negative =
        build_internal_review_event_message_with_activity(&event, "evt123", &negative_activity)
            .unwrap();
    assert_eq!(message_accent_color(&event_negative), REVIEW_REJECTED_RED);

    let advisory = sample_advisory();
    let advisory_pending = build_internal_review_message(&advisory, "abc123").unwrap();
    assert_eq!(message_accent_color(&advisory_pending), REVIEW_PENDING_BLUE);

    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    db.upsert_advisory(&advisory, 0.8, 0.4, 0.8).unwrap();
    db.upsert_feedback(&advisory.advisory_id, "user-1", 1, 1.0)
        .unwrap();
    db.upsert_feedback(&advisory.advisory_id, "user-2", 0, 1.0)
        .unwrap();
    let tied_counts = db.feedback_counts_for(&advisory.advisory_id).unwrap();
    let advisory_tied =
        build_internal_review_message_with_feedback(&advisory, "abc123", &tied_counts).unwrap();
    assert_eq!(message_accent_color(&advisory_tied), REVIEW_PENDING_BLUE);

    db.upsert_feedback(&advisory.advisory_id, "user-3", 1, 1.0)
        .unwrap();
    let positive_counts = db.feedback_counts_for(&advisory.advisory_id).unwrap();
    let advisory_positive =
        build_internal_review_message_with_feedback(&advisory, "abc123", &positive_counts).unwrap();
    assert_eq!(
        message_accent_color(&advisory_positive),
        REVIEW_ACCEPTED_GREEN
    );
}

#[test]
fn discord_message_uses_title_and_description_with_versions() {
    let mut advisory = sample_advisory();
    advisory.vendor = Some("Atlassian".to_string());
    advisory.product = Some("Confluence Server and Data Center".to_string());
    advisory.title = "Atlassian Traversal Vulnerability".to_string();
    advisory.summary = Some(
        "Atlassian Confluence Server and Data Center contain a path traversal vulnerability in the downloadallattachments resource that may allow a privileged, remote attacker to write files. Exploitation can lead to remote code execution."
            .to_string(),
    );
    advisory.source_url = Some("https://confluence.atlassian.com/security".to_string());
    advisory.normalized_json = json!({
        "affected_versions": [
            "Affects Confluence Server and Data Center `8.0.0 - 8.5.13`",
            "Affects Confluence before 2.2.0"
        ],
        "patched_versions": ["Fixed in Confluence 2.2.1"]
    });

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Atlassian Traversal Vulnerability\n"));
    assert!(content.contains("Atlassian Confluence Server and Data Center contain a path traversal vulnerability in the downloadallattachments resource"));
    assert!(!content.contains("**CVE-2026-12345** -"));
    assert!(content.contains("**Affected / Patched Versions:**\n- Affects Confluence Server"));
    assert!(content.contains("- Affects Confluence before `2.2.0`"));
    assert!(content.contains("- Fixed in Confluence `2.2.1`"));
    assert!(!content.contains("Severity:"));
    assert_eq!(
        payload["components"][0]["components"][2]["components"][3]["label"],
        "More Details"
    );
    assert_eq!(
        payload["components"][0]["components"][2]["components"][3]["url"],
        "https://confluence.atlassian.com/security"
    );
}

#[test]
fn discord_event_message_hides_exploration_reason_from_description() {
    let mut event = sample_event();
    event.exploration = true;
    event.review_reason = "exploratory supply-chain candidate".to_string();

    let internal = build_internal_review_event_message(&event, "evt123").unwrap();
    let internal_content = internal["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();
    assert!(internal_content.starts_with("### Supply Chain Attack"));
    assert!(!internal_content.contains("Exploratory review"));
    assert!(!internal_content.contains("exploratory supply-chain candidate"));
    assert!(internal_content.contains("**Affected / Patched Versions:**"));
    assert_eq!(
        internal["components"][0]["components"][2]["components"][2]["custom_id"],
        "send:v1:advisories:evt123"
    );
    assert_eq!(
        internal["components"][0]["components"][2]["components"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let sources = internal["components"][0]["components"][4]["content"]
        .as_str()
        .unwrap();
    assert!(
        sources.starts_with(
            "**Sources:**\n- https://socket.dev/blog/tanstack-start-package-compromise"
        )
    );

    let public = build_advisories_channel_event_message(&event).unwrap();
    let public_content = public["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();
    assert!(!public_content.contains("Exploratory review"));
    assert_eq!(public["components"][0]["components"][2]["type"], 10);
    assert!(
        public["components"][0]["components"][2]["content"]
            .as_str()
            .unwrap()
            .starts_with("**Sources:**")
    );
}

#[test]
fn discord_event_message_removes_low_value_vulnerability_boilerplate() {
    let mut event = sample_event();
    event.lane = EventLane::CriticalVulnerability;
    event.title = "CVE-2026-1709".to_string();
    event.summary = Some(
        "A flaw was found in Keylime. The Keylime registrar, since version 7.12.0, does not enforce client-side Transport Layer Security (TLS) authentication. This vulnerability is fixed in 7.12.1."
            .to_string(),
    );
    event.packages = Vec::new();
    event.products = Vec::new();
    event.cve_id = Some("CVE-2026-1709".to_string());

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Keylime - CVE-2026-1709\n"));
    assert!(!content.contains("A flaw was found in"));
    assert!(!content.contains("This vulnerability is fixed in"));
    assert!(content.contains("The Keylime registrar"));
}

#[test]
fn discord_event_message_infers_cve_title_from_subject_intro() {
    let mut event = sample_event();
    event.lane = EventLane::CriticalVulnerability;
    event.title = "CVE-2026-22778".to_string();
    event.summary = Some(
        "vLLM is an inference and serving engine for large language models. From 0.8.3 to before 0.14.1, an invalid image can leak a heap address."
            .to_string(),
    );
    event.packages = Vec::new();
    event.products = Vec::new();
    event.cve_id = Some("CVE-2026-22778".to_string());

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### vLLM - CVE-2026-22778\n"));
}

#[test]
fn advisories_channel_event_message_includes_sender_footer() {
    let event = sample_event();
    let payload =
        build_advisories_channel_event_message_with_sender(&event, "ShadowArcanist", "123456")
            .unwrap();
    let components = payload["components"][0]["components"].as_array().unwrap();
    assert_eq!(components[components.len() - 2]["type"], 14);
    let footer = components.last().unwrap()["content"].as_str().unwrap();

    assert_eq!(footer, "-# Sent by ShadowArcanist (<@123456>)");
    assert_eq!(
        payload["allowed_mentions"]["parse"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn advisories_channel_event_message_can_ping_role_outside_card() {
    let event = sample_event();
    let payload = build_advisories_channel_event_message_with_sender_and_role_ping(
        &event,
        "ShadowArcanist",
        "123456",
        Some("987654321"),
    )
    .unwrap();

    assert_eq!(payload["components"][0]["type"], 10);
    assert_eq!(payload["components"][0]["content"], "<@&987654321>");
    assert_eq!(payload["components"][1]["type"], 17);
    assert_eq!(
        payload["allowed_mentions"]["parse"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(payload["allowed_mentions"]["roles"][0], "987654321");
    assert!(payload.get("content").is_none());
    assert!(payload.get("embeds").is_none());
}

#[test]
fn discord_event_message_prefixes_cve_only_titles_with_subject() {
    let mut event = sample_event();
    event.lane = EventLane::CriticalVulnerability;
    event.title = "CVE-2026-42010".to_string();
    event.summary = Some("A flaw was found in gnutls.".to_string());
    event.packages = vec!["gnutls".to_string()];
    event.products = Vec::new();

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### gnutls - CVE-2026-42010\n"));
}

#[test]
fn discord_event_message_infers_cve_title_subject_from_summary_when_missing() {
    let mut event = sample_event();
    event.lane = EventLane::CriticalVulnerability;
    event.title = "CVE-2026-42010".to_string();
    event.summary = Some("A flaw was found in gnutls.".to_string());
    event.packages = Vec::new();
    event.products = Vec::new();

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### gnutls - CVE-2026-42010\n"));
}

#[test]
fn duplicate_send_confirmation_message_is_stable_without_sender_activity() {
    assert_eq!(
        duplicate_send_confirmation_message(Some("ShadowArcanist"), "4m"),
        "ShadowArcanist already sent this advisory to the advisories channel 4m ago. Do you want to send it again?"
    );
    assert_eq!(
        duplicate_send_confirmation_message(None, "4m"),
        "This advisory was already sent to the advisories channel 4m ago. Do you want to send it again?"
    );
}

#[test]
fn discord_event_message_uses_h3_and_blank_lines_between_sentences() {
    let mut event = sample_event();
    event.summary = Some(
        "GitGuardian researchers discovered a supply chain attack. Malicious workflows exfiltrated PyPI, npm, and DockerHub tokens."
            .to_string(),
    );

    let payload = build_internal_review_event_message(&event, "evt123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Supply Chain Attack"));
    assert!(content.contains("attack.\n\nMalicious workflows"));
}

#[test]
fn event_database_activity_log_roundtrips() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let event = sample_event();
    db.upsert_security_event(&event).unwrap();

    db.add_event_activity(
        &event.event_id,
        "Belinda",
        "clicked Doesn't Belong Here button",
    )
    .unwrap();
    db.add_event_activity(
        &event.event_id,
        "Alex",
        "sent this report to advisories channel",
    )
    .unwrap();

    let activity = db.event_activity(&event.event_id).unwrap();
    assert_eq!(activity.len(), 2);
    assert_eq!(activity[0].display_name, "Belinda");
    assert_eq!(activity[0].action, "clicked Doesn't Belong Here button");
    assert_eq!(activity[1].display_name, "Alex");

    let payload =
        build_internal_review_event_message_with_activity(&event, "evt123", &activity).unwrap();
    let activity_content = payload["components"][0]["components"][6]["content"]
        .as_str()
        .unwrap();
    assert!(
        activity_content.contains("**Activity:**\n- Belinda clicked Doesn't Belong Here button")
    );
    assert!(activity_content.contains("- Alex sent this report to advisories channel"));
}

#[test]
fn discord_message_removes_repeated_title_subject_and_splits_sentences() {
    let mut advisory = sample_advisory();
    advisory.vendor = Some("Microsoft".to_string());
    advisory.product = Some("SharePoint".to_string());
    advisory.title = "Microsoft SharePoint Remote Code Execution Vulnerability".to_string();
    advisory.summary = Some(
        "Microsoft SharePoint fails to check the source markup of an application package. An attacker who successfully exploits the vulnerability could run remote code in the context of the SharePoint application pool and the SharePoint server farm account."
            .to_string(),
    );

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Microsoft SharePoint RCE Vulnerability\n"));
    assert!(content.contains("\n\nFails to check the source markup of an application package."));
    assert!(content.contains(
        "\nAn attacker who successfully exploits the vulnerability could run remote code"
    ));
    assert!(!content.contains("\n\nMicrosoft SharePoint fails"));
}

#[test]
fn discord_message_uses_readable_paragraph_spacing_and_code_spans() {
    let mut advisory = sample_advisory();
    advisory.vendor = Some("Docker".to_string());
    advisory.product = Some("Docker Desktop Community Edition".to_string());
    advisory.title =
        "Docker Desktop Community Edition Privilege Escalation Vulnerability".to_string();
    advisory.summary = Some(
        "Contains a vulnerability that may allow local users to escalate privileges by placing a trojan horse docker-credential-wincred.exe file in %PROGRAMDATA%\\DockerDesktop\\version-bin."
            .to_string(),
    );

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.contains("\n\nMay allow local users to escalate privileges"));
    assert!(content.contains("`docker-credential-wincred.exe`"));
    assert!(content.contains("`%PROGRAMDATA%\\DockerDesktop\\version-bin`"));
    assert!(!content.contains("Contains a vulnerability"));
}

#[test]
fn discord_message_separates_long_exploit_conditions() {
    let mut advisory = sample_advisory();
    advisory.vendor = Some("Apache".to_string());
    advisory.product = Some("Struts".to_string());
    advisory.title = "Apache Struts Remote Code Execution Vulnerability".to_string();
    advisory.summary = Some(
        "Contains a vulnerability that allows for remote code execution under two circumstances. One, where the alwaysSelectFullNamespace option is true and the value isn't set for a result defined in underlying configurations and in same time, its upper package configuration have no or wildcard namespace. Or, using URL tag which doesn't have value and action set and in same time, its upper package configuration have no or wildcard namespace."
            .to_string(),
    );

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.starts_with("### Apache Struts RCE Vulnerability"));
    assert!(content.contains("\n\nAllows remote code execution under two circumstances."));
    assert!(content.contains("\n\nOne, where"));
    assert!(!content.contains("\n\nOr, using URL tag"));
    assert!(content.contains("`alwaysSelectFullNamespace`"));
}

#[test]
fn discord_message_keeps_description_compact_when_summary_is_missing() {
    let mut advisory = sample_advisory();
    advisory.summary = None;
    advisory.description = Some(
        "First sentence introduces the issue. Second sentence contains the important exploitation condition. Third sentence contains remediation context."
            .to_string(),
    );

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(content.contains("First sentence introduces the issue."));
    assert!(content.contains("Second sentence contains the important exploitation condition."));
    assert!(!content.contains("Third sentence contains remediation context."));
}

#[test]
fn discord_message_hides_raw_cpes_and_limits_version_ranges() {
    let mut advisory = sample_advisory();
    advisory.source = SourceKind::Nvd;
    advisory.title = "CVE-2018-1274".to_string();
    advisory.summary = Some(
        "Spring Data Commons contains a property path parser vulnerability caused by unlimited resource allocation."
            .to_string(),
    );
    advisory.normalized_json = json!({
        "affected_versions": [
            "Affects `cpe:2.3:a:broadcom:spring_data_commons:*:*:*:*:*:*:*:*` before `1.13.11`",
            "Affects `cpe:2.3:a:broadcom:spring_data_commons:*:*:*:*:*:*:*:*` from `2.0.0` before `2.0.6`",
            "Affects `cpe:2.3:a:pivotal_software:spring_data_rest:*:*:*:*:*:*:*:*` from `3.0` through `3.0.5`",
            "Affects `cpe:2.3:a:vmware:spring_data_rest:*:*:*:*:*:*:*:*` from `2.6` through `2.6.10`"
        ]
    });

    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(!content.contains("cpe:2.3"));
    assert!(content.contains("- Affects Spring Data Commons before `1.13.11`"));
    assert!(content.contains("- Affects Spring Data Commons from `2.0.0` before `2.0.6`"));
    assert!(content.contains("- Affects Spring Data REST from `3.0` through `3.0.5`"));
    assert!(content.contains("- +1 more affected/patched range in source"));
}

#[test]
fn discord_message_omits_versions_section_when_unknown() {
    let advisory = sample_advisory();
    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let content = payload["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();

    assert!(!content.contains("Affected / Patched Versions:"));
    assert!(!content.contains("Not provided by source"));
}

#[test]
fn discord_source_links_fallback_when_source_url_is_invalid() {
    let mut advisory = sample_advisory();
    advisory.source_url = Some("Please see vendor advisory".to_string());
    let payload = build_internal_review_message(&advisory, "abc123").unwrap();

    assert_eq!(
        payload["components"][0]["components"][2]["components"][3]["url"],
        "https://nvd.nist.gov/vuln/detail/CVE-2026-12345"
    );
}

#[test]
fn internal_review_message_can_send_to_advisories() {
    let advisory = sample_advisory();
    let payload = build_internal_review_message(&advisory, "abc123").unwrap();
    let buttons = payload["components"][0]["components"][2]["components"]
        .as_array()
        .unwrap();

    assert_eq!(buttons[0]["label"], "Belongs Here");
    assert_eq!(buttons[1]["label"], "Doesn't Belong Here");
    assert_eq!(buttons[2]["label"], "Send to Advisories");
    assert_eq!(buttons[2]["custom_id"], "send:v1:advisories:abc123");
    assert_eq!(buttons[3]["label"], "More Details");
}

#[test]
fn advisories_channel_message_has_no_feedback_buttons() {
    let advisory = sample_advisory();
    let payload = build_advisories_channel_message(&advisory).unwrap();
    let buttons = payload["components"][0]["components"][2]["components"]
        .as_array()
        .unwrap();

    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0]["label"], "More Details");
    assert!(buttons[0].get("custom_id").is_none());
}

#[test]
fn advisories_channel_message_can_ping_role_outside_card() {
    let advisory = sample_advisory();
    let payload =
        build_advisories_channel_message_with_role_ping(&advisory, Some("987654321")).unwrap();

    assert_eq!(payload["components"][0]["type"], 10);
    assert_eq!(payload["components"][0]["content"], "<@&987654321>");
    assert_eq!(payload["components"][1]["type"], 17);
    assert_eq!(
        payload["allowed_mentions"]["parse"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(payload["allowed_mentions"]["roles"][0], "987654321");
    assert!(payload.get("content").is_none());
    assert!(payload.get("embeds").is_none());
}

#[test]
fn individual_startup_posts_are_delayed_between_messages() {
    assert_eq!(ready_advisory_post_limit(), 5);
    assert_eq!(post_delay_seconds_after(0, 5), 5);
    assert_eq!(post_delay_seconds_after(3, 5), 5);
    assert_eq!(post_delay_seconds_after(4, 5), 0);
    assert_eq!(post_delay_seconds_after(0, 1), 0);
}
