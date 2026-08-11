use anyhow::{Context, Result};
use serenity::all::ChannelId;
use sqlx::SqlitePool;

pub async fn claim(pool: &SqlitePool, thread_id: ChannelId, cooldown_seconds: i64) -> Result<bool> {
    let result = sqlx::query(
        "INSERT INTO solved_suggestions (thread_id) VALUES (?) \
         ON CONFLICT(thread_id) DO UPDATE SET suggested_at = unixepoch() \
         WHERE solved_suggestions.suggested_at <= unixepoch() - ?",
    )
    .bind(thread_id.get() as i64)
    .bind(cooldown_seconds)
    .execute(pool)
    .await
    .context("failed to reserve solved suggestion")?;
    Ok(result.rows_affected() == 1)
}

pub async fn record(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query(
        "INSERT INTO solved_suggestions (thread_id) VALUES (?) \
         ON CONFLICT(thread_id) DO UPDATE SET suggested_at = unixepoch()",
    )
    .bind(thread_id.get() as i64)
    .execute(pool)
    .await
    .context("failed to record solved suggestion")?;
    Ok(())
}

pub async fn release(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM solved_suggestions WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to release solved suggestion")?;
    Ok(())
}
