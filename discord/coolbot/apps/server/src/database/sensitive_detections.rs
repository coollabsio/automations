use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, FromRow)]
pub struct Detection {
    pub message_id: i64,
    pub channel_id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub categories_json: String,
    pub sources_json: String,
    pub dm_delivered: bool,
    pub message_url: String,
    pub detected_at: i64,
    pub updated_at: i64,
}

pub async fn categories(pool: &SqlitePool, message_id: u64) -> Result<Vec<String>> {
    let value = sqlx::query_scalar::<_, String>(
        "SELECT categories_json FROM sensitive_detections WHERE message_id = ?",
    )
    .bind(message_id as i64)
    .fetch_optional(pool)
    .await?;
    Ok(value
        .map(|value| serde_json::from_str(&value))
        .transpose()?
        .unwrap_or_default())
}

#[allow(clippy::too_many_arguments)]
pub async fn record(
    pool: &SqlitePool,
    message_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    categories: &[String],
    sources: &[String],
    dm_delivered: bool,
    message_url: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO sensitive_detections (message_id, channel_id, user_id, user_name, avatar_url, categories_json, sources_json, dm_delivered, message_url) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(message_id) DO UPDATE SET user_name = excluded.user_name, avatar_url = excluded.avatar_url, categories_json = excluded.categories_json, sources_json = excluded.sources_json, dm_delivered = excluded.dm_delivered, updated_at = unixepoch()")
        .bind(message_id as i64).bind(channel_id as i64).bind(user_id as i64).bind(user_name)
        .bind(avatar_url).bind(serde_json::to_string(categories)?).bind(serde_json::to_string(sources)?)
        .bind(dm_delivered).bind(message_url).execute(pool).await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Detection>> {
    Ok(
        sqlx::query_as("SELECT * FROM sensitive_detections ORDER BY detected_at DESC")
            .fetch_all(pool)
            .await?,
    )
}

pub async fn is_ignored(pool: &SqlitePool, channel_id: u64, user_id: u64) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM sensitive_scanner_ignores WHERE ((scope = 'channel' AND target_id = ?) OR (scope = 'user' AND target_id = ?)) AND (expires_at IS NULL OR expires_at > unixepoch()))")
        .bind(channel_id as i64)
        .bind(user_id as i64)
        .fetch_one(pool)
        .await?)
}

pub async fn ignore(
    pool: &SqlitePool,
    scope: &str,
    target_id: u64,
    expires_at: Option<i64>,
    created_by: u64,
) -> Result<()> {
    sqlx::query("INSERT INTO sensitive_scanner_ignores (scope, target_id, expires_at, created_by) VALUES (?, ?, ?, ?) ON CONFLICT(scope, target_id) DO UPDATE SET expires_at = excluded.expires_at, created_by = excluded.created_by, created_at = unixepoch()")
        .bind(scope)
        .bind(target_id as i64)
        .bind(expires_at)
        .bind(created_by as i64)
        .execute(pool)
        .await?;
    Ok(())
}
