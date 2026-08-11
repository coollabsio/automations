use anyhow::{Context as _, Result};
use serenity::all::{
    ChannelId, CreateAllowedMentions, CreateAttachment, CreateMessage, GetMessages, Message, UserId,
};

pub async fn owner_messages(
    ctx: &serenity::all::Context,
    thread_id: ChannelId,
    owner: UserId,
) -> Result<Vec<Message>> {
    let mut messages = Vec::new();
    let mut before = None;
    loop {
        let mut request = GetMessages::new().limit(100);
        if let Some(message_id) = before {
            request = request.before(message_id);
        }
        let page = thread_id
            .messages(&ctx.http, request)
            .await
            .context("failed to load support post history")?;
        if page.is_empty() {
            break;
        }
        before = page.iter().map(|message| message.id).min();
        messages.extend(
            page.into_iter()
                .filter(|message| !message.author.bot && message.author.id == owner),
        );
        if messages
            .last()
            .is_some_and(|message| message.id.get() == thread_id.get())
        {
            break;
        }
        if before.is_none() {
            break;
        }
    }
    messages.sort_by_key(|message| message.id);
    messages.dedup_by_key(|message| message.id);
    Ok(messages)
}

pub async fn messages(
    ctx: &serenity::all::Context,
    destination: ChannelId,
    source_messages: &[Message],
) -> Result<()> {
    for message in source_messages {
        copy_message(ctx, destination, message).await?;
    }
    Ok(())
}

async fn copy_message(
    ctx: &serenity::all::Context,
    destination: ChannelId,
    source: &Message,
) -> Result<()> {
    let header = format!(
        "-# Originally sent <t:{}:f>",
        source.timestamp.unix_timestamp()
    );
    let chunks = split_with_header(&header, source.content.trim());
    let attachments = download_attachments(source).await?;
    let mut chunks = chunks.into_iter();
    let first = chunks.next().unwrap_or(header);
    destination
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(first)
                .files(attachments)
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await
        .context("failed to copy support post message")?;
    for chunk in chunks {
        destination
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .content(chunk)
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy long support post message")?;
    }
    Ok(())
}

async fn download_attachments(message: &Message) -> Result<Vec<CreateAttachment>> {
    let mut files = Vec::with_capacity(message.attachments.len());
    for attachment in &message.attachments {
        let data = attachment
            .download()
            .await
            .with_context(|| format!("failed to download attachment {}", attachment.filename))?;
        files.push(CreateAttachment::bytes(data, attachment.filename.clone()));
    }
    Ok(files)
}

fn split_with_header(header: &str, content: &str) -> Vec<String> {
    if content.is_empty() {
        return vec![header.to_string()];
    }
    let first_limit = 2_000usize.saturating_sub(header.chars().count() + 1);
    let mut parts = split(content, first_limit.max(1));
    let first = parts.remove(0);
    let mut result = vec![format!("{header}\n{first}")];
    result.extend(parts);
    result
}

fn split(content: &str, limit: usize) -> Vec<String> {
    let mut remaining = content.trim();
    let mut parts = Vec::new();
    while remaining.chars().count() > limit {
        let boundary = remaining
            .char_indices()
            .nth(limit)
            .map(|(index, _)| index)
            .unwrap_or(remaining.len());
        let candidate = &remaining[..boundary];
        let split_at = candidate
            .rfind('\n')
            .or_else(|| candidate.rfind(' '))
            .filter(|index| *index > 0)
            .unwrap_or(boundary);
        parts.push(remaining[..split_at].trim().to_string());
        remaining = remaining[split_at..].trim();
    }
    if !remaining.is_empty() {
        parts.push(remaining.to_string());
    }
    parts
}
