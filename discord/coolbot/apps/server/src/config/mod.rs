mod environment;
mod model;

use std::{env, fs};

use anyhow::{Context, Result};

pub use environment::Environment;
pub use model::{
    ActivityType, Config, DeveloperReviewUserType, ForumConfig, PresenceStatus, ProductConfig,
    SelfRoleAccessSummaryType, SelfRoleConfig, SensitiveDetectionConfig,
};

pub struct Settings {
    pub environment: Environment,
    pub coolbot_token: String,
    pub coolmod_token: String,
    pub config: Config,
    pub paging: PagingSecrets,
}

#[derive(Clone)]
pub struct PagingSecrets {
    pub topic: Option<String>,
    pub response_topic: Option<String>,
    pub access_token: Option<String>,
}

impl Settings {
    pub fn load() -> Result<Self> {
        dotenvy::dotenv().ok();

        let environment = env::var("APP_ENV")
            .context("APP_ENV is required")?
            .parse::<Environment>()?;
        let coolbot_token = env::var("COOLBOT_DISCORD_TOKEN")
            .context("COOLBOT_DISCORD_TOKEN is required")?
            .trim()
            .to_owned();
        let coolmod_token = env::var("COOLMOD_DISCORD_TOKEN")
            .context("COOLMOD_DISCORD_TOKEN is required")?
            .trim()
            .to_owned();
        if coolbot_token.is_empty() || coolmod_token.is_empty() {
            anyhow::bail!("Discord bot tokens cannot be empty");
        }

        let path = environment.config_path();
        let contents = fs::read_to_string(path)
            .with_context(|| format!("failed to read configuration from {path}"))?;
        let config: Config = serde_json::from_str(&contents)
            .with_context(|| format!("failed to parse configuration from {path}"))?;
        config.validate()?;

        Ok(Self {
            environment,
            coolbot_token,
            coolmod_token,
            config,
            paging: PagingSecrets {
                topic: optional_env("NTFY_TOPIC"),
                response_topic: optional_env("NTFY_RESPONSE_TOPIC"),
                access_token: optional_env("NTFY_ACCESS_TOKEN"),
            },
        })
    }
}

fn optional_env(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
