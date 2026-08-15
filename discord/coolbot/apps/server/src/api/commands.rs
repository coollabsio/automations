use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use axum::{Json, extract::State};
use serde::Serialize;

use crate::{
    bot::{State as BotState, commands::COMMANDS},
    database::command_statistics,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandInfo {
    name: &'static str,
    description: &'static str,
    access: &'static str,
    scope: &'static str,
    uses: i64,
    success_rate: Option<f64>,
    average_latency_ms: Option<f64>,
    last_used_at: Option<i64>,
    status: &'static str,
}

pub async fn list(State(state): State<Arc<BotState>>) -> Json<Vec<CommandInfo>> {
    Json(load(&state).await.expect("failed to load Discord commands"))
}

async fn load(state: &BotState) -> anyhow::Result<Vec<CommandInfo>> {
    let registered = state
        .guild_id
        .get_commands(state.http()?)
        .await?
        .into_iter()
        .map(|command| command.name)
        .collect::<HashSet<_>>();
    let statistics = command_statistics::all(&state.database)
        .await?
        .into_iter()
        .map(|statistics| (statistics.command_name.clone(), statistics))
        .collect::<HashMap<_, _>>();
    Ok(COMMANDS
        .iter()
        .map(|command| {
            let stats = statistics.get(command.name);
            let uses = stats.map_or(0, |stats| stats.uses);
            CommandInfo {
                name: command.name,
                description: command.description,
                access: command.access,
                scope: command.scope,
                uses,
                success_rate: (uses > 0)
                    .then(|| stats.map_or(0, |stats| stats.successes) as f64 / uses as f64 * 100.0),
                average_latency_ms: (uses > 0)
                    .then(|| stats.map_or(0, |stats| stats.total_duration_ms) as f64 / uses as f64),
                last_used_at: stats.map(|stats| stats.last_used_at),
                status: if registered.contains(command.name) {
                    "Enabled"
                } else {
                    "Not registered"
                },
            }
        })
        .collect())
}
