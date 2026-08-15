use anyhow::{Context, Result};
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, Debug, FromRow)]
pub struct Page {
    pub id: String,
    pub requester_id: i64,
    pub requester_name: String,
    pub requester_avatar_url: Option<String>,
    pub channel_id: i64,
    pub message_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub priority: i64,
    pub status: String,
    pub response: Option<String>,
    pub created_at: i64,
    pub expires_at: i64,
}

pub async fn insert(pool: &SqlitePool, page: &Page) -> Result<()> {
    sqlx::query("INSERT INTO pages (id, requester_id, requester_name, requester_avatar_url, channel_id, title, description, priority, status, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&page.id).bind(page.requester_id).bind(&page.requester_name).bind(&page.requester_avatar_url).bind(page.channel_id).bind(&page.title)
        .bind(&page.description).bind(page.priority).bind(&page.status).bind(page.created_at)
        .bind(page.expires_at).execute(pool).await.context("failed to save page")?;
    Ok(())
}

pub async fn recent_matching(pool: &SqlitePool, title: &str, since: i64) -> Result<Option<Page>> {
    sqlx::query_as("SELECT id, requester_id, requester_name, requester_avatar_url, channel_id, message_id, title, description, priority, status, response, created_at, expires_at, acknowledged_at FROM pages WHERE lower(title) = lower(?) AND created_at >= ? AND status IN ('sending', 'pending', 'acknowledged') ORDER BY created_at DESC LIMIT 1")
        .bind(title.trim()).bind(since).fetch_optional(pool).await.context("failed to check recent pages")
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<Page>> {
    sqlx::query_as("SELECT id, requester_id, requester_name, requester_avatar_url, channel_id, message_id, title, description, priority, status, response, created_at, expires_at, acknowledged_at FROM pages WHERE id = ?")
        .bind(id).fetch_optional(pool).await.context("failed to load page")
}

pub async fn mark_pending(pool: &SqlitePool, id: &str, message_id: u64) -> Result<()> {
    sqlx::query("UPDATE pages SET status = 'pending', message_id = ? WHERE id = ?")
        .bind(message_id as i64)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_status(pool: &SqlitePool, id: &str, status: &str) -> Result<()> {
    sqlx::query("UPDATE pages SET status = ? WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn claim_acknowledgement(pool: &SqlitePool, id: &str) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE pages SET status = 'acknowledging' WHERE id = ? AND status = 'pending'",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn finish_acknowledgement(
    pool: &SqlitePool,
    id: &str,
    response: &str,
    event_id: &str,
) -> Result<()> {
    sqlx::query("UPDATE pages SET status = 'acknowledged', response = ?, ntfy_event_id = ?, acknowledged_at = unixepoch() WHERE id = ? AND status = 'acknowledging'")
        .bind(response).bind(event_id).bind(id).execute(pool).await?;
    Ok(())
}

pub async fn expired(pool: &SqlitePool) -> Result<Vec<Page>> {
    sqlx::query_as("SELECT id, requester_id, requester_name, requester_avatar_url, channel_id, message_id, title, description, priority, status, response, created_at, expires_at, acknowledged_at FROM pages WHERE status = 'pending' AND expires_at <= unixepoch()")
        .fetch_all(pool).await.context("failed to load expired pages")
}

pub async fn cursor(pool: &SqlitePool) -> Result<Option<String>> {
    sqlx::query_scalar("SELECT value FROM paging_state WHERE key = 'ntfy_cursor'")
        .fetch_optional(pool)
        .await
        .context("failed to load paging cursor")
}

pub async fn set_cursor(pool: &SqlitePool, value: &str) -> Result<()> {
    sqlx::query("INSERT INTO paging_state (key, value) VALUES ('ntfy_cursor', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(value).execute(pool).await?;
    Ok(())
}

pub async fn recover_acknowledgements(pool: &SqlitePool) -> Result<()> {
    sqlx::query("UPDATE pages SET status = 'pending' WHERE status = 'acknowledging'")
        .execute(pool)
        .await?;
    Ok(())
}
