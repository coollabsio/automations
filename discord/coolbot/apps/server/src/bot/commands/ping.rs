use std::{
    sync::atomic::Ordering,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use serde_json::json;
use serenity::all::{CommandInteraction, Context as SerenityContext};

use crate::bot::State;

const DISCORD_EPOCH_MILLIS: u64 = 1_420_070_400_000;
const STATUS_PAGE_URL: &str = "https://coolbot.coolify.io/status";

pub async fn run(ctx: &SerenityContext, command: &CommandInteraction, state: &State) -> Result<()> {
    let received_at = unix_millis()?;
    let interaction_created_at = (command.id.get() >> 22) + DISCORD_EPOCH_MILLIS;
    let client_latency = received_at.saturating_sub(interaction_created_at);

    let rest_started = Instant::now();
    ctx.http
        .get_current_user()
        .await
        .context("failed to measure Discord REST latency")?;
    let rest_latency = rest_started.elapsed().as_millis();

    let gateway_latency = gateway_latency(ctx, state).await.map_or_else(
        || "Pending heartbeat".to_owned(),
        |latency| format!("{latency} ms"),
    );
    let uptime = format_duration(state.started_at.elapsed().as_secs());
    let session_age = format_duration(
        state
            .session_started_at
            .read()
            .expect("session age lock poisoned")
            .elapsed()
            .as_secs(),
    );
    let reconnects = state.reconnects.load(Ordering::Relaxed);
    let environment = state.environment.to_string();

    let payload = json!({
        "type": 4,
        "data": {
            "flags": 32768,
            "components": [{
                "type": 17,
                "accent_color": 0x2AB8A6,
                "components": [
                    {
                        "type": 10,
                        "content": format!(
                            "### ● COOLBOT SIGNAL\n-# {} · PRIVATE DIAGNOSTIC",
                            environment.to_uppercase()
                        )
                    },
                    { "type": 14, "divider": true, "spacing": 1 },
                    {
                        "type": 10,
                        "content": format!(
                            "**Gateway latency**  `{gateway_latency}`\n**Discord REST latency**  `{rest_latency} ms`\n**Client latency**  `{client_latency} ms`\n**Uptime**  `{uptime}`\n**Session age**  `{session_age}`\n**Gateway reconnects**  `{reconnects}`\n**Version**  `v{}`",
                            env!("CARGO_PKG_VERSION")
                        )
                    },
                    { "type": 14, "divider": true, "spacing": 1 },
                    {
                        "type": 1,
                        "components": [{
                            "type": 2,
                            "style": 5,
                            "label": "View status page",
                            "url": STATUS_PAGE_URL
                        }]
                    }
                ]
            }]
        }
    });
    let url = format!(
        "https://discord.com/api/v10/interactions/{}/{}/callback",
        command.id, command.token
    );

    state
        .http_client
        .post(url)
        .json(&payload)
        .send()
        .await
        .context("failed to send /ping response")?
        .error_for_status()
        .context("Discord rejected the /ping response")?;
    Ok(())
}

async fn gateway_latency(ctx: &SerenityContext, state: &State) -> Option<u128> {
    let manager = state.shard_manager.get()?;
    let runners = manager.runners.lock().await;
    runners
        .get(&ctx.shard_id)
        .and_then(|runner| runner.latency)
        .map(|latency| latency.as_millis())
}

fn unix_millis() -> Result<u64> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_millis();
    u64::try_from(millis).context("current timestamp is too large")
}

fn format_duration(total_seconds: u64) -> String {
    let days = total_seconds / 86_400;
    let hours = total_seconds % 86_400 / 3_600;
    let minutes = total_seconds % 3_600 / 60;
    let seconds = total_seconds % 60;

    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else {
        format!("{minutes}m {seconds}s")
    }
}
