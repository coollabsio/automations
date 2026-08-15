use anyhow::{Context as _, Result};
use serenity::{
    all::{Context, CreateEmbed, CreateMessage, Message, MessageId},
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
    if let Ok(role) = state.config.authorization.authorized_role_id() {
        if message
            .member
            .as_ref()
            .is_some_and(|member| member.roles.contains(&role))
        {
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

    let delete_error = message
        .delete(&ctx.http)
        .await
        .err()
        .map(|error| format!("Message deletion failed: {error}"));
    let dm_sent = if config.dm_enabled {
        Some(message.author.direct_message(&ctx.http, CreateMessage::new().embed(
            CreateEmbed::new()
                .title("Honeypot triggered")
                .description("You were removed from the Coolify Discord server after sending a message in a honeypot channel. This may indicate that your Discord account or session has been compromised. Secure your account, revoke unknown sessions, scan your device, and only rejoin after confirming the account is safe.")
                .color(0xF0_B232),
        )).await.is_ok())
    } else {
        None
    };

    let action_result = state
        .guild_id
        .kick_with_reason(
            &ctx.http,
            message.author.id,
            "Triggered the configured honeypot channel",
        )
        .await;
    let mut errors = Vec::new();
    if let Some(error) = delete_error {
        errors.push(error);
    }
    if let Err(error) = &action_result {
        errors.push(format!("Kick failed: {error}"));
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
        if let Err(error) = ensure_warning(ctx, state).await {
            warn!(%error, "Failed to update honeypot warning count");
        }
    }
    if let Err(error) = action_result {
        anyhow::bail!(
            "failed to kick honeypot user {}: {error}",
            message.author.id
        );
    }
    Ok(true)
}

pub async fn ensure_warning(ctx: &Context, state: &State) -> Result<()> {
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
            return Ok(());
        }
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
    channel_id
        .pin(&ctx.http, MessageId::new(message_id.parse()?))
        .await?;
    Ok(())
}

fn warning_payload(count: i64) -> serde_json::Value {
    serde_json::json!({
        "flags": 32768,
        "allowed_mentions": { "parse": [] },
        "components": [{
            "type": 17,
            "accent_color": 15773746,
            "components": [
                { "type": 9, "components": [{ "type": 10, "content": "# DO NOT SEND MESSAGES IN THIS CHANNEL" }], "accessory": { "type": 11, "media": { "url": "https://honeypot.riskymh.dev/honeypot.png" }, "description": "Honey pot" } },
                { "type": 14, "divider": true, "spacing": 1 },
                { "type": 10, "content": "This channel is used to catch compromised accounts and spam bots. **Any message sent here will result in automatic removal.**" },
                { "type": 1, "components": [{ "type": 2, "style": 2, "custom_id": "honeypot_count", "label": format!("Bans: {count}"), "emoji": { "name": "🍯" }, "disabled": true }] }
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
