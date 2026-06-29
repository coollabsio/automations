use crate::{
    event::{EventImpact, SecurityEvent, SourceTrust},
    scoring::features::{hash_feature, tokenize},
};

pub fn event_to_features(event: &SecurityEvent, n_features: usize) -> Vec<usize> {
    let text = format!(
        "{} {} {} {} {}",
        event.title,
        event.summary.as_deref().unwrap_or(""),
        event.packages.join(" "),
        event.products.join(" "),
        event.review_reason
    );
    let mut features = Vec::new();
    for token in tokenize(&text) {
        features.push(hash_feature(&format!("event_tok:{token}"), n_features));
    }
    features.push(hash_feature(&format!("lane:{}", event.lane), n_features));
    features.push(hash_feature(
        &format!("impact:{}", event.impact),
        n_features,
    ));
    features.push(hash_feature(
        &format!("exploration:{}", event.exploration),
        n_features,
    ));
    for evidence in &event.evidence {
        features.push(hash_feature(
            &format!("source:{}", evidence.source),
            n_features,
        ));
        features.push(hash_feature(
            &format!("trust:{}", evidence.source_trust),
            n_features,
        ));
    }
    if high_impact(event.impact) {
        features.push(hash_feature("impact:high", n_features));
    }
    if event
        .evidence
        .iter()
        .any(|evidence| evidence.source_trust >= SourceTrust::TrustedIncidentReport)
    {
        features.push(hash_feature("source:trusted", n_features));
    }
    features.sort_unstable();
    features.dedup();
    features
}

fn high_impact(impact: EventImpact) -> bool {
    matches!(
        impact,
        EventImpact::RemoteCodeExecution
            | EventImpact::AuthBypass
            | EventImpact::PrivilegeEscalation
            | EventImpact::InfoStealer
            | EventImpact::MaliciousPackage
            | EventImpact::CiCdCompromise
            | EventImpact::DataExposure
    )
}
