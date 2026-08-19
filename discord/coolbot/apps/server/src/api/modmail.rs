use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use serenity::all::UserId;

use crate::{
    bot::State as BotState,
    config::{ActivityType, PresenceStatus},
    database::modmail,
};

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let tickets = modmail::tickets(&state.database).await?;
    let blacklist = modmail::blacklist_entries(&state.database).await?;
    let open = tickets
        .iter()
        .filter(|ticket| ticket.status == "open")
        .count();
    let closed = tickets
        .iter()
        .filter(|ticket| ticket.status == "closed")
        .count();
    Ok(Json(json!({
        "summary": { "enabled": state.config.modmail.enabled, "open": open, "closed": closed, "blacklisted": blacklist.len(), "latestAt": tickets.first().map(|ticket| ticket.opened_at) },
        "tickets": tickets.into_iter().map(ticket_json).collect::<Vec<_>>(),
        "blacklist": blacklist.into_iter().map(|entry| json!({ "userId": entry.user_id.to_string(), "user": entry.user_name, "reason": entry.reason, "createdBy": entry.created_by.to_string(), "createdAt": entry.created_at })).collect::<Vec<_>>(),
        "configuration": { "enabled": state.config.modmail.enabled, "guildId": state.guild_id.to_string(), "presenceStatus": presence_name(state.config.modmail.presence.status), "activity": format!("{} {}", activity_name(state.config.modmail.presence.activity.kind), state.config.modmail.presence.activity.text), "presenceReconcileMinutes": state.config.modmail.presence.reconcile_minutes, "forumChannelId": state.config.modmail.forum_channel_id()?.to_string(), "authorizedRoleId": state.config.modmail.authorized_role_id()?.to_string(), "unansweredTagId": state.config.modmail.unanswered_tag_id()?.to_string(), "waitingForReplyTagId": state.config.modmail.waiting_for_reply_tag_id()?.to_string(), "solvedTagId": state.config.modmail.solved_tag_id()?.to_string(), "needsAttentionTagId": state.config.modmail.needs_attention_tag_id()?.to_string() }
    })))
}

fn presence_name(status: PresenceStatus) -> &'static str {
    match status {
        PresenceStatus::Online => "Online",
        PresenceStatus::Idle => "Idle",
        PresenceStatus::DoNotDisturb => "Do not disturb",
        PresenceStatus::Invisible => "Invisible",
    }
}

fn activity_name(activity: ActivityType) -> &'static str {
    match activity {
        ActivityType::Playing => "Playing",
        ActivityType::Watching => "Watching",
        ActivityType::Listening => "Listening to",
        ActivityType::Competing => "Competing in",
    }
}

pub async fn close(
    State(state): State<Arc<BotState>>,
    Path(ticket_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    crate::bot::modmail::close_from_dashboard(&state, ticket_id).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn unblacklist(
    State(state): State<Arc<BotState>>,
    Path(user_id): Path<u64>,
) -> Result<Json<Value>, ApiError> {
    modmail::unblacklist(&state.database, user_id).await?;
    state.notify_modmail_update();
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct BlacklistRequest {
    user_id: String,
    reason: Option<String>,
}

pub async fn blacklist(
    State(state): State<Arc<BotState>>,
    Json(request): Json<BlacklistRequest>,
) -> Result<Json<Value>, ApiError> {
    let user_id = request.user_id.parse::<u64>()?;
    let user = state
        .modmail_context()?
        .http
        .get_user(UserId::new(user_id))
        .await?;
    modmail::blacklist(
        &state.database,
        user_id,
        user.display_name(),
        request
            .reason
            .as_deref()
            .filter(|reason| !reason.trim().is_empty()),
        0,
    )
    .await?;
    if let Some(ticket) = modmail::active_ticket(&state.database, user_id).await? {
        crate::bot::modmail::close_blacklisted_from_dashboard(&state, ticket.id).await?;
    }
    state.notify_modmail_update();
    Ok(Json(json!({ "ok": true })))
}

fn ticket_json(ticket: modmail::Ticket) -> Value {
    json!({
        "id": ticket.id.to_string(), "userId": ticket.user_id.to_string(), "user": ticket.user_name,
        "avatarUrl": ticket.avatar_url, "threadId": ticket.thread_id.to_string(), "status": if ticket.status == "open" { "Open" } else { "Closed" }, "workflowState": ticket.workflow_state,
        "openedAt": ticket.opened_at, "closedAt": ticket.closed_at, "closedBy": ticket.closed_by.map(|id| id.to_string())
    })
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
