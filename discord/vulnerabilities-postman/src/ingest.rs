use crate::{
    advisory::{Advisory, SourceKind},
    config::Config,
    db::Database,
    decision::{
        gates::{DecisionAction, decide_event},
        scoring::event_to_features,
    },
    event::{EventEvidence, SecurityEvent, advisory_to_evidence, evidence_to_event},
    scoring::{
        features::advisory_to_features,
        model::Model,
        rules::{final_score, rule_score},
    },
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IngestOutcome {
    pub advisory_score: f32,
    pub event_score: f32,
    pub used_exploration: bool,
}

pub fn ingest_event_evidence_with_exploration(
    db: &Database,
    evidence: &EventEvidence,
    model: &Model,
    config: &Config,
    exploration_used: usize,
) -> anyhow::Result<IngestOutcome> {
    let incoming_event = evidence_to_event(evidence);
    let mut event = match db.security_event(&incoming_event.event_id)? {
        Some(existing) => merge_security_events(&existing, &incoming_event),
        None => incoming_event,
    };
    let features = event_to_features(&event, config.ml.n_features);
    let ml = model.predict(&features);
    let decision = decide_event(&event, config, exploration_used, ml);
    event.community_relevance = decision.score;
    event.review_reason = decision.reason;
    event.exploration = decision.exploration;
    if matches!(decision.action, DecisionAction::Reject) {
        event.community_relevance = event.community_relevance.min(0.20);
    }
    db.upsert_security_event(&event)?;
    db.ensure_event_token(&event.event_id)?;
    Ok(IngestOutcome {
        advisory_score: 0.0,
        event_score: event.community_relevance,
        used_exploration: matches!(decision.action, DecisionAction::Explore),
    })
}

pub fn ingest_advisory(
    db: &Database,
    advisory: &Advisory,
    model: &Model,
    config: &Config,
) -> anyhow::Result<f32> {
    Ok(ingest_advisory_with_exploration(db, advisory, model, config, 0)?.advisory_score)
}

pub fn ingest_advisory_with_exploration(
    db: &Database,
    advisory: &Advisory,
    model: &Model,
    config: &Config,
    exploration_used: usize,
) -> anyhow::Result<IngestOutcome> {
    let merged_advisory = match db.advisory(&advisory.advisory_id)? {
        Some(existing) => merge_advisories(&existing, advisory),
        None => merge_advisories(advisory, advisory),
    };
    let features = advisory_to_features(&merged_advisory, config.ml.n_features);
    let rule = rule_score(&merged_advisory, config);
    let ml = model.predict(&features);
    let labels = db.feedback_counts()?.total;
    let final_value = final_score(rule, ml, labels, config);
    db.upsert_advisory(&merged_advisory, rule, ml, final_value)?;
    db.ensure_token(&merged_advisory.advisory_id)?;
    let incoming_event = evidence_to_event(&advisory_to_evidence(advisory));
    let mut event = match db.security_event(&incoming_event.event_id)? {
        Some(existing) => merge_security_events(&existing, &incoming_event),
        None => incoming_event,
    };
    let event_features = event_to_features(&event, config.ml.n_features);
    let event_ml = model.predict(&event_features);
    let decision = decide_event(&event, config, exploration_used, event_ml);
    event.community_relevance = decision.score;
    event.review_reason = decision.reason;
    event.exploration = decision.exploration;
    if matches!(decision.action, DecisionAction::Reject) {
        event.community_relevance = event.community_relevance.min(0.20);
    }
    db.upsert_security_event(&event)?;
    db.ensure_event_token(&event.event_id)?;
    Ok(IngestOutcome {
        advisory_score: final_value,
        event_score: event.community_relevance,
        used_exploration: matches!(decision.action, DecisionAction::Explore),
    })
}

fn merge_advisories(existing: &Advisory, incoming: &Advisory) -> Advisory {
    let mut merged = incoming.clone();
    merged.source = incoming.source;
    merged.title = richer_text(&existing.title, &incoming.title);
    merged.summary = richer_option_text(&existing.summary, &incoming.summary);
    merged.description = richer_option_text(&existing.description, &incoming.description);
    merged.canonical_id = existing
        .canonical_id
        .clone()
        .or(incoming.canonical_id.clone());
    merged.cve_id = existing.cve_id.clone().or(incoming.cve_id.clone());
    merged.ghsa_id = existing.ghsa_id.clone().or(incoming.ghsa_id.clone());
    merged.osv_id = existing.osv_id.clone().or(incoming.osv_id.clone());
    merged.vendor = existing.vendor.clone().or(incoming.vendor.clone());
    merged.product = existing.product.clone().or(incoming.product.clone());
    merged.ecosystem = existing.ecosystem.clone().or(incoming.ecosystem.clone());
    merged.package_name = existing
        .package_name
        .clone()
        .or(incoming.package_name.clone());
    merged.severity = existing.severity.clone().or(incoming.severity.clone());
    merged.cvss_score = max_score(existing.cvss_score, incoming.cvss_score);
    merged.cwe = existing.cwe.clone().or(incoming.cwe.clone());
    merged.known_exploited = existing.known_exploited || incoming.known_exploited;
    merged.source_url = prefer_source_url(existing, incoming);
    merged.published_at = min_time(existing.published_at, incoming.published_at);
    merged.modified_at = max_time(existing.modified_at, incoming.modified_at);
    merged.normalized_json = merge_normalized_json(existing, incoming);
    merged
}

fn merge_security_events(existing: &SecurityEvent, incoming: &SecurityEvent) -> SecurityEvent {
    let mut merged = incoming.clone();
    merged.title = richer_text(&existing.title, &incoming.title);
    merged.summary = richer_option_text(&existing.summary, &incoming.summary);
    merged.confidence = existing.confidence.max(incoming.confidence);
    merged.community_relevance = existing
        .community_relevance
        .max(incoming.community_relevance);
    merged.source_url = incoming.source_url.clone().or(existing.source_url.clone());
    merged.cve_id = existing.cve_id.clone().or(incoming.cve_id.clone());
    merged.ghsa_id = existing.ghsa_id.clone().or(incoming.ghsa_id.clone());
    merged.osv_id = existing.osv_id.clone().or(incoming.osv_id.clone());
    merged.packages = merged_text_vecs(&existing.packages, &incoming.packages);
    merged.products = merged_text_vecs(&existing.products, &incoming.products);
    merged.ecosystems = merged_text_vecs(&existing.ecosystems, &incoming.ecosystems);
    let prefer_incoming_versions = has_github_evidence(incoming);
    merged.affected_versions = merged_version_vecs(
        &existing.affected_versions,
        &incoming.affected_versions,
        prefer_incoming_versions,
    );
    merged.patched_versions = merged_version_vecs(
        &existing.patched_versions,
        &incoming.patched_versions,
        prefer_incoming_versions,
    );
    merged.evidence = merged_evidence(&existing.evidence, &incoming.evidence);
    merged.first_seen_at = min_time(existing.first_seen_at, incoming.first_seen_at);
    merged.last_seen_at = max_time(existing.last_seen_at, incoming.last_seen_at);
    merged
}

fn merged_text_vecs(existing: &[String], incoming: &[String]) -> Vec<String> {
    let mut merged = existing.to_vec();
    merged.extend(incoming.iter().cloned());
    dedup_preserving_order(&mut merged);
    merged
}

fn merged_version_vecs(
    existing: &[String],
    incoming: &[String],
    prefer_incoming: bool,
) -> Vec<String> {
    let mut merged = if prefer_incoming {
        incoming.to_vec()
    } else {
        existing.to_vec()
    };
    let trailing = if prefer_incoming { existing } else { incoming };
    merged.extend(trailing.iter().cloned());
    dedup_preserving_order(&mut merged);
    merged
}

fn has_github_evidence(event: &SecurityEvent) -> bool {
    event
        .evidence
        .iter()
        .any(|evidence| evidence.source == SourceKind::Github)
}

fn merged_evidence(existing: &[EventEvidence], incoming: &[EventEvidence]) -> Vec<EventEvidence> {
    let mut merged = existing.to_vec();
    for evidence in incoming {
        if !merged
            .iter()
            .any(|item| item.evidence_id == evidence.evidence_id)
        {
            merged.push(evidence.clone());
        }
    }
    merged
}

fn richer_option_text(existing: &Option<String>, incoming: &Option<String>) -> Option<String> {
    match (existing, incoming) {
        (Some(existing), Some(incoming)) => Some(richer_text(existing, incoming)),
        (Some(existing), None) => Some(existing.clone()),
        (None, Some(incoming)) => Some(incoming.clone()),
        (None, None) => None,
    }
}

fn richer_text(existing: &str, incoming: &str) -> String {
    let existing_score = text_score(existing);
    let incoming_score = text_score(incoming);
    if incoming_score > existing_score {
        incoming.to_string()
    } else {
        existing.to_string()
    }
}

fn text_score(value: &str) -> usize {
    let trimmed = value.trim();
    let length = trimmed.chars().count().min(700);
    let specificity = [
        "nginx",
        "apache",
        "docker",
        "kubernetes",
        "gitlab",
        "wordpress",
        "njs",
    ]
    .iter()
    .filter(|term| trimmed.to_lowercase().contains(*term))
    .count()
        * 40;
    length + specificity
}

fn max_score(existing: Option<f32>, incoming: Option<f32>) -> Option<f32> {
    match (existing, incoming) {
        (Some(existing), Some(incoming)) => Some(existing.max(incoming)),
        (Some(existing), None) => Some(existing),
        (None, Some(incoming)) => Some(incoming),
        (None, None) => None,
    }
}

fn min_time(existing: Option<i64>, incoming: Option<i64>) -> Option<i64> {
    match (existing, incoming) {
        (Some(existing), Some(incoming)) => Some(existing.min(incoming)),
        (Some(existing), None) => Some(existing),
        (None, Some(incoming)) => Some(incoming),
        (None, None) => None,
    }
}

fn max_time(existing: Option<i64>, incoming: Option<i64>) -> Option<i64> {
    match (existing, incoming) {
        (Some(existing), Some(incoming)) => Some(existing.max(incoming)),
        (Some(existing), None) => Some(existing),
        (None, Some(incoming)) => Some(incoming),
        (None, None) => None,
    }
}

fn prefer_source_url(existing: &Advisory, incoming: &Advisory) -> Option<String> {
    incoming
        .source_url
        .clone()
        .filter(|url| !url.contains("nvd.nist.gov"))
        .or_else(|| existing.source_url.clone())
        .or_else(|| incoming.source_url.clone())
}

fn merge_normalized_json(existing: &Advisory, incoming: &Advisory) -> serde_json::Value {
    let mut merged = incoming.normalized_json.clone();
    for key in ["affected_versions", "patched_versions"] {
        let mut lines = merged_version_lines(existing, incoming, key);
        dedup_preserving_order(&mut lines);
        if !lines.is_empty() {
            merged[key] = serde_json::json!(lines);
        }
    }
    let mut sources = version_lines(&existing.normalized_json["sources"]);
    sources.push(existing.source.as_str().to_string());
    sources.extend(version_lines(&incoming.normalized_json["sources"]));
    sources.push(incoming.source.as_str().to_string());
    dedup_preserving_order(&mut sources);
    merged["sources"] = serde_json::json!(sources);
    merged
}

fn merged_version_lines(existing: &Advisory, incoming: &Advisory, key: &str) -> Vec<String> {
    let existing_lines = version_lines(&existing.normalized_json[key]);
    let incoming_lines = version_lines(&incoming.normalized_json[key]);
    let mut lines = Vec::new();
    if incoming.source.as_str() == "github" && !incoming_lines.is_empty() {
        lines.extend(incoming_lines);
        lines.extend(existing_lines);
    } else {
        lines.extend(existing_lines);
        lines.extend(incoming_lines);
    }
    lines
}

fn dedup_preserving_order(lines: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    lines.retain(|line| seen.insert(line.clone()));
}

fn version_lines(value: &serde_json::Value) -> Vec<String> {
    if let Some(items) = value.as_array() {
        items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect()
    } else if let Some(item) = value.as_str() {
        vec![item.to_string()]
    } else {
        Vec::new()
    }
}
