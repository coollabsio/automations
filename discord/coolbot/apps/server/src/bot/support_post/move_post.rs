use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use serenity::all::{
    ChannelId, CreateAllowedMentions, CreateAttachment, CreateEmbed, CreateForumPost,
    CreateMessage, GetMessages, Mentionable, Message,
};
use tracing::warn;

use crate::bot::State;

const SUPPORT_NOTE: &str = "Please remember that everyone in this community helps others voluntarily.\n\nDo not ping anyone (including Admins, Mods, Community Experts, or Developers) for attention, and avoid posting your question or request in any other channel.\n\nFailure to follow these guidelines may result in temporary exclusion from the community.\n\nWhile you wait, you can refer to our [documentation](https://coolify.io/docs/) for potential solutions to your issue.";

pub async fn run(
    ctx: &serenity::all::Context,
    state: &Arc<State>,
    trigger: &Message,
    destination: ChannelId,
) -> Result<()> {
    let replied = super::resolve_reference(ctx, trigger)
        .await?
        .context("replied message no longer exists")?;
    let messages = collect_messages(ctx, trigger, &replied).await?;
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
    let title = post_title(&replied);
    let mut initial = format!("{} needs assistance!", replied.author.mention());
    if !content.is_empty() {
        initial.push_str(&format!("\n\n__**Original Message:**__\n{content}"));
    }
    if attachment_count > 0 {
        initial.push_str(&format!("\n\nAttached **{attachment_count}** files"));
    }
    let mut chunks = split_message(&initial).into_iter();
    let first = chunks
        .next()
        .unwrap_or_else(|| "Support request".to_string());
    let thread = destination
        .create_forum_post(
            &ctx.http,
            CreateForumPost::new(
                title,
                CreateMessage::new()
                    .content(first)
                    .allowed_mentions(CreateAllowedMentions::new().users([replied.author.id])),
            ),
        )
        .await
        .context("failed to create destination forum post")?;

    let copy_result = copy_remainder(ctx, thread.id, chunks.collect(), attachments).await;
    if let Err(error) = copy_result {
        if let Err(cleanup_error) = thread.id.delete(&ctx.http).await {
            return Err(error).context(format!(
                "partial post {} could not be removed: {cleanup_error}",
                thread.id
            ));
        }
        return Err(error).context("partial destination was removed");
    }

    let jump = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, thread.id, thread.id
    );
    let source_notification = trigger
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
            trigger.channel_id,
            error,
        )
        .await;
    }
    let dm_result = replied
        .author
        .direct_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Your support post is ready")
                    .description(format!(
                        "Your messages were moved to the appropriate support forum.\n\n[Continue the conversation]({jump})"
                    ))
                    .color(0x57F287),
            ),
        )
        .await;
    if let Err(error) = &dm_result {
        super::logging::report_dm_notice(ctx, state, &jump, replied.author.id, error).await;
    }

    if let Err(error) = send_success_log(
        ctx,
        state,
        trigger,
        &replied,
        content.chars().count(),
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
    if let Err(error) = trigger.delete(&ctx.http).await {
        warn!(message_id = %trigger.id, %error, "Failed to delete support post trigger");
        cleanup_errors.push(format!("trigger {}: {error}", trigger.id));
    }
    if !cleanup_errors.is_empty() {
        super::report_error(
            ctx,
            state,
            format!(
                "Support post {} was created, but source cleanup was incomplete:\n{}",
                thread.id,
                cleanup_errors.join("\n")
            ),
        )
        .await;
    }

    Ok(())
}

async fn collect_messages(
    ctx: &serenity::all::Context,
    trigger: &Message,
    replied: &Message,
) -> Result<Vec<Message>> {
    let mut messages = vec![replied.clone()];
    let mut cursor = trigger.id;
    loop {
        let page = trigger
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
                        && message.id < trigger.id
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
    thread_id: ChannelId,
    chunks: Vec<String>,
    attachments: Vec<CreateAttachment>,
) -> Result<()> {
    for chunk in chunks {
        thread_id
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .content(chunk)
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy message content")?;
    }
    for batch in attachments.chunks(10) {
        thread_id
            .send_message(&ctx.http, CreateMessage::new().files(batch.iter().cloned()))
            .await
            .context("failed to copy attachments")?;
    }
    thread_id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Note")
                    .description(SUPPORT_NOTE)
                    .color(0xFEE75C),
            ),
        )
        .await
        .context("failed to send support guidelines")?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn send_success_log(
    ctx: &serenity::all::Context,
    state: &State,
    trigger: &Message,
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
        trigger.author.id,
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
