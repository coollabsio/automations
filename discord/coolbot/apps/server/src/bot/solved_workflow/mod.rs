mod close_worker;
mod presentation;

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelType, CommandInteraction, ComponentInteraction, Context, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    EditInteractionResponse, EditMessage, EditThread, ForumTagId, GuildChannel, UserId,
};

use crate::{
    bot::{State, post_owner},
    config::ForumConfig,
    database::closures,
};

const CLOSE_DELAY_SECONDS: i64 = 60 * 60;

pub use close_worker::start as start_closure_worker;
pub(crate) use presentation::solved_components as solved_button_components;

pub(crate) async fn dashboard(
    ctx: &Context,
    state: &State,
    thread_id: serenity::all::ChannelId,
) -> Result<()> {
    let (thread, forum) = configured_thread(ctx, thread_id, state).await?;
    if thread.applied_tags.contains(&forum.solved_tag_id()?) {
        anyhow::bail!("this post is already marked as solved");
    }
    let close_at = mark_solved(ctx, state, &thread, forum).await?;
    let actor = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    if let Err(error) = thread
        .id
        .send_message(&ctx.http, presentation::solved_message(actor, close_at))
        .await
    {
        let _ = restore_tags(ctx, state, &thread, thread.applied_tags.clone()).await;
        return Err(error).context("failed to send solved post message");
    }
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
                        .description("An error occurred while updating this post.")
                        .color(0xED4245),
                ),
            )
            .await;
    }
    result
}

async fn command_inner(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let (thread, forum) = configured_thread(ctx, command.channel_id, state).await?;
    if forum.ignores_post(thread.id) {
        return command_error(
            ctx,
            command,
            "This pinned conversation is not a support post.",
        )
        .await;
    }
    if !authorized(
        ctx,
        state,
        &thread,
        command.user.id,
        command.member.as_deref(),
    )
    .await?
    {
        return command_error(ctx, command, "You are not authorized to update this post.").await;
    }
    let solved = forum.solved_tag_id()?;
    if thread.applied_tags.contains(&solved) {
        return command_error(ctx, command, "This post is already marked as solved.").await;
    }

    let close_at = mark_solved(ctx, state, &thread, forum).await?;
    if let Err(error) = thread
        .id
        .send_message(
            &ctx.http,
            presentation::solved_message(command.user.id, close_at),
        )
        .await
    {
        let _ = restore_tags(ctx, state, &thread, thread.applied_tags.clone()).await;
        return Err(error).context("failed to send solved post message");
    }
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content("The post was marked as solved."),
        )
        .await?;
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
    let (thread, forum) = configured_thread(ctx, component.channel_id, state).await?;
    if forum.ignores_post(thread.id)
        || !authorized(
            ctx,
            state,
            &thread,
            component.user.id,
            component.member.as_ref(),
        )
        .await?
    {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("No Permission")
                                .description("You are not authorized to update this post.")
                                .color(0xED4245),
                        )
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    let is_solved = thread.applied_tags.contains(&forum.solved_tag_id()?);
    let requests_solved = presentation::requests_solved(&component.data.custom_id);
    if (requests_solved && is_solved) || (!requests_solved && !is_solved) {
        let message = if is_solved {
            "This post is already marked as solved."
        } else {
            "This post is already marked as not solved."
        };
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(message)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    component
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    let result: Result<()> = async {
        let edit = if requests_solved {
            let close_at = mark_solved(ctx, state, &thread, forum).await?;
            EditMessage::new()
                .embed(presentation::solved_embed(component.user.id, close_at))
                .components(presentation::not_solved_components())
        } else {
            mark_not_solved(ctx, state, &thread, forum).await?;
            EditMessage::new()
                .embed(presentation::not_solved_embed(component.user.id))
                .components(presentation::solved_components())
        };
        component
            .channel_id
            .edit_message(&ctx.http, component.message.id, edit)
            .await
            .context("failed to update solved workflow message")?;
        Ok(())
    }
    .await;
    if let Err(error) = result {
        component
            .create_followup(
                &ctx.http,
                CreateInteractionResponseFollowup::new()
                    .content("The workflow did not finish cleanly. Check the post tags before trying again.")
                    .ephemeral(true),
            )
            .await?;
        return Err(error);
    }
    Ok(())
}

