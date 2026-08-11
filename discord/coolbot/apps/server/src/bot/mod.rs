mod commands;
mod events;
mod presence;
mod startup;
mod support_post;

use std::{
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU64},
    },
    time::Instant,
};

use anyhow::{Context, Result};
use serenity::{
    Client,
    all::{GatewayIntents, GuildId, UserId},
    gateway::ShardManager,
};
use tracing::info;

use crate::config::{Config, Environment, Settings};

pub struct State {
    config: Config,
    environment: Environment,
    guild_id: GuildId,
    initialized: AtomicBool,
    presence_reconciler_started: AtomicBool,
    started_at: Instant,
    reconnects: AtomicU64,
    shard_manager: OnceLock<Arc<ShardManager>>,
    session_started_at: RwLock<Instant>,
    user_id: OnceLock<UserId>,
}

pub struct Handler {
    state: Arc<State>,
}

pub async fn run(settings: Settings) -> Result<()> {
    let state = Arc::new(State {
        guild_id: settings.config.discord.guild_id()?,
        config: settings.config,
        environment: settings.environment,
        initialized: AtomicBool::new(false),
        presence_reconciler_started: AtomicBool::new(false),
        started_at: Instant::now(),
        reconnects: AtomicU64::new(0),
        shard_manager: OnceLock::new(),
        session_started_at: RwLock::new(Instant::now()),
        user_id: OnceLock::new(),
    });
    let handler = Handler {
        state: Arc::clone(&state),
    };
    let intents =
        GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
    let mut client = Client::builder(&settings.bot_token, intents)
        .event_handler(handler)
        .await
        .context("failed to create Discord client")?;
    state
        .shard_manager
        .set(Arc::clone(&client.shard_manager))
        .map_err(|_| anyhow::anyhow!("Discord shard manager was already initialized"))?;

    info!(guild_id = %state.guild_id, "Starting Discord gateway client");
    client
        .start()
        .await
        .context("Discord gateway client stopped unexpectedly")
}
