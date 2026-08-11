use anyhow::{Context, Result};
use serenity::all::ChannelId;
use sqlx::SqlitePool;

pub async fn schedule(pool: &SqlitePool, thread_id: ChannelId, close_at: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO scheduled_post_closures (thread_id, close_at) VALUES (?, ?) \
         ON CONFLICT(thread_id) DO UPDATE SET close_at = excluded.close_at",
    )
    .bind(thread_id.get() as i64)
    .bind(close_at)
    .execute(pool)
    .await
    .context("failed to schedule post closure")?;
    Ok(())
}

pub async fn cancel(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM scheduled_post_closures WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to cancel post closure")?;
    Ok(())
}

pub async fn due(pool: &SqlitePool, now: i64) -> Result<Vec<ChannelId>> {
    let ids = sqlx::query_scalar::<_, i64>(
        "SELECT thread_id FROM scheduled_post_closures WHERE close_at <= ? ORDER BY close_at",
    )
    .bind(now)
    .fetch_all(pool)
    .await
    .context("failed to load due post closures")?;
    Ok(ids
        .into_iter()
        .filter_map(|id| u64::try_from(id).ok())
        .map(ChannelId::new)
        .collect())
}