async fn mark_solved(
    ctx: &Context,
    state: &State,
    thread: &GuildChannel,
    forum: &ForumConfig,
) -> Result<i64> {
    let _guard = state.tag_automation_lock.lock().await;
    let close_at = unix_timestamp()? + CLOSE_DELAY_SECONDS;
    let tags = solved_tags(&thread.applied_tags, forum)?;
    closures::schedule(&state.database, thread.id, close_at).await?;
    if let Err(error) = thread
        .id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason("Marked support post as solved"),
        )
        .await
    {
        let _ = closures::cancel(&state.database, thread.id).await;
        return Err(error).context("failed to apply solved post tags");
    }
    crate::database::developer_reviews::resolve_thread(&state.database, thread.id).await?;
    Ok(close_at)
}

async fn mark_not_solved(
    ctx: &Context,
    state: &State,
    thread: &GuildChannel,
    forum: &ForumConfig,
) -> Result<()> {
    let _guard = state.tag_automation_lock.lock().await;
    let tags = not_solved_tags(&thread.applied_tags, forum)?;
    thread
        .id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason("Marked support post as not solved"),
        )
        .await
        .context("failed to apply not-solved post tags")?;
    closures::cancel(&state.database, thread.id).await?;
    crate::database::suggestions::release(&state.database, thread.id).await?;
    Ok(())
}

async fn restore_tags(
    ctx: &Context,
    state: &State,
    thread: &GuildChannel,
    tags: Vec<ForumTagId>,
) -> Result<()> {
    let _guard = state.tag_automation_lock.lock().await;
    thread
        .id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason("Rolled back incomplete solved workflow"),
        )
        .await?;
    closures::cancel(&state.database, thread.id).await?;
    Ok(())
}

pub(crate) fn solved_tags(existing: &[ForumTagId], forum: &ForumConfig) -> Result<Vec<ForumTagId>> {
    let removable = forum.remove_when_solved_tag_ids()?;
    let solved = forum.solved_tag_id()?;
    let mut tags: Vec<_> = existing
        .iter()
        .copied()
        .filter(|tag| !removable.contains(tag) && *tag != solved)
        .collect();
    tags.push(solved);
    Ok(tags)
}

fn not_solved_tags(existing: &[ForumTagId], forum: &ForumConfig) -> Result<Vec<ForumTagId>> {
    let removable = forum.remove_when_solved_tag_ids()?;
    let solved = forum.solved_tag_id()?;
    let not_solved = forum.tag_automation.not_solved_tag_id()?;
    let mut tags: Vec<_> = existing
        .iter()
        .copied()
        .filter(|tag| !removable.contains(tag) && *tag != solved)
        .collect();
    tags.push(not_solved);
    Ok(tags)
}

async fn configured_thread<'a>(
    ctx: &Context,
    channel_id: serenity::all::ChannelId,
    state: &'a State,
) -> Result<(GuildChannel, &'a ForumConfig)> {
    let channel = channel_id.to_channel(&ctx.http).await?;
    let Channel::Guild(thread) = channel else {
        anyhow::bail!("command is not inside a support post");
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) {
        anyhow::bail!("command is not inside a support post");
    }
    let parent_id = thread
        .parent_id
        .context("support post has no parent forum")?;
    let forum = state
        .config
        .forum_for_channel(parent_id)
        .context("post does not belong to a configured forum")?;
    Ok((thread, forum))
}

async fn authorized(
    ctx: &Context,
    state: &State,
    thread: &GuildChannel,
    user_id: UserId,
    member: Option<&serenity::all::Member>,
) -> Result<bool> {
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    if post_owner::resolve(ctx, &state.database, thread, bot_id).await? == user_id {
        return Ok(true);
    }
    let role_id = state.config.authorization.authorized_role_id()?;
    Ok(member.is_some_and(|member| member.roles.contains(&role_id)))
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
                .embed(CreateEmbed::new().description(description).color(0xED4245)),
        )
        .await?;
    Ok(())
}

fn unix_timestamp() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system time is before Unix epoch")?
        .as_secs() as i64)
}
