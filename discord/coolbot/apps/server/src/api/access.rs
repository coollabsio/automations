use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{bot::State as BotState, database::dashboard_auth};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessSnapshot {
    users: Vec<AccessUser>,
    sessions: Vec<AccessSession>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessUser {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
    active_sessions: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessSession {
    id: String,
    user_id: String,
    display_name: String,
    avatar_url: Option<String>,
    created_at: i64,
    last_seen_at: i64,
    expires_at: i64,
    current: bool,
}

pub async fn snapshot(State(state): State<Arc<BotState>>, headers: HeaderMap) -> Response {
    match build_snapshot(&state, &headers).await {
        Ok(snapshot) => Json(snapshot).into_response(),
        Err(error) => {
            tracing::error!(%error, "Dashboard access snapshot failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn build_snapshot(state: &BotState, headers: &HeaderMap) -> anyhow::Result<AccessSnapshot> {
    let sessions = dashboard_auth::active_sessions(&state.database).await?;
    let current = super::auth::current_session_hash(state, headers);
    let mut users = Vec::new();
    for user_id in state.config.dashboard_auth.allowed_user_ids()? {
        let member = state
            .guild_id
            .member(&state.dashboard_context()?.http, user_id)
            .await
            .ok();
        let active_sessions = sessions
            .iter()
            .filter(|session| session.user_id == user_id.to_string())
            .count();
        users.push(AccessUser {
            id: user_id.to_string(),
            display_name: member
                .as_ref()
                .map(|member| member.display_name().to_owned())
                .unwrap_or_else(|| "Unknown member".to_owned()),
            avatar_url: member.and_then(|member| member.user.avatar_url()),
            active_sessions,
        });
    }
    Ok(AccessSnapshot {
        users,
        sessions: sessions
            .into_iter()
            .map(|session| AccessSession {
                current: current.as_deref() == Some(&session.token_hash),
                id: session.token_hash,
                user_id: session.user_id,
                display_name: session.display_name,
                avatar_url: session.avatar_url,
                created_at: session.created_at,
                last_seen_at: session.last_seen_at,
                expires_at: session.expires_at,
            })
            .collect(),
    })
}

pub async fn revoke_session(
    State(state): State<Arc<BotState>>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Response {
    if super::auth::current_session_hash(&state, &headers).as_deref() == Some(&session_id) {
        return (
            StatusCode::CONFLICT,
            "Use sign out to end the current session",
        )
            .into_response();
    }
    match dashboard_auth::delete_session(&state.database, &session_id).await {
        Ok(()) => {
            state.notify_access_update();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => {
            tracing::error!(%error, "Dashboard session revocation failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn revoke_user_sessions(
    State(state): State<Arc<BotState>>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Response {
    let current_user = super::auth::current_session_hash(&state, &headers);
    let sessions = match dashboard_auth::active_sessions(&state.database).await {
        Ok(sessions) => sessions,
        Err(error) => {
            tracing::error!(%error, "Dashboard sessions could not be loaded for revocation");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    if sessions.iter().any(|session| {
        session.user_id == user_id && current_user.as_deref() == Some(&session.token_hash)
    }) {
        return (
            StatusCode::CONFLICT,
            "Use sign out to end your current session",
        )
            .into_response();
    }
    match dashboard_auth::delete_user_sessions(&state.database, &user_id).await {
        Ok(_) => {
            state.notify_access_update();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => {
            tracing::error!(%error, "Dashboard user session revocation failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
