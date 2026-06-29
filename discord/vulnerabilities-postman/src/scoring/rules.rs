use crate::{advisory::Advisory, config::Config};

pub fn rule_score(advisory: &Advisory, config: &Config) -> f32 {
    let mut score: f32 = 0.0;
    let text = searchable_text(advisory);
    let self_hosted_match = matches_self_hosted_interest(&text, config);
    if advisory.known_exploited {
        score += 0.35;
    }
    if let Some(cvss) = advisory.cvss_score {
        if cvss >= 9.0 {
            score += 0.25;
        } else if cvss >= 7.0 {
            score += 0.15;
        }
    }
    if self_hosted_match {
        score += 0.25;
    }
    for keyword in &config.interest.keywords_positive {
        if text.contains(keyword) {
            score += 0.10;
        }
    }
    for keyword in &config.interest.keywords_negative {
        if text.contains(keyword) {
            score -= 0.10;
        }
    }
    if !self_hosted_match {
        score = score.min(config.scoring.review_post_threshold - 0.01);
    }
    score.clamp(0.0, 1.0)
}

fn searchable_text(advisory: &Advisory) -> String {
    [
        advisory.title.as_str(),
        advisory.summary.as_deref().unwrap_or(""),
        advisory.description.as_deref().unwrap_or(""),
        advisory.vendor.as_deref().unwrap_or(""),
        advisory.product.as_deref().unwrap_or(""),
        advisory.ecosystem.as_deref().unwrap_or(""),
        advisory.package_name.as_deref().unwrap_or(""),
    ]
    .join(" ")
    .to_lowercase()
}

fn matches_self_hosted_interest(text: &str, config: &Config) -> bool {
    config
        .interest
        .vendors
        .iter()
        .any(|term| text.contains(&term.to_lowercase()))
}

pub fn final_score(rule_score: f32, ml_score: f32, label_count: usize, config: &Config) -> f32 {
    if label_count < config.scoring.min_labels_before_ml_weight {
        return rule_score.clamp(0.0, 1.0);
    }
    (config.scoring.rule_weight_after_warmup * rule_score
        + config.scoring.ml_weight_after_warmup * ml_score)
        .clamp(0.0, 1.0)
}
