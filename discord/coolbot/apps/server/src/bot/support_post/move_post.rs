use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use serenity::all::{
    Channel, ChannelId, CreateActionRow, CreateAllowedMentions, CreateAttachment, CreateButton,
    CreateEmbed, CreateMessage, ExecuteWebhook, GetMessages, Mentionable, Message, MessageId,
    UserId, Webhook,
};
use tracing::warn;

use crate::bot::State;

pub async fn run(
    ctx: &serenity::all::Context,
    state: &Arc<State>,
    trigger: &Message,
    destination: ChannelId,
) -> Result<()> {
    let replied = super::resolve_reference(ctx, trigger)
        .await?
        .context("replied message no longer exists")?;
    run_inner(
        ctx,
        state,
        &replied,
        trigger.id,
        trigger.author.id,
        Some(trigger),
        destination,
    )
    .await
}

pub async fn run_from_message(
    ctx: &serenity::all::Context,
    state: &Arc<State>,
    source: &Message,
    boundary: MessageId,
    moved_by: UserId,
    destination: ChannelId,
) -> Result<()> {
    run_inner(ctx, state, source, boundary, moved_by, None, destination).await
}

async fn run_inner(
    ctx: &serenity::all::Context,
    state: &Arc<State>,
    replied: &Message,
    boundary: MessageId,
    moved_by: UserId,
    trigger: Option<&Message>,
    destination: ChannelId,
) -> Result<()> {
    let webhook = super::webhook::resolve(ctx, state, destination).await?;
    let owner = state
        .guild_id
        .member(&ctx.http, replied.author.id)
        .await
        .context("failed to resolve support post owner")?;
    let messages = collect_messages(ctx, replied, boundary).await?;
    let content = messages
        .iter()
        .filter_map(|message| {
            let content = message.content.trim();
            (!content.is_empty()).then_some(content)
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let attachments = download_attachments(&messages).await?;
    let attachment_count = attachments.len();
    let character_count = content.chars().count();
    let title = post_title(&replied);
    let initial = if content.is_empty() {
        "Support request".to_string()
    } else {
        content
    };
    let mut chunks = split_message(&initial).into_iter();
    let first = chunks
        .next()
        .unwrap_or_else(|| "Support request".to_string());
    let first = format!("{first}\n\n{}", replied.author.mention());
    let identity = RelayIdentity::from_member(&owner);
    let first_files = attachments.iter().take(10).cloned();
    let starter = webhook
        .execute(
            &ctx.http,
            true,
            identity
                .apply(ExecuteWebhook::new())
                .thread_name(title)
                .content(first)
                .files(first_files)
                .allowed_mentions(CreateAllowedMentions::new().users([replied.author.id])),
        )
        .await
        .context("failed to create destination forum post through relay webhook")?
        .context("Discord did not return the relay starter message")?;
    let thread_id = starter.channel_id;
    crate::bot::post_owner::remember(&state.database, thread_id, replied.author.id)
        .await
        .context("failed to record relayed support post owner")?;
    if let Channel::Guild(thread) = thread_id.to_channel(&ctx.http).await? {
        crate::bot::support_index::thread_changed(ctx, state, &thread).await?;
    }

    let copy_result = copy_remainder(
        ctx,
        &webhook,
        &identity,
        thread_id,
        chunks.collect(),
        attachments.into_iter().skip(10).collect(),
    )
    .await;
    if let Err(error) = copy_result {
        if let Err(cleanup_error) = thread_id.delete(&ctx.http).await {
            return Err(error).context(format!(
                "partial post {} could not be removed: {cleanup_error}",
                thread_id
            ));
        }
        return Err(error).context("partial destination was removed");
    }

    let jump = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, thread_id, starter.id
    );
    let source_name = match replied.channel_id.to_channel(&ctx.http).await {
        Ok(Channel::Guild(channel)) => format!("#{}", channel.name),
        _ => "the original channel".to_string(),
    };
    let destination_name = state
        .config
        .forum_label(destination)
        .unwrap_or_else(|| "the support forum".to_string());
    let source_notification = replied
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(format!(
                    "Hey {}! We’ve moved your message to the support channel so it’s easier for everyone to assist. You can continue the conversation here: {jump}\n-# Friendly reminder: Using the support channels for questions (even quick yes/no ones) helps us get you answers faster and keeps things organized!",
                    replied.author.mention()
                ))
                .allowed_mentions(CreateAllowedMentions::new().users([replied.author.id])),
        )
        .await;
    if let Err(error) = &source_notification {
        super::logging::report_source_notification_notice(
            ctx,
            state,
            &jump,
            replied.author.id,
            replied.channel_id,
            error,
        )
        .await;
    }
    let dm_result = replied
        .author
        .direct_message(
            &ctx.http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("Your message was moved to a support post")
                        .description(format!(
                            "A Coolify team member moved your recent Discord messages into **{destination_name}** so the community can help you in the correct place.\n\n- From: `{source_name}`\n- Moved to: `{destination_name}`\n- Reason: `Support questions are moved into dedicated forum posts to keep discussions organized and make it easier for others to respond.`\n- Next step: `Continue the conversation in your new support post.`"
                        ))
                        .color(0x57F287),
                )
                .components(vec![CreateActionRow::Buttons(vec![
                    CreateButton::new_link(&jump)
                        .label("Open support post"),
                ])]),
        )
        .await;
    if let Err(error) = &dm_result {
        super::logging::report_dm_notice(ctx, state, &jump, replied.author.id, error).await;
    }

    if let Err(error) = send_success_log(
        ctx,
        state,
        moved_by,
        &replied,
        character_count,
        attachment_count,
        &jump,
        dm_result.is_ok(),
    )
    .await
    {
        super::report_error(ctx, state, error.to_string()).await;
    }

    let mut cleanup_errors = Vec::new();
    for message in &messages {
        if let Err(error) = message.delete(&ctx.http).await {
            warn!(message_id = %message.id, %error, "Failed to delete copied source message");
            cleanup_errors.push(format!("source message {}: {error}", message.id));
        }
    }
    if let Some(trigger) = trigger
        && let Err(error) = trigger.delete(&ctx.http).await
    {
        warn!(message_id = %trigger.id, %error, "Failed to delete support post trigger");
        cleanup_errors.push(format!("trigger {}: {error}", trigger.id));
    }
    if !cleanup_errors.is_empty() {
        super::report_error(
            ctx,
            state,
            format!(
                "Support post {} was created, but source cleanup was incomplete:\n{}",
                thread_id,
                cleanup_errors.join("\n")
            ),
        )
        .await;
    }

    Ok(())
}

