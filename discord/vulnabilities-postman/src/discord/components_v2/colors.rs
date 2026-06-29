use crate::{
    advisory::Advisory,
    db::{EventActivity, FeedbackCounts},
    event::{EventImpact, SecurityEvent},
};

const REVIEW_PENDING_BLUE: u32 = 5_793_266;
const REVIEW_ACCEPTED_GREEN: u32 = 3_066_993;
const REVIEW_REJECTED_RED: u32 = 15_158_332;
const REVIEW_WARNING_ORANGE: u32 = 16_750_880;
const PUBLIC_LOW_BLUE: u32 = 5_869_455;

pub(super) fn pending_review_accent_color() -> u32 {
    REVIEW_PENDING_BLUE
}

pub(super) fn feedback_review_accent_color(counts: &FeedbackCounts) -> u32 {
    review_accent_from_counts(counts.positive, counts.negative)
}

pub(super) fn activity_review_accent_color(activity: &[EventActivity]) -> u32 {
    let positive = activity
        .iter()
        .filter(|entry| entry.action == "clicked Belongs Here button")
        .count();
    let negative = activity
        .iter()
        .filter(|entry| entry.action == "clicked Doesn't Belong Here button")
        .count();
    review_accent_from_counts(positive, negative)
}

pub(super) fn accent_color(advisory: &Advisory) -> u32 {
    if advisory.known_exploited || advisory.cvss_score.unwrap_or(0.0) >= 9.0 {
        REVIEW_REJECTED_RED
    } else if advisory.cvss_score.unwrap_or(0.0) >= 7.0 {
        REVIEW_WARNING_ORANGE
    } else {
        PUBLIC_LOW_BLUE
    }
}

pub(super) fn event_accent_color(event: &SecurityEvent) -> u32 {
    match event.impact {
        EventImpact::RemoteCodeExecution
        | EventImpact::AuthBypass
        | EventImpact::InfoStealer
        | EventImpact::MaliciousPackage
        | EventImpact::CiCdCompromise => REVIEW_REJECTED_RED,
        EventImpact::PrivilegeEscalation | EventImpact::DataExposure => REVIEW_WARNING_ORANGE,
        EventImpact::DenialOfService | EventImpact::Unknown => PUBLIC_LOW_BLUE,
    }
}

fn review_accent_from_counts(positive: usize, negative: usize) -> u32 {
    match positive.cmp(&negative) {
        std::cmp::Ordering::Greater => REVIEW_ACCEPTED_GREEN,
        std::cmp::Ordering::Less => REVIEW_REJECTED_RED,
        std::cmp::Ordering::Equal => REVIEW_PENDING_BLUE,
    }
}
