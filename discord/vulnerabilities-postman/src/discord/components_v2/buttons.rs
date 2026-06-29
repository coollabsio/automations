use serde_json::{Value, json};
use url::Url;

use crate::advisory::Advisory;

pub(super) fn internal_review_buttons(advisory: &Advisory, token: &str) -> Vec<Value> {
    let source_url = source_url(advisory);
    vec![
        json!({"type": 2, "style": 3, "label": "Belongs Here", "custom_id": format!("fb:v1:yes:{token}")}),
        json!({"type": 2, "style": 4, "label": "Doesn't Belong Here", "custom_id": format!("fb:v1:no:{token}")}),
        json!({"type": 2, "style": 1, "label": "Send to Advisories", "custom_id": format!("send:v1:advisories:{token}")}),
        json!({"type": 2, "style": 5, "label": "More Details", "url": source_url}),
    ]
}

pub(super) fn advisories_channel_buttons(advisory: &Advisory) -> Vec<Value> {
    vec![json!({"type": 2, "style": 5, "label": "More Details", "url": source_url(advisory)})]
}

pub(super) fn internal_review_event_buttons(token: &str) -> Vec<Value> {
    vec![
        json!({"type": 2, "style": 3, "label": "Belongs Here", "custom_id": format!("fb:v1:yes:{token}")}),
        json!({"type": 2, "style": 4, "label": "Doesn't Belong Here", "custom_id": format!("fb:v1:no:{token}")}),
        json!({"type": 2, "style": 1, "label": "Send to Advisories", "custom_id": format!("send:v1:advisories:{token}")}),
    ]
}

fn source_url(advisory: &Advisory) -> String {
    advisory
        .source_url
        .as_deref()
        .and_then(valid_http_url)
        .or_else(|| {
            advisory
                .cve_id
                .as_deref()
                .map(|cve| format!("https://nvd.nist.gov/vuln/detail/{cve}"))
        })
        .unwrap_or_else(|| "https://nvd.nist.gov/".to_string())
}

fn valid_http_url(value: &str) -> Option<String> {
    let trimmed = value.trim().trim_matches(['.', ',', ';', ')', ']', '}']);
    let parsed = Url::parse(trimmed).ok()?;
    match parsed.scheme() {
        "http" | "https" => Some(parsed.to_string()),
        _ => None,
    }
}
