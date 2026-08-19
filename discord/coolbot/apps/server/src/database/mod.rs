pub mod activity_logs;
pub mod automation;
pub mod cleanup;
pub mod closures;
pub mod command_statistics;
pub mod contributors;
pub mod dashboard_auth;
pub mod developer_reviews;
pub mod documentation;
pub mod honeypot;
pub mod incomplete_posts;
pub mod member_statistics;
pub mod modmail;
pub mod pages;
pub mod post_owners;
pub mod post_timeline;
pub mod private_details;
pub mod recovery;
pub mod self_roles;
pub mod sensitive_detections;
pub mod suggestions;
pub mod support_posts;
pub mod verification;

use std::{fs, path::Path, time::Duration};

use anyhow::{Context, Result};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqliteSynchronous},
};

pub async fn connect(path: &Path) -> Result<SqlitePool> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create database directory {}", parent.display()))?;
    }

    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePool::connect_with(options)
        .await
        .context("failed to connect to SQLite")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("failed to apply database migrations")?;

    Ok(pool)
}
