use anyhow::Result;
use serenity::all::{Context, CreateEmbed, CreateMessage, Message};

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
    if let Err(error) = action_result {
        anyhow::bail!(
            "failed to kick honeypot user {}: {error}",
            message.author.id
        );
    }
    Ok(true)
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
