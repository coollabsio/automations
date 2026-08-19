use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::Serialize;
use sqlx::{Row, SqlitePool};
use tracing::error;

const RETENTION_MILLIS: i64 = 24 * 60 * 60 * 1_000;
const CLEANUP_INTERVAL_MILLIS: i64 = 24 * 60 * 60 * 1_000;
const DAY_SECONDS: i64 = 24 * 60 * 60;
const THIRTY_DAYS_SECONDS: i64 = 30 * 24 * 60 * 60;
const REVIEW_RETENTION_SECONDS: i64 = 90 * 24 * 60 * 60;
const MEMBER_RETENTION_MILLIS: i64 = 120 * 24 * 60 * 60 * 1_000;
const TASK: &str = "database_retention";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPolicy {
    dataset: &'static str,
    purpose: &'static str,
    retention: &'static str,
    eligible_rows: i64,
    last_cleanup_at: Option<i64>,
    state: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupStatus {
    status: String,
    interval_hours: i64,
    last_started_at: Option<i64>,
    last_completed_at: Option<i64>,
    next_run_at: i64,
    rows_removed: i64,
    error: Option<String>,
    policies: Vec<CleanupPolicy>,
}

pub fn start(database: SqlitePool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            match is_due(&database).await {
                Ok(true) => {
                    if let Err(error) = run(&database).await {
                        error!(%error, "Database cleanup task failed");
                    }
                }
                Ok(false) => {}
                Err(error) => error!(%error, "Failed to schedule database cleanup"),
            }
        }
    });
}

async fn is_due(database: &SqlitePool) -> Result<bool> {
    let next = sqlx::query_scalar::<_, i64>(
        "SELECT next_run_at FROM database_cleanup_status WHERE task = ?",
    )
    .bind(TASK)
    .fetch_optional(database)
    .await?;
    Ok(next.is_none_or(|next| next <= unix_millis()))
}

