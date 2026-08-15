use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::{bot::State as BotState, database::honeypot};

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    filter: String,
    sort: String,
    page: u32,
    page_size: u32,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            filter: "all".into(),
            sort: "newest".into(),
            page: 1,
            page_size: 10,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    enabled: bool,
    channel_id: Option<String>,
    action: &'static str,
    dm_enabled: bool,
    total: i64,
    removed: i64,
    last_triggered_at: Option<i64>,
    history: Vec<Point>,
}
#[derive(Serialize)]
pub struct Point {
    timestamp: i64,
    value: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    items: Vec<Event>,
    page: u32,
    page_size: u32,
    total: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    id: String,
    user_id: String,
    member: String,
    avatar_url: Option<String>,
    action: String,
    action_success: bool,
    dm: String,
    trigger: String,
    error: Option<String>,
    triggered_at: i64,
}

pub async fn snapshot(
    State(state): State<Arc<BotState>>,
) -> Result<Json<Snapshot>, (StatusCode, String)> {
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM honeypot_events")
        .fetch_one(&state.database)
        .await
        .map_err(internal_error)?;
    let removed = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM honeypot_events WHERE action_success = 1",
    )
    .fetch_one(&state.database)
    .await
    .map_err(internal_error)?;
    let last_triggered_at =
        sqlx::query_scalar::<_, Option<i64>>("SELECT MAX(triggered_at) FROM honeypot_events")
            .fetch_one(&state.database)
            .await
            .map_err(internal_error)?;
    let rows = sqlx::query_as::<_, (i64, i64)>("SELECT triggered_at / 3600 * 3600 AS bucket, COUNT(*) FROM honeypot_events WHERE triggered_at >= unixepoch() - 2592000 GROUP BY bucket ORDER BY bucket").fetch_all(&state.database).await.map_err(internal_error)?;
    let config = &state.config.honeypot;
    Ok(Json(Snapshot {
        enabled: config.enabled,
        channel_id: config.channel_id().ok().map(|id| id.to_string()),
        action: config.action.name(),
        dm_enabled: config.dm_enabled,
        total,
        removed,
        last_triggered_at,
        history: rows
            .into_iter()
            .map(|(timestamp, value)| Point {
                timestamp: timestamp * 1_000,
                value,
            })
            .collect(),
    }))
}

pub async fn events(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<Page>, (StatusCode, String)> {
    let page = parameters.page.max(1);
    let page_size = parameters.page_size.clamp(5, 20);
    let filter = match parameters.filter.as_str() {
        "kick" | "failed" | "dm-sent" | "dm-failed" => parameters.filter.as_str(),
        _ => "all",
    };
    let order = match parameters.sort.as_str() {
        "oldest" => "triggered_at ASC",
        "member" => "user_name COLLATE NOCASE ASC",
        _ => "triggered_at DESC",
    };
    let (rows, total) = honeypot::list(
        &state.database,
        &parameters.query,
        filter,
        order,
        page_size as i64,
        ((page - 1) * page_size) as i64,
    )
    .await
    .map_err(internal_error)?;
    Ok(Json(Page {
        items: rows
            .into_iter()
            .map(|row| Event {
                id: row.id.to_string(),
                user_id: (row.user_id as u64).to_string(),
                member: row.user_name,
                avatar_url: row.avatar_url,
                action: if row.action_success {
                    row.action
                } else {
                    format!("{} failed", row.action)
                },
                action_success: row.action_success,
                dm: match row.dm_sent {
                    Some(true) => "Sent",
                    Some(false) => "Not sent",
                    None => "Disabled",
                }
                .into(),
                trigger: row.trigger_type,
                error: row.error,
                triggered_at: row.triggered_at,
            })
            .collect(),
        page,
        page_size,
        total,
    }))
}
fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
