mod copy;
mod presentation;

use anyhow::{Context as _, Result, bail};
use serenity::all::{
    ButtonStyle, Channel, ChannelId, ChannelType, CommandInteraction, ComponentInteraction,
    Context, CreateActionRow, CreateButton, CreateEmbed, CreateForumPost,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditInteractionResponse,
    EditThread, GuildChannel, Member, ResolvedTarget, UserId,
};

use crate::{
    bot::{State, post_owner},
    config::ForumConfig,
    database::{closures, incomplete_posts, post_owners, recovery, suggestions},
};

const CONFIRM_PREFIX: &str = "move-community:confirm:";
const CANCEL_PREFIX: &str = "move-community:cancel:";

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
    let thread =
        match validate_request(ctx, command.channel_id, command.member.as_deref(), state).await {
            Ok(thread) => thread,
            Err(error) => {
                command
                    .edit_response(&ctx.http, error_response(&error.to_string()))
                    .await?;
                return Ok(());
            }
        };
    match move_post(ctx, thread, state).await {
        Ok(destination_url) => {
            command
                .edit_response(&ctx.http, success_response(&destination_url))
                .await?;
            Ok(())
        }
        Err(error) => {
            let _ = command.edit_response(&ctx.http, failure_response()).await;
            Err(error)
        }
    }
}

pub async fn context_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    let channel_id = match command.data.target() {
        Some(ResolvedTarget::Message(message)) => message.channel_id,
        _ => {
            return context_error(ctx, command, "Select a message inside the post to move.").await;
        }
    };
    let result = validate_request(ctx, channel_id, command.member.as_deref(), state).await;
    let thread = match result {
        Ok(thread) => thread,
        Err(error) => return context_error(ctx, command, &error.to_string()).await,
    };
    let actor = command.user.id;
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("Move post to Community Support?")
                            .description(format!(
                                "**{}** will be copied to Community Support. The original post will then be marked as solved, locked, and closed.",
                                thread.name
                            ))
                            .color(0x58_65F2),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![
                        CreateButton::new(format!("{CONFIRM_PREFIX}{channel_id}:{actor}"))
                            .label("Move post")
                            .style(ButtonStyle::Primary),
                        CreateButton::new(format!("{CANCEL_PREFIX}{channel_id}:{actor}"))
                            .label("Cancel")
                            .style(ButtonStyle::Secondary),
                    ])])
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let custom_id = &component.data.custom_id;
    let (action, payload) = if let Some(payload) = custom_id.strip_prefix(CONFIRM_PREFIX) {
        ("confirm", payload)
    } else if let Some(payload) = custom_id.strip_prefix(CANCEL_PREFIX) {
        ("cancel", payload)
    } else {
        return Ok(());
    };
    let (channel, actor) = payload
        .split_once(':')
        .context("move-to-community confirmation is malformed")?;
    let channel_id = ChannelId::new(channel.parse()?);
    let actor = UserId::new(actor.parse()?);
    if component.user.id != actor {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Only the moderator who opened this confirmation can use it.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    if action == "cancel" {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .description("The post was not moved.")
                                .color(0x58_65F2),
                        )
                        .components(Vec::new()),
                ),
            )
            .await?;
        return Ok(());
    }
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description("Collecting the post owner’s messages…")
                            .color(0x58_65F2),
                    )
                    .components(Vec::new()),
            ),
        )
        .await?;
    let thread = match validate_request(ctx, channel_id, component.member.as_ref(), state).await {
        Ok(thread) => thread,
        Err(error) => {
            component
                .edit_response(&ctx.http, error_response(&error.to_string()))
                .await?;
            return Ok(());
        }
    };
    match move_post(ctx, thread, state).await {
        Ok(destination_url) => {
            component
                .edit_response(&ctx.http, success_response(&destination_url))
                .await?;
            Ok(())
        }
        Err(error) => {
            let _ = component.edit_response(&ctx.http, failure_response()).await;
            Err(error)
        }
    }
}

async fn move_post(ctx: &Context, thread: GuildChannel, state: &State) -> Result<String> {
    let (source_config, destination_config) = coolify_forums(state)?;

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
    Ok(destination_url)
}

async fn validate_request(
    ctx: &Context,
    channel_id: ChannelId,
    member: Option<&Member>,
    state: &State,
) -> Result<GuildChannel> {
    if !has_authorized_role(member, state)? {
        bail!("You are not authorized to move this post.");
    }
    let (source_config, _) = coolify_forums(state)?;
    let Some(thread) = source_thread(ctx, channel_id, source_config).await? else {
        bail!("This command can only be used inside a Coolify Support post.");
    };
    if source_config.ignores_post(thread.id) {
        bail!("This pinned conversation cannot be moved.");
    }
    if inactive(&thread) {
        bail!("This post is already closed or locked.");
    }
    Ok(thread)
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

fn has_authorized_role(member: Option<&Member>, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(member.is_some_and(|member| member.roles.contains(&role)))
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

async fn context_error(
    ctx: &Context,
    command: &CommandInteraction,
    description: &str,
) -> Result<()> {
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(CreateEmbed::new().description(description).color(0xED_4245))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

fn success_response(destination_url: &str) -> EditInteractionResponse {
    EditInteractionResponse::new().embed(
        CreateEmbed::new()
            .title("Post Moved")
            .description(format!(
                "The post was moved to [Community Support]({destination_url})."
            ))
            .color(0x57_F287),
    )
}

fn failure_response() -> EditInteractionResponse {
    EditInteractionResponse::new().embed(
        CreateEmbed::new()
            .description("The post could not be moved. The original post was left open.")
            .color(0xED_4245),
    )
}

fn error_response(description: &str) -> EditInteractionResponse {
    EditInteractionResponse::new()
        .embed(CreateEmbed::new().description(description).color(0xED_4245))
}
