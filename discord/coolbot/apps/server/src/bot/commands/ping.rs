use std::{
    sync::atomic::Ordering,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use serenity::{
    all::{CommandInteraction, Context as SerenityContext},
    builder::{
        CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
        CreateInteractionResponseMessage,
    },
};

use crate::bot::State;

const DISCORD_EPOCH_MILLIS: u64 = 1_420_070_400_000;
const STATUS_PAGE_URL: &str = "https://coolbot.coolify.io/status";

pub async fn run(ctx: &SerenityContext, command: &CommandInteraction, state: &State) -> Result<()> {
    let received_at = unix_millis()?;
    let interaction_created_at = (command.id.get() >> 22) + DISCORD_EPOCH_MILLIS;
    let client_latency = received_at.saturating_sub(interaction_created_at);

    let rest_started = Instant::now();
    ctx.http
        .get_current_user()
        .await
        .context("failed to measure Discord REST latency")?;
    let rest_latency = rest_started.elapsed().as_millis();

    let gateway_latency = gateway_latency(ctx, state).await.map_or_else(
        || "Pending heartbeat".to_owned(),
        |latency| format!("{latency} ms"),
    );
    let uptime = format_duration(state.started_at.elapsed().as_secs());
    let session_age = format_duration(
        state
            .session_started_at
            .read()
            .expect("session age lock poisoned")
            .elapsed()
            .as_secs(),
    );
    let reconnects = state.reconnects.load(Ordering::Relaxed);
    let environment = state.environment.to_string();

    let embed = CreateEmbed::new()
        .title("I’m Alive!")
        .color(0x2A_B8A6)
        .field("Gateway latency", format!("`{gateway_latency}`"), true)
        .field("Discord REST latency", format!("`{rest_latency} ms`"), true)
        .field("Client latency", format!("`{client_latency} ms`"), true)
        .field("Uptime", format!("`{uptime}`"), true)
        .field("Session age", format!("`{session_age}`"), true)
        .field("Gateway reconnects", format!("`{reconnects}`"), true)
        .field("Version", format!("`v{}`", env!("CARGO_PKG_VERSION")), true)
        .field("Environment", format!("`{environment}`"), true);
    let status_button = CreateButton::new_link(STATUS_PAGE_URL).label("View status page");

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .components(vec![CreateActionRow::Buttons(vec![status_button])]),
            ),
        )
        .await
        .context("failed to send /ping response")?;
    Ok(())
}

async fn gateway_latency(ctx: &SerenityContext, state: &State) -> Option<u128> {
    let manager = state.shard_manager.get()?;
    let runners = manager.runners.lock().await;
    runners
        .get(&ctx.shard_id)
        .and_then(|runner| runner.latency)
        .map(|latency| latency.as_millis())
}

fn unix_millis() -> Result<u64> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_millis();
    u64::try_from(millis).context("current timestamp is too large")
}

fn format_duration(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = total_seconds % 86_400 / 3_600;
    let minutes = total_seconds % 3_600 / 60;
    let seconds = total_seconds % 60;

    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else {
        format!("{minutes}m {seconds}s")
    }
}
