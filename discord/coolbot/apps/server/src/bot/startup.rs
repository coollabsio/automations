use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serenity::{
    all::{Context, Ready},
    builder::{CreateEmbed, CreateMessage},
};

use crate::bot::State;

pub async fn send(ctx: &Context, ready: &Ready, state: &State) -> Result<()> {
    let guild = state
        .guild_id
        .to_partial_guild(&ctx.http)
        .await
        .context("failed to load configured guild")?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_secs();
    let embed = CreateEmbed::new()
        .title("Coolbot connected")
        .description(format!(
            "**Bot:** {}\n**Guild:** {}\n**Environment:** {}\n**Version:** {}\n**Started:** <t:{timestamp}:R>",
            ready.user.name,
            guild.name,
            state.environment,
            env!("CARGO_PKG_VERSION")
        ))
        .color(0x6B_AA45);

    state
        .config
        .logging
        .startup_thread_id()?
        .send_message(&ctx.http, CreateMessage::new().embed(embed))
        .await
        .context("failed to send startup log")?;
    Ok(())
}
