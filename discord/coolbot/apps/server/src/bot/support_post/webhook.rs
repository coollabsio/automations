use anyhow::{Context as _, Result};
use serenity::all::{ChannelId, Context, CreateWebhook, Webhook};

use crate::bot::State;

const NAME: &str = "Coolbot Post Relay";

pub async fn resolve(ctx: &Context, state: &State, channel_id: ChannelId) -> Result<Webhook> {
    let _guard = state.webhook_lock.lock().await;
    let bot_id = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let webhooks = channel_id
        .webhooks(&ctx.http)
        .await
        .with_context(|| format!("cannot manage webhooks in forum {channel_id}"))?;
    if let Some(webhook) = webhooks.into_iter().find(|webhook| {
        webhook.name.as_deref() == Some(NAME)
            && webhook.user.as_ref().is_some_and(|user| user.id == bot_id)
            && webhook.token.is_some()
    }) {
        return Ok(webhook);
    }
    channel_id
        .create_webhook(
            &ctx,
            CreateWebhook::new(NAME).audit_log_reason("Reusable support post relay"),
        )
        .await
        .with_context(|| format!("cannot create support relay webhook in forum {channel_id}"))
}

pub async fn validate_all(ctx: &Context, state: &State) {
    for (_, channel_id) in state.config.forum_choices().unwrap_or_default() {
        if let Err(error) = resolve(ctx, state, channel_id).await {
            super::report_error(
                ctx,
                state,
                format!(
                    "Support post webhook unavailable\n- Destination: <#{channel_id}>\n- Required permission: `Manage Webhooks`\n- Result: `Support post creation is unavailable for this forum`\n- Reason: `{error:#}`"
                ),
            )
            .await;
        }
    }
}
