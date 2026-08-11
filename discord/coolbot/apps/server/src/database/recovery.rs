use anyhow::{Context, Result};
use serenity::all::{ChannelId, MessageId, UserId};
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    StarterDeleted,
    OwnerLeft,
}

impl Reason {
    fn as_str(self) -> &'static str {
        match self {
            Self::StarterDeleted => "starter_deleted",
            Self::OwnerLeft => "owner_left",
        }
    }
}

#[derive(FromRow)]
struct Row {
    thread_id: i64,
    owner_id: i64,
    prompt_message_id: i64,
    reason: String,
}

pub struct Task {
    pub thread_id: ChannelId,
    pub owner_id: UserId,
    pub prompt_message_id: MessageId,
    pub reason: Reason,
}

pub async fn schedule(
    pool: &SqlitePool,
    thread_id: ChannelId,
    owner_id: UserId,
    prompt_message_id: MessageId,
    reason: Reason,
    close_at: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO post_recovery_tasks \
         (thread_id, owner_id, prompt_message_id, reason, close_at) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(thread_id) DO UPDATE SET owner_id = excluded.owner_id, \
         prompt_message_id = excluded.prompt_message_id, reason = excluded.reason, \
         close_at = excluded.close_at",
    )
    .bind(thread_id.get() as i64)
    .bind(owner_id.get() as i64)
    .bind(prompt_message_id.get() as i64)
    .bind(reason.as_str())
    .bind(close_at)
    .execute(pool)
    .await
    .context("failed to schedule post recovery")?;
    Ok(())
}

pub async fn cancel(pool: &SqlitePool, thread_id: ChannelId) -> Result<()> {
    sqlx::query("DELETE FROM post_recovery_tasks WHERE thread_id = ?")
        .bind(thread_id.get() as i64)
        .execute(pool)
        .await
        .context("failed to cancel post recovery")?;
    Ok(())
}

pub async fn find(pool: &SqlitePool, thread_id: ChannelId) -> Result<Option<Task>> {
    let row = sqlx::query_as::<_, Row>(
        "SELECT thread_id, owner_id, prompt_message_id, reason FROM post_recovery_tasks \
         WHERE thread_id = ?",
    )
    .bind(thread_id.get() as i64)
    .fetch_optional(pool)
    .await
    .context("failed to load post recovery")?;
    row.map(convert).transpose()
}

pub async fn due(pool: &SqlitePool, now: i64) -> Result<Vec<Task>> {
    let rows = sqlx::query_as::<_, Row>(
        "SELECT thread_id, owner_id, prompt_message_id, reason FROM post_recovery_tasks \
         WHERE close_at <= ? ORDER BY close_at",
    )
    .bind(now)
    .fetch_all(pool)
    .await
    .context("failed to load due post recoveries")?;
    rows.into_iter().map(convert).collect()
}

fn convert(row: Row) -> Result<Task> {
    let reason = match row.reason.as_str() {
        "starter_deleted" => Reason::StarterDeleted,
        "owner_left" => Reason::OwnerLeft,
        value => anyhow::bail!("unknown post recovery reason {value}"),
    };
    Ok(Task {
        thread_id: ChannelId::new(u64::try_from(row.thread_id)?),
        owner_id: UserId::new(u64::try_from(row.owner_id)?),
        prompt_message_id: MessageId::new(u64::try_from(row.prompt_message_id)?),
        reason,
    })
}
