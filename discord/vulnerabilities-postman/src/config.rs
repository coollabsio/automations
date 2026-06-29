use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
};

use crate::policy::RelevancePolicyFile;

#[derive(Debug, Clone)]
pub struct Config {
    pub discord_token: Option<String>,
    pub guild_id: Option<String>,
    pub internal_review_channel_id: Option<String>,
    pub advisories_channel_id: Option<String>,
    pub advisories_role_id: Option<String>,
    pub nvd_api_key: Option<String>,
    pub github_token: Option<String>,
    pub environment: Environment,
    pub database_path: PathBuf,
    pub log_level: String,
    pub polling: PollingConfig,
    pub scoring: ScoringConfig,
    pub ml: MlConfig,
    pub discord: DiscordConfig,
    pub interest: InterestConfig,
    pub incident_feeds: Vec<IncidentFeedConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Dev,
    Prod,
}

impl Environment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Prod => "prod",
        }
    }

    fn database_path(self) -> PathBuf {
        match self {
            Self::Dev => PathBuf::from("./vulnbot.sqlite3"),
            Self::Prod => PathBuf::from("/data/vulnbot.sqlite3"),
        }
    }
}

impl std::str::FromStr for Environment {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "dev" => Ok(Self::Dev),
            "prod" => Ok(Self::Prod),
            other => anyhow::bail!("ENVIRONMENT must be dev or prod, got {other}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PollingConfig {
    pub cisa_kev_minutes: u64,
    pub nvd_minutes: u64,
    pub github_advisories_minutes: u64,
    pub osv_minutes: u64,
    pub startup_nvd_lookback_hours: u64,
    pub scheduled_nvd_lookback_hours: u64,
}

#[derive(Debug, Clone)]
pub struct ScoringConfig {
    pub main_post_threshold: f32,
    pub review_post_threshold: f32,
    pub min_labels_before_ml_weight: usize,
    pub rule_weight_after_warmup: f32,
    pub ml_weight_after_warmup: f32,
}

#[derive(Debug, Clone)]
pub struct MlConfig {
    pub n_features: usize,
    pub learning_rate: f32,
    pub l2: f32,
    pub daily_retrain: bool,
}

#[derive(Debug, Clone)]
pub struct DiscordConfig {
    pub disable_mentions: bool,
}

#[derive(Debug, Clone, Default)]
pub struct InterestConfig {
    pub vendors: Vec<String>,
    pub coding_watchlist: Vec<String>,
    pub major_surfaces: Vec<String>,
    pub keywords_positive: Vec<String>,
    pub keywords_negative: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct IncidentFeedConfig {
    pub name: String,
    pub url: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        Self::from_lookup(|key| env::var(key).ok(), env::current_dir().ok().as_deref())
    }

    pub fn from_dotenv_path(path: &Path) -> anyhow::Result<Self> {
        let values = dotenvy::from_path_iter(path)?
            .collect::<Result<HashMap<String, String>, dotenvy::Error>>()?;
        Self::from_lookup(|key| values.get(key).cloned(), path.parent())
    }

    fn from_lookup(
        mut lookup: impl FnMut(&str) -> Option<String>,
        policy_base_dir: Option<&Path>,
    ) -> anyhow::Result<Self> {
        let mut cfg = Self::default_for_test();
        cfg.discord_token = lookup("DISCORD_TOKEN");
        cfg.guild_id = lookup("DISCORD_GUILD_ID");
        cfg.internal_review_channel_id = lookup("DISCORD_INTERNAL_REVIEW_CHANNEL_ID");
        cfg.advisories_channel_id = lookup("DISCORD_ADVISORIES_CHANNEL_ID");
        cfg.advisories_role_id = lookup("DISCORD_ADVISORIES_ROLE_ID");
        cfg.nvd_api_key = lookup("NVD_API_KEY");
        cfg.github_token = lookup("GITHUB_TOKEN");
        cfg.environment = lookup("ENVIRONMENT").as_deref().unwrap_or("dev").parse()?;
        cfg.database_path = cfg.environment.database_path();
        cfg.log_level = lookup("LOG_LEVEL").unwrap_or_else(|| "info".to_string());
        cfg.apply_relevance_policy(RelevancePolicyFile::from_default_path(policy_base_dir)?);
        Ok(cfg)
    }

    pub fn default_for_test() -> Self {
        Self {
            discord_token: None,
            guild_id: None,
            internal_review_channel_id: None,
            advisories_channel_id: None,
            advisories_role_id: None,
            nvd_api_key: None,
            github_token: None,
            environment: Environment::Dev,
            database_path: PathBuf::from(":memory:"),
            log_level: "info".to_string(),
            polling: PollingConfig {
                cisa_kev_minutes: 60,
                nvd_minutes: 60,
                github_advisories_minutes: 60,
                osv_minutes: 120,
                startup_nvd_lookback_hours: 24,
                scheduled_nvd_lookback_hours: 2,
            },
            scoring: ScoringConfig {
                main_post_threshold: 0.80,
                review_post_threshold: 0.45,
                min_labels_before_ml_weight: 100,
                rule_weight_after_warmup: 0.35,
                ml_weight_after_warmup: 0.65,
            },
            ml: MlConfig {
                n_features: 16_384,
                learning_rate: 0.03,
                l2: 0.00001,
                daily_retrain: true,
            },
            discord: DiscordConfig {
                disable_mentions: true,
            },
            interest: InterestConfig::default(),
            incident_feeds: Vec::new(),
        }
        .with_default_relevance_policy()
    }

    fn with_default_relevance_policy(mut self) -> Self {
        self.apply_relevance_policy(RelevancePolicyFile::default_policy());
        self
    }

    fn apply_relevance_policy(&mut self, policy: RelevancePolicyFile) {
        let major_surfaces = policy.major_surface_terms();
        self.interest = InterestConfig {
            vendors: policy.interest_vendors,
            coding_watchlist: policy.coding_watchlist,
            major_surfaces,
            keywords_positive: policy.keywords_positive,
            keywords_negative: policy.keywords_negative,
        };
        self.incident_feeds = policy
            .incident_feeds
            .into_iter()
            .map(|feed| IncidentFeedConfig {
                name: feed.name,
                url: feed.url,
            })
            .collect();
    }
}
