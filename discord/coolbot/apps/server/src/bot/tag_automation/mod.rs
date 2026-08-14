use std::sync::Arc;

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelType, Context, CreateMessage, EditThread, ForumTagId, GuildChannel, Message,
    UserId,
};

use crate::{
    bot::{State, post_owner, support_note},
    config::ForumConfig,
};

pub async fn handle_message(ctx: &Context, message: &Message, state: &Arc<State>) -> Result<bool> {
    if message.guild_id != Some(state.guild_id) {
        return Ok(false);
    }
    let Some(bot_id) = state.user_id.get().copied() else {
        return Ok(false);
    };

    let _guard = state.tag_automation_lock.lock().await;
    let channel = message
        .channel_id
        .to_channel(&ctx.http)
        .await
        .context("failed to resolve support post channel")?;
    let Channel::Guild(thread) = channel else {
        return Ok(false);
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) {
        return Ok(false);
    }
    let Some(parent_id) = thread.parent_id else {
        return Ok(false);
    };
    let Some(forum) = state.config.forum_for_channel(parent_id) else {
        return Ok(false);
    };
    if forum.ignores_post(thread.id) {
        return Ok(false);
    }

    if message.id.get() == thread.id.get() {
        initialize_post(ctx, state, message, &thread, forum, bot_id).await?;
    } else if !message.author.bot {
        update_reply_tags(ctx, state, message, &thread, forum, bot_id).await?;
    }

    Ok(message.id.get() == thread.id.get() || !message.author.bot)
}

async fn initialize_post(
    ctx: &Context,
    state: &State,
    starter: &Message,
    thread: &GuildChannel,
    forum: &ForumConfig,
    bot_id: UserId,
) -> Result<()> {
    post_owner::remember_starter(&state.database, thread.id, starter, bot_id).await?;
    let solved = forum.solved_tag_id()?;
    if !thread.applied_tags.contains(&solved) {
        let automation = &forum.tag_automation;
        let unanswered = automation.unanswered_tag_id()?;
        let mut tags = without(
            &thread.applied_tags,
            &[
                automation.not_solved_tag_id()?,
                automation.waiting_for_reply_tag_id()?,
            ],
        );
        push_unique(&mut tags, unanswered);
        apply_tags(ctx, thread.id, tags, "Initialized support post tags").await?;
    }

    if starter.author.id != bot_id {
        thread
            .id
            .send_message(&ctx.http, CreateMessage::new().embed(support_note::embed()))
            .await
            .context("failed to send support post note")?;
    }

    Ok(())
}

async fn update_reply_tags(
    ctx: &Context,
    state: &State,
    message: &Message,
    thread: &GuildChannel,
    forum: &ForumConfig,
    bot_id: UserId,
) -> Result<()> {
    let solved = forum.solved_tag_id()?;
    if thread.applied_tags.contains(&solved) {
        return Ok(());
    }

    let owner = post_owner::resolve(ctx, &state.database, thread, bot_id).await?;
    let automation = &forum.tag_automation;
    let unanswered = automation.unanswered_tag_id()?;
    let not_solved = automation.not_solved_tag_id()?;
    let waiting = automation.waiting_for_reply_tag_id()?;
    let mut tags = thread.applied_tags.clone();

    if message.author.id == owner {
        if !tags.contains(&unanswered) {
            push_unique(&mut tags, waiting);
        }
    } else {
        let was_unanswered = tags.contains(&unanswered);
        tags.retain(|tag| *tag != unanswered && *tag != waiting);
        if was_unanswered {
            push_unique(&mut tags, not_solved);
        }
    }

    if tags != thread.applied_tags {
        apply_tags(
            ctx,
            thread.id,
            tags,
            "Updated support post conversation tags",
        )
        .await?;
    }
    Ok(())
}

async fn apply_tags(
    ctx: &Context,
    thread_id: serenity::all::ChannelId,
    tags: Vec<ForumTagId>,
    reason: &'static str,
) -> Result<()> {
    thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason(reason),
        )
        .await
        .context("failed to update support post tags")?;
    Ok(())
}

fn without(tags: &[ForumTagId], removed: &[ForumTagId]) -> Vec<ForumTagId> {
    tags.iter()
        .copied()
        .filter(|tag| !removed.contains(tag))
        .collect()
}

fn push_unique(tags: &mut Vec<ForumTagId>, tag: ForumTagId) {
    if !tags.contains(&tag) {
        tags.push(tag);
    }
}
