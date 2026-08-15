use anyhow::Result;
use serenity::all::ChannelId;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Event {
    pub kind: String,
    pub description: String,
    pub occurred_at: i64,
}

pub async fn record(
    database: &SqlitePool,
    thread_id: ChannelId,
    kind: &str,
    description: &str,
    occurred_at: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO post_timeline (thread_id, kind, description, occurred_at) VALUES (?, ?, ?, ?)",
    )
    .bind(thread_id.get() as i64)
    .bind(kind)
    .bind(description)
    .bind(occurred_at)
    .execute(database)
    .await?;
    Ok(())
}

pub async fn list(database: &SqlitePool, thread_id: i64) -> Result<Vec<Event>> {
    Ok(sqlx::query_as("SELECT kind, description, occurred_at FROM (SELECT id, kind, description, occurred_at FROM post_timeline WHERE thread_id = ? ORDER BY occurred_at DESC, id DESC LIMIT 50) ORDER BY occurred_at ASC, id ASC")
        .bind(thread_id).fetch_all(database).await?)
}
