mod environment;
mod model;

use std::{env, fs};

use anyhow::{Context, Result};

pub use environment::Environment;
pub use model::{
    ActivityType, Config, DeveloperReviewUserType, ForumConfig, PresenceConfig, PresenceStatus,
    ProductConfig, SelfRoleAccessSummaryType, SelfRoleConfig, SensitiveDetectionConfig,
};

pub struct Settings {
    pub environment: Environment,
    pub trusted_proxy_hops: usize,
    pub coolbot_token: String,
    pub modmail_token: String,
    pub config: Config,
    pub paging: PagingSecrets,
    pub dashboard_auth: DashboardAuthSecrets,
}

#[derive(Clone)]
pub struct PagingSecrets {
    pub topic: Option<String>,
    pub response_topic: Option<String>,
    pub access_token: Option<String>,
}

#[derive(Clone, Default)]
pub struct DashboardAuthSecrets {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub session_secret: Option<String>,
}

impl Settings {
    pub fn load() -> Result<Self> {
        dotenvy::dotenv().ok();

        let environment = env::var("APP_ENV")
            .context("APP_ENV is required")?
            .parse::<Environment>()?;
        let trusted_proxy_hops = env::var("TRUST_PROXY_HOPS")
            .unwrap_or_else(|_| "0".to_owned())
            .parse::<usize>()
            .context("TRUST_PROXY_HOPS must be a non-negative integer")?;
        if trusted_proxy_hops > 8 {
            anyhow::bail!("TRUST_PROXY_HOPS cannot be greater than 8");
        }
        let coolbot_token = env::var("COOLBOT_DISCORD_TOKEN")
            .context("COOLBOT_DISCORD_TOKEN is required")?
            .trim()
            .to_owned();
        let modmail_token = env::var("MODMAIL_DISCORD_TOKEN")
            .context("MODMAIL_DISCORD_TOKEN is required")?
            .trim()
            .to_owned();
        if coolbot_token.is_empty() || modmail_token.is_empty() {
            anyhow::bail!("Discord bot tokens cannot be empty");
        }

        let public_url = public_url()?;
        let path = environment.config_path();
        let contents = fs::read_to_string(path)
            .with_context(|| format!("failed to read configuration from {path}"))?;
        let mut config: Config = serde_json::from_str(&contents)
            .with_context(|| format!("failed to parse configuration from {path}"))?;
        config.dashboard_auth.redirect_uri = Some(format!("{public_url}/api/auth/callback"));
        config.validate()?;

        let dashboard_auth = DashboardAuthSecrets {
            client_id: optional_env("DISCORD_OAUTH_CLIENT_ID"),
            client_secret: optional_env("DISCORD_OAUTH_CLIENT_SECRET"),
            session_secret: optional_env("DASHBOARD_SESSION_SECRET"),
        };
        if config.dashboard_auth.enabled
            && (dashboard_auth.client_id.is_none()
                || dashboard_auth.client_secret.is_none()
                || dashboard_auth.session_secret.is_none())
        {
            anyhow::bail!(
                "DISCORD_OAUTH_CLIENT_ID, DISCORD_OAUTH_CLIENT_SECRET, and DASHBOARD_SESSION_SECRET are required when dashboard authentication is enabled"
            );
        }
        if config.dashboard_auth.enabled
            && dashboard_auth
                .session_secret
                .as_deref()
                .is_some_and(|secret| secret.len() < 32)
        {
            anyhow::bail!("DASHBOARD_SESSION_SECRET must contain at least 32 characters");
        }

        Ok(Self {
            environment,
            trusted_proxy_hops,
            coolbot_token,
            modmail_token,
            config,
            dashboard_auth,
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

fn public_url() -> Result<String> {
    let value = env::var("PUBLIC_URL")
        .context("PUBLIC_URL is required")?
        .trim()
        .trim_end_matches('/')
        .to_owned();
    let url = reqwest::Url::parse(&value).context("PUBLIC_URL must be a valid URL")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        anyhow::bail!("PUBLIC_URL must be an HTTP(S) origin without a path, query, or fragment");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn bundled_configs_parse() {
        for contents in [
            include_str!("../../config/dev.json"),
            include_str!("../../config/production.json"),
        ] {
            serde_json::from_str::<Config>(contents).expect("bundled configuration should parse");
        }
    }
}
