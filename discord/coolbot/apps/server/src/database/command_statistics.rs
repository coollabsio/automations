use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct CommandStatistics {
    pub command_name: String,
    pub uses: i64,
    pub successes: i64,
    pub total_duration_ms: i64,
    pub last_used_at: i64,
}

pub async fn record(
    database: &SqlitePool,
    command_name: &str,
    success: bool,
    duration_ms: u64,
) -> Result<()> {
    sqlx::query("INSERT INTO command_statistics (command_name, uses, successes, total_duration_ms, last_used_at) VALUES (?, 1, ?, ?, unixepoch()) ON CONFLICT(command_name) DO UPDATE SET uses = uses + 1, successes = successes + excluded.successes, total_duration_ms = total_duration_ms + excluded.total_duration_ms, last_used_at = excluded.last_used_at")
        .bind(command_name)
        .bind(i64::from(success))
        .bind(duration_ms as i64)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn all(database: &SqlitePool) -> Result<Vec<CommandStatistics>> {
    Ok(sqlx::query_as::<_, CommandStatistics>("SELECT command_name, uses, successes, total_duration_ms, last_used_at FROM command_statistics")
        .fetch_all(database)
        .await?)
}
