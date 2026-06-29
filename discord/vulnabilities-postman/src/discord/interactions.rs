use std::str::FromStr;

use crate::{
    config::Config,
    db::Database,
    decision::scoring::event_to_features,
    scoring::{model::Model, train::train_one_advisory},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackCustomId {
    pub label: i64,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendToAdvisoriesCustomId {
    pub force: bool,
    pub token: String,
}

impl FromStr for FeedbackCustomId {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let parts = value.split(':').collect::<Vec<_>>();
        anyhow::ensure!(parts.len() == 4, "invalid feedback custom id");
        anyhow::ensure!(parts[0] == "fb", "invalid feedback prefix");
        anyhow::ensure!(parts[1] == "v1", "unsupported feedback version");
        anyhow::ensure!(
            !parts[3].is_empty() && parts[3].len() <= 32,
            "invalid advisory token"
        );
        let label = match parts[2] {
            "yes" => 1,
            "no" => 0,
            _ => anyhow::bail!("invalid feedback label"),
        };
        Ok(Self {
            label,
            token: parts[3].to_string(),
        })
    }
}

impl FromStr for SendToAdvisoriesCustomId {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let parts = value.split(':').collect::<Vec<_>>();
        anyhow::ensure!(parts.len() == 4, "invalid send custom id");
        anyhow::ensure!(parts[0] == "send", "invalid send prefix");
        anyhow::ensure!(parts[1] == "v1", "unsupported send version");
        let force = match parts[2] {
            "advisories" => false,
            "advisories_force" => true,
            _ => anyhow::bail!("invalid send target"),
        };
        anyhow::ensure!(
            !parts[3].is_empty() && parts[3].len() <= 32,
            "invalid advisory token"
        );
        Ok(Self {
            force,
            token: parts[3].to_string(),
        })
    }
}

pub fn apply_feedback(
    db: &Database,
    model: &mut Model,
    config: &Config,
    custom_id: &str,
    user_id: &str,
    weight: f64,
) -> anyhow::Result<String> {
    let parsed: FeedbackCustomId = custom_id.parse()?;
    if let Some(event_id) = db.resolve_event_token(&parsed.token)? {
        db.upsert_feedback(&event_id, user_id, parsed.label, weight)?;
        if let Some(event) = db.security_event(&event_id)? {
            let features = event_to_features(&event, config.ml.n_features);
            model.train_one(&features, parsed.label as f32, weight as f32);
            db.save_model_blob("model:v1:weights", &model.to_blob())?;
        }
        return Ok("Feedback saved.".to_string());
    }
    let advisory_id = db
        .resolve_token(&parsed.token)?
        .ok_or_else(|| anyhow::anyhow!("unknown advisory token"))?;
    db.upsert_feedback(&advisory_id, user_id, parsed.label, weight)?;
    if let Some(advisory) = db.advisory(&advisory_id)? {
        train_one_advisory(model, &advisory, parsed.label, weight, config);
        db.save_model_blob("model:v1:weights", &model.to_blob())?;
    }
    Ok("Feedback saved.".to_string())
}