pub async fn run(database: &SqlitePool) -> Result<CleanupStatus> {
    let started_at = unix_millis();
    let next_run_at = started_at + CLEANUP_INTERVAL_MILLIS;
    sqlx::query("INSERT INTO database_cleanup_status (task, status, last_started_at, next_run_at) VALUES (?, 'running', ?, ?) ON CONFLICT(task) DO UPDATE SET status = 'running', last_started_at = excluded.last_started_at, next_run_at = excluded.next_run_at, error = NULL")
        .bind(TASK).bind(started_at).bind(next_run_at).execute(database).await.context("failed to mark database cleanup running")?;

    let cleanup = async {
        let mut transaction = database.begin().await?;
        let metrics = sqlx::query("DELETE FROM metric_samples WHERE bucket_started_at < ?")
            .bind(started_at - RETENTION_MILLIS).execute(&mut *transaction).await?;
        let suggestions = sqlx::query("DELETE FROM solved_suggestions WHERE suggested_at < ?")
            .bind(started_at / 1_000 - THIRTY_DAYS_SECONDS).execute(&mut *transaction).await?;
        let pages = sqlx::query("DELETE FROM pages WHERE created_at < ? AND status IN ('acknowledged', 'failed', 'expired', 'cancelled')")
            .bind(started_at / 1_000 - THIRTY_DAYS_SECONDS).execute(&mut *transaction).await?;
        let members = sqlx::query("DELETE FROM member_statistics WHERE day_started_at < ?")
            .bind(started_at - MEMBER_RETENTION_MILLIS).execute(&mut *transaction).await?;
        let logs = sqlx::query("DELETE FROM activity_logs WHERE occurred_at < ?")
            .bind(started_at / 1_000 - THIRTY_DAYS_SECONDS).execute(&mut *transaction).await?;
        let reviews = sqlx::query("DELETE FROM developer_review_history WHERE resolved_at IS NOT NULL AND resolved_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let documentation = sqlx::query("DELETE FROM documentation_sync_history WHERE synced_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let honeypot = sqlx::query("DELETE FROM honeypot_events WHERE triggered_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let sensitive_detections = sqlx::query("DELETE FROM sensitive_detections WHERE updated_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let sensitive_ignores = sqlx::query("DELETE FROM sensitive_scanner_ignores WHERE expires_at IS NOT NULL AND expires_at <= unixepoch()")
            .execute(&mut *transaction).await?;
        let contributor_verifications = sqlx::query("DELETE FROM contributor_verifications WHERE expires_at <= unixepoch()")
            .execute(&mut *transaction).await?;
        let autoresponse_activity = sqlx::query("DELETE FROM autoresponse_activity WHERE created_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let moderation_activity = sqlx::query("DELETE FROM moderation_activity WHERE created_at < ?")
            .bind(started_at / 1_000 - REVIEW_RETENTION_SECONDS).execute(&mut *transaction).await?;
        let autoresponse_cooldowns = sqlx::query("DELETE FROM autoresponse_cooldowns WHERE triggered_at < ?")
            .bind(started_at / 1_000 - THIRTY_DAYS_SECONDS).execute(&mut *transaction).await?;
        let oauth_states = sqlx::query("DELETE FROM dashboard_oauth_states WHERE expires_at <= unixepoch()")
            .execute(&mut *transaction).await?;
        let dashboard_sessions = sqlx::query("DELETE FROM dashboard_sessions WHERE expires_at <= unixepoch()")
            .execute(&mut *transaction).await?;
        let pending_modmail = sqlx::query("DELETE FROM modmail_pending_messages WHERE created_at < ?")
            .bind(started_at / 1_000 - DAY_SECONDS).execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok::<u64, sqlx::Error>(metrics.rows_affected() + suggestions.rows_affected() + pages.rows_affected() + members.rows_affected() + logs.rows_affected() + reviews.rows_affected() + documentation.rows_affected() + honeypot.rows_affected() + sensitive_detections.rows_affected() + sensitive_ignores.rows_affected() + contributor_verifications.rows_affected() + autoresponse_activity.rows_affected() + moderation_activity.rows_affected() + autoresponse_cooldowns.rows_affected() + oauth_states.rows_affected() + dashboard_sessions.rows_affected() + pending_modmail.rows_affected())
    }.await;
    match cleanup {
        Ok(rows_removed) => {
            sqlx::query("UPDATE database_cleanup_status SET status = 'completed', last_completed_at = ?, rows_removed = ?, error = NULL WHERE task = ?")
                .bind(unix_millis()).bind(rows_removed as i64).bind(TASK).execute(database).await?;
            status(database).await
        }
        Err(error) => {
            let message = error.to_string();
            sqlx::query(
                "UPDATE database_cleanup_status SET status = 'failed', error = ? WHERE task = ?",
            )
            .bind(&message)
            .bind(TASK)
            .execute(database)
            .await?;
            Err(error).context("database retention cleanup failed")
        }
    }
}

pub async fn status(database: &SqlitePool) -> Result<CleanupStatus> {
    let row = sqlx::query("SELECT status, last_started_at, last_completed_at, next_run_at, rows_removed, error FROM database_cleanup_status WHERE task = ?")
        .bind(TASK)
        .fetch_optional(database).await?;
    let cutoff = unix_millis() - RETENTION_MILLIS;
    let eligible_rows = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM metric_samples WHERE bucket_started_at < ?",
    )
    .bind(cutoff)
    .fetch_one(database)
    .await?;
    let suggestions_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM solved_suggestions WHERE suggested_at < ?",
    )
    .bind(unix_millis() / 1_000 - THIRTY_DAYS_SECONDS)
    .fetch_one(database)
    .await?;
    let pages_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM pages WHERE created_at < ? AND status IN ('acknowledged', 'failed', 'expired', 'cancelled')",
    ).bind(unix_millis() / 1_000 - THIRTY_DAYS_SECONDS).fetch_one(database).await?;
    let members_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM member_statistics WHERE day_started_at < ?",
    )
    .bind(unix_millis() - MEMBER_RETENTION_MILLIS)
    .fetch_one(database)
    .await?;
    let logs_eligible =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM activity_logs WHERE occurred_at < ?")
            .bind(unix_millis() / 1_000 - THIRTY_DAYS_SECONDS)
            .fetch_one(database)
            .await?;
    let reviews_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM developer_review_history WHERE resolved_at IS NOT NULL AND resolved_at < ?",
    )
    .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
    .fetch_one(database)
    .await?;
    let documentation_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM documentation_sync_history WHERE synced_at < ?",
    )
    .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
    .fetch_one(database)
    .await?;
    let honeypot_eligible =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM honeypot_events WHERE triggered_at < ?")
            .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
            .fetch_one(database)
            .await?;
    let sensitive_detections_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM sensitive_detections WHERE updated_at < ?",
    )
    .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
    .fetch_one(database)
    .await?;
    let autoresponse_activity_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM autoresponse_activity WHERE created_at < ?",
    )
    .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
    .fetch_one(database)
    .await?;
    let moderation_activity_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM moderation_activity WHERE created_at < ?",
    )
    .bind(unix_millis() / 1_000 - REVIEW_RETENTION_SECONDS)
    .fetch_one(database)
    .await?;
    let pending_modmail_eligible = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM modmail_pending_messages WHERE created_at < ?",
    )
    .bind(unix_millis() / 1_000 - DAY_SECONDS)
    .fetch_one(database)
    .await?;

    let (task_status, last_started_at, last_completed_at, next_run_at, rows_removed, task_error) =
        if let Some(row) = row {
            (
                row.get("status"),
                row.get("last_started_at"),
                row.get("last_completed_at"),
                row.get("next_run_at"),
                row.get("rows_removed"),
                row.get("error"),
            )
        } else {
            ("scheduled".to_owned(), None, None, unix_millis(), 0, None)
        };
    Ok(CleanupStatus {
        status: task_status,
        interval_hours: CLEANUP_INTERVAL_MILLIS / (60 * 60 * 1_000),
        last_started_at,
        last_completed_at,
        next_run_at,
        rows_removed,
        error: task_error,
        policies: vec![
            CleanupPolicy {
                dataset: "modmail_pending_messages",
                purpose: "Unconfirmed Modmail messages",
                retention: "24 hours",
                eligible_rows: pending_modmail_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "metric_samples",
                purpose: "Expired dashboard metric buckets",
                retention: "24 hours",
                eligible_rows,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "member_statistics",
                purpose: "Aggregate Discord membership history",
                retention: "120 days",
                eligible_rows: members_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "solved_suggestions",
                purpose: "Expired solved-suggestion cooldown records",
                retention: "30 days",
                eligible_rows: suggestions_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "pages",
                purpose: "Finished paging delivery records",
                retention: "30 days",
                eligible_rows: pages_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "activity_logs",
                purpose: "Structured dashboard activity and error history",
                retention: "30 days",
                eligible_rows: logs_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "developer_review_history",
                purpose: "Resolved developer review workflow history",
                retention: "90 days",
                eligible_rows: reviews_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "documentation_sync_history",
                purpose: "Documentation synchronization history",
                retention: "90 days",
                eligible_rows: documentation_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "honeypot_events",
                purpose: "Honeypot moderation event history",
                retention: "90 days",
                eligible_rows: honeypot_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "sensitive_detections",
                purpose: "Sensitive-information alert metadata",
                retention: "90 days",
                eligible_rows: sensitive_detections_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "autoresponse_activity",
                purpose: "Automated message delivery and cooldown history",
                retention: "90 days",
                eligible_rows: autoresponse_activity_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
            CleanupPolicy {
                dataset: "moderation_activity",
                purpose: "Automated moderation action history",
                retention: "90 days",
                eligible_rows: moderation_activity_eligible,
                last_cleanup_at: last_completed_at,
                state: "Enabled",
            },
        ],
    })
}

fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
