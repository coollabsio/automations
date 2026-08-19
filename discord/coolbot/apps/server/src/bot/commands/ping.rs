use std::{sync::atomic::Ordering, time::Instant};

use anyhow::{Context, Result};
use serenity::{
    all::{CommandInteraction, Context as SerenityContext},
    builder::{CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage},
};

use crate::bot::State;

pub async fn run(ctx: &SerenityContext, command: &CommandInteraction, state: &State) -> Result<()> {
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
        .description(format!(
            "- Gateway latency: `{gateway_latency}`\n- Discord REST latency: `{rest_latency} ms`\n- Uptime: `{uptime}`\n- Session age: `{session_age}`\n- Gateway reconnects: `{reconnects}`\n- Version: `v{}`\n- Environment: `{environment}`",
            env!("CARGO_PKG_VERSION")
        ));
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(embed),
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
