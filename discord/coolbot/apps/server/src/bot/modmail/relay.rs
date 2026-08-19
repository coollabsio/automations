use anyhow::{Context as _, Result, bail};
use serenity::all::{
    ChannelId, Context, CreateAllowedMentions, CreateAttachment, CreateWebhook, EditThread,
    ExecuteWebhook, ForumTagId, Message, MessageId, UserId, Webhook,
};

use crate::{bot::State, database::modmail};

use super::presentation;
pub(super) async fn create_ticket(
    ctx: &Context,
    state: &State,
    user_id: UserId,
) -> Result<modmail::Ticket> {
    let _guard = state.modmail_lock.lock().await;
    if let Some(ticket) = modmail::active_ticket(&state.database, user_id.get()).await? {
        return Ok(ticket);
    }
    if modmail::is_blacklisted(&state.database, user_id.get()).await? {
        bail!("user is blacklisted from modmail");
    }
    let pending = modmail::pending(&state.database, user_id.get()).await?;
    let first = pending
        .first()
        .context("pending modmail message is missing")?;
    let forum_id = state.config.modmail.forum_channel_id()?;
    let webhook = forum_id
        .create_webhook(
            &ctx.http,
            CreateWebhook::new(format!("Modmail ticket {user_id}"))
                .audit_log_reason("Modmail ticket relay"),
        )
        .await
        .context("failed to create modmail webhook")?;
    let files = download_stored_attachments(&pending[0]).await;
    let starter = webhook
        .execute(
            &ctx.http,
            true,
            identity(
                ExecuteWebhook::new(),
                &first.user_name,
                first.avatar_url.as_deref(),
            )
            .thread_name(ticket_title(&first.user_name, user_id))
            .content(message_content(&first.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?
        .context("Discord did not return the modmail thread")?;
    let ticket = modmail::create_ticket(
        &state.database,
        user_id.get(),
        &first.user_name,
        first.avatar_url.as_deref(),
        starter.channel_id.get(),
        webhook.id.get(),
    )
    .await?;
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        user_id.get(),
        &first.content,
        serde_json::from_str::<Vec<modmail::Attachment>>(&first.attachments_json)?.len(),
    )
    .await?;
    apply_state(
        ctx,
        state,
        &ticket,
        "unanswered",
        state.config.modmail.unanswered_tag_id()?,
    )
    .await?;
    for message in pending.iter().skip(1) {
        relay_pending(ctx, state, &ticket, message).await?;
    }
    let controls = starter
        .channel_id
        .send_message(&ctx.http, presentation::controls(&ticket))
        .await?;
    modmail::set_controls_message(&state.database, ticket.id, controls.id.get()).await?;
    modmail::clear_pending(&state.database, user_id.get()).await?;
    Ok(ticket)
}

pub(super) async fn relay_user_message(
    ctx: &Context,
    state: &State,
    ticket: &modmail::Ticket,
    message: &Message,
) -> Result<()> {
    let _guard = state.modmail_lock.lock().await;
    let ticket = ticket_by_id(&state.database, ticket.id).await?;
    delete_old_controls(ctx, &ticket).await;
    let webhook = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await?;
    let files = download_message_attachments(message).await;
    webhook
        .execute(
            &ctx.http,
            false,
            identity(
                ExecuteWebhook::new(),
                message.author.display_name(),
                message.author.avatar_url().as_deref(),
            )
            .in_thread(ChannelId::new(ticket.thread_id as u64))
            .content(message_content(&message.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?;
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        message.author.id.get(),
        &message.content,
        message.attachments.len(),
    )
    .await?;
    if ticket.workflow_state == "waiting_for_reply" {
        apply_state(
            ctx,
            state,
            &ticket,
            "needs_attention",
            state.config.modmail.needs_attention_tag_id()?,
        )
        .await?;
    }
    let controls = ChannelId::new(ticket.thread_id as u64)
        .send_message(&ctx.http, presentation::controls(&ticket))
        .await?;
    modmail::set_controls_message(&state.database, ticket.id, controls.id.get()).await?;
    state.notify_modmail_update();
    Ok(())
}

async fn relay_pending(
    ctx: &Context,
    state: &State,
    ticket: &modmail::Ticket,
    message: &modmail::PendingMessage,
) -> Result<()> {
    let webhook = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await?;
    let files = download_stored_attachments(message).await;
    webhook
        .execute(
            &ctx.http,
            false,
            identity(
                ExecuteWebhook::new(),
                &message.user_name,
                message.avatar_url.as_deref(),
            )
            .in_thread(ChannelId::new(ticket.thread_id as u64))
            .content(message_content(&message.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?;
    let count = serde_json::from_str::<Vec<modmail::Attachment>>(&message.attachments_json)?.len();
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        message.user_id as u64,
        &message.content,
        count,
    )
    .await?;
    Ok(())
}

pub(super) async fn close_ticket(
    ctx: &Context,
    state: &State,
    ticket_id: i64,
    moderator: u64,
    notify: bool,
) -> Result<()> {
    let ticket = ticket_by_id(&state.database, ticket_id).await?;
    if ticket.status != "open" {
        bail!("modmail ticket is already closed");
    }
    modmail::close(&state.database, ticket.id, moderator).await?;
    delete_old_controls(ctx, &ticket).await;
    if notify {
        let _ = UserId::new(ticket.user_id as u64)
            .direct_message(&ctx.http, presentation::closed())
            .await;
    }
    if let Ok(webhook) = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await
    {
        let _ = webhook.delete(&ctx.http).await;
    }
    apply_state(
        ctx,
        state,
        &ticket,
        "solved",
        state.config.modmail.solved_tag_id()?,
    )
    .await?;
    ChannelId::new(ticket.thread_id as u64)
        .edit_thread(&ctx.http, EditThread::new().archived(true))
        .await?;
    state.notify_modmail_update();
    Ok(())
}

pub(crate) async fn close_from_dashboard(state: &State, ticket_id: i64) -> Result<()> {
    close_ticket(state.modmail_context()?, state, ticket_id, 0, true).await
}

pub(crate) async fn close_blacklisted_from_dashboard(state: &State, ticket_id: i64) -> Result<()> {
    close_ticket(state.modmail_context()?, state, ticket_id, 0, false).await
}

fn ticket_title(name: &str, user_id: UserId) -> String {
    format!(
        "{} · {}",
        name.chars().take(60).collect::<String>(),
        user_id
    )
}
fn message_content(content: &str, no_files: bool) -> &str {
    if content.trim().is_empty() && no_files {
        "(empty message)"
    } else if content.trim().is_empty() {
        "-# Attachment from user"
    } else {
        content
    }
}
fn identity(mut builder: ExecuteWebhook, name: &str, avatar: Option<&str>) -> ExecuteWebhook {
    builder = builder.username(name);
    if let Some(avatar) = avatar {
        builder = builder.avatar_url(avatar);
    }
    builder
}

async fn download_message_attachments(message: &Message) -> Vec<CreateAttachment> {
    let mut files = Vec::new();
    for attachment in message.attachments.iter().take(10) {
        if let Ok(bytes) = attachment.download().await {
            files.push(CreateAttachment::bytes(bytes, &attachment.filename));
        }
    }
    files
}
async fn download_stored_attachments(message: &modmail::PendingMessage) -> Vec<CreateAttachment> {
    let Ok(attachments) =
        serde_json::from_str::<Vec<modmail::Attachment>>(&message.attachments_json)
    else {
        return Vec::new();
    };
    let client = reqwest::Client::new();
    let mut files = Vec::new();
    for attachment in attachments.into_iter().take(10) {
        if let Ok(response) = client.get(&attachment.url).send().await
            && let Ok(bytes) = response.bytes().await
        {
            files.push(CreateAttachment::bytes(bytes, attachment.filename));
        }
    }
    files
}
pub(super) async fn ticket_by_id(pool: &sqlx::SqlitePool, id: i64) -> Result<modmail::Ticket> {
    Ok(sqlx::query_as("SELECT * FROM modmail_tickets WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?)
}

pub(super) fn is_unknown_channel(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<serenity::Error>()
            .is_some_and(|error| match error {
                serenity::Error::Http(serenity::http::HttpError::UnsuccessfulRequest(response)) => {
                    response.error.code == 10_003
                }
                _ => false,
            })
    })
}

pub(super) async fn apply_state(
    ctx: &Context,
    state: &State,
    ticket: &modmail::Ticket,
    workflow_state: &str,
    tag: ForumTagId,
) -> Result<()> {
    ChannelId::new(ticket.thread_id as u64)
        .edit_thread(&ctx.http, EditThread::new().applied_tags(vec![tag]))
        .await?;
    modmail::set_workflow_state(&state.database, ticket.id, workflow_state).await
}

async fn delete_old_controls(ctx: &Context, ticket: &modmail::Ticket) {
    let Some(message_id) = ticket.controls_message_id else {
        return;
    };
    let _ = ChannelId::new(ticket.thread_id as u64)
        .delete_message(&ctx.http, MessageId::new(message_id as u64))
        .await;
}
