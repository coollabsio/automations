use anyhow::Result;
use serenity::all::{ChannelId, MessageId, UserId};
use sqlx::{FromRow, SqlitePool};

const SIX_HOURS_SECONDS: i64 = 6 * 60 * 60;

#[derive(FromRow)]
struct StoredMessage {
    message_id: i64,
    channel_id: i64,
}

pub struct RecentMessage {
    pub message_id: MessageId,
    pub channel_id: ChannelId,
}

pub async fn record(
    pool: &SqlitePool,
    message_id: MessageId,
    channel_id: ChannelId,
    user_id: UserId,
    created_at: i64,
) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO recent_member_messages (message_id, channel_id, user_id, created_at) VALUES (?, ?, ?, ?)")
        .bind(message_id.get() as i64)
        .bind(channel_id.get() as i64)
        .bind(user_id.get() as i64)
        .bind(created_at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn for_user(pool: &SqlitePool, user_id: UserId) -> Result<Vec<RecentMessage>> {
    let rows = sqlx::query_as::<_, StoredMessage>(
        "SELECT message_id, channel_id FROM recent_member_messages WHERE user_id = ? AND created_at >= unixepoch() - ? ORDER BY channel_id, created_at",
    )
    .bind(user_id.get() as i64)
    .bind(SIX_HOURS_SECONDS)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(RecentMessage {
                message_id: MessageId::new(u64::try_from(row.message_id)?),
                channel_id: ChannelId::new(u64::try_from(row.channel_id)?),
            })
        })
        .collect()
}

pub async fn remove(pool: &SqlitePool, message_ids: &[MessageId]) -> Result<()> {
    for message_id in message_ids {
        sqlx::query("DELETE FROM recent_member_messages WHERE message_id = ?")
            .bind(message_id.get() as i64)
            .execute(pool)
            .await?;
    }
    Ok(())
}
