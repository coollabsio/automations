use anyhow::{Context as _, Result};
use serenity::all::{Context, GuildChannel, Message, UserId};
use sqlx::SqlitePool;

use crate::database::post_owners;

pub async fn resolve(
    ctx: &Context,
    pool: &SqlitePool,
    thread: &GuildChannel,
    bot_id: UserId,
) -> Result<UserId> {
    if let Some(owner) = post_owners::find(pool, thread.id).await? {
        return Ok(owner);
    }
    let starter = thread
        .id
        .message(&ctx.http, thread.id.get())
        .await
        .context("failed to load support post starter message")?;
    let owner = if starter.author.id == bot_id {
        starter
            .mentions
            .first()
            .map(|user| user.id)
            .context("bot-created support post does not mention its owner")?
    } else {
        starter.author.id
    };
    post_owners::remember(pool, thread.id, owner).await?;
    Ok(owner)
}

pub async fn remember_starter(
    pool: &SqlitePool,
    thread_id: serenity::all::ChannelId,
    starter: &Message,
    bot_id: UserId,
) -> Result<()> {
    let owner = if starter.author.id == bot_id {
        starter
            .mentions
            .first()
            .map(|user| user.id)
            .context("bot-created support post does not mention its owner")?
    } else {
        starter.author.id
    };
    post_owners::remember(pool, thread_id, owner).await
}
