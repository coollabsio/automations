use anyhow::{Context as _, Result};
use serenity::all::{
    ChannelId, CreateAllowedMentions, CreateAttachment, CreateMessage, GetMessages, Message, UserId,
};

pub struct Payload {
    pub first: String,
    pub remaining: Vec<String>,
    pub attachments: Vec<CreateAttachment>,
}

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

pub async fn prepare(owner: UserId, messages: &[Message], destination: &str) -> Result<Payload> {
    let content = messages
        .iter()
        .filter_map(|message| {
            let content = message.content.trim();
            (!content.is_empty()).then_some(content)
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let prefix =
        format!("<@{owner}> needs assistance in {destination}!\n\n__**Original Message:**__");
    let combined = if content.is_empty() {
        prefix
    } else {
        format!("{prefix}\n{content}")
    };
    let mut chunks = split(&combined, 2_000).into_iter();
    let first = chunks.next().context("destination post content is empty")?;

    let mut attachments = Vec::new();
    for attachment in messages
        .iter()
        .flat_map(|message| message.attachments.iter())
    {
        let data = attachment
            .download()
            .await
            .with_context(|| format!("failed to download attachment {}", attachment.filename))?;
        attachments.push(CreateAttachment::bytes(data, attachment.filename.clone()));
    }

    Ok(Payload {
        first,
        remaining: chunks.collect(),
        attachments,
    })
}

pub async fn send_remainder(
    ctx: &serenity::all::Context,
    destination: ChannelId,
    remaining: Vec<String>,
    attachments: &[CreateAttachment],
) -> Result<()> {
    for chunk in remaining {
        destination
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .content(chunk)
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy long support post content")?;
    }
    for batch in attachments.chunks(10) {
        destination
            .send_message(
                &ctx.http,
                CreateMessage::new()
                    .files(batch.iter().cloned())
                    .allowed_mentions(CreateAllowedMentions::new()),
            )
            .await
            .context("failed to copy support post attachments")?;
    }
    Ok(())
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
