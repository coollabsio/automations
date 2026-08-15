use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::Serialize;
use sqlx::{Row, SqlitePool};
use tracing::error;

const RETENTION_MILLIS: u64 = 24 * 60 * 60 * 1_000;
const CLEANUP_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupStatus {
    task: String,
    status: String,
    last_started_at: Option<i64>,
    last_completed_at: Option<i64>,
    next_run_at: i64,
    rows_removed: i64,
    error: Option<String>,
}

pub fn start(database: SqlitePool) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = run(&database).await {
                error!(%error, "Database cleanup task failed");
            }
            tokio::time::sleep(CLEANUP_INTERVAL).await;
        }
    });
}

async fn run(database: &SqlitePool) -> Result<()> {
    let started_at = unix_millis() as i64;
    let next_run_at = started_at + CLEANUP_INTERVAL.as_millis() as i64;
    sqlx::query("INSERT INTO database_cleanup_status (task, status, last_started_at, next_run_at) VALUES ('metric_samples', 'running', ?, ?) ON CONFLICT(task) DO UPDATE SET status = 'running', last_started_at = excluded.last_started_at, next_run_at = excluded.next_run_at, error = NULL")
        .bind(started_at).bind(next_run_at).execute(database).await.context("failed to mark metric cleanup running")?;

    let cutoff = started_at - RETENTION_MILLIS as i64;
    match sqlx::query("DELETE FROM metric_samples WHERE bucket_started_at < ?")
        .bind(cutoff)
        .execute(database)
        .await
    {
        Ok(result) => {
            sqlx::query("UPDATE database_cleanup_status SET status = 'completed', last_completed_at = ?, rows_removed = ?, error = NULL WHERE task = 'metric_samples'")
                .bind(unix_millis() as i64).bind(result.rows_affected() as i64).execute(database).await?;
            Ok(())
        }
        Err(error) => {
            let message = error.to_string();
            sqlx::query("UPDATE database_cleanup_status SET status = 'failed', error = ? WHERE task = 'metric_samples'")
                .bind(&message).execute(database).await?;
            Err(error).context("failed to delete expired metric samples")
        }
    }
}

pub async fn status(database: &SqlitePool) -> Result<CleanupStatus> {
    let row = sqlx::query("SELECT task, status, last_started_at, last_completed_at, next_run_at, rows_removed, error FROM database_cleanup_status WHERE task = 'metric_samples'")
        .fetch_one(database).await.context("metric cleanup status is unavailable")?;
    Ok(CleanupStatus {
        task: row.get("task"),
        status: row.get("status"),
        last_started_at: row.get("last_started_at"),
        last_completed_at: row.get("last_completed_at"),
        next_run_at: row.get("next_run_at"),
        rows_removed: row.get("rows_removed"),
        error: row.get("error"),
    })
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
