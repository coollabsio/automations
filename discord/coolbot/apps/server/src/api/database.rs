use std::{collections::HashMap, sync::Arc};

use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::Row;

use crate::{bot::State as BotState, database::cleanup::CleanupStatus};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseSnapshot {
    sqlite_version: String,
    database_size_bytes: i64,
    journal_mode: String,
    synchronous: i64,
    foreign_keys: bool,
    schema_version: i64,
    stored_rows: i64,
    open_connections: u32,
    idle_connections: usize,
    tables: Vec<TableInfo>,
    migrations: Vec<MigrationInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TableInfo {
    name: String,
    purpose: String,
    rows: i64,
    state: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MigrationInfo {
    version: i64,
    name: String,
    state: &'static str,
    applied_at: String,
    duration_milliseconds: f64,
}

#[derive(Serialize)]
pub struct IntegrityResult {
    result: String,
}

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Json<DatabaseSnapshot> {
    Json(
        load_snapshot(&state)
            .await
            .expect("failed to load database details"),
    )
}

pub async fn integrity(State(state): State<Arc<BotState>>) -> Json<IntegrityResult> {
    let rows = sqlx::query("PRAGMA integrity_check")
        .fetch_all(&state.database)
        .await
        .expect("database integrity check failed");
    let result = rows
        .iter()
        .map(|row| row.get::<String, _>(0))
        .collect::<Vec<_>>()
        .join("; ");
    Json(IntegrityResult { result })
}

pub async fn cleanup_status(State(state): State<Arc<BotState>>) -> Json<CleanupStatus> {
    Json(
        crate::database::cleanup::status(&state.database)
            .await
            .expect("failed to load database cleanup status"),
    )
}

pub async fn run_cleanup(State(state): State<Arc<BotState>>) -> Json<CleanupStatus> {
    Json(
        crate::database::cleanup::run(&state.database)
            .await
            .expect("database cleanup failed"),
    )
}

async fn load_snapshot(state: &BotState) -> anyhow::Result<DatabaseSnapshot> {
    let sqlite_version = sqlx::query_scalar::<_, String>("SELECT sqlite_version()")
        .fetch_one(&state.database)
        .await?;
    let page_count = sqlx::query_scalar::<_, i64>("PRAGMA page_count")
        .fetch_one(&state.database)
        .await?;
    let page_size = sqlx::query_scalar::<_, i64>("PRAGMA page_size")
        .fetch_one(&state.database)
        .await?;
    let journal_mode = sqlx::query_scalar::<_, String>("PRAGMA journal_mode")
        .fetch_one(&state.database)
        .await?;
    let synchronous = sqlx::query_scalar::<_, i64>("PRAGMA synchronous")
        .fetch_one(&state.database)
        .await?;
    let foreign_keys = sqlx::query_scalar::<_, i64>("PRAGMA foreign_keys")
        .fetch_one(&state.database)
        .await?
        != 0;
    let table_names = sqlx::query_scalar::<_, String>(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(&state.database)
    .await?;
    let purposes = table_purposes();
    let mut tables = Vec::with_capacity(table_names.len());
    let mut stored_rows = 0;
    for name in table_names {
        let quoted = name.replace('"', "\"\"");
        let rows = sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM \"{quoted}\""))
            .fetch_one(&state.database)
            .await?;
        stored_rows += rows;
        tables.push(TableInfo {
            purpose: purposes
                .get(name.as_str())
                .copied()
                .unwrap_or("Internal SQLite state")
                .to_owned(),
            name,
            rows,
            state: if rows == 0 { "Empty" } else { "Healthy" },
        });
    }
    let migration_rows = sqlx::query(
        "SELECT version, description, CAST(installed_on AS TEXT) AS installed_on, success, execution_time FROM _sqlx_migrations ORDER BY version DESC",
    )
    .fetch_all(&state.database)
    .await?;
    let migrations = migration_rows
        .into_iter()
        .map(|row| MigrationInfo {
            version: row.get("version"),
            name: row.get("description"),
            state: if row.get::<bool, _>("success") {
                "Applied"
            } else {
                "Failed"
            },
            applied_at: row.get("installed_on"),
            duration_milliseconds: row.get::<i64, _>("execution_time") as f64 / 1_000_000.0,
        })
        .collect::<Vec<_>>();
    Ok(DatabaseSnapshot {
        sqlite_version,
        database_size_bytes: page_count * page_size,
        journal_mode,
        synchronous,
        foreign_keys,
        schema_version: migrations.first().map_or(0, |migration| migration.version),
        stored_rows,
        open_connections: state.database.size(),
        idle_connections: state.database.num_idle(),
        tables,
        migrations,
    })
}

fn table_purposes() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("_sqlx_migrations", "Applied database migration history"),
        ("app_metadata", "Application-level key/value state"),
        (
            "scheduled_post_closures",
            "Solved posts awaiting automatic closure",
        ),
        ("solved_suggestions", "Per-post solved suggestion cooldowns"),
        (
            "support_post_owners",
            "Support thread to post owner mapping",
        ),
        (
            "post_recovery_tasks",
            "Deleted starter and departed-owner recovery",
        ),
        (
            "incomplete_post_tasks",
            "Posts awaiting additional information",
        ),
        (
            "developer_review_requests",
            "Developer review request state",
        ),
        ("developer_review_alerts", "Developer review alert messages"),
        ("private_detail_requests", "Pending private detail requests"),
        (
            "documentation_entries",
            "Synchronized documentation search entries",
        ),
        (
            "documentation_sync",
            "Documentation synchronization metadata",
        ),
        ("pages", "Page delivery and acknowledgement state"),
        ("paging_state", "Persistent ntfy subscription cursor"),
        ("metric_samples", "Minute-bucket dashboard statistics"),
        (
            "database_cleanup_status",
            "Background retention task status",
        ),
        (
            "command_statistics",
            "Persistent command usage and performance totals",
        ),
        (
            "member_statistics",
            "Aggregate Discord member counts, joins, and leaves",
        ),
        (
            "support_posts",
            "Dashboard index of configured product support posts",
        ),
        ("post_timeline", "Recorded support-post workflow events"),
        (
            "developer_review_history",
            "Developer review workflow history",
        ),
        (
            "documentation_sync_history",
            "Documentation synchronization history",
        ),
        ("honeypot_events", "Honeypot moderation event history"),
        (
            "activity_logs",
            "Structured dashboard activity and error history",
        ),
    ])
}
