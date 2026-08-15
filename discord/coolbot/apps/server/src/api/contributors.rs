use std::sync::Arc;

use anyhow::Result;
use axum::{Json, extract::State};
use serde_json::{Value, json};

use crate::{bot::State as BotState, database::contributors};

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let claims = contributors::claims(&state.database).await?;
    let repositories = contributors::repositories(&state.database).await?;
    let today = unix_day_start();
    let history = sqlx::query_as::<_, (i64, i64)>("SELECT (granted_at / 86400) * 86400 AS day, COUNT(*) FROM contributor_claims GROUP BY day ORDER BY day")
        .fetch_all(&state.database).await?;
    let last_sync = repositories
        .iter()
        .filter_map(|repository| repository.last_synced_at)
        .max();
    Ok(Json(json!({
        "summary": {
            "roleHolders": claims.len(),
            "githubVerified": claims.iter().filter(|claim| claim.github_username.is_some()).count(),
            "manualGrants": claims.iter().filter(|claim| claim.granted_through == "Manual").count(),
            "claimsToday": claims.iter().filter(|claim| claim.granted_at >= today).count(),
            "repositories": state.config.contributors.repositories.len(),
            "lastSyncAt": last_sync,
        },
        "history": history.into_iter().map(|(timestamp, value)| json!({ "timestamp": timestamp * 1000, "value": value })).collect::<Vec<_>>(),
        "contributors": claims.into_iter().map(|claim| json!({
            "id": claim.discord_user_id.to_string(), "discordId": claim.discord_user_id.to_string(),
            "discord": claim.discord_name, "avatarUrl": claim.avatar_url,
            "github": claim.github_username, "repositories": claim.repository_count,
            "grantedBy": claim.granted_through, "grantedAt": claim.granted_at,
        })).collect::<Vec<_>>(),
        "repositories": repositories.into_iter().map(|repository| json!({
            "name": repository.repository, "contributors": repository.contributor_count,
            "lastSyncAt": repository.last_synced_at, "state": repository.status,
            "error": repository.error,
        })).collect::<Vec<_>>(),
        "configuration": {
            "enabled": state.config.contributors.enabled,
            "roleId": state.config.contributors.role_id()?.to_string(),
            "repositoryCount": state.config.contributors.repositories.len(),
            "syncHours": state.config.contributors.sync_hours,
            "verificationExpiryMinutes": state.config.contributors.verification_expiry_minutes,
        }
    })))
}

pub async fn sync(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let count = state.sync_contributors().await?;
    Ok(Json(json!({ "contributors": count })))
}

fn unix_day_start() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    now / 86_400 * 86_400
}

pub struct ApiError(anyhow::Error);
impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}
impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": self.0.to_string() })),
        )
            .into_response()
    }
}
