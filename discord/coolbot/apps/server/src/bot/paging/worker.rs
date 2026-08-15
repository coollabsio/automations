use std::{sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use serde::Deserialize;
use serenity::all::{ChannelId, Context, MessageId};
use tracing::{error, warn};

use crate::{bot::State, database::pages};

use super::presentation;

#[derive(Deserialize)]
struct Event {
    id: Option<String>,
    event: String,
    topic: Option<String>,
    title: Option<String>,
    message: Option<String>,
}

pub fn start(ctx: Context, state: Arc<State>) {
    if !state.config.paging.enabled
        || state.paging.response_topic.is_none()
        || state
            .paging_worker_started
            .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    let expiry_ctx = ctx.clone();
    let expiry_state = Arc::clone(&state);
    tokio::spawn(async move { expiry_loop(expiry_ctx, expiry_state).await });
    tokio::spawn(async move {
        let mut delay = 1;
        if let Err(error) = pages::recover_acknowledgements(&state.database).await {
            error!(%error, "Failed to recover interrupted page acknowledgements");
        } else {
            state.notify_paging_update();
        }
        loop {
            match subscribe(&ctx, &state).await {
                Ok(()) => delay = 1,
                Err(error) => {
                    warn!(%error, retry_seconds = delay, "Ntfy response stream disconnected");
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    delay = (delay * 2).min(30);
                }
            }
        }
    });
}

async fn subscribe(ctx: &Context, state: &State) -> Result<()> {
    let topic = state
        .paging
        .response_topic
        .as_deref()
        .context("missing response topic")?;
    let cursor = pages::cursor(&state.database).await?;
    let mut url = format!(
        "{}/{topic}/json",
        state.config.paging.base_url.trim_end_matches('/')
    );
    if let Some(cursor) = &cursor {
        url.push_str(&format!("?since={cursor}"));
    }
    let client = reqwest::Client::builder()
        .user_agent(format!("coolbot/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let mut request = client.get(url);
    if let Some(token) = &state.paging.access_token {
        request = request.bearer_auth(token);
    }
    let mut response = request.send().await?.error_for_status()?;
    let mut buffer = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        buffer.extend_from_slice(&chunk);
        while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
            let line: Vec<_> = buffer.drain(..=position).collect();
            process(ctx, state, &line).await?;
        }
    }
    anyhow::bail!("Ntfy response stream ended")
}

async fn process(ctx: &Context, state: &State, line: &[u8]) -> Result<()> {
    let event: Event = serde_json::from_slice(line)?;
    if event.event != "message" {
        return Ok(());
    }
    let expected_topic = state
        .paging
        .response_topic
        .as_deref()
        .context("missing response topic")?;
    if event.topic.as_deref() != Some(expected_topic) {
        return Ok(());
    }
    let event_id = event.id.context("Ntfy response has no ID")?;
    let page_id = event.message.context("Ntfy response has no page ID")?;
    let response = event.title.context("Ntfy response has no title")?;
    if !["On it", "Within 30 minutes", "More than 1 hour"].contains(&response.as_str()) {
        return Ok(());
    }
    let Some(mut page) = pages::get(&state.database, &page_id).await? else {
        pages::set_cursor(&state.database, &event_id).await?;
        return Ok(());
    };
    if page.status != "pending" {
        pages::set_cursor(&state.database, &event_id).await?;
        return Ok(());
    }
    if !pages::claim_acknowledgement(&state.database, &page.id).await? {
        return Ok(());
    }
    let delivery = async {
        let channel = ChannelId::new(page.channel_id as u64);
        page.response = Some(response.clone());
        let message_id = MessageId::new(
            page.message_id
                .context("pending page has no Discord message")? as u64,
        );
        channel
            .edit_message(
                &ctx.http,
                message_id,
                presentation::edit(presentation::acknowledged(&page, &response)),
            )
            .await?;
        channel
            .send_message(&ctx.http, presentation::acknowledgement(&page, &response))
            .await?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if let Err(error) = delivery {
        pages::set_status(&state.database, &page.id, "pending").await?;
        return Err(error);
    }
    pages::finish_acknowledgement(&state.database, &page.id, &response, &event_id).await?;
    state.notify_paging_update();
    pages::set_cursor(&state.database, &event_id).await?;
    Ok(())
}

async fn expiry_loop(ctx: Context, state: Arc<State>) {
    loop {
        match pages::expired(&state.database).await {
            Ok(expired) => {
                for page in expired {
                    let result = async {
                        let message = page
                            .message_id
                            .context("pending page has no Discord message")?;
                        ChannelId::new(page.channel_id as u64)
                            .edit_message(
                                &ctx.http,
                                MessageId::new(message as u64),
                                presentation::edit(presentation::expired(&page)),
                            )
                            .await?;
                        pages::set_status(&state.database, &page.id, "expired").await
                    }
                    .await;
                    if let Err(error) = result {
                        error!(page_id = %page.id, %error, "Failed to expire page");
                    } else {
                        state.notify_paging_update();
                    }
                }
            }
            Err(error) => error!(%error, "Failed to load expired pages"),
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
