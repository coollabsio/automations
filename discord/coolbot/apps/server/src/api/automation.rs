use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::{
    bot::{State as BotState, automation},
    database::automation as database,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagesSnapshot {
    enabled: bool,
    rules: Vec<MessageRule>,
    activity: Vec<MessageActivity>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationSnapshot {
    enabled: bool,
    timeout_hours: u64,
    cleanup_minutes: u64,
    report_channel_id: Option<String>,
    report_role_id: Option<String>,
    rules: Vec<ModerationRule>,
    activity: Vec<ModerationActivity>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRule {
    id: String,
    name: String,
    pattern: String,
    response: String,
    cooldown_minutes: i64,
    enabled: bool,
    matches: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationRule {
    id: String,
    name: String,
    pattern: String,
    reason: String,
    enabled: bool,
    matches: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageActivity {
    id: String,
    rule: String,
    user_id: String,
    member: String,
    avatar_url: Option<String>,
    channel_id: String,
    channel: String,
    result: String,
    created_at: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModerationActivity {
    id: String,
    rule: String,
    user_id: String,
    member: String,
    avatar_url: Option<String>,
    channel_id: String,
    channel: String,
    action: String,
    reason: String,
    success: bool,
    error: Option<String>,
    created_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRuleInput {
    name: String,
    pattern: String,
    response: String,
    cooldown_minutes: i64,
    enabled: bool,
}
#[derive(Deserialize)]
pub struct ModerationRuleInput {
    name: String,
    pattern: String,
    reason: String,
    enabled: bool,
}

pub async fn messages(
    State(state): State<Arc<BotState>>,
) -> Result<Json<MessagesSnapshot>, ApiError> {
    let rules = database::autoresponse_rules(&state.database)
        .await
        .map_err(internal)?;
    let activity = database::autoresponse_activity(&state.database)
        .await
        .map_err(internal)?;
    Ok(Json(MessagesSnapshot {
        enabled: state.config.automated_messages.enabled,
        rules: rules
            .into_iter()
            .map(|rule| MessageRule {
                id: rule.id.to_string(),
                name: rule.name,
                pattern: rule.pattern,
                response: rule.response,
                cooldown_minutes: rule.cooldown_minutes,
                enabled: rule.enabled,
                matches: rule.match_count,
            })
            .collect(),
        activity: activity
            .into_iter()
            .map(|row| MessageActivity {
                id: row.id.to_string(),
                rule: row.rule_name,
                user_id: (row.user_id as u64).to_string(),
                member: row.user_name,
                avatar_url: row.avatar_url,
                channel_id: (row.channel_id as u64).to_string(),
                channel: row.channel_name,
                result: row.result,
                created_at: row.created_at,
            })
            .collect(),
    }))
}

pub async fn moderation(
    State(state): State<Arc<BotState>>,
) -> Result<Json<ModerationSnapshot>, ApiError> {
    let config = &state.config.moderation;
    let rules = database::moderation_rules(&state.database)
        .await
        .map_err(internal)?;
    let activity = database::moderation_activity(&state.database)
        .await
        .map_err(internal)?;
    Ok(Json(ModerationSnapshot {
        enabled: config.enabled,
        timeout_hours: config.timeout_hours,
        cleanup_minutes: config.cleanup_minutes,
        report_channel_id: config
            .report_channel_id()
            .map_err(bad_request)?
            .map(|id| id.to_string()),
        report_role_id: config
            .report_role_id()
            .map_err(bad_request)?
            .map(|id| id.to_string()),
        rules: rules
            .into_iter()
            .map(|rule| ModerationRule {
                id: rule.id.to_string(),
                name: rule.name,
                pattern: rule.pattern,
                reason: rule.reason,
                enabled: rule.enabled,
                matches: rule.match_count,
            })
            .collect(),
        activity: activity
            .into_iter()
            .map(|row| ModerationActivity {
                id: row.id.to_string(),
                rule: row.rule_name,
                user_id: (row.user_id as u64).to_string(),
                member: row.user_name,
                avatar_url: row.avatar_url,
                channel_id: (row.channel_id as u64).to_string(),
                channel: row.channel_name,
                action: row.action,
                reason: row.reason,
                success: row.success,
                error: row.error,
                created_at: row.created_at,
            })
            .collect(),
    }))
}

pub async fn create_message(
    State(state): State<Arc<BotState>>,
    Json(input): Json<MessageRuleInput>,
) -> Result<StatusCode, ApiError> {
    validate(&input.name, &input.pattern)?;
    if input.response.trim().is_empty() || input.cooldown_minutes < 0 {
        return Err(bad_request(
            "Response is required and cooldown cannot be negative.",
        ));
    }
    sqlx::query("INSERT INTO autoresponse_rules (name, pattern, response, cooldown_minutes, enabled) VALUES (?, ?, ?, ?, ?)").bind(input.name.trim()).bind(input.pattern.trim()).bind(input.response.trim()).bind(input.cooldown_minutes).bind(input.enabled).execute(&state.database).await.map_err(internal)?;
    changed(&state).await?;
    Ok(StatusCode::CREATED)
}
pub async fn update_message(
    State(state): State<Arc<BotState>>,
    Path(id): Path<i64>,
    Json(input): Json<MessageRuleInput>,
) -> Result<StatusCode, ApiError> {
    validate(&input.name, &input.pattern)?;
    if input.response.trim().is_empty() || input.cooldown_minutes < 0 {
        return Err(bad_request(
            "Response is required and cooldown cannot be negative.",
        ));
    }
    ensure(sqlx::query("UPDATE autoresponse_rules SET name = ?, pattern = ?, response = ?, cooldown_minutes = ?, enabled = ?, updated_at = unixepoch() WHERE id = ?").bind(input.name.trim()).bind(input.pattern.trim()).bind(input.response.trim()).bind(input.cooldown_minutes).bind(input.enabled).bind(id).execute(&state.database).await.map_err(internal)?.rows_affected())?;
    changed(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn delete_message(
    State(state): State<Arc<BotState>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    ensure(
        sqlx::query("DELETE FROM autoresponse_rules WHERE id = ?")
            .bind(id)
            .execute(&state.database)
            .await
            .map_err(internal)?
            .rows_affected(),
    )?;
    changed(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_moderation(
    State(state): State<Arc<BotState>>,
    Json(input): Json<ModerationRuleInput>,
) -> Result<StatusCode, ApiError> {
    validate(&input.name, &input.pattern)?;
    if input.reason.trim().is_empty() {
        return Err(bad_request("Reason is required."));
    }
    sqlx::query(
        "INSERT INTO moderation_rules (name, pattern, reason, enabled) VALUES (?, ?, ?, ?)",
    )
    .bind(input.name.trim())
    .bind(input.pattern.trim())
    .bind(input.reason.trim())
    .bind(input.enabled)
    .execute(&state.database)
    .await
    .map_err(internal)?;
    changed(&state).await?;
    Ok(StatusCode::CREATED)
}
pub async fn update_moderation(
    State(state): State<Arc<BotState>>,
    Path(id): Path<i64>,
    Json(input): Json<ModerationRuleInput>,
) -> Result<StatusCode, ApiError> {
    validate(&input.name, &input.pattern)?;
    if input.reason.trim().is_empty() {
        return Err(bad_request("Reason is required."));
    }
    ensure(sqlx::query("UPDATE moderation_rules SET name = ?, pattern = ?, reason = ?, enabled = ?, updated_at = unixepoch() WHERE id = ?").bind(input.name.trim()).bind(input.pattern.trim()).bind(input.reason.trim()).bind(input.enabled).bind(id).execute(&state.database).await.map_err(internal)?.rows_affected())?;
    changed(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn delete_moderation(
    State(state): State<Arc<BotState>>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    ensure(
        sqlx::query("DELETE FROM moderation_rules WHERE id = ?")
            .bind(id)
            .execute(&state.database)
            .await
            .map_err(internal)?
            .rows_affected(),
    )?;
    changed(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn changed(state: &BotState) -> Result<(), ApiError> {
    automation::refresh(state).await.map_err(internal)?;
    state.notify_message_automation_update();
    Ok(())
}
fn validate(name: &str, pattern: &str) -> Result<(), ApiError> {
    if name.trim().is_empty() || pattern.trim().is_empty() {
        return Err(bad_request("Name and pattern are required."));
    }
    regex::RegexBuilder::new(pattern.trim())
        .case_insensitive(true)
        .build()
        .map_err(|error| bad_request(format!("Invalid regex: {error}")))?;
    Ok(())
}
fn ensure(rows: u64) -> Result<(), ApiError> {
    if rows == 0 {
        Err((StatusCode::NOT_FOUND, "Rule not found.".into()))
    } else {
        Ok(())
    }
}
type ApiError = (StatusCode, String);
fn internal(error: impl std::fmt::Display) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
fn bad_request(error: impl std::fmt::Display) -> ApiError {
    (StatusCode::BAD_REQUEST, error.to_string())
}
