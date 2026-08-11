use anyhow::{Context, Result};
use serenity::all::ChannelId;
use sqlx::SqlitePool;

pub async fn claim(pool: &SqlitePool, thread_id: ChannelId) -> Result<bool> {
    let result = sqlx::query("INSERT OR IGNORE INTO solved_suggestions (thread_id) VALUES (?)")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to reserve solved suggestion")?;
    Ok(result.rows_affected() == 1)
}

pub async fn record(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO solved_suggestions (thread_id) VALUES (?)")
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
