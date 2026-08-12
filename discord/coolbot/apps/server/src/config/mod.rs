mod environment;
mod model;

use std::{env, fs};

use anyhow::{Context, Result};

pub use environment::Environment;
pub use model::{ActivityType, Config, DeveloperReviewUserType, ForumConfig, ProductConfig};

pub struct Settings {
    pub environment: Environment,
    pub bot_token: String,
    pub config: Config,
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
            config,
        })
    }
}
