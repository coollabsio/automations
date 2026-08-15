use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Entry {
    pub id: i64,
    pub summary: String,
    pub level: String,
    pub feature: String,
    pub actor: String,
    pub context: String,
    pub details: String,
    pub url: Option<String>,
    pub occurred_at: i64,
}

pub struct NewEntry<'a> {
    pub summary: &'a str,
    pub level: &'a str,
    pub feature: &'a str,
    pub actor: &'a str,
    pub context: &'a str,
    pub details: &'a str,
    pub url: Option<&'a str>,
}

pub async fn record(database: &SqlitePool, entry: NewEntry<'_>) -> Result<()> {
    sqlx::query("INSERT INTO activity_logs (summary, level, feature, actor, context, details, url) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(entry.summary)
        .bind(entry.level)
        .bind(entry.feature)
        .bind(entry.actor)
        .bind(entry.context)
        .bind(entry.details)
        .bind(entry.url)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn list(
    database: &SqlitePool,
    query: &str,
    level: &str,
    limit: i64,
    offset: i64,
) -> Result<(Vec<Entry>, i64)> {
    let pattern = format!("%{}%", query.trim());
    let rows = sqlx::query_as::<_, Entry>("SELECT id, summary, level, feature, actor, context, details, url, occurred_at FROM activity_logs WHERE (? = '' OR level = ?) AND (? = '%%' OR summary LIKE ? OR feature LIKE ? OR actor LIKE ? OR context LIKE ? OR details LIKE ?) ORDER BY occurred_at DESC, id DESC LIMIT ? OFFSET ?")
        .bind(level).bind(level).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(limit).bind(offset)
        .fetch_all(database).await?;
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM activity_logs WHERE (? = '' OR level = ?) AND (? = '%%' OR summary LIKE ? OR feature LIKE ? OR actor LIKE ? OR context LIKE ? OR details LIKE ?)")
        .bind(level).bind(level).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern)
        .fetch_one(database).await?;
    Ok((rows, total))
}
