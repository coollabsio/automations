mod common;
use common::*;

#[test]
fn sqlite_migrations_and_repositories_work() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let advisory = sample_advisory();

    db.upsert_advisory(&advisory, 0.8, 0.4, 0.8).unwrap();
    let loaded = db.advisory("CVE-2026-12345").unwrap().unwrap();
    assert_eq!(loaded.title, advisory.title);

    let token = db.ensure_token("CVE-2026-12345").unwrap();
    assert_eq!(
        db.resolve_token(&token).unwrap().as_deref(),
        Some("CVE-2026-12345")
    );

    db.upsert_feedback("CVE-2026-12345", "user-1", 1, 1.5)
        .unwrap();
    db.upsert_feedback("CVE-2026-12345", "user-1", 0, 1.0)
        .unwrap();
    let counts = db.feedback_counts().unwrap();
    assert_eq!(counts.total, 1);
    assert_eq!(counts.negative, 1);
    assert_eq!(db.feedback_event_count().unwrap(), 2);
}

#[test]
fn event_database_repositories_work() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    let event = sample_event();

    db.upsert_security_event(&event).unwrap();
    let loaded = db.security_event(&event.event_id).unwrap().unwrap();
    assert_eq!(loaded.event_id, event.event_id);
    assert_eq!(loaded.lane, EventLane::SupplyChainIncident);
    assert_eq!(loaded.impact, EventImpact::MaliciousPackage);
    assert!(loaded.review_reason.contains("trusted incident report"));

    let token = db.ensure_event_token(&event.event_id).unwrap();
    assert_eq!(
        db.resolve_event_token(&token).unwrap().as_deref(),
        Some(event.event_id.as_str())
    );

    let ready = db
        .security_events_ready_to_post("main", 0.75, None, 5)
        .unwrap();
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].event_id, event.event_id);
}

#[test]
fn event_posts_can_be_matched_by_source_link_after_restart() {
    let db = Database::from_connection(Connection::open_in_memory().unwrap());
    db.migrate().unwrap();
    db.save_event_post("event:old-wording", "advisories", "message-1", "advisories")
        .unwrap();
    db.save_event_post_sources(
        "event:old-wording",
        "advisories",
        &["https://github.com/advisories/GHSA-same-source".to_string()],
    )
    .unwrap();

    let duplicate = db
        .latest_event_post_for_sources(
            "advisories",
            &["https://github.com/advisories/GHSA-same-source".to_string()],
        )
        .unwrap()
        .unwrap();

    assert_eq!(duplicate.channel_id, "advisories");
    assert_eq!(duplicate.message_id, "message-1");
}
