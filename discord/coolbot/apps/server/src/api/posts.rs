use std::sync::Arc;

use anyhow::Result;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::bot::State as BotState;

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    product: String,
    status: String,
    sort: String,
    page: u32,
    page_size: u32,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            product: "all".to_owned(),
            status: "all".to_owned(),
            sort: "newest".to_owned(),
            page: 1,
            page_size: 10,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostList {
    items: Vec<PostRecord>,
    products: Vec<String>,
    page: u32,
    page_size: u32,
    total: i64,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct PostRecord {
    id: String,
    title: String,
    owner: String,
    avatar_url: Option<String>,
    product: String,
    forum: String,
    status: String,
    message_count: i64,
    created_at: i64,
    updated_at: i64,
    archived: bool,
    locked: bool,
    discord_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostDetail {
    post: PostRecord,
    scheduled_close_at: Option<i64>,
    incomplete_close_at: Option<i64>,
    recovery_close_at: Option<i64>,
    recovery_reason: Option<String>,
    solved_suggested_at: Option<i64>,
    private_details_pending: bool,
    developer_review_pending: bool,
}

#[derive(FromRow)]
struct StoredPost {
    thread_id: i64,
    title: String,
    owner_id: Option<i64>,
    owner_name: Option<String>,
    owner_avatar_url: Option<String>,
    product: String,
    forum: String,
    status: String,
    message_count: i64,
    created_at: i64,
    updated_at: i64,
    archived: bool,
    locked: bool,
}

pub async fn list(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Json<PostList> {
    Json(
        load(&state, parameters)
            .await
            .expect("failed to load support posts"),
    )
}

pub async fn detail(
    State(state): State<Arc<BotState>>,
    Path(id): Path<i64>,
) -> Result<Json<PostDetail>, StatusCode> {
    load_detail(&state, id)
        .await
        .expect("failed to load support post details")
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn load(state: &BotState, parameters: Parameters) -> Result<PostList> {
    let page_size = parameters.page_size.clamp(5, 20);
    let page = parameters.page.max(1);
    let product = if state.config.products.contains_key(&parameters.product) {
        parameters.product.as_str()
    } else {
        "all"
    };
    let status = normalized_status(&parameters.status);
    let query = format!("%{}%", parameters.query.trim().to_lowercase());
    let condition = "(? = 'all' OR product = ?) AND (? = 'all' OR status = ?) AND (? = '%%' OR lower(title || ' ' || COALESCE(owner_name, '') || ' ' || product || ' ' || forum) LIKE ?)";
    let count_sql = format!("SELECT COUNT(*) FROM support_posts WHERE {condition}");
    let total = sqlx::query_scalar(&count_sql)
        .bind(product)
        .bind(product)
        .bind(status)
        .bind(status)
        .bind(&query)
        .bind(&query)
        .fetch_one(&state.database)
        .await?;
    let order = match parameters.sort.as_str() {
        "oldest" => "updated_at ASC",
        "title" => "title COLLATE NOCASE ASC",
        "product" => "product COLLATE NOCASE ASC, updated_at DESC",
        _ => "updated_at DESC",
    };
    let sql = format!(
        "SELECT thread_id, title, owner_id, owner_name, owner_avatar_url, product, forum, status, message_count, created_at, updated_at, archived, locked FROM support_posts WHERE {condition} ORDER BY {order} LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query_as::<_, StoredPost>(&sql)
        .bind(product)
        .bind(product)
        .bind(status)
        .bind(status)
        .bind(&query)
        .bind(&query)
        .bind(page_size)
        .bind((page - 1) * page_size)
        .fetch_all(&state.database)
        .await?;
    let guild_id = state.guild_id.get();
    let items = rows.into_iter().map(|row| present(row, guild_id)).collect();
    Ok(PostList {
        items,
        products: state.config.products.keys().cloned().collect(),
        page,
        page_size,
        total,
    })
}

async fn load_detail(state: &BotState, id: i64) -> Result<Option<PostDetail>> {
    let row = sqlx::query_as::<_, StoredPost>("SELECT thread_id, title, owner_id, owner_name, owner_avatar_url, product, forum, status, message_count, created_at, updated_at, archived, locked FROM support_posts WHERE thread_id = ?")
        .bind(id).fetch_optional(&state.database).await?;
    let Some(row) = row else { return Ok(None) };
    let scheduled_close_at =
        sqlx::query_scalar("SELECT close_at FROM scheduled_post_closures WHERE thread_id = ?")
            .bind(id)
            .fetch_optional(&state.database)
            .await?;
    let incomplete_close_at =
        sqlx::query_scalar("SELECT close_at FROM incomplete_post_tasks WHERE thread_id = ?")
            .bind(id)
            .fetch_optional(&state.database)
            .await?;
    let recovery = sqlx::query_as::<_, (i64, String)>(
        "SELECT close_at, reason FROM post_recovery_tasks WHERE thread_id = ?",
    )
    .bind(id)
    .fetch_optional(&state.database)
    .await?;
    let solved_suggested_at =
        sqlx::query_scalar("SELECT suggested_at FROM solved_suggestions WHERE thread_id = ?")
            .bind(id)
            .fetch_optional(&state.database)
            .await?;
    let private_details_pending = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM private_detail_requests WHERE thread_id = ?",
    )
    .bind(id)
    .fetch_one(&state.database)
    .await?
        > 0;
    let developer_review_pending = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM developer_review_requests WHERE thread_id = ?",
    )
    .bind(id)
    .fetch_one(&state.database)
    .await?
        > 0;
    Ok(Some(PostDetail {
        post: present(row, state.guild_id.get()),
        scheduled_close_at,
        incomplete_close_at,
        recovery_close_at: recovery.as_ref().map(|(close_at, _)| *close_at),
        recovery_reason: recovery.map(|(_, reason)| reason),
        solved_suggested_at,
        private_details_pending,
        developer_review_pending,
    }))
}

fn present(row: StoredPost, guild_id: u64) -> PostRecord {
    PostRecord {
        id: row.thread_id.to_string(),
        discord_url: format!("https://discord.com/channels/{guild_id}/{}", row.thread_id),
        title: row.title,
        owner: row.owner_name.unwrap_or_else(|| {
            row.owner_id
                .map_or_else(|| "Unknown owner".to_owned(), |id| format!("User {id}"))
        }),
        avatar_url: row.owner_avatar_url,
        product: row.product,
        forum: row.forum,
        status: row.status,
        message_count: row.message_count,
        created_at: row.created_at,
        updated_at: row.updated_at,
        archived: row.archived,
        locked: row.locked,
    }
}

fn normalized_status(status: &str) -> &str {
    match status {
        "Open" | "Solved" | "Developer review" | "Waiting for reply" | "Unanswered" => status,
        _ => "all",
    }
}
