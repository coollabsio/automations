use crate::{bot::State as BotState, database::verification};
use axum::{Json, extract::State, response::IntoResponse};
use serde_json::{Value, json};
use std::sync::Arc;

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let attempts = verification::attempts(&state.database).await?;
    let today = now() / 86_400 * 86_400;
    let verified_today = attempts
        .iter()
        .filter(|attempt| attempt.result == "verified" && attempt.completed_at >= today)
        .count();
    let failed_today = attempts
        .iter()
        .filter(|attempt| attempt.result == "failed" && attempt.completed_at >= today)
        .count();
    let completed = attempts.len();
    let successful = attempts
        .iter()
        .filter(|attempt| attempt.result == "verified")
        .count();
    let average_seconds = if successful == 0 {
        0
    } else {
        attempts
            .iter()
            .filter(|attempt| attempt.result == "verified")
            .filter_map(|attempt| {
                attempt
                    .joined_at
                    .map(|joined| attempt.completed_at.saturating_sub(joined))
            })
            .sum::<i64>()
            / successful as i64
    };
    let history = sqlx::query_as::<_, (i64, String, i64)>("SELECT (completed_at / 86400) * 86400 AS day, result, COUNT(*) FROM verification_attempts GROUP BY day, result ORDER BY day")
        .fetch_all(&state.database).await?;
    Ok(Json(json!({
        "summary": { "enabled": state.config.verification.enabled, "verifiedToday": verified_today, "failedToday": failed_today, "completionRate": if completed == 0 { 0.0 } else { successful as f64 / completed as f64 * 100.0 }, "averageSeconds": average_seconds },
        "successfulHistory": history.iter().filter(|(_, result, _)| result == "verified").map(|(day, _, count)| json!({ "timestamp": day * 1000, "value": count })).collect::<Vec<_>>(),
        "failedHistory": history.iter().filter(|(_, result, _)| result == "failed").map(|(day, _, count)| json!({ "timestamp": day * 1000, "value": count })).collect::<Vec<_>>(),
        "attempts": attempts.into_iter().map(|attempt| json!({ "id": attempt.id.to_string(), "user": attempt.user_name, "userId": attempt.user_id.to_string(), "avatarUrl": attempt.avatar_url, "result": if attempt.result == "verified" { "Verified" } else { "Failed" }, "joinedAt": attempt.joined_at, "completedAt": attempt.completed_at, "error": attempt.error })).collect::<Vec<_>>(),
        "configuration": { "enabled": state.config.verification.enabled, "channelId": state.config.verification.channel_id()?.map(|id| id.to_string()), "roleId": state.config.verification.role_id()?.to_string() }
    })))
}
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub struct ApiError(anyhow::Error);
impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": self.0.to_string() })),
        )
            .into_response()
    }
}
