mod presentation;
mod worker;

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelId, ComponentInteraction, Context, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, EditThread, GuildChannel, GuildId, MessageId, User,
};

use crate::{
    bot::{State, post_owner},
    database::{
        post_owners,
        recovery::{self, Reason, Task},
    },
};

const RECOVERY_DELAY_SECONDS: i64 = 5 * 60;

pub use worker::start;

pub async fn starter_deleted(
    ctx: &Context,
    state: &Arc<State>,
    channel_id: ChannelId,
    deleted_message_id: MessageId,
    guild_id: Option<GuildId>,
) -> Result<()> {
    if guild_id != Some(state.guild_id) || channel_id.get() != deleted_message_id.get() {
        return Ok(());
    }
    let Some((thread, _)) = configured_thread(ctx, state, channel_id).await? else {
        return Ok(());
    };
    let Some(owner) = post_owners::find(&state.database, thread.id).await? else {
        anyhow::bail!("owner is unknown for post whose starter message was deleted");
    };
    schedule(ctx, state, &thread, owner, Reason::StarterDeleted).await
}

pub async fn owner_left(
    ctx: &Context,
    state: &Arc<State>,
    guild_id: GuildId,
    user: &User,
) -> Result<()> {
    if guild_id != state.guild_id {
        return Ok(());
    }
    for thread_id in post_owners::threads_for_owner(&state.database, user.id).await? {
        let Some((thread, _)) = configured_thread(ctx, state, thread_id).await? else {
            continue;
        };
        if thread
            .thread_metadata
            .as_ref()
            .is_some_and(|metadata| metadata.archived)
        {
            continue;
        }
        schedule(ctx, state, &thread, user.id, Reason::OwnerLeft).await?;
    }
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &Arc<State>,
) -> Result<()> {
    if !presentation::recognizes(&component.data.custom_id) {
        return Ok(());
    }
    let Some(task) = recovery::find(&state.database, component.channel_id).await? else {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("This recovery action is no longer active.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let authorized = component.user.id == task.owner_id
        || component.member.as_ref().is_some_and(|member| {
            state
                .config
                .authorization
                .authorized_role_id()
                .is_ok_and(|role| member.roles.contains(&role))
        });
    if !authorized {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("No Permission")
                                .description("You are not authorized to update this post.")
                                .color(0xED_4245),
                        )
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    component
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    if presentation::confirms(&component.data.custom_id) {
        close(ctx, state, &task).await?;
    } else {
        recovery::cancel(&state.database, task.thread_id).await?;
        task.thread_id
            .edit_message(
                &ctx.http,
                task.prompt_message_id,
                presentation::cancelled(component.user.id),
            )
            .await?;
    }
    Ok(())
}

async fn schedule(
    ctx: &Context,
    state: &State,
    thread: &GuildChannel,
    owner: serenity::all::UserId,
    reason: Reason,
) -> Result<()> {
    if recovery::find(&state.database, thread.id).await?.is_some() {
        return Ok(());
    }
    let close_at = unix_timestamp()? + RECOVERY_DELAY_SECONDS;
    let prompt = thread
        .id
        .send_message(&ctx.http, presentation::prompt(owner, reason, close_at))
        .await
        .context("failed to send post recovery prompt")?;
    recovery::schedule(
        &state.database,
        thread.id,
        owner,
        prompt.id,
        reason,
        close_at,
    )
    .await
}

async fn close(ctx: &Context, state: &State, task: &Task) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, state, task.thread_id).await? else {
        recovery::cancel(&state.database, task.thread_id).await?;
        return Ok(());
    };
    if thread
        .thread_metadata
        .as_ref()
        .is_some_and(|metadata| metadata.archived)
    {
        recovery::cancel(&state.database, task.thread_id).await?;
        return Ok(());
    }
    let _guard = state.tag_automation_lock.lock().await;
    let tags = crate::bot::solved_workflow::solved_tags(&thread.applied_tags, forum)?;
    task.thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason("Automatically recovered abandoned support post"),
        )
        .await
        .context("failed to mark recovered post as solved")?;
    task.thread_id
        .edit_message(
            &ctx.http,
            task.prompt_message_id,
            presentation::closed(task.reason),
        )
        .await
        .context("failed to update post recovery prompt")?;
    task.thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .locked(true)
                .archived(true)
                .audit_log_reason("Automatically closed abandoned support post"),
        )
        .await
        .context("failed to close recovered post")?;
    crate::database::closures::cancel(&state.database, task.thread_id).await?;
    recovery::cancel(&state.database, task.thread_id).await?;
    Ok(())
}

async fn configured_thread<'a>(
    ctx: &Context,
    state: &'a State,
    thread_id: ChannelId,
) -> Result<Option<(GuildChannel, &'a crate::config::ForumConfig)>> {
    let channel = match thread_id.to_channel(&ctx.http).await {
        Ok(channel) => channel,
        Err(serenity::Error::Http(error))
            if error.status_code() == Some(serenity::http::StatusCode::NOT_FOUND) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };
    let Channel::Guild(thread) = channel else {
        return Ok(None);
    };
    let Some(parent_id) = thread.parent_id else {
        return Ok(None);
    };
    let Some(forum) = state.config.forum_for_channel(parent_id) else {
        return Ok(None);
    };
    if forum.ignores_post(thread.id) {
        return Ok(None);
    }
    Ok(Some((thread, forum)))
}

async fn remember_active_owners(ctx: &Context, state: &State) -> Result<()> {
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let threads = ctx.http.get_guild_active_threads(state.guild_id).await?;
    for thread in threads.threads {
        let Some(parent_id) = thread.parent_id else {
            continue;
        };
        let Some(forum) = state.config.forum_for_channel(parent_id) else {
            continue;
        };
        if forum.ignores_post(thread.id) {
            continue;
        }
        if let Err(error) = post_owner::resolve(ctx, &state.database, &thread, bot_id).await {
            tracing::warn!(thread_id = %thread.id, %error, "Could not remember support post owner");
        }
    }
    Ok(())
}

pub(crate) fn unix_timestamp() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system time is before Unix epoch")?
        .as_secs() as i64)
}
