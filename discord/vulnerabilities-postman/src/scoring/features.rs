use crate::advisory::Advisory;
use xxhash_rust::xxh3::xxh3_64;

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "from", "that", "this", "was", "were", "are", "has", "have",
    "into", "via", "its", "can", "may", "not", "only", "server",
];

pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| (3..=40).contains(&token.len()))
        .filter(|token| !STOPWORDS.contains(token))
        .map(str::to_string)
        .collect()
}

pub fn hash_feature(feature: &str, n_features: usize) -> usize {
    (xxh3_64(feature.as_bytes()) as usize) % n_features
}

pub fn advisory_to_features(advisory: &Advisory, n_features: usize) -> Vec<usize> {
    let mut features = Vec::with_capacity(128);
    let text = format!(
        "{} {} {}",
        advisory.title,
        advisory.summary.as_deref().unwrap_or(""),
        advisory.description.as_deref().unwrap_or("")
    );
    let tokens = tokenize(&text);
    for token in &tokens {
        features.push(hash_feature(&format!("tok:{token}"), n_features));
    }
    for pair in tokens.windows(2) {
        features.push(hash_feature(
            &format!("bi:{}_{}", pair[0], pair[1]),
            n_features,
        ));
    }
    features.push(hash_feature(
        &format!("source:{}", advisory.source),
        n_features,
    ));
    if advisory.known_exploited {
        features.push(hash_feature("known_exploited:true", n_features));
    }
    if let Some(severity) = &advisory.severity {
        features.push(hash_feature(
            &format!("severity:{}", severity.to_lowercase()),
            n_features,
        ));
    }
    if let Some(score) = advisory.cvss_score {
        let bucket = if score >= 9.0 {
            "cvss:critical"
        } else if score >= 7.0 {
            "cvss:high"
        } else if score >= 4.0 {
            "cvss:medium"
        } else {
            "cvss:low"
        };
        features.push(hash_feature(bucket, n_features));
    }
    for (prefix, value) in [
        ("cwe", advisory.cwe.as_deref()),
        ("vendor", advisory.vendor.as_deref()),
        ("product", advisory.product.as_deref()),
        ("ecosystem", advisory.ecosystem.as_deref()),
    ] {
        if let Some(value) = value {
            features.push(hash_feature(
                &format!("{prefix}:{}", value.to_lowercase()),
                n_features,
            ));
        }
    }
    add_phrase_features(&text, n_features, &mut features);
    features.sort_unstable();
    features.dedup();
    features
}

fn add_phrase_features(text: &str, n_features: usize, features: &mut Vec<usize>) {
    let lower = text.to_lowercase();
    for (phrase, feature) in [
        ("rce", "kw:rce"),
        ("remote code execution", "kw:remote_code_execution"),
        ("authentication bypass", "kw:auth_bypass"),
        ("actively exploited", "kw:actively_exploited"),
        ("zero day", "kw:zero_day"),
        ("zero-day", "kw:zero_day"),
        ("privilege escalation", "kw:privilege_escalation"),
        ("supply chain", "kw:supply_chain"),
        ("path traversal", "kw:path_traversal"),
        ("deserialization", "kw:deserialization"),
        ("ssrf", "kw:ssrf"),
        ("sandbox escape", "kw:sandbox_escape"),
    ] {
        if lower.contains(phrase) {
            features.push(hash_feature(feature, n_features));
        }
    }
}
