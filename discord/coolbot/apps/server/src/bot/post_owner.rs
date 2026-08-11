use anyhow::{Context as _, Result};
use serenity::all::{Context, GuildChannel, UserId};

pub async fn resolve(ctx: &Context, thread: &GuildChannel, bot_id: UserId) -> Result<UserId> {
    let starter = thread
        .id
        .message(&ctx.http, thread.id.get())
        .await
        .context("failed to load support post starter message")?;
    if starter.author.id == bot_id {
        return starter
            .mentions
            .first()
            .map(|user| user.id)
            .context("bot-created support post does not mention its owner");
    }
    Ok(starter.author.id)
}
