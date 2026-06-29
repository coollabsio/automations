use std::collections::HashSet;

use url::Url;

use crate::{
    advisory::SourceKind,
    config::Config,
    decision::{reasons::review_reason, watchlist::event_matches_major_surface},
    event::{EventImpact, EventLane, SecurityEvent, SourceTrust},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionAction {
    Reject,
    Review,
    Explore,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventDecision {
    pub action: DecisionAction,
    pub score: f32,
    pub reason: String,
    pub exploration: bool,
}

pub fn decide_event(
    event: &SecurityEvent,
    config: &Config,
    exploration_used: usize,
    ml_score: f32,
) -> EventDecision {
    match event.lane {
        EventLane::CriticalVulnerability => {
            decide_critical_vulnerability(event, config, exploration_used, ml_score)
        }
        EventLane::SupplyChainIncident => {
            decide_supply_chain_incident(event, config, exploration_used, ml_score)
        }
    }
}

fn decide_critical_vulnerability(
    event: &SecurityEvent,
    config: &Config,
    _exploration_used: usize,
    ml_score: f32,
) -> EventDecision {
    let impact = has_high_vulnerability_impact(event);
    let major_surface = event_matches_major_surface(event, config);
    if !impact {
        return EventDecision {
            action: DecisionAction::Reject,
            score: 0.10,
            reason: "rejected: no high-impact signal".to_string(),
            exploration: false,
        };
    }
    if has_known_exploited_source(event) {
        if !major_surface {
            return EventDecision {
                action: DecisionAction::Reject,
                score: 0.20,
                reason: "rejected: known exploited but not a major surface".to_string(),
                exploration: false,
            };
        }
        return EventDecision {
            action: DecisionAction::Review,
            score: 0.95_f32.max(ml_score),
            reason: review_reason(event, "known exploited source"),
            exploration: false,
        };
    }
    if !has_two_source_domains(event) {
        return EventDecision {
            action: DecisionAction::Reject,
            score: 0.20,
            reason: "rejected: needs corroboration from 2 source domains".to_string(),
            exploration: false,
        };
    }
    if major_surface {
        return EventDecision {
            action: DecisionAction::Review,
            score: 0.90_f32.max(ml_score),
            reason: review_reason(event, "impact and community relevance matched"),
            exploration: false,
        };
    }
    EventDecision {
        action: DecisionAction::Reject,
        score: 0.20,
        reason: "rejected: high-impact item is not a major surface".to_string(),
        exploration: false,
    }
}

fn decide_supply_chain_incident(
    event: &SecurityEvent,
    config: &Config,
    _exploration_used: usize,
    ml_score: f32,
) -> EventDecision {
    if has_supply_chain_impact(event) && !event_matches_major_surface(event, config) {
        return EventDecision {
            action: DecisionAction::Reject,
            score: 0.20,
            reason: "rejected: supply-chain item is not a major surface".to_string(),
            exploration: false,
        };
    }
    if has_supply_chain_impact(event)
        && !has_two_source_domains(event)
        && !has_single_source_incident_override(event)
    {
        return EventDecision {
            action: DecisionAction::Reject,
            score: 0.20,
            reason: "rejected: needs corroboration from 2 source domains".to_string(),
            exploration: false,
        };
    }
    if has_trusted_incident_source(event) && has_supply_chain_impact(event) {
        return EventDecision {
            action: DecisionAction::Review,
            score: 0.95_f32.max(ml_score),
            reason: review_reason(event, "trusted incident report"),
            exploration: false,
        };
    }
    if has_supply_chain_impact(event) && event_matches_major_surface(event, config) {
        return EventDecision {
            action: DecisionAction::Review,
            score: 0.85_f32.max(ml_score),
            reason: review_reason(event, "supply-chain behavior on watched project"),
            exploration: false,
        };
    }
    EventDecision {
        action: DecisionAction::Reject,
        score: 0.10,
        reason: "rejected: no high-risk supply-chain signal".to_string(),
        exploration: false,
    }
}

fn has_high_vulnerability_impact(event: &SecurityEvent) -> bool {
    matches!(
        event.impact,
        EventImpact::RemoteCodeExecution
            | EventImpact::AuthBypass
            | EventImpact::PrivilegeEscalation
            | EventImpact::DataExposure
    ) || event
        .evidence
        .iter()
        .any(|evidence| evidence.source_trust == SourceTrust::KnownExploited)
}

fn has_two_source_domains(event: &SecurityEvent) -> bool {
    distinct_source_domains(event).len() >= 2
}

fn distinct_source_domains(event: &SecurityEvent) -> HashSet<String> {
    let mut domains = HashSet::new();
    for evidence in &event.evidence {
        if let Some(domain) = evidence_source_domain(evidence.source_url.as_deref())
            .or_else(|| default_source_domain(evidence.source).map(str::to_string))
        {
            domains.insert(domain);
        }
    }
    domains
}

fn evidence_source_domain(source_url: Option<&str>) -> Option<String> {
    let url = source_url.and_then(|value| Url::parse(value).ok())?;
    let host = url.host_str()?.trim_start_matches("www.");
    Some(host.to_ascii_lowercase())
}

fn default_source_domain(source: SourceKind) -> Option<&'static str> {
    match source {
        SourceKind::CisaKev => Some("cisa.gov"),
        SourceKind::Nvd => Some("nvd.nist.gov"),
        SourceKind::Github => Some("github.com"),
        SourceKind::Osv => Some("osv.dev"),
        SourceKind::VendorRss => None,
    }
}

fn has_known_exploited_source(event: &SecurityEvent) -> bool {
    event
        .evidence
        .iter()
        .any(|evidence| evidence.source_trust == SourceTrust::KnownExploited)
}

fn has_single_source_incident_override(event: &SecurityEvent) -> bool {
    event.evidence.iter().any(|evidence| {
        matches!(
            evidence.source_trust,
            SourceTrust::TrustedIncidentReport | SourceTrust::KnownExploited
        )
    })
}

fn has_supply_chain_impact(event: &SecurityEvent) -> bool {
    matches!(
        event.impact,
        EventImpact::InfoStealer | EventImpact::MaliciousPackage | EventImpact::CiCdCompromise
    )
}

fn has_trusted_incident_source(event: &SecurityEvent) -> bool {
    event.evidence.iter().any(|evidence| {
        matches!(
            evidence.source_trust,
            SourceTrust::TrustedIncidentReport | SourceTrust::Vendor | SourceTrust::KnownExploited
        )
    })
}
