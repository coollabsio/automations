use anyhow::Result;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Attachment {
    pub filename: String,
    pub url: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Ticket {
    pub id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub thread_id: i64,
    pub webhook_id: i64,
    pub status: String,
    pub opened_at: i64,
    pub closed_at: Option<i64>,
    pub closed_by: Option<i64>,
    pub controls_message_id: Option<i64>,
    pub workflow_state: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct PendingMessage {
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub content: String,
    pub attachments_json: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct BlacklistEntry {
    pub user_id: i64,
    pub user_name: String,
    pub reason: Option<String>,
    pub created_by: i64,
    pub created_at: i64,
}

pub async fn active_ticket(pool: &SqlitePool, user_id: u64) -> Result<Option<Ticket>> {
    Ok(
        sqlx::query_as("SELECT * FROM modmail_tickets WHERE user_id = ? AND status = 'open'")
            .bind(user_id as i64)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn ticket_for_thread(pool: &SqlitePool, thread_id: u64) -> Result<Option<Ticket>> {
    Ok(
        sqlx::query_as("SELECT * FROM modmail_tickets WHERE thread_id = ? AND status = 'open'")
            .bind(thread_id as i64)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn add_pending(
    pool: &SqlitePool,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    content: &str,
    attachments: &[Attachment],
) -> Result<bool> {
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM modmail_pending_messages WHERE user_id = ?",
    )
    .bind(user_id as i64)
    .fetch_one(pool)
    .await?;
    sqlx::query("INSERT INTO modmail_pending_messages (user_id, user_name, avatar_url, content, attachments_json) VALUES (?, ?, ?, ?, ?)")
        .bind(user_id as i64).bind(user_name).bind(avatar_url).bind(content)
        .bind(serde_json::to_string(attachments)?).execute(pool).await?;
    Ok(existing == 0)
}

pub async fn pending(pool: &SqlitePool, user_id: u64) -> Result<Vec<PendingMessage>> {
    Ok(sqlx::query_as(
        "SELECT * FROM modmail_pending_messages WHERE user_id = ? ORDER BY created_at, id",
    )
    .bind(user_id as i64)
    .fetch_all(pool)
    .await?)
}

pub async fn clear_pending(pool: &SqlitePool, user_id: u64) -> Result<()> {
    sqlx::query("DELETE FROM modmail_pending_messages WHERE user_id = ?")
        .bind(user_id as i64)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn create_ticket(
    pool: &SqlitePool,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    thread_id: u64,
    webhook_id: u64,
) -> Result<Ticket> {
    let id = sqlx::query("INSERT INTO modmail_tickets (user_id, user_name, avatar_url, thread_id, webhook_id) VALUES (?, ?, ?, ?, ?)")
        .bind(user_id as i64).bind(user_name).bind(avatar_url).bind(thread_id as i64)
        .bind(webhook_id as i64).execute(pool).await?.last_insert_rowid();
    Ok(sqlx::query_as("SELECT * FROM modmail_tickets WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?)
}

pub async fn record_message(
    pool: &SqlitePool,
    ticket_id: i64,
    direction: &str,
    author_id: u64,
    content: &str,
    attachment_count: usize,
) -> Result<()> {
    sqlx::query("INSERT INTO modmail_messages (ticket_id, direction, author_id, content, attachment_count) VALUES (?, ?, ?, ?, ?)")
        .bind(ticket_id).bind(direction).bind(author_id as i64).bind(content).bind(attachment_count as i64).execute(pool).await?;
    Ok(())
}

pub async fn set_controls_message(
    pool: &SqlitePool,
    ticket_id: i64,
    message_id: u64,
) -> Result<()> {
    sqlx::query("UPDATE modmail_tickets SET controls_message_id = ? WHERE id = ?")
        .bind(message_id as i64)
        .bind(ticket_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_workflow_state(pool: &SqlitePool, ticket_id: i64, state: &str) -> Result<()> {
    sqlx::query("UPDATE modmail_tickets SET workflow_state = ? WHERE id = ?")
        .bind(state)
        .bind(ticket_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn close(pool: &SqlitePool, ticket_id: i64, moderator_id: u64) -> Result<()> {
    sqlx::query("UPDATE modmail_tickets SET status = 'closed', closed_at = unixepoch(), closed_by = ? WHERE id = ? AND status = 'open'")
        .bind(moderator_id as i64).bind(ticket_id).execute(pool).await?;
    Ok(())
}

pub async fn is_blacklisted(pool: &SqlitePool, user_id: u64) -> Result<bool> {
    Ok(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM modmail_blacklist WHERE user_id = ?")
            .bind(user_id as i64)
            .fetch_one(pool)
            .await?
            > 0,
    )
}

pub async fn blacklist(
    pool: &SqlitePool,
    user_id: u64,
    user_name: &str,
    reason: Option<&str>,
    moderator_id: u64,
) -> Result<()> {
    sqlx::query("INSERT INTO modmail_blacklist (user_id, user_name, reason, created_by) VALUES (?, ?, ?, ?) ON CONFLICT(user_id) DO UPDATE SET user_name = excluded.user_name, reason = excluded.reason, created_by = excluded.created_by, created_at = unixepoch()")
        .bind(user_id as i64).bind(user_name).bind(reason).bind(moderator_id as i64).execute(pool).await?;
    Ok(())
}

pub async fn unblacklist(pool: &SqlitePool, user_id: u64) -> Result<()> {
    sqlx::query("DELETE FROM modmail_blacklist WHERE user_id = ?")
        .bind(user_id as i64)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn tickets(pool: &SqlitePool) -> Result<Vec<Ticket>> {
    Ok(
        sqlx::query_as("SELECT * FROM modmail_tickets ORDER BY opened_at DESC")
            .fetch_all(pool)
            .await?,
    )
}

pub async fn blacklist_entries(pool: &SqlitePool) -> Result<Vec<BlacklistEntry>> {
    Ok(
        sqlx::query_as("SELECT * FROM modmail_blacklist ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?,
    )
}
