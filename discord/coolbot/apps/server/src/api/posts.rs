use std::sync::Arc;

use anyhow::Result;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serenity::all::ChannelId;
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
    developer_review_types: Vec<ReviewType>,
    timeline: Vec<TimelineEvent>,
}

#[derive(Serialize)]
struct ReviewType {
    key: String,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimelineEvent {
    kind: String,
    description: String,
    occurred_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionRequest {
    action: String,
    user_type: Option<String>,
    user_id: Option<String>,
}

#[derive(Serialize)]
pub struct ActionResult {
    message: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewMember {
    id: String,
    name: String,
    avatar_url: String,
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

pub async fn action(
    State(state): State<Arc<BotState>>,
    Path(id): Path<u64>,
    Json(request): Json<ActionRequest>,
) -> Result<Json<ActionResult>, (StatusCode, String)> {
    let ctx = state.dashboard_context().map_err(internal_error)?;
    let thread_id = ChannelId::new(id);
    let result = match request.action.as_str() {
        "solve" => crate::bot::solved_workflow::dashboard(ctx, &state, thread_id).await,
        "suggest-solved" => crate::bot::suggest_solved::dashboard(ctx, &state, thread_id).await,
        "request-details" => crate::bot::incomplete_post::dashboard(ctx, &state, thread_id).await,
        "developer-review" => {
            let user_type = request.user_type.as_deref().ok_or((
                StatusCode::BAD_REQUEST,
                "A developer-review user type is required.".to_owned(),
            ))?;
            crate::bot::developer_review::dashboard(ctx, &state, thread_id, user_type).await
        }
        "developer-review-request" => {
            let user_type = request.user_type.as_deref().ok_or((
                StatusCode::BAD_REQUEST,
                "A developer-review user type is required.".to_owned(),
            ))?;
            let user_id = request
                .user_id
                .as_deref()
                .and_then(|id| id.parse().ok())
                .map(serenity::all::UserId::new)
                .ok_or((
                    StatusCode::BAD_REQUEST,
                    "A valid post follower is required.".to_owned(),
                ))?;
            crate::bot::developer_review::dashboard_request_details(
                ctx, &state, thread_id, user_type, user_id,
            )
            .await
        }
        _ => return Err((StatusCode::BAD_REQUEST, "Unknown post action.".to_owned())),
    };
    result.map_err(|error| (StatusCode::BAD_REQUEST, format!("{error:#}")))?;
    let timeline = match request.action.as_str() {
        "suggest-solved" => Some((
            "suggestion",
            "A solved suggestion was sent from the dashboard.",
        )),
        "request-details" => Some((
            "information",
            "Additional information was requested from the dashboard.",
        )),
        "developer-review-request" => Some((
            "information",
            "Developer review details were requested from a post follower.",
        )),
        _ => None,
    };
    if let Some((kind, description)) = timeline {
        crate::database::post_timeline::record(
            &state.database,
            thread_id,
            kind,
            description,
            unix_timestamp(),
        )
        .await
        .map_err(internal_error)?;
    }
    state.notify_post_update();
    let message = match request.action.as_str() {
        "solve" => "Post marked as solved.",
        "suggest-solved" => "Solved suggestion sent.",
        "request-details" => "Information request sent.",
        "developer-review" => "Developers alerted.",
        "developer-review-request" => "Developer review details requested.",
        _ => "Action completed.",
    };
    let context = thread_id.to_string();
    let url = format!(
        "https://discord.com/channels/{}/{thread_id}",
        state.guild_id
    );
    state
        .record_log(crate::database::activity_logs::NewEntry {
            summary: message,
            level: "information",
            feature: "Post workflow",
            actor: "Dashboard",
            context: &context,
            details: message,
            url: Some(&url),
        })
        .await
        .map_err(internal_error)?;
    Ok(Json(ActionResult { message }))
}

pub async fn review_members(
    State(state): State<Arc<BotState>>,
    Path(id): Path<u64>,
) -> Result<Json<Vec<ReviewMember>>, (StatusCode, String)> {
    let members = crate::bot::developer_review::dashboard_members(
        state.dashboard_context().map_err(internal_error)?,
        &state,
        ChannelId::new(id),
    )
    .await
    .map_err(internal_error)?;
    Ok(Json(
        members
            .into_iter()
            .map(|member| ReviewMember {
                id: member.id.to_string(),
                name: member.name,
                avatar_url: member.avatar_url,
            })
            .collect(),
    ))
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
        "SELECT (SELECT COUNT(*) FROM developer_review_requests WHERE thread_id = ?) + (SELECT COUNT(*) FROM developer_review_alerts WHERE thread_id = ?)",
    )
    .bind(id)
    .bind(id)
    .fetch_one(&state.database)
    .await?
        > 0;
    let timeline = crate::database::post_timeline::list(&state.database, id)
        .await?
        .into_iter()
        .map(|event| TimelineEvent {
            kind: event.kind,
            description: event.description,
            occurred_at: event.occurred_at,
        })
        .collect();
    let developer_review_types = state
        .config
        .products
        .get(&row.product)
        .and_then(|product| product.developer_review.as_ref())
        .map(|review| {
            review
                .user_types
                .iter()
                .map(|(key, value)| ReviewType {
                    key: key.clone(),
                    label: value.label.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(PostDetail {
        post: present(row, state.guild_id.get()),
        scheduled_close_at,
        incomplete_close_at,
        recovery_close_at: recovery.as_ref().map(|(close_at, _)| *close_at),
        recovery_reason: recovery.map(|(_, reason)| reason),
        solved_suggested_at,
        private_details_pending,
        developer_review_pending,
        developer_review_types,
        timeline,
    }))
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
