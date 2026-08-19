mod copy;
mod presentation;

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelId, ChannelType, CommandInteraction, Context, CreateEmbed, CreateForumPost,
    EditInteractionResponse, EditThread, GuildChannel,
};

use crate::{
    bot::{State, post_owner},
    config::ForumConfig,
    database::{closures, incomplete_posts, post_owners, recovery, suggestions},
};

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    command.defer_ephemeral(&ctx.http).await?;
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().embed(
                CreateEmbed::new()
                    .description("Collecting the post owner’s messages…")
                    .color(0x58_65F2),
            ),
        )
        .await?;
    let result = command_inner(ctx, command, state).await;
    if result.is_err() {
        let _ = command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .description(
                            "The post could not be moved. The original post was left open.",
                        )
                        .color(0xED_4245),
                ),
            )
            .await;
    }
    result
}

async fn command_inner(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let (source_config, destination_config) = coolify_forums(state)?;
    let Some(thread) = source_thread(ctx, command.channel_id, source_config).await? else {
        return command_error(
            ctx,
            command,
            "This command can only be used inside a Coolify Support post.",
        )
        .await;
    };
    if source_config.ignores_post(thread.id) {
        return command_error(ctx, command, "This pinned conversation cannot be moved.").await;
    }
    if inactive(&thread) {
        return command_error(ctx, command, "This post is already closed or locked.").await;
    }
    if !has_authorized_role(command, state)? {
        return command_error(ctx, command, "You are not authorized to move this post.").await;
    }

    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let owner = post_owner::resolve(ctx, &state.database, &thread, bot_id).await?;
    let messages = copy::owner_messages(ctx, thread.id, owner).await?;
    if messages.is_empty() {
        anyhow::bail!("support post has no messages from its owner");
    }
    let mut payload = copy::prepare(owner, &messages).await?;
    let extra_attachments = payload
        .attachments
        .split_off(payload.attachments.len().min(10));

    let destination_forum = destination_config.channel_id()?;
    let created = destination_forum
        .create_forum_post(
            &ctx.http,
            CreateForumPost::new(
                thread.name.clone(),
                presentation::destination_starter(owner, payload.first, payload.attachments),
            ),
        )
        .await
        .context("failed to create Community Support post")?;
    let destination = created.id;
    let copied = async {
        copy::send_remainder(ctx, destination, payload.remaining, &extra_attachments).await?;
        destination
            .send_message(&ctx.http, presentation::guidance())
            .await
            .context("failed to send Community Support guidance")?;
        post_owners::remember(&state.database, destination, owner).await?;
        Result::<()>::Ok(())
    }
    .await;
    if let Err(error) = copied {
        let _ = destination.delete(&ctx.http).await;
        return Err(error).context("partial Community Support post was removed");
    }

    let destination_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, destination, destination
    );
    let notice = match thread
        .id
        .send_message(
            &ctx.http,
            presentation::source_notice(owner, &destination_url),
        )
        .await
    {
        Ok(message) => message,
        Err(error) => {
            let _ = destination.delete(&ctx.http).await;
            return Err(error).context("failed to notify the original support post");
        }
    };

    let tags = crate::bot::solved_workflow::solved_tags(&thread.applied_tags, source_config)?;
    if let Err(error) = thread
        .id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .name(moved_name(&thread.name))
                .applied_tags(tags)
                .locked(true)
                .archived(true)
                .audit_log_reason("Moved Coolify post to Community Support"),
        )
        .await
    {
        let _ = notice.delete(&ctx.http).await;
        let _ = destination.delete(&ctx.http).await;
        return Err(error).context("failed to close the original support post");
    }

    cancel_tasks(state, thread.id).await;
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().embed(
                CreateEmbed::new()
                    .title("Post Moved")
                    .description(format!(
                        "The post was moved to [Community Support]({destination_url})."
                    ))
                    .color(0x57_F287),
            ),
        )
        .await?;
    Ok(())
}

fn coolify_forums(state: &State) -> Result<(&ForumConfig, &ForumConfig)> {
    let coolify = state
        .config
        .products
        .get("coolify")
        .context("products.coolify is not configured")?;
    let source = coolify
        .forums
        .get("support")
        .context("products.coolify.forums.support is not configured")?;
    let destination = coolify
        .forums
        .get("community_support")
        .context("products.coolify.forums.community_support is not configured")?;
    Ok((source, destination))
}

async fn source_thread(
    ctx: &Context,
    channel_id: ChannelId,
    source: &ForumConfig,
) -> Result<Option<GuildChannel>> {
    let channel = channel_id.to_channel(&ctx.http).await?;
    let Channel::Guild(thread) = channel else {
        return Ok(None);
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) || thread.parent_id != Some(source.channel_id()?)
    {
        return Ok(None);
    }
    Ok(Some(thread))
}

fn inactive(thread: &GuildChannel) -> bool {
    thread
        .thread_metadata
        .as_ref()
        .is_some_and(|metadata| metadata.archived || metadata.locked)
}

fn has_authorized_role(command: &CommandInteraction, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(command
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&role)))
}

fn moved_name(original: &str) -> String {
    const PREFIX: &str = "[Moved to Community] ";
    let remaining = 100usize.saturating_sub(PREFIX.chars().count());
    format!(
        "{PREFIX}{}",
        original.chars().take(remaining).collect::<String>()
    )
}

async fn cancel_tasks(state: &State, thread_id: ChannelId) {
    let _ = closures::cancel(&state.database, thread_id).await;
    let _ = incomplete_posts::cancel(&state.database, thread_id).await;
    let _ = recovery::cancel(&state.database, thread_id).await;
    let _ = suggestions::release(&state.database, thread_id).await;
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
