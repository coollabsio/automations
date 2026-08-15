mod keywords;
mod presentation;

use std::sync::Arc;

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelType, CommandInteraction, Context, CreateEmbed, EditInteractionResponse,
    GetMessages, GuildChannel, Message,
};

use crate::{
    bot::{State, post_owner},
    config::ForumConfig,
    database::suggestions,
};

const SUGGESTION_COOLDOWN_SECONDS: i64 = 15 * 60;

pub(crate) async fn dashboard(
    ctx: &Context,
    state: &State,
    thread_id: serenity::all::ChannelId,
) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, thread_id, state).await? else {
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
    let recent = thread
        .id
        .messages(&ctx.http, GetMessages::new().limit(5))
        .await?;
    let owner_message = recent.iter().find(|message| message.author.id == owner);
    thread
        .id
        .send_message(&ctx.http, presentation::message(owner, owner_message))
        .await?;
    suggestions::record(&state.database, thread.id).await?;
    Ok(())
}

pub async fn handle_message(ctx: &Context, message: &Message, state: &Arc<State>) -> Result<()> {
    if message.author.bot
        || message.guild_id != Some(state.guild_id)
        || message.content.trim().is_empty()
    {
        return Ok(());
    }
    let suggests_success = keywords::suggests_success(&message.content);
    let suggests_failure = keywords::suggests_failure(&message.content);
    if !suggests_success && !suggests_failure {
        return Ok(());
    }

    let Some((thread, forum)) = configured_thread(ctx, message.channel_id, state).await? else {
        return Ok(());
    };
    if message.id.get() == thread.id.get() || forum.ignores_post(thread.id) {
        return Ok(());
    }
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let Some(owner) = post_owner::try_resolve(ctx, &state.database, &thread, bot_id).await? else {
        return Ok(());
    };
    if message.author.id != owner {
        return Ok(());
    }
    if suggests_failure {
        suggestions::release(&state.database, thread.id).await?;
        return Ok(());
    }
    if inactive(&thread)
        || thread.applied_tags.contains(&forum.solved_tag_id()?)
        || !suggestions::claim(&state.database, thread.id, SUGGESTION_COOLDOWN_SECONDS).await?
    {
        return Ok(());
    }

    if let Err(error) = thread
        .id
        .send_message(&ctx.http, presentation::message(owner, Some(message)))
        .await
    {
        let _ = suggestions::release(&state.database, thread.id).await;
        return Err(error).context("failed to send automatic solved suggestion");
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
                        .description("An error occurred while sending the suggestion.")
                        .color(0xED4245),
                ),
            )
            .await;
    }
    result
}

async fn command_inner(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let Some((thread, forum)) = configured_thread(ctx, command.channel_id, state).await? else {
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
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !command
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        return command_error(ctx, command, "You are not authorized to use this command.").await;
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
    let recent = thread
        .id
        .messages(&ctx.http, GetMessages::new().limit(5))
        .await
        .context("failed to load recent support post messages")?;
    let owner_message = recent.iter().find(|message| message.author.id == owner);
    thread
        .id
        .send_message(&ctx.http, presentation::message(owner, owner_message))
        .await
        .context("failed to send solved suggestion")?;
    suggestions::record(&state.database, thread.id).await?;
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content("Suggestion sent to the post owner."),
        )
        .await?;
    Ok(())
}

async fn configured_thread<'a>(
    ctx: &Context,
    channel_id: serenity::all::ChannelId,
    state: &'a State,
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
