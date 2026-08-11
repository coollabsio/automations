use anyhow::{Context, Result};
use serenity::all::{ChannelId, MessageId, UserId};
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
struct Row {
    thread_id: i64,
    owner_id: i64,
    notice_message_id: i64,
}

pub struct Task {
    pub thread_id: ChannelId,
    pub owner_id: UserId,
    pub notice_message_id: MessageId,
}

pub async fn schedule(
    pool: &SqlitePool,
    thread_id: ChannelId,
    owner_id: UserId,
    notice_message_id: MessageId,
    close_at: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO incomplete_post_tasks \
         (thread_id, owner_id, notice_message_id, close_at) VALUES (?, ?, ?, ?) \
         ON CONFLICT(thread_id) DO UPDATE SET owner_id = excluded.owner_id, \
         notice_message_id = excluded.notice_message_id, close_at = excluded.close_at",
    )
    .bind(thread_id.get() as i64)
    .bind(owner_id.get() as i64)
    .bind(notice_message_id.get() as i64)
    .bind(close_at)
    .execute(pool)
    .await
    .context("failed to schedule incomplete post closure")?;
    Ok(())
}

pub async fn cancel(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM incomplete_post_tasks WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to cancel incomplete post closure")?;
    Ok(())
}

pub async fn find(pool: &SqlitePool, thread_id: ChannelId) -> Result<Option<Task>> {
    let row = sqlx::query_as::<_, Row>(
        "SELECT thread_id, owner_id, notice_message_id FROM incomplete_post_tasks \
         WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_optional(pool)
    .await
    .context("failed to load incomplete post task")?;
    row.map(convert).transpose()
}

pub async fn due(pool: &SqlitePool, now: i64) -> Result<Vec<Task>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT thread_id, owner_id, notice_message_id FROM incomplete_post_tasks \
         WHERE close_at <= ? ORDER BY close_at",
    )
    .bind(now)
    .fetch_all(pool)
    .await
    .context("failed to load due incomplete post tasks")?;
    rows.into_iter().map(convert).collect()
}

fn convert(row: Row) -> Result<Task> {
    Ok(Task {
        thread_id: ChannelId::new(u64::try_from(row.thread_id)?),
        owner_id: UserId::new(u64::try_from(row.owner_id)?),
        notice_message_id: MessageId::new(u64::try_from(row.notice_message_id)?),
    })
}
