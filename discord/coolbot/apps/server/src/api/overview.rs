use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::bot::State as BotState;

const DAY_SECONDS: i64 = 86_400;

#[derive(Deserialize)]
pub struct Parameters {
    days: Option<u16>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    total_posts: i64,
    solved_posts: i64,
    member_joins: i64,
    member_leaves: i64,
    support_post_history: Vec<Point>,
    recent_activity: Vec<Activity>,
}

#[derive(Serialize, FromRow)]
struct Point {
    timestamp: i64,
    value: i64,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct Activity {
    id: i64,
    event: String,
    product: String,
    status: String,
    occurred_at: i64,
    url: String,
}

pub async fn snapshot(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<Snapshot>, (axum::http::StatusCode, String)> {
    let days = parameters.days.unwrap_or(7).clamp(1, 30);
    let cutoff = unix_timestamp() - i64::from(days) * DAY_SECONDS;
    let total_posts =
        sqlx::query_scalar("SELECT COUNT(*) FROM support_posts WHERE created_at >= ?")
            .bind(cutoff)
            .fetch_one(&state.database)
            .await
            .map_err(internal_error)?;
    let solved_posts = sqlx::query_scalar(
        "SELECT COUNT(*) FROM post_timeline WHERE kind = 'status:solved' AND occurred_at >= ?",
    )
    .bind(cutoff)
    .fetch_one(&state.database)
    .await
    .map_err(internal_error)?;
    let (member_joins, member_leaves) = sqlx::query_as::<_, (i64, i64)>("SELECT COALESCE(SUM(joins), 0), COALESCE(SUM(leaves), 0) FROM member_statistics WHERE day_started_at >= ?")
        .bind(cutoff * 1_000).fetch_one(&state.database).await.map_err(internal_error)?;
    let support_post_history = sqlx::query_as::<_, Point>("SELECT (created_at - created_at % 86400) * 1000 AS timestamp, COUNT(*) AS value FROM support_posts WHERE created_at >= ? GROUP BY timestamp ORDER BY timestamp")
        .bind(cutoff).fetch_all(&state.database).await.map_err(internal_error)?;
    let guild_id = state.guild_id.get();
    let recent_activity = sqlx::query_as::<_, Activity>("SELECT timeline.id, CASE WHEN timeline.kind = 'created' THEN 'Support post created.' ELSE timeline.description END AS event, posts.product, CASE WHEN timeline.kind = 'status:not_solved' OR (timeline.kind = 'status' AND timeline.description LIKE '%Not solved%') THEN 'Not solved' WHEN timeline.kind = 'status:solved' OR (timeline.kind = 'status' AND timeline.description LIKE '%Solved%') THEN 'Solved' WHEN timeline.kind = 'status:unanswered' OR (timeline.kind = 'status' AND timeline.description LIKE '%Unanswered%') THEN 'Unanswered' WHEN timeline.kind = 'status:waiting_for_reply' OR (timeline.kind = 'status' AND timeline.description LIKE '%Waiting for reply%') THEN 'Waiting for reply' WHEN timeline.kind = 'status:developer_review' OR (timeline.kind = 'status' AND timeline.description LIKE '%Developer review%') THEN 'Developer review' WHEN timeline.kind = 'created' THEN 'Created' WHEN timeline.kind = 'suggestion' THEN 'Suggested' WHEN timeline.kind = 'information' THEN 'Information' ELSE 'Updated' END AS status, timeline.occurred_at, 'https://discord.com/channels/' || ? || '/' || posts.thread_id AS url FROM post_timeline timeline JOIN support_posts posts ON posts.thread_id = timeline.thread_id ORDER BY timeline.occurred_at DESC, timeline.id DESC LIMIT 10")
        .bind(guild_id as i64).fetch_all(&state.database).await.map_err(internal_error)?;
    Ok(Json(Snapshot {
        total_posts,
        solved_posts,
        member_joins,
        member_leaves,
        support_post_history,
        recent_activity,
    }))
}

fn unix_timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn internal_error(error: impl std::fmt::Display) -> (axum::http::StatusCode, String) {
    (
        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
        error.to_string(),
    )
}
