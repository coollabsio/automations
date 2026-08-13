use anyhow::{Context, Result};
use serenity::all::{ChannelId, MessageId, UserId};
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
struct Row {
    thread_id: i64,
    target_user_id: i64,
    staff_user_id: i64,
    request_message_id: i64,
}

pub struct Request {
    pub thread_id: ChannelId,
    pub target_user_id: UserId,
    pub staff_user_id: UserId,
    pub request_message_id: MessageId,
}

pub async fn save(pool: &SqlitePool, request: &Request) -> Result<()> {
    sqlx::query(
        "INSERT INTO private_detail_requests \
         (thread_id, target_user_id, staff_user_id, request_message_id) VALUES (?, ?, ?, ?) \
         ON CONFLICT(thread_id) DO UPDATE SET target_user_id = excluded.target_user_id, \
         staff_user_id = excluded.staff_user_id, request_message_id = excluded.request_message_id",
    )
    .bind(request.thread_id.get() as i64)
    .bind(request.target_user_id.get() as i64)
    .bind(request.staff_user_id.get() as i64)
    .bind(request.request_message_id.get() as i64)
    .execute(pool)
    .await
    .context("failed to save private details request")?;
    Ok(())
}

pub async fn find(pool: &SqlitePool, thread_id: ChannelId) -> Result<Option<Request>> {
    let row = sqlx::query_as::<_, Row>(
        "SELECT thread_id, target_user_id, staff_user_id, request_message_id \
         FROM private_detail_requests WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_optional(pool)
    .await
    .context("failed to load private details request")?;
    row.map(convert).transpose()
}

pub async fn remove(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM private_detail_requests WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to remove private details request")?;
    Ok(())
}

fn convert(row: Row) -> Result<Request> {
    Ok(Request {
        thread_id: ChannelId::new(u64::try_from(row.thread_id)?),
        target_user_id: UserId::new(u64::try_from(row.target_user_id)?),
        staff_user_id: UserId::new(u64::try_from(row.staff_user_id)?),
        request_message_id: MessageId::new(u64::try_from(row.request_message_id)?),
    })
}
