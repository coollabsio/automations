use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};

use crate::{bot::State as BotState, database::activity_logs};

#[derive(Deserialize)]
pub struct Parameters {
    #[serde(default)]
    query: String,
    #[serde(default)]
    level: String,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_page_size")]
    page_size: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogList {
    items: Vec<LogEntry>,
    page: i64,
    page_size: i64,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    id: String,
    summary: String,
    level: String,
    feature: String,
    actor: String,
    context: String,
    details: String,
    url: Option<String>,
    occurred_at: i64,
}

pub async fn list(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<LogList>, (axum::http::StatusCode, String)> {
    let page = parameters.page.max(1);
    let page_size = parameters.page_size.clamp(5, 20);
    let level = match parameters.level.as_str() {
        "information" | "error" => parameters.level.as_str(),
        _ => "",
    };
    let (items, total) = activity_logs::list(
        &state.database,
        &parameters.query,
        level,
        page_size,
        (page - 1) * page_size,
    )
    .await
    .map_err(internal_error)?;
    Ok(Json(LogList {
        items: items
            .into_iter()
            .map(|entry| LogEntry {
                id: entry.id.to_string(),
                summary: entry.summary,
                level: entry.level,
                feature: entry.feature,
                actor: entry.actor,
                context: entry.context,
                details: entry.details,
                url: entry.url,
                occurred_at: entry.occurred_at,
            })
            .collect(),
        page,
        page_size,
        total,
    }))
}

fn default_page() -> i64 {
    1
}
fn default_page_size() -> i64 {
    10
}
fn internal_error(error: impl std::fmt::Display) -> (axum::http::StatusCode, String) {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        error.to_string(),
    )
}
