use crate::event::{EventImpact, SecurityEvent};

pub fn review_reason(event: &SecurityEvent, reason: &str) -> String {
    format!(
        "{}: {}",
        lane_label(event),
        reason.trim().trim_end_matches('.')
    )
}

fn lane_label(event: &SecurityEvent) -> &'static str {
    match event.impact {
        EventImpact::RemoteCodeExecution => "impact remote code execution",
        EventImpact::AuthBypass => "impact authentication bypass",
        EventImpact::PrivilegeEscalation => "impact privilege escalation",
        EventImpact::InfoStealer => "impact credential theft",
        EventImpact::MaliciousPackage => "impact malicious package",
        EventImpact::CiCdCompromise => "impact CI/CD compromise",
        EventImpact::DataExposure => "impact data exposure",
        EventImpact::DenialOfService => "impact denial of service",
        EventImpact::Unknown => "impact unknown",
    }
}
