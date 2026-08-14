mod logging;
mod move_post;
mod webhook;

pub(crate) use webhook::validate_all as validate_webhooks;

pub(crate) use logging::report_error;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelType, ComponentInteraction, ComponentInteractionDataKind, Context,
    CreateActionRow, CreateAllowedMentions, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, Message, MessageId,
};
use tracing::warn;

use crate::bot::State;

const SELECT_PREFIX: &str = "support-post:";

pub async fn handle_message(ctx: &Context, message: &Message, state: &Arc<State>) -> Result<bool> {
    let Some(bot_id) = state.user_id.get().copied() else {
        return Ok(false);
    };
    if message.author.bot
        || message.guild_id != Some(state.guild_id)
        || !message.attachments.is_empty()
        || !message.sticker_items.is_empty()
        || message.poll.is_some()
        || !is_exact_mention(&message.content, bot_id.get())
    {
        return Ok(false);
    }

    let channel = message
        .channel_id
        .to_channel(&ctx.http)
        .await
        .context("failed to resolve trigger channel")?;
    let Channel::Guild(channel) = channel else {
        return Ok(false);
    };
    if !matches!(channel.kind, ChannelType::Text | ChannelType::News)
        || state.config.forum_for_channel(channel.id).is_some()
    {
        return Ok(false);
    }

    let Some(replied) = resolve_reference(ctx, message).await? else {
        return Ok(false);
    };
    if replied.author.bot {
        return Ok(false);
    }

    if !is_authorized(ctx, message, state).await? {
        let dm = CreateMessage::new().embed(
            CreateEmbed::new()
                .title("Not authorized")
                .description("You are not allowed to create support posts with this bot.")
                .color(0xED4245),
        );
        match message.author.direct_message(&ctx.http, dm).await {
            Ok(_) => {
                if let Err(error) = message.delete(&ctx.http).await {
                    warn!(message_id = %message.id, %error, "Failed to delete unauthorized trigger");
                }
            }
            Err(error) => {
                report_error(
                    ctx,
                    state,
                    format!(
                        "Could not DM unauthorized user {} after trigger {}: {error}",
                        message.author.id, message.id
                    ),
                )
                .await;
            }
        }
        return Ok(true);
    }

    let options = state
        .config
        .forum_choices()?
        .into_iter()
        .map(|(label, channel_id)| CreateSelectMenuOption::new(label, channel_id.to_string()))
        .collect();
    let select = CreateSelectMenu::new(
        format!("{SELECT_PREFIX}{}", message.id),
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Choose a product support forum");
    let prompt = message
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("Create support post")
                        .description("Choose where this conversation should be moved.")
                        .color(0x5865F2),
                )
                .components(vec![CreateActionRow::SelectMenu(select)])
                .reference_message(message)
                .allowed_mentions(CreateAllowedMentions::new().replied_user(false)),
        )
        .await
        .context("failed to send support forum selector")?;
    let http = Arc::clone(&ctx.http);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let _ = prompt.delete(&http).await;
    });

    Ok(true)
}

pub async fn handle_selection(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &Arc<State>,
) -> Result<()> {
    let Some(trigger_id) = component
        .data
        .custom_id
        .strip_prefix(SELECT_PREFIX)
        .and_then(|id| id.parse::<u64>().ok())
        .map(MessageId::new)
    else {
        return Ok(());
    };
    let trigger = component
        .channel_id
        .message(&ctx.http, trigger_id)
        .await
        .context("support post trigger no longer exists")?;
    if component.user.id != trigger.author.id {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Only the moderator who opened this menu can use it.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        return Ok(());
    };
    let Some(destination) = values
        .first()
        .and_then(|value| value.parse::<u64>().ok())
        .map(serenity::all::ChannelId::new)
    else {
        return Ok(());
    };
    if state.config.forum_for_channel(destination).is_none() {
        return Ok(());
    }

    let started = state
        .support_moves
        .lock()
        .expect("support moves lock poisoned")
        .insert(trigger.id);
    if !started {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("This support post is already being created.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    if let Err(error) = component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .title("Creating support post")
                            .description("Collecting the conversation and copying its attachments…")
                            .color(0x5865F2),
                    )
                    .components(Vec::new()),
            ),
        )
        .await
    {
        state
            .support_moves
            .lock()
            .expect("support moves lock poisoned")
            .remove(&trigger.id);
        return Err(error.into());
    }
    let state_for_cleanup = Arc::clone(state);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(600)).await;
        state_for_cleanup
            .support_moves
            .lock()
            .expect("support moves lock poisoned")
            .remove(&trigger_id);
    });

    let result = move_post::run(ctx, state, &trigger, destination).await;
    let _ = component.message.delete(&ctx.http).await;
    if let Err(error) = &result {
        report_error(
            ctx,
            state,
            format!(
                "Support post move failed for trigger {}: {error:#}",
                trigger.id
            ),
        )
        .await;
        component
            .create_followup(
                &ctx.http,
                serenity::all::CreateInteractionResponseFollowup::new()
                    .content(format!(
                        "I could not create the support post. The original messages were left untouched. Please try again.\n\n-# Details: {}",
                        truncate(&format!("{error:#}"), 1_200)
                    ))
                    .ephemeral(true),
            )
            .await?;
    }

    Ok(())
}

async fn is_authorized(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    let role_id = state.config.authorization.authorized_role_id()?;
    if let Some(member) = &message.member {
        return Ok(member.roles.contains(&role_id));
    }
    let member = state
        .guild_id
        .member(&ctx.http, message.author.id)
        .await
        .context("failed to fetch trigger author")?;
    Ok(member.roles.contains(&role_id))
}

async fn resolve_reference(ctx: &Context, message: &Message) -> Result<Option<Message>> {
    if let Some(replied) = &message.referenced_message {
        return Ok(Some((**replied).clone()));
    }
    let Some(message_id) = message
        .message_reference
        .as_ref()
        .and_then(|reference| reference.message_id)
    else {
        return Ok(None);
    };
    Ok(Some(
        message.channel_id.message(&ctx.http, message_id).await?,
    ))
}

fn is_exact_mention(content: &str, bot_id: u64) -> bool {
    let content = content.trim();
    content == format!("<@{bot_id}>") || content == format!("<@!{bot_id}>")
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}
