use anyhow::Result;
use serenity::all::{Context, GuildChannel, Message, User};

use crate::{
    bot::State,
    database::{post_owners, support_posts},
};

pub async fn backfill_active(ctx: &Context, state: &State) -> Result<()> {
    let active = state.guild_id.get_active_threads(&ctx.http).await?;
    let mut indexed = 0;
    for thread in active.threads {
        if index_thread(state, &thread, None).await? {
            indexed += 1;
        }
    }
    if indexed > 0 {
        state.notify_post_update();
    }
    tracing::info!(indexed, "Backfilled active support posts");
    Ok(())
}

pub async fn thread_changed(state: &State, thread: &GuildChannel) -> Result<()> {
    if index_thread(state, thread, None).await? {
        state.notify_post_update();
    }
    Ok(())
}

pub async fn message(state: &State, message: &Message) -> Result<()> {
    if message.guild_id != Some(state.guild_id) || message.author.bot {
        return Ok(());
    }
    if support_posts::record_message(
        &state.database,
        message.channel_id,
        &message.author,
        message.timestamp.unix_timestamp(),
    )
    .await?
    {
        state.notify_post_update();
    }
    Ok(())
}

async fn index_thread(state: &State, thread: &GuildChannel, owner: Option<&User>) -> Result<bool> {
    let Some(parent_id) = thread.parent_id else {
        return Ok(false);
    };
    let Some((product, forum_name, forum)) = state.config.forum_identity(parent_id) else {
        return Ok(false);
    };
    if forum.ignores_post(thread.id) {
        return Ok(false);
    }
    let stored_owner = post_owners::find(&state.database, thread.id).await?;
    let owner_id = stored_owner.or(thread.owner_id).map(|id| id.get());
    let metadata = thread.thread_metadata.as_ref();
    let created_at = metadata
        .and_then(|metadata| metadata.create_timestamp)
        .map_or_else(
            || thread.id.created_at().unix_timestamp(),
            |timestamp| timestamp.unix_timestamp(),
        );
    let updated_at = thread
        .last_message_id
        .map_or(created_at, |id| id.created_at().unix_timestamp());
    let status = if thread.applied_tags.contains(&forum.solved_tag_id()?) {
        "Solved"
    } else if forum
        .developer_review_tag_id()?
        .is_some_and(|tag| thread.applied_tags.contains(&tag))
    {
        "Developer review"
    } else if thread
        .applied_tags
        .contains(&forum.tag_automation.waiting_for_reply_tag_id()?)
    {
        "Waiting for reply"
    } else if thread
        .applied_tags
        .contains(&forum.tag_automation.unanswered_tag_id()?)
    {
        "Unanswered"
    } else {
        "Open"
    };
    support_posts::upsert(
        &state.database,
        &support_posts::SupportPost {
            thread_id: thread.id,
            forum_id: parent_id,
            product,
            forum: forum_name,
            title: &thread.name,
            owner_id,
            owner,
            status,
            message_count: thread
                .total_message_sent
                .unwrap_or_else(|| u64::from(thread.message_count.unwrap_or_default())),
            created_at,
            updated_at,
            archived: metadata.is_some_and(|metadata| metadata.archived),
            locked: metadata.is_some_and(|metadata| metadata.locked),
        },
    )
    .await?;
    Ok(true)
}
