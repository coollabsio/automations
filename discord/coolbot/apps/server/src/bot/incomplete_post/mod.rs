mod presentation;
mod worker;

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelId, ChannelType, CommandInteraction, ComponentInteraction, Context,
    CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage,
    EditInteractionResponse, EditThread, GuildChannel, Message,
};

use crate::{
    bot::{State, post_owner},
    config::ForumConfig,
    database::incomplete_posts::{self, Task},
};

const CLOSE_DELAY_SECONDS: i64 = 12 * 60 * 60;

pub use worker::start;

pub(crate) async fn dashboard(ctx: &Context, state: &State, thread_id: ChannelId) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, state, thread_id).await? else {
        anyhow::bail!("post is not configured")
    };
    if inactive(&thread) || thread.applied_tags.contains(&forum.solved_tag_id()?) {
        anyhow::bail!("post is closed, locked, or already solved");
    }
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let owner = post_owner::resolve(ctx, &state.database, &thread, bot_id).await?;
    let close_at = unix_timestamp()? + CLOSE_DELAY_SECONDS;
    let notice = thread
        .id
        .send_message(&ctx.http, presentation::request(owner, close_at))
        .await?;
    incomplete_posts::schedule(&state.database, thread.id, owner, notice.id, close_at).await?;
    crate::database::closures::cancel(&state.database, thread.id).await?;
    crate::database::recovery::cancel(&state.database, thread.id).await?;
    Ok(())
}

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    command.defer_ephemeral(&ctx.http).await?;
    let result = command_inner(ctx, command, state).await;
    if result.is_err() {
        let _ = command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .description("An error occurred while creating the information request.")
                        .color(0xED_4245),
                ),
            )
            .await;
    }
    result
}

async fn command_inner(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, state, command.channel_id).await? else {
        return command_error(
            ctx,
            command,
            "This command can only be used inside a configured support post.",
        )
        .await;
    };
    if forum.ignores_post(thread.id) {
        return command_error(
            ctx,
            command,
            "This pinned conversation is not a support post.",
        )
        .await;
    }
    if inactive(&thread) {
        return command_error(ctx, command, "This post is already closed or locked.").await;
    }
    if thread.applied_tags.contains(&forum.solved_tag_id()?) {
        return command_error(ctx, command, "This post is already marked as solved.").await;
    }
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let owner = post_owner::resolve(ctx, &state.database, &thread, bot_id).await?;
    if command.user.id != owner && !has_authorized_role(command.member.as_deref(), state)? {
        return command_error(
            ctx,
            command,
            "You are not authorized to mark this post as incomplete.",
        )
        .await;
    }

    let close_at = unix_timestamp()? + CLOSE_DELAY_SECONDS;
    let notice = if let Some(existing) = incomplete_posts::find(&state.database, thread.id).await? {
        match thread
            .id
            .edit_message(
                &ctx.http,
                existing.notice_message_id,
                presentation::refresh(close_at),
            )
            .await
        {
            Ok(message) => message,
            Err(_) => thread
                .id
                .send_message(&ctx.http, presentation::request(owner, close_at))
                .await
                .context("failed to replace incomplete post notice")?,
        }
    } else {
        thread
            .id
            .send_message(&ctx.http, presentation::request(owner, close_at))
            .await
            .context("failed to send incomplete post notice")?
    };
    incomplete_posts::schedule(&state.database, thread.id, owner, notice.id, close_at).await?;
    crate::database::closures::cancel(&state.database, thread.id).await?;
    crate::database::recovery::cancel(&state.database, thread.id).await?;
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content("Information request sent to the post owner."),
        )
        .await?;
    Ok(())
}

pub async fn handle_message(ctx: &Context, message: &Message, state: &State) -> Result<()> {
    if message.author.bot || message.guild_id != Some(state.guild_id) {
        return Ok(());
    }
    let Some(task) = incomplete_posts::find(&state.database, message.channel_id).await? else {
        return Ok(());
    };
    if message.author.id != task.owner_id || message.id.get() == message.channel_id.get() {
        return Ok(());
    }
    incomplete_posts::cancel(&state.database, task.thread_id).await?;
    task.thread_id
        .edit_message(&ctx.http, task.notice_message_id, presentation::answered())
        .await
        .context("failed to acknowledge incomplete post response")?;
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    if !presentation::recognizes(&component.data.custom_id) {
        return Ok(());
    }
    let Some(task) = incomplete_posts::find(&state.database, component.channel_id).await? else {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("This information request is no longer active.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    if component.user.id != task.owner_id && !has_authorized_role(component.member.as_ref(), state)?
    {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("No Permission")
                                .description("You are not authorized to cancel this request.")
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
    incomplete_posts::cancel(&state.database, task.thread_id).await?;
    task.thread_id
        .edit_message(
            &ctx.http,
            task.notice_message_id,
            presentation::cancelled(component.user.id),
        )
        .await?;
    Ok(())
}

pub(crate) async fn close(ctx: &Context, state: &State, task: &Task) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, state, task.thread_id).await? else {
        incomplete_posts::cancel(&state.database, task.thread_id).await?;
        return Ok(());
    };
    if inactive(&thread) {
        incomplete_posts::cancel(&state.database, task.thread_id).await?;
        return Ok(());
    }
    let _guard = state.tag_automation_lock.lock().await;
    let tags = crate::bot::solved_workflow::solved_tags(&thread.applied_tags, forum)?;
    if task
        .thread_id
        .edit_message(&ctx.http, task.notice_message_id, presentation::closed())
        .await
        .is_err()
    {
        task.thread_id
            .send_message(&ctx.http, presentation::closed_message())
            .await
            .context("failed to send incomplete post closure notice")?;
    }
    task.thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .locked(true)
                .archived(true)
                .audit_log_reason("Automatically closed incomplete support post"),
        )
        .await
        .context("failed to close incomplete post")?;
    crate::database::closures::cancel(&state.database, task.thread_id).await?;
    crate::database::recovery::cancel(&state.database, task.thread_id).await?;
    incomplete_posts::cancel(&state.database, task.thread_id).await?;
    Ok(())
}

async fn configured_thread<'a>(
    ctx: &Context,
    state: &'a State,
    channel_id: ChannelId,
) -> Result<Option<(GuildChannel, &'a ForumConfig)>> {
    let channel = channel_id.to_channel(&ctx.http).await?;
    let Channel::Guild(thread) = channel else {
        return Ok(None);
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) {
        return Ok(None);
    }
    let Some(parent_id) = thread.parent_id else {
        return Ok(None);
    };
    Ok(state
        .config
        .forum_for_channel(parent_id)
        .map(|forum| (thread, forum)))
}

fn inactive(thread: &GuildChannel) -> bool {
    thread
        .thread_metadata
        .as_ref()
        .is_some_and(|metadata| metadata.archived || metadata.locked)
}

fn has_authorized_role(member: Option<&serenity::all::Member>, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(member.is_some_and(|member| member.roles.contains(&role)))
}

async fn command_error(
    ctx: &Context,
    command: &CommandInteraction,
    description: &str,
) -> Result<()> {
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .embed(CreateEmbed::new().description(description).color(0xED_4245)),
        )
        .await?;
    Ok(())
}

pub(crate) fn unix_timestamp() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system time is before Unix epoch")?
        .as_secs() as i64)
}
