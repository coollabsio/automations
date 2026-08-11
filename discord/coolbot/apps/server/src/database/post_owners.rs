use anyhow::{Context, Result};
use serenity::all::{ChannelId, UserId};
use sqlx::SqlitePool;

pub async fn remember(pool: &SqlitePool, thread_id: ChannelId, owner_id: UserId) -> Result<()> {
    sqlx::query(
        "INSERT INTO support_post_owners (thread_id, owner_id) VALUES (?, ?) \
         ON CONFLICT(thread_id) DO UPDATE SET owner_id = excluded.owner_id",
    )
    .bind(thread_id.get() as i64)
    .bind(owner_id.get() as i64)
    .execute(pool)
    .await
    .context("failed to remember support post owner")?;
    Ok(())
}

pub async fn find(pool: &SqlitePool, thread_id: ChannelId) -> Result<Option<UserId>> {
    let id = sqlx::query_scalar::<_, i64>(
        "SELECT owner_id FROM support_post_owners WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_optional(pool)
    .await
    .context("failed to load support post owner")?;
    Ok(id.and_then(|id| u64::try_from(id).ok()).map(UserId::new))
}

pub async fn threads_for_owner(pool: &SqlitePool, owner_id: UserId) -> Result<Vec<ChannelId>> {
    let ids = sqlx::query_scalar::<_, i64>(
        "SELECT thread_id FROM support_post_owners WHERE owner_id = ?",
    )
    .bind(owner_id.get() as i64)
    .fetch_all(pool)
    .await
    .context("failed to load support posts for owner")?;
    Ok(ids
        .into_iter()
        .filter_map(|id| u64::try_from(id).ok())
        .map(ChannelId::new)
        .collect())
}
