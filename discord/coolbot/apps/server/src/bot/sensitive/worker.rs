use std::{
    collections::{BTreeSet, HashSet},
    sync::{
        Arc, LazyLock, Mutex, OnceLock, RwLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
};

use anyhow::Result;
use serenity::all::{Channel, ChannelId, Context, CreateEmbed, CreateMessage, Message};
use tracing::{error, warn};

use crate::{bot::State, database::sensitive_detections};

use super::{
    ocr, presentation,
    scanner::{self, Finding},
};

static HANDLE: OnceLock<Handle> = OnceLock::new();
static CHANNELS: LazyLock<RwLock<HashSet<ChannelId>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

struct Handle {
    sender: SyncSender<Message>,
    queued: AtomicUsize,
    processing: AtomicUsize,
    processed: AtomicU64,
    dropped: AtomicU64,
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pub queued: usize,
    pub processing: usize,
    pub processed: u64,
    pub dropped: u64,
}

pub async fn initialize(ctx: &Context, state: Arc<State>) -> Result<()> {
    if HANDLE.get().is_some() || !state.config.sensitive_scanner.enabled {
        return Ok(());
    }
    let categories = state
        .config
        .sensitive_scanner
        .category_ids()?
        .into_iter()
        .collect::<HashSet<_>>();
    let channels = state.guild_id.channels(&ctx.http).await?;
    CHANNELS
        .write()
        .expect("sensitive channel cache poisoned")
        .extend(
            channels
                .values()
                .filter(|channel| {
                    channel
                        .parent_id
                        .is_some_and(|parent| categories.contains(&parent))
                })
                .map(|channel| channel.id),
        );
    let (sender, receiver) = sync_channel(state.config.sensitive_scanner.queue_capacity);
    let handle = Handle {
        sender,
        queued: AtomicUsize::new(0),
        processing: AtomicUsize::new(0),
        processed: AtomicU64::new(0),
        dropped: AtomicU64::new(0),
    };
    HANDLE
        .set(handle)
        .map_err(|_| anyhow::anyhow!("sensitive scanner already initialized"))?;
    let receiver = Arc::new(Mutex::new(receiver));
    let runtime = tokio::runtime::Handle::current();
    for worker in 0..state.config.sensitive_scanner.ocr_workers {
        let receiver = Arc::clone(&receiver);
        let state = Arc::clone(&state);
        let runtime = runtime.clone();
        std::thread::Builder::new()
            .name(format!("sensitive-ocr-{worker}"))
            .spawn(move || {
                let engine = match ocr::Engine::load() {
                    Ok(engine) => engine,
                    Err(error) => {
                        error!(%error, worker, "Sensitive OCR worker failed to load");
                        return;
                    }
                };
                loop {
                    let message = { receiver.lock().expect("sensitive queue poisoned").recv() };
                    let Ok(message) = message else {
                        break;
                    };
                    if let Some(handle) = HANDLE.get() {
                        handle.queued.fetch_sub(1, Ordering::Relaxed);
                        handle.processing.fetch_add(1, Ordering::Relaxed);
                    }
                    state.notify_sensitive_update();
                    if let Err(error) = runtime.block_on(process(&state, &engine, message)) {
                        error!(%error, worker, "Sensitive scan failed");
                    }
                    if let Some(handle) = HANDLE.get() {
                        handle.processing.fetch_sub(1, Ordering::Relaxed);
                        handle.processed.fetch_add(1, Ordering::Relaxed);
                    }
                    state.notify_sensitive_update();
                }
            })?;
    }
    Ok(())
}

pub async fn enqueue(ctx: &Context, state: &State, message: Message) -> Result<()> {
    if !state.config.sensitive_scanner.enabled
        || message.author.bot
        || message.webhook_id.is_some()
        || message.guild_id != Some(state.guild_id)
    {
        return Ok(());
    }
    if state
        .config
        .sensitive_scanner
        .ignored_user_ids()?
        .contains(&message.author.id)
    {
        return Ok(());
    }
    if !scoped(ctx, state, message.channel_id).await? {
        return Ok(());
    }
    if sensitive_detections::is_ignored(
        &state.database,
        message.channel_id.get(),
        message.author.id.get(),
    )
    .await?
    {
        return Ok(());
    }
    let Some(handle) = HANDLE.get() else {
        return Ok(());
    };
    handle.queued.fetch_add(1, Ordering::Relaxed);
    match handle.sender.try_send(message) {
        Ok(()) => {
            state.notify_sensitive_update();
        }
        Err(std::sync::mpsc::TrySendError::Full(message)) => {
            handle.queued.fetch_sub(1, Ordering::Relaxed);
            handle.dropped.fetch_add(1, Ordering::Relaxed);
            state.notify_sensitive_update();
            warn!(message_id = %message.id, channel_id = %message.channel_id, "Sensitive scan queue is full");
            anyhow::bail!("sensitive scan queue is full for message {}", message.id);
        }
        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
            handle.queued.fetch_sub(1, Ordering::Relaxed);
            anyhow::bail!("sensitive scan workers are unavailable")
        }
    }
    Ok(())
}

