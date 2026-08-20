use std::sync::Arc;

use axum::{Json, extract::State, response::IntoResponse};
use serde_json::{Value, json};

use crate::{bot::State as BotState, database::self_roles};

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let events = self_roles::events(&state.database).await?;
    let today = now() / 86_400 * 86_400;
    let additions_today = events
        .iter()
        .filter(|event| event.action == "added" && event.created_at >= today)
        .count();
    let removals_today = events
        .iter()
        .filter(|event| event.action != "added" && event.created_at >= today)
        .count();
    let unique_members = events
        .iter()
        .map(|event| event.user_id)
        .collect::<std::collections::HashSet<_>>()
        .len();
    let history = sqlx::query_as::<_, (i64, i64)>("SELECT (created_at / 86400) * 86400 AS day, COUNT(*) FROM self_role_events GROUP BY day ORDER BY day")
        .fetch_all(&state.database)
        .await?;
    let groups = state
        .config
        .self_roles
        .groups
        .iter()
        .map(|(key, group)| {
            let mut roles = group
                .roles
                .iter()
                .map(|(role_key, role)| {
                    json!({
                        "key": role_key,
                        "label": role.label,
                        "description": role.description,
                        "accessSummary": role.access_summary,
                        "roleId": role.role_id().map(|id| id.to_string()).unwrap_or_default()
                    })
                })
                .collect::<Vec<_>>();
            if let Some(claim) = &group.contributor_claim {
                roles.push(json!({
                    "key": "contributor",
                    "label": claim.label,
                    "description": claim.description,
                    "accessSummary": null,
                    "roleId": state.config.contributors.role_id().map(|id| id.to_string()).unwrap_or_default()
                }));
            }
            json!({
                "key": key,
                "label": group.label,
                "roles": roles
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "summary": {
            "enabled": state.config.self_roles.enabled,
            "additionsToday": additions_today,
            "removalsToday": removals_today,
            "uniqueMembers": unique_members,
            "groups": groups.len(),
            "roles": state.config.self_roles.groups.values().map(|group| group.roles.len() + usize::from(group.contributor_claim.is_some())).sum::<usize>()
        },
        "history": history.into_iter().map(|(day, count)| json!({ "timestamp": day * 1000, "value": count })).collect::<Vec<_>>(),
        "events": events.into_iter().map(|event| json!({
            "id": event.id.to_string(),
            "user": event.user_name,
            "userId": event.user_id.to_string(),
            "avatarUrl": event.avatar_url,
            "group": event.group_label,
            "role": event.role_label,
            "action": match event.action.as_str() { "added" => "Added", "removed" => "Removed", _ => "Removed all" },
            "createdAt": event.created_at
        })).collect::<Vec<_>>(),
        "configuration": {
            "enabled": state.config.self_roles.enabled,
            "channelId": state.config.self_roles.channel_id()?.map(|id| id.to_string()),
            "groups": groups
        }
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
