use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    bot::State as BotState,
    database::{activity_logs, closures, post_timeline},
};

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    state: String,
    sort: String,
    page: u32,
    page_size: u32,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            state: "all".to_owned(),
            sort: "soonest".to_owned(),
            page: 1,
            page_size: 10,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowList {
    items: Vec<WorkflowItem>,
    total: i64,
    page: u32,
    page_size: u32,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct WorkflowItem {
    id: String,
    title: String,
    owner: String,
    avatar_url: Option<String>,
    product: String,
    state: String,
    timing_at: i64,
    detail: Option<String>,
    url: String,
}

pub async fn list(
    State(state): State<Arc<BotState>>,
    Path(kind): Path<String>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<WorkflowList>, (StatusCode, String)> {
    let (table, timing, state_sql, detail) = source(&kind)?;
    let page = parameters.page.max(1);
    let page_size = parameters.page_size.clamp(5, 20);
    let pattern = format!("%{}%", parameters.query.trim().to_lowercase());
    let condition = format!(
        "(? = '%%' OR lower(posts.title || ' ' || COALESCE(posts.owner_name, '') || ' ' || posts.product || ' ' || posts.status) LIKE ?) AND (? = 'all' OR lower({state_sql}) = ?)"
    );
    let total_sql = format!(
        "SELECT COUNT(*) FROM {table} workflow JOIN support_posts posts ON posts.thread_id = workflow.thread_id WHERE {condition}"
    );
    let selected_state = parameters.state.to_lowercase();
    let total = sqlx::query_scalar(&total_sql)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&selected_state)
        .bind(&selected_state)
        .fetch_one(&state.database)
        .await
        .map_err(internal_error)?;
    let order = if parameters.sort == "latest" {
        "DESC"
    } else {
        "ASC"
    };
    let sql = format!(
        "SELECT CAST(posts.thread_id AS TEXT) AS id, posts.title, COALESCE(posts.owner_name, 'Unknown owner') AS owner, posts.owner_avatar_url AS avatar_url, posts.product, {state_sql} AS state, {timing} AS timing_at, {detail} AS detail, 'https://discord.com/channels/' || ? || '/' || posts.thread_id AS url FROM {table} workflow JOIN support_posts posts ON posts.thread_id = workflow.thread_id WHERE {condition} ORDER BY timing_at {order} LIMIT ? OFFSET ?"
    );
    let items = sqlx::query_as::<_, WorkflowItem>(&sql)
        .bind(state.guild_id.get() as i64)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&selected_state)
        .bind(&selected_state)
        .bind(page_size)
        .bind((page - 1) * page_size)
        .fetch_all(&state.database)
        .await
        .map_err(internal_error)?;
    Ok(Json(WorkflowList {
        items,
        total,
        page,
        page_size,
    }))
}

pub async fn cancel_closure(
    State(state): State<Arc<BotState>>,
    Path(id): Path<u64>,
) -> Result<StatusCode, (StatusCode, String)> {
    let thread_id = serenity::all::ChannelId::new(id);
    closures::cancel(&state.database, thread_id)
        .await
        .map_err(internal_error)?;
    post_timeline::record(
        &state.database,
        thread_id,
        "information",
        "Scheduled closure was cancelled from the dashboard.",
        unix_timestamp(),
    )
    .await
    .map_err(internal_error)?;
    let context = id.to_string();
    let url = format!("https://discord.com/channels/{}/{id}", state.guild_id);
    state
        .record_log(activity_logs::NewEntry {
            summary: "Scheduled post closure cancelled.",
            level: "information",
            feature: "Post workflow",
            actor: "Dashboard",
            context: &context,
            details: "The pending automatic close and lock workflow was cancelled.",
            url: Some(&url),
        })
        .await
        .map_err(internal_error)?;
    state.notify_post_update();
    Ok(StatusCode::NO_CONTENT)
}

fn source(
    kind: &str,
) -> Result<(&'static str, &'static str, &'static str, &'static str), (StatusCode, String)> {
    match kind {
        "scheduled" => Ok((
            "scheduled_post_closures",
            "workflow.close_at",
            "'Scheduled'",
            "NULL",
        )),
        "incomplete" => Ok((
            "incomplete_post_tasks",
            "workflow.close_at",
            "'Waiting for update'",
            "NULL",
        )),
        "recovery" => Ok((
            "post_recovery_tasks",
            "workflow.close_at",
            "'Monitoring'",
            "replace(workflow.reason, '_', ' ')",
        )),
        "suggestions" => Ok((
            "solved_suggestions",
            "workflow.suggested_at + 120",
            "CASE WHEN workflow.suggested_at + 120 <= unixepoch() THEN 'Available' ELSE 'Cooldown' END",
            "NULL",
        )),
        "private-details" => Ok((
            "private_detail_requests",
            "((workflow.request_message_id >> 22) + 1420070400000) / 1000",
            "'Awaiting submission'",
            "NULL",
        )),
        _ => Err((StatusCode::NOT_FOUND, "Unknown workflow.".to_owned())),
    }
}

fn unix_timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
