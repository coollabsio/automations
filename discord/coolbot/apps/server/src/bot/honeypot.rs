use anyhow::{Context as _, Result};
use serenity::{
    all::{
        ComponentInteraction, Context, CreateActionRow, CreateButton, CreateEmbed,
        CreateEmbedFooter, CreateInteractionResponse, CreateMessage, Message, MessageId,
    },
    http::{LightMethod, Request, Route},
};
use tracing::warn;

use crate::{bot::State, database::honeypot};

pub async fn handle_message(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    let config = &state.config.honeypot;
    if !config.enabled
        || message.guild_id != Some(state.guild_id)
        || message.author.bot
        || message.channel_id != config.channel_id()?
    {
        return Ok(false);
    }
    let bot_mention = state.user_id.get().is_some_and(|bot_id| {
        let content = message.content.trim();
        content == format!("<@{bot_id}>") || content == format!("<@!{bot_id}>")
    });
    if let Ok(role) = state.config.authorization.authorized_role_id() {
        if message
            .member
            .as_ref()
            .is_some_and(|member| member.roles.contains(&role))
        {
            if bot_mention {
                sync_warning(ctx, state, true).await?;
                if let Err(error) = message.delete(&ctx.http).await {
                    warn!(message_id = %message.id, %error, "Honeypot warning trigger cleanup failed");
                }
            }
            return Ok(true);
        }
    }
    let guild = state.guild_id.to_partial_guild(&ctx.http).await?;
    if guild.owner_id == message.author.id {
        return Ok(true);
    }
    let trigger = trigger_type(message);
    let action = config.action.name();
    let avatar_url = message.author.avatar_url();
    if !honeypot::claim(
        &state.database,
        message.id.get(),
        message.author.id.get(),
        message.author.display_name(),
        avatar_url.as_deref(),
        action,
        trigger,
    )
    .await?
    {
        return Ok(true);
    }

    let dm_sent = if config.dm_enabled {
        Some(
            message
                .author
                .direct_message(
                    &ctx.http,
                    CreateMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("You were removed from coolLabs community")
                                .description("The coolLabs community’s automoderation system kicked you from the server because you sent a message in the honeypot channel, even though the channel clearly said not to.")
                                .color(0xFF_2C4E)
                                .footer(CreateEmbedFooter::new(
                                    "This is an automated message. Replies are not monitored.",
                                )),
                        )
                        .components(vec![CreateActionRow::Buttons(vec![
                            CreateButton::new_link("https://coollabs.io/discord")
                                .label("Join back coolLabs community"),
                        ])]),
                )
                .await
                .is_ok(),
        )
    } else {
        None
    };

    let action_result = softban(ctx, state, message).await;
    let mut errors = Vec::new();
    if let Err(error) = &action_result {
        errors.push(format!("Softban failed: {error:#}"));
    }
    let error = (!errors.is_empty()).then(|| errors.join("; "));
    honeypot::complete(
        &state.database,
        message.id.get(),
        action_result.is_ok(),
        dm_sent,
        error.as_deref(),
    )
    .await?;
    state.notify_honeypot_update();
    if action_result.is_ok() {
        if let Err(error) = sync_warning(ctx, state, false).await {
            warn!(%error, "Failed to update honeypot warning count");
        }
    }
    if let Err(error) = action_result {
        anyhow::bail!(
            "failed to softban honeypot user {}: {error:#}",
            message.author.id
        );
    }
    Ok(true)
}

async fn softban(ctx: &Context, state: &State, message: &Message) -> Result<()> {
    let request = Request::new(
        Route::GuildBan {
            guild_id: state.guild_id,
            user_id: message.author.id,
        },
        LightMethod::Put,
    )
    .params(Some(vec![(
        "delete_message_seconds",
        (6 * 60 * 60).to_string(),
    )]));
    ctx.http.request(request).await?.error_for_status()?;
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    state.guild_id.unban(&ctx.http, message.author.id).await?;
    Ok(())
}

async fn sync_warning(ctx: &Context, state: &State, create: bool) -> Result<()> {
    if !state.config.honeypot.enabled {
        return Ok(());
    }
    let channel_id = state.config.honeypot.channel_id()?;
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM honeypot_events WHERE action_success = 1",
    )
    .fetch_one(&state.database)
    .await?;
    let payload = warning_payload(count);
    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'honeypot_warning_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|value| value.parse::<u64>().ok())
    .map(MessageId::new);
    if let Some(message_id) = stored {
        let request = Request::new(
            Route::ChannelMessage {
                channel_id,
                message_id,
            },
            LightMethod::Patch,
        )
        .body(Some(serde_json::to_vec(&payload)?));
        if ctx.http.request(request).await.is_ok() {
            channel_id.unpin(&ctx.http, message_id).await?;
            return Ok(());
        }
    }
    if !create {
        return Ok(());
    }
    let request = Request::new(Route::ChannelMessages { channel_id }, LightMethod::Post)
        .body(Some(serde_json::to_vec(&payload)?));
    let response = ctx.http.request(request).await?;
    let body = response
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    let message_id = body["id"]
        .as_str()
        .context("Discord did not return the honeypot warning message ID")?;
    sqlx::query("INSERT INTO app_metadata (key, value, updated_at) VALUES ('honeypot_warning_message_id', ?, unixepoch()) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
        .bind(message_id).execute(&state.database).await?;
    Ok(())
}

pub async fn component(ctx: &Context, component: &ComponentInteraction) -> Result<()> {
    if component.data.custom_id != "honeypot_count" {
        return Ok(());
    }
    component
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    Ok(())
}

fn warning_payload(count: i64) -> serde_json::Value {
    serde_json::json!({
        "flags": 32768,
        "allowed_mentions": { "parse": [] },
        "components": [{
            "type": 17,
            "accent_color": 16723022,
            "components": [
                { "type": 10, "content": "# STOP. DO NOT TYPE HERE." },
                { "type": 12, "items": [{ "media": { "url": "https://cdn.coollabs.io/discord/andras-images/stop.webp" } }] },
                { "type": 10, "content": "This channel exists solely to identify bots, hacked accounts, and individuals with an irresistible urge to press the big red button.\n\n- If you can read this, don't type.\n- If you type, you get banned.\n- If you're a bot, thanks for your cooperation." },
                { "type": 1, "components": [{ "type": 2, "style": 2, "custom_id": "honeypot_count", "label": format!("Kicks: {count}"), "emoji": { "name": "🍯" } }] }
            ]
        }]
    })
}

fn trigger_type(message: &Message) -> &'static str {
    if !message.attachments.is_empty() {
        "Attachment"
    } else if message.content.contains("https://") || message.content.contains("http://") {
        "Link"
    } else {
        "Text message"
    }
}
