use anyhow::{Context as _, Result};
use serenity::{
    all::{
        ComponentInteraction, Context, CreateEmbed, CreateInteractionResponse,
        CreateInteractionResponseMessage, MessageId,
    },
    http::{LightMethod, Request, Route},
};

use crate::{bot::State, database::verification};

const VERIFY: &str = "verification:verify";

pub async fn ensure_panel(ctx: &Context, state: &State) -> Result<()> {
    if !state.config.verification.enabled {
        return Ok(());
    }
    let channel_id = state
        .config
        .verification
        .channel_id()?
        .context("verification channel is not configured")?;
    let payload = panel_payload();
    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'verification_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|id| id.parse::<u64>().ok())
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
    let response = ctx
        .http
        .request(request)
        .await?
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    let message_id = response["id"]
        .as_str()
        .context("Discord did not return the verification message ID")?;
    sqlx::query("INSERT INTO app_metadata (key, value, updated_at) VALUES ('verification_message_id', ?, unixepoch()) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
        .bind(message_id).execute(&state.database).await?;
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    if component.data.custom_id != VERIFY {
        return Ok(());
    }
    if !state.config.verification.enabled {
        return reply(
            ctx,
            component,
            "Verification is currently disabled.",
            0xED_4245,
        )
        .await;
    }
    let role_id = state.config.verification.role_id()?;
    let member = state.guild_id.member(&ctx.http, component.user.id).await?;
    if member.roles.contains(&role_id) {
        return reply(
            ctx,
            component,
            "You are already verified and have access to the community.",
            0x57_F287,
        )
        .await;
    }
    let joined_at = member.joined_at.map(|timestamp| timestamp.unix_timestamp());
    match member.add_role(&ctx.http, role_id).await {
        Ok(()) => {
            verification::record(
                &state.database,
                component.user.id,
                component.user.display_name(),
                component.user.avatar_url().as_deref(),
                "verified",
                joined_at,
                None,
            )
            .await?;
            state.notify_verification_update();
            reply(
                ctx,
                component,
                "You’re verified! You now have access to the coolLabs community.",
                0x57_F287,
            )
            .await
        }
        Err(error) => {
            verification::record(
                &state.database,
                component.user.id,
                component.user.display_name(),
                component.user.avatar_url().as_deref(),
                "failed",
                joined_at,
                Some(&error.to_string()),
            )
            .await?;
            state.notify_verification_update();
            reply(ctx, component, "Verification could not assign your Member role. Please try again or contact a moderator.", 0xED_4245).await
        }
    }
}

fn panel_payload() -> serde_json::Value {
    serde_json::json!({
        "flags": 32768,
        "allowed_mentions": { "parse": [] },
        "components": [
            {
                "type": 17,
                "accent_color": 5793266,
                "components": [
                    { "type": 10, "content": "# Welcome to the coolLabs community!" },
                    { "type": 14, "divider": true, "spacing": 1 },
                    { "type": 10, "content": "Click **Verify** below to confirm you’re human and unlock access to the community." }
                ]
            },
            {
                "type": 1,
                "components": [
                    { "type": 2, "style": 1, "custom_id": VERIFY, "label": "Verify", "emoji": { "name": "✅" } }
                ]
            }
        ]
    })
}

async fn reply(
    ctx: &Context,
    component: &ComponentInteraction,
    description: &str,
    color: u32,
) -> Result<()> {
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .embed(CreateEmbed::new().description(description).color(color)),
            ),
        )
        .await?;
    Ok(())
}