async fn collect_messages(
    ctx: &serenity::all::Context,
    replied: &Message,
    boundary: MessageId,
) -> Result<Vec<Message>> {
    let mut messages = vec![replied.clone()];
    let mut cursor = boundary;
    loop {
        let page = replied
            .channel_id
            .messages(&ctx.http, GetMessages::new().before(cursor).limit(100))
            .await
            .context("failed to read source channel history")?;
        if page.is_empty() {
            bail!("replied message was not found in source channel history");
        }
        let reached_start = page.iter().any(|message| message.id <= replied.id);
        messages.extend(
            page.iter()
                .filter(|message| {
                    message.id > replied.id
                        && message.id < boundary
                        && message.author.id == replied.author.id
                })
                .cloned(),
        );
        if reached_start {
            break;
        }
        cursor = page
            .iter()
            .map(|message| message.id)
            .min()
            .context("source history page was empty")?;
    }
    messages.sort_by_key(|message| message.id);
    messages.dedup_by_key(|message| message.id);
    Ok(messages)
}

async fn download_attachments(messages: &[Message]) -> Result<Vec<CreateAttachment>> {
    let mut files = Vec::new();
    for attachment in messages
        .iter()
        .flat_map(|message| message.attachments.iter())
    {
        let data = attachment
            .download()
            .await
            .with_context(|| format!("failed to download attachment {}", attachment.filename))?;
        files.push(CreateAttachment::bytes(data, attachment.filename.clone()));
    }
    Ok(files)
}

async fn copy_remainder(
    ctx: &serenity::all::Context,
    webhook: &Webhook,
    identity: &RelayIdentity,
    thread_id: ChannelId,
    chunks: Vec<String>,
    attachments: Vec<CreateAttachment>,
) -> Result<()> {
    for chunk in chunks {
        webhook
            .execute(
                &ctx.http,
                false,
                identity
                    .apply(ExecuteWebhook::new())
                    .in_thread(thread_id)
                    .content(chunk)
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy message content")?;
    }
    for batch in attachments.chunks(10) {
        webhook
            .execute(
                &ctx.http,
                false,
                identity
                    .apply(ExecuteWebhook::new())
                    .in_thread(thread_id)
                    .files(batch.iter().cloned())
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy attachments")?;
    }
    Ok(())
}

struct RelayIdentity {
    name: String,
    avatar_url: Option<String>,
}

impl RelayIdentity {
    fn from_member(member: &serenity::all::Member) -> Self {
        Self {
            name: member.display_name().to_owned(),
            avatar_url: member.avatar_url().or_else(|| member.user.avatar_url()),
        }
    }

    fn apply(&self, webhook: ExecuteWebhook) -> ExecuteWebhook {
        let webhook = webhook.username(&self.name);
        self.avatar_url
            .as_ref()
            .map_or(webhook.clone(), |avatar| webhook.avatar_url(avatar))
    }
}

#[allow(clippy::too_many_arguments)]
async fn send_success_log(
    ctx: &serenity::all::Context,
    state: &State,
    moved_by: UserId,
    replied: &Message,
    characters: usize,
    attachments: usize,
    jump: &str,
    dm_sent: bool,
) -> Result<()> {
    let channel_id = state.config.logging.post_create_thread_id()?;
    let description = format!(
        "- Owner: `{}`\n- Moved by: `{}`\n- Characters: `{characters}`\n- Attachments: `{attachments}`\n- User DM: `{}`\n- Location: {jump}",
        replied.author.id,
        moved_by,
        if dm_sent { "sent" } else { "failed" }
    );
    channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Support post created")
                    .description(description)
                    .color(0x57F287),
            ),
        )
        .await
        .context("support post was created, but its success log could not be sent")?;
    Ok(())
}

fn post_title(message: &Message) -> String {
    let source = if message.content.trim().is_empty() {
        format!("Support request from {}", message.author.name)
    } else {
        message.content.trim().to_string()
    };
    let title = truncate_utf16(&source, 100);
    if title.chars().count() < 2 {
        "Support request".to_string()
    } else {
        title
    }
}

fn truncate_utf16(value: &str, max_units: usize) -> String {
    let mut units = 0;
    value
        .chars()
        .take_while(|character| {
            let next = units + character.len_utf16();
            if next > max_units {
                return false;
            }
            units = next;
            true
        })
        .collect()
}

fn split_message(content: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for character in content.chars() {
        if current.len() + character.len_utf8() > 1_900 {
            chunks.push(current);
            current = String::new();
        }
        current.push(character);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}
