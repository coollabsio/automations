use std::time::Instant;

use anyhow::{Context, Result};
use serenity::{
    all::{CommandInteraction, Context as SerenityContext},
    builder::{CreateInteractionResponse, CreateInteractionResponseMessage},
};

use crate::bot::State;

pub async fn run(ctx: &SerenityContext, command: &CommandInteraction, state: &State) -> Result<()> {
    let started = Instant::now();
    ctx.http
        .get_current_user()
        .await
        .context("failed to measure Discord API latency")?;
    let response_time = started.elapsed().as_millis();
    let uptime = state.started_at.elapsed().as_secs();
    let content = format!(
        "**Status:** Healthy\n**Response time:** {}ms\n**Uptime:** {}\n**Environment:** {}",
        response_time,
        format_duration(uptime),
        state.environment
    );

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
        .context("failed to respond to /ping")?;
    Ok(())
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
