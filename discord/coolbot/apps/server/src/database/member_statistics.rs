use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1_000;

#[derive(FromRow)]
pub struct MemberStatistics {
    pub day_started_at: i64,
    pub member_count: i64,
    pub joins: i64,
    pub leaves: i64,
}

pub async fn set_count(database: &SqlitePool, member_count: u64) -> Result<()> {
    sqlx::query("INSERT INTO member_statistics (day_started_at, member_count) VALUES (?, ?) ON CONFLICT(day_started_at) DO UPDATE SET member_count = excluded.member_count")
        .bind(today())
        .bind(member_count as i64)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn record_join(database: &SqlitePool, member_count: u64) -> Result<()> {
    record(database, member_count, 1, 0).await
}

pub async fn record_leave(database: &SqlitePool, member_count: u64) -> Result<()> {
    record(database, member_count, 0, 1).await
}

async fn record(database: &SqlitePool, member_count: u64, joins: i64, leaves: i64) -> Result<()> {
    sqlx::query("INSERT INTO member_statistics (day_started_at, member_count, joins, leaves) VALUES (?, ?, ?, ?) ON CONFLICT(day_started_at) DO UPDATE SET member_count = excluded.member_count, joins = member_statistics.joins + excluded.joins, leaves = member_statistics.leaves + excluded.leaves")
        .bind(today())
        .bind(member_count as i64)
        .bind(joins)
        .bind(leaves)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn since(database: &SqlitePool, days: u16) -> Result<Vec<MemberStatistics>> {
    let cutoff = today() - (i64::from(days.saturating_sub(1)) * DAY_MILLIS);
    Ok(sqlx::query_as::<_, MemberStatistics>("SELECT day_started_at, member_count, joins, leaves FROM member_statistics WHERE day_started_at >= ? ORDER BY day_started_at")
        .bind(cutoff)
        .fetch_all(database)
        .await?)
}

fn today() -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    now - now.rem_euclid(DAY_MILLIS)
}
