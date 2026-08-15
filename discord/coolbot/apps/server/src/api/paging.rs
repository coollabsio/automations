use std::sync::Arc;

use anyhow::Result;
use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use crate::bot::State as BotState;

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    filter: String,
    sort: String,
    page: u32,
    page_size: u32,
    active: bool,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            filter: "all".to_owned(),
            sort: "newest".to_owned(),
            page: 1,
            page_size: 10,
            active: false,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageList {
    items: Vec<PageRecord>,
    page: u32,
    page_size: u32,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageRecord {
    id: String,
    title: String,
    requester: String,
    avatar_url: Option<String>,
    priority: i64,
    status: String,
    response: Option<String>,
    created_at: i64,
    expires_at: i64,
    acknowledged_at: Option<i64>,
    discord_url: Option<String>,
}

#[derive(FromRow)]
struct StoredPage {
    id: String,
    title: String,
    requester_name: String,
    requester_avatar_url: Option<String>,
    priority: i64,
    status: String,
    response: Option<String>,
    created_at: i64,
    expires_at: i64,
    acknowledged_at: Option<i64>,
    channel_id: i64,
    message_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagingConfiguration {
    enabled: bool,
    ntfy_server: String,
    duplicate_cooldown_minutes: u64,
    response_timeout_hours: u64,
    retention_hours: u8,
}

pub async fn pages(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Json<PageList> {
    Json(
        load_pages(&state, parameters)
            .await
            .expect("failed to load pages"),
    )
}

pub async fn configuration(State(state): State<Arc<BotState>>) -> Json<PagingConfiguration> {
    Json(PagingConfiguration {
        enabled: state.config.paging.enabled,
        ntfy_server: state.config.paging.base_url.clone(),
        duplicate_cooldown_minutes: state.config.paging.duplicate_cooldown_minutes,
        response_timeout_hours: state.config.paging.response_timeout_hours,
        retention_hours: 12,
    })
}

async fn load_pages(state: &BotState, parameters: Parameters) -> Result<PageList> {
    let page_size = parameters.page_size.clamp(5, 20);
    let page = parameters.page.max(1);
    let filter = normalized_filter(&parameters.filter);
    let query = format!("%{}%", parameters.query.trim().to_lowercase());
    let order = match parameters.sort.as_str() {
        "oldest" => "created_at ASC",
        "title" => "title COLLATE NOCASE ASC",
        _ => "created_at DESC",
    };
    let condition = "(? = 0 OR status IN ('sending', 'pending', 'acknowledging')) AND (? = 'all' OR status = ?) AND (? = '%%' OR lower(id || ' ' || title || ' ' || requester_name || ' ' || status) LIKE ?)";
    let total = count(
        &state.database,
        condition,
        parameters.active,
        filter,
        &query,
    )
    .await?;
    let sql = format!(
        "SELECT id, title, requester_name, requester_avatar_url, priority, status, response, created_at, expires_at, acknowledged_at, channel_id, message_id FROM pages WHERE {condition} ORDER BY {order} LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query_as::<_, StoredPage>(&sql)
        .bind(parameters.active)
        .bind(filter)
        .bind(filter)
        .bind(&query)
        .bind(&query)
        .bind(page_size)
        .bind((page - 1) * page_size)
        .fetch_all(&state.database)
        .await?;
    let guild_id = state.guild_id.get();
    let items = rows
        .into_iter()
        .map(|row| PageRecord {
            discord_url: row.message_id.map(|message_id| {
                format!(
                    "https://discord.com/channels/{guild_id}/{}/{message_id}",
                    row.channel_id
                )
            }),
            id: row.id,
            title: row.title,
            requester: row.requester_name,
            avatar_url: row.requester_avatar_url,
            priority: row.priority,
            status: row.status,
            response: row.response,
            created_at: row.created_at,
            expires_at: row.expires_at,
            acknowledged_at: row.acknowledged_at,
        })
        .collect();
    Ok(PageList {
        items,
        page,
        page_size,
        total,
    })
}

async fn count(
    database: &SqlitePool,
    condition: &str,
    active: bool,
    filter: &str,
    query: &str,
) -> Result<i64> {
    let sql = format!("SELECT COUNT(*) FROM pages WHERE {condition}");
    Ok(sqlx::query_scalar(&sql)
        .bind(active)
        .bind(filter)
        .bind(filter)
        .bind(query)
        .bind(query)
        .fetch_one(database)
        .await?)
}

fn normalized_filter(filter: &str) -> &str {
    match filter {
        "pending" | "acknowledged" | "failed" | "expired" | "cancelled" => filter,
        _ => "all",
    }
}