pub fn snapshot() -> Snapshot {
    HANDLE.get().map_or(
        Snapshot {
            queued: 0,
            processing: 0,
            processed: 0,
            dropped: 0,
        },
        |handle| Snapshot {
            queued: handle.queued.load(Ordering::Relaxed),
            processing: handle.processing.load(Ordering::Relaxed),
            processed: handle.processed.load(Ordering::Relaxed),
            dropped: handle.dropped.load(Ordering::Relaxed),
        },
    )
}

async fn scoped(ctx: &Context, state: &State, channel_id: ChannelId) -> Result<bool> {
    if CHANNELS
        .read()
        .expect("sensitive channel cache poisoned")
        .contains(&channel_id)
    {
        return Ok(true);
    }
    let categories = state
        .config
        .sensitive_scanner
        .category_ids()?
        .into_iter()
        .collect::<HashSet<_>>();
    let channel = match channel_id.to_channel(&ctx.http).await {
        Ok(Channel::Guild(channel)) => channel,
        Ok(_) => return Ok(false),
        Err(error) => {
            warn!(%channel_id, %error, "Sensitive scanner could not inspect channel scope");
            return Ok(false);
        }
    };
    let direct = channel
        .parent_id
        .is_some_and(|parent| categories.contains(&parent));
    let threaded = if !direct {
        match channel.parent_id {
            Some(parent) => match parent.to_channel(&ctx.http).await {
                Ok(Channel::Guild(parent)) => parent
                    .parent_id
                    .is_some_and(|category| categories.contains(&category)),
                _ => false,
            },
            None => false,
        }
    } else {
        false
    };
    if direct || threaded {
        CHANNELS
            .write()
            .expect("sensitive channel cache poisoned")
            .insert(channel_id);
    }
    Ok(direct || threaded)
}

