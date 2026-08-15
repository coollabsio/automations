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
    let owner = if starter.author.id == bot_id || starter.webhook_id.is_some() {
        if let Some(owner) = starter.mentions.first().map(|user| user.id) {
            owner
        } else {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            post_owners::find(pool, thread.id)
                .await?
                .context("bot-created support post owner was not recorded")?
        }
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
    let owner = if starter.author.id == bot_id || starter.webhook_id.is_some() {
        let Some(owner) = starter.mentions.first().map(|user| user.id) else {
            return Ok(());
        };
        owner
    } else {
        starter.author.id
    };
    post_owners::remember(pool, thread_id, owner).await
}

pub async fn remember(
    pool: &SqlitePool,
    thread_id: serenity::all::ChannelId,
    owner: UserId,
) -> Result<()> {
    post_owners::remember(pool, thread_id, owner).await
}
