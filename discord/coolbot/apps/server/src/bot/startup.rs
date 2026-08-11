use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serenity::{
    all::Context,
    builder::{CreateEmbed, CreateMessage},
};

use crate::bot::State;

pub async fn send(ctx: &Context, state: &State) -> Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_secs();
    let embed = CreateEmbed::new()
        .title("Coolbot connected")
        .color(0x2A_B8A6)
        .field("Environment", format!("`{}`", state.environment), true)
        .field("Version", format!("`v{}`", env!("CARGO_PKG_VERSION")), true)
        .field("Started", format!("<t:{timestamp}:R>"), true);

    state
        .config
        .logging
        .startup_thread_id()?
        .send_message(&ctx.http, CreateMessage::new().embed(embed))
        .await
        .context("failed to send startup log")?;
    Ok(())
}
