mod commands;
mod events;
mod presence;
mod startup;

use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use anyhow::{Context, Result};
use serenity::{
    Client,
    all::{GatewayIntents, GuildId},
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
    http_client: reqwest::Client,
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
        http_client: reqwest::Client::new(),
    });
    let handler = Handler {
        state: Arc::clone(&state),
    };
    let mut client = Client::builder(&settings.bot_token, GatewayIntents::GUILDS)
        .event_handler(handler)
        .await
        .context("failed to create Discord client")?;

    info!(guild_id = %state.guild_id, "Starting Discord gateway client");
    client
        .start()
        .await
        .context("Discord gateway client stopped unexpectedly")
}
