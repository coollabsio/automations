use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::bot::State as BotState;

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    status: String,
    sort: String,
    page: u32,
    page_size: u32,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            status: "all".to_owned(),
            sort: "newest".to_owned(),
            page: 1,
            page_size: 10,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewList {
    items: Vec<Review>,
    page: u32,
    page_size: u32,
    total: i64,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    id: String,
    title: String,
    owner: String,
    avatar_url: Option<String>,
    product: String,
    user_type: String,
    status: String,
    requested_at: i64,
    updated_at: i64,
    discord_url: String,
}

pub async fn list(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<ReviewList>, (StatusCode, String)> {
    let page = parameters.page.max(1);
    let page_size = parameters.page_size.clamp(5, 20);
    let status = match parameters.status.as_str() {
        "active" | "waiting" | "alerted" | "resolved" => parameters.status.as_str(),
        _ => "all",
    };
    let pattern = format!("%{}%", parameters.query.trim());
    let base = "SELECT CAST(sp.thread_id AS TEXT) AS id, sp.title, COALESCE(sp.owner_name, 'Unknown') AS owner, sp.owner_avatar_url AS avatar_url, sp.product, review.user_type, review.status, review.requested_at, MAX(sp.updated_at, COALESCE(review.resolved_at, 0)) AS updated_at, 'https://discord.com/channels/' || ? || '/' || sp.thread_id || '/' || sp.thread_id AS discord_url FROM support_posts sp JOIN developer_review_history review ON review.thread_id = sp.thread_id WHERE (? = 'all' OR (? = 'active' AND review.status != 'resolved') OR review.status = ?) AND (? = '%%' OR sp.title LIKE ? OR COALESCE(sp.owner_name, '') LIKE ? OR sp.product LIKE ? OR review.user_type LIKE ?)";
    let order = match parameters.sort.as_str() {
        "oldest" => "requested_at ASC",
        "activity" => "updated_at DESC",
        _ => "requested_at DESC",
    };
    let rows_sql = format!("{base} ORDER BY {order} LIMIT ? OFFSET ?");
    let items = sqlx::query_as::<_, Review>(&rows_sql)
        .bind(state.guild_id.to_string())
        .bind(status)
        .bind(status)
        .bind(status)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(page_size as i64)
        .bind(((page - 1) * page_size) as i64)
        .fetch_all(&state.database)
        .await
        .map_err(internal_error)?;
    let count_sql = "SELECT COUNT(*) FROM support_posts sp JOIN developer_review_history review ON review.thread_id = sp.thread_id WHERE (? = 'all' OR (? = 'active' AND review.status != 'resolved') OR review.status = ?) AND (? = '%%' OR sp.title LIKE ? OR COALESCE(sp.owner_name, '') LIKE ? OR sp.product LIKE ? OR review.user_type LIKE ?)";
    let total = sqlx::query_scalar::<_, i64>(count_sql)
        .bind(status)
        .bind(status)
        .bind(status)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(&state.database)
        .await
        .map_err(internal_error)?;
    Ok(Json(ReviewList {
        items,
        page,
        page_size,
        total,
    }))
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