async fn process(state: &State, engine: &ocr::Engine, message: Message) -> Result<()> {
    let detections = &state.config.sensitive_scanner.detections;
    let mut findings = scanner::scan(&message.content, "message", detections);
    let mut source_types = BTreeSet::new();
    if !findings.is_empty() {
        source_types.insert("message".to_owned());
    }
    for attachment in message
        .attachments
        .iter()
        .take(state.config.sensitive_scanner.max_attachments_per_message)
    {
        let extension = attachment
            .filename
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        if text_extension(&extension)
            && attachment.size <= state.config.sensitive_scanner.max_text_file_bytes as u32
        {
            if let Ok(bytes) = attachment.download().await
                && let Ok(text) = String::from_utf8(bytes)
            {
                let found = scanner::scan(&text, &attachment.filename, detections);
                if !found.is_empty() {
                    source_types.insert("text_file".to_owned());
                    findings.extend(found);
                }
            }
        } else if image_extension(&extension)
            && attachment.size <= state.config.sensitive_scanner.max_image_bytes as u32
        {
            if let Ok(bytes) = attachment.download().await {
                match engine.text(&bytes, state.config.sensitive_scanner.max_image_pixels) {
                    Ok(text) => {
                        let mut found = scanner::scan(&text, &attachment.filename, detections);
                        let needs_private_key_pass = detections.private_keys
                            && !found
                                .iter()
                                .any(|finding| finding.kind == scanner::Kind::PrivateKey);
                        if (found.is_empty() || needs_private_key_pass)
                            && let Err(error) = engine.visit_detailed_text(
                                &bytes,
                                state.config.sensitive_scanner.max_image_pixels,
                                |text| {
                                    found.extend(scanner::scan(
                                        text,
                                        &attachment.filename,
                                        detections,
                                    ));
                                    if needs_private_key_pass {
                                        !found.iter().any(|finding| {
                                            finding.kind == scanner::Kind::PrivateKey
                                        })
                                    } else {
                                        found.is_empty()
                                    }
                                },
                            )
                        {
                            warn!(message_id = %message.id, filename = %attachment.filename, %error, "Sensitive scanner detailed image pass failed");
                        }
                        let mut unique = HashSet::new();
                        found.retain(|finding| {
                            unique.insert((
                                finding.kind,
                                finding.value.clone(),
                                finding.source.clone(),
                            ))
                        });
                        if !found.is_empty() {
                            source_types.insert("screenshot".to_owned());
                            findings.extend(found);
                        }
                    }
                    Err(error) => {
                        warn!(message_id = %message.id, filename = %attachment.filename, %error, "Sensitive scanner skipped image")
                    }
                }
            }
        }
    }
    if findings.is_empty() {
        return Ok(());
    }
    let previous = sensitive_detections::categories(&state.database, message.id.get())
        .await?
        .into_iter()
        .collect::<HashSet<_>>();
    let new_categories = findings
        .iter()
        .map(|finding| finding.kind.key().to_owned())
        .filter(|category| !previous.contains(category))
        .collect::<BTreeSet<_>>();
    if new_categories.is_empty() {
        return Ok(());
    }
    let relevant = findings
        .iter()
        .filter(|finding| new_categories.contains(finding.kind.key()))
        .collect::<Vec<&Finding>>();
    let message_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, message.channel_id, message.id
    );
    let context = state.dashboard_context()?;
    let server_name = state.guild_name();
    let dm_result = message
        .author
        .direct_message(
            context.http.clone(),
            presentation::private(&relevant, &message_url, &server_name),
        )
        .await;
    let dm_delivered = dm_result.is_ok();
    if let Err(error) = dm_result {
        report_dm_failure(state, &message, &message_url, &error).await;
    }
    message
        .channel_id
        .send_message(
            &context.http,
            presentation::public(
                message.author.id,
                dm_delivered,
                public_source(&message, &source_types),
            )
            .reference_message(&message),
        )
        .await?;
    let categories = previous
        .into_iter()
        .chain(new_categories)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    sensitive_detections::record(
        &state.database,
        message.id.get(),
        message.channel_id.get(),
        message.author.id.get(),
        message.author.display_name(),
        message.author.avatar_url().as_deref(),
        &categories,
        &source_types.into_iter().collect::<Vec<_>>(),
        dm_delivered,
        &message_url,
    )
    .await?;
    state.notify_sensitive_update();
    Ok(())
}

fn public_source<'a>(message: &Message, source_types: &'a BTreeSet<String>) -> &'a str {
    if message.content.trim().is_empty() && source_types.contains("screenshot") {
        "screenshot"
    } else if message.content.trim().is_empty() && source_types.contains("text_file") {
        "attachment"
    } else {
        "message or one of its attachments"
    }
}

fn text_extension(extension: &str) -> bool {
    matches!(
        extension,
        "txt" | "log" | "json" | "yaml" | "yml" | "env" | "conf" | "config" | "toml" | "sql"
    )
}
fn image_extension(extension: &str) -> bool {
    matches!(extension, "png" | "jpg" | "jpeg" | "webp")
}

async fn report_dm_failure(
    state: &State,
    message: &Message,
    message_url: &str,
    error: &serenity::Error,
) {
    let user = message.author.id.to_string();
    let _ = state
        .record_log(crate::database::activity_logs::NewEntry {
            summary: "Sensitive scanner DM could not be delivered",
            level: "information",
            feature: "Sensitive scanner",
            actor: "System",
            context: &user,
            details: "The public warning was sent without private finding details.",
            url: Some(message_url),
        })
        .await;
    if let Ok(channel) = state.config.logging.info_thread_id()
        && let Ok(ctx) = state.dashboard_context()
    {
        let _ = channel
            .send_message(
                &ctx.http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("Sensitive scanner notice")
                        .description(format!("- Message: [Open message]({message_url})\n- User: `{}`\n- Stage: `Private findings notification`\n- Result: `DM could not be delivered`", message.author.id))
                        .color(0xF5_A623),
                ),
            )
            .await;
    }
    warn!(message_id = %message.id, user_id = %message.author.id, %error, "Sensitive scanner DM failed");
}
