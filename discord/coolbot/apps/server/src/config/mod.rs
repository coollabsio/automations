mod environment;
mod model;

use std::{env, fs};

use anyhow::{Context, Result};

pub use environment::Environment;
pub use model::{
    ActivityType, Config, DeveloperReviewUserType, ForumConfig, PresenceStatus, ProductConfig,
};

pub struct Settings {
    pub environment: Environment,
    pub bot_token: String,
    pub github_token: Option<String>,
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
        let bot_token = env::var("DISCORD_BOT_TOKEN")
            .context("DISCORD_BOT_TOKEN is required")?
            .trim()
            .to_owned();
        if bot_token.is_empty() {
            anyhow::bail!("DISCORD_BOT_TOKEN cannot be empty");
        }

        let path = environment.config_path();
        let contents = fs::read_to_string(path)
            .with_context(|| format!("failed to read configuration from {path}"))?;
        let config: Config = serde_json::from_str(&contents)
            .with_context(|| format!("failed to parse configuration from {path}"))?;
        config.validate()?;

        Ok(Self {
            environment,
            bot_token,
            github_token: optional_env("GITHUB_TOKEN"),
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
