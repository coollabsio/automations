use anyhow::{Context, Result};
use serenity::all::{ChannelId, MessageId, UserId};
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
struct RequestRow {
    thread_id: i64,
    target_user_id: i64,
    staff_user_id: i64,
    user_type: String,
    request_message_id: i64,
}

pub struct Request {
    pub thread_id: ChannelId,
    pub target_user_id: UserId,
    pub staff_user_id: UserId,
    pub user_type: String,
    pub request_message_id: MessageId,
}

pub async fn save_request(pool: &SqlitePool, request: &Request) -> Result<()> {
    sqlx::query(
        "INSERT INTO developer_review_requests \
         (thread_id, target_user_id, staff_user_id, user_type, request_message_id, requested_at) \
         VALUES (?, ?, ?, ?, ?, unixepoch()) ON CONFLICT(thread_id) DO UPDATE SET \
         target_user_id = excluded.target_user_id, staff_user_id = excluded.staff_user_id, \
         user_type = excluded.user_type, request_message_id = excluded.request_message_id, requested_at = excluded.requested_at",
    )
    .bind(request.thread_id.get() as i64)
    .bind(request.target_user_id.get() as i64)
    .bind(request.staff_user_id.get() as i64)
    .bind(&request.user_type)
    .bind(request.request_message_id.get() as i64)
    .execute(pool)
    .await
    .context("failed to save developer review request")?;
    sqlx::query("INSERT INTO developer_review_history (thread_id, user_type, status) SELECT ?, ?, 'waiting' WHERE NOT EXISTS (SELECT 1 FROM developer_review_history WHERE thread_id = ? AND resolved_at IS NULL)")
        .bind(request.thread_id.get() as i64)
        .bind(&request.user_type)
        .bind(request.thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to save developer review history")?;
    Ok(())
}

pub async fn request(pool: &SqlitePool, thread_id: ChannelId) -> Result<Option<Request>> {
    let row = sqlx::query_as::<_, RequestRow>(
        "SELECT thread_id, target_user_id, staff_user_id, user_type, request_message_id \
         FROM developer_review_requests WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_optional(pool)
    .await
    .context("failed to load developer review request")?;
    row.map(convert_request).transpose()
}

pub async fn remove_request(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM developer_review_requests WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to remove developer review request")?;
    Ok(())
}

pub async fn save_alert(
    pool: &SqlitePool,
    thread_id: ChannelId,
    message_id: MessageId,
    user_type: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO developer_review_alerts (thread_id, alert_message_id, user_type, requested_at) VALUES (?, ?, ?, unixepoch()) \
         ON CONFLICT(thread_id) DO UPDATE SET alert_message_id = excluded.alert_message_id, user_type = excluded.user_type, requested_at = excluded.requested_at",
    )
    .bind(thread_id.get() as i64)
    .bind(message_id.get() as i64)
    .bind(user_type)
    .execute(pool)
    .await
    .context("failed to save developer review alert")?;
    sqlx::query("INSERT INTO developer_review_history (thread_id, user_type, status) SELECT ?, ?, 'alerted' WHERE NOT EXISTS (SELECT 1 FROM developer_review_history WHERE thread_id = ? AND resolved_at IS NULL)")
        .bind(thread_id.get() as i64)
        .bind(user_type)
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to initialize developer review history")?;
    sqlx::query("UPDATE developer_review_history SET user_type = ?, status = 'alerted' WHERE thread_id = ? AND resolved_at IS NULL")
        .bind(user_type)
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to update developer review history")?;
    Ok(())
}

pub async fn has_alert(pool: &SqlitePool, thread_id: ChannelId) -> Result<bool> {
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM developer_review_alerts WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_one(pool)
    .await
    .context("failed to check developer review alert")?;
    Ok(count > 0)
}

pub async fn resolve_thread(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query("UPDATE developer_review_history SET status = 'resolved', resolved_at = unixepoch() WHERE thread_id = ? AND resolved_at IS NULL")
        .bind(thread_id.get() as i64)
        .execute(&mut *transaction)
        .await
        .context("failed to resolve developer review history")?;
    sqlx::query("DELETE FROM developer_review_requests WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM developer_review_alerts WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn remove_alert_by_message(pool: &SqlitePool, message_id: MessageId) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query("UPDATE developer_review_history SET status = 'resolved', resolved_at = unixepoch() WHERE thread_id = (SELECT thread_id FROM developer_review_alerts WHERE alert_message_id = ?) AND resolved_at IS NULL")
        .bind(message_id.get() as i64)
        .execute(&mut *transaction)
        .await
        .context("failed to resolve developer review history")?;
    sqlx::query("DELETE FROM developer_review_alerts WHERE alert_message_id = ?")
        .bind(message_id.get() as i64)
        .execute(&mut *transaction)
        .await
        .context("failed to resolve developer review alert")?;
    transaction.commit().await?;
    Ok(())
}

fn convert_request(row: RequestRow) -> Result<Request> {
    Ok(Request {
        thread_id: ChannelId::new(u64::try_from(row.thread_id)?),
        target_user_id: UserId::new(u64::try_from(row.target_user_id)?),
        staff_user_id: UserId::new(u64::try_from(row.staff_user_id)?),
        user_type: row.user_type,
        request_message_id: MessageId::new(u64::try_from(row.request_message_id)?),
    })
}
