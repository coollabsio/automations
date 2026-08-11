use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serenity::all::{ChannelId, GuildId, OnlineStatus};

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub discord: DiscordConfig,
    pub presence: PresenceConfig,
    pub logging: LoggingConfig,
    pub commands: CommandConfig,
    pub database: DatabaseConfig,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiscordConfig {
    guild_id: String,
}

impl DiscordConfig {
    pub fn guild_id(&self) -> Result<GuildId> {
        parse_id(&self.guild_id, "discord.guild_id").map(GuildId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct PresenceConfig {
    pub status: PresenceStatus,
    pub activity: ActivityConfig,
    pub reconcile_minutes: u64,
}

impl PresenceConfig {
    pub fn online_status(&self) -> OnlineStatus {
        match self.status {
            PresenceStatus::Online => OnlineStatus::Online,
            PresenceStatus::Idle => OnlineStatus::Idle,
            PresenceStatus::DoNotDisturb => OnlineStatus::DoNotDisturb,
            PresenceStatus::Invisible => OnlineStatus::Invisible,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceStatus {
    Online,
    Idle,
    DoNotDisturb,
    Invisible,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ActivityConfig {
    #[serde(rename = "type")]
    pub kind: ActivityType,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Playing,
    Watching,
    Listening,
    Competing,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LoggingConfig {
    startup_thread_id: String,
}

impl LoggingConfig {
    pub fn startup_thread_id(&self) -> Result<ChannelId> {
        parse_id(&self.startup_thread_id, "logging.startup_thread_id").map(ChannelId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommandConfig {
    pub sync: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DatabaseConfig {
    pub path: PathBuf,
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        self.discord.guild_id()?;
        self.logging.startup_thread_id()?;

        if self.presence.activity.text.trim().is_empty() {
            bail!("presence.activity.text cannot be empty");
        }
        if self.presence.reconcile_minutes == 0 {
            bail!("presence.reconcile_minutes must be greater than zero");
        }

        Ok(())
    }
}

fn parse_id(value: &str, field: &str) -> Result<u64> {
    let id = value
        .parse::<u64>()
        .with_context(|| format!("{field} must be a Discord snowflake string"))?;
    if id == 0 {
        bail!("{field} cannot be zero");
    }
    Ok(id)
}
