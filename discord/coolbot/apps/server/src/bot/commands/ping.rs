use std::time::Instant;

use anyhow::{Context, Result};
use serde_json::json;
use serenity::all::{CommandInteraction, Context as SerenityContext};

use crate::bot::State;

pub async fn run(ctx: &SerenityContext, command: &CommandInteraction, state: &State) -> Result<()> {
    let started = Instant::now();
    ctx.http
        .get_current_user()
        .await
        .context("failed to measure Discord API latency")?;
    let response_time = started.elapsed().as_millis();
    let uptime = state.started_at.elapsed().as_secs();
    let environment = state.environment.to_string();
    let payload = json!({
        "type": 4,
        "data": {
            "flags": 64 | 32768,
            "components": [{
                "type": 17,
                "accent_color": 0x2AB8A6,
                "components": [
                    {
                        "type": 10,
                        "content": format!(
                            "### ◉ COOLBOT SIGNAL\n-# PRIVATE DIAGNOSTIC  •  {} MODE",
                            environment.to_uppercase()
                        )
                    },
                    { "type": 14, "divider": true, "spacing": 2 },
                    {
                        "type": 10,
                        "content": format!(
                            "## Operational\n**Discord API**  `{response_time} ms`\n**Session age**  `{}`\n**Environment**  `{environment}`",
                            format_duration(uptime)
                        )
                    },
                    { "type": 14, "divider": true, "spacing": 1 },
                    {
                        "type": 10,
                        "content": "`✓` Gateway link active   `✓` Commands responsive"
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
