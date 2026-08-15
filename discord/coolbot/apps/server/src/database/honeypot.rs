use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Event {
    pub id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub action: String,
    pub action_success: bool,
    pub dm_sent: Option<bool>,
    pub trigger_type: String,
    pub error: Option<String>,
    pub triggered_at: i64,
}

pub async fn claim(
    pool: &SqlitePool,
    message_id: u64,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    action: &str,
    trigger_type: &str,
) -> Result<bool> {
    let result = sqlx::query("INSERT OR IGNORE INTO honeypot_events (message_id, user_id, user_name, avatar_url, action, trigger_type) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(message_id as i64).bind(user_id as i64).bind(user_name).bind(avatar_url).bind(action).bind(trigger_type).execute(pool).await?;
    Ok(result.rows_affected() == 1)
}

pub async fn complete(
    pool: &SqlitePool,
    message_id: u64,
    action_success: bool,
    dm_sent: Option<bool>,
    error: Option<&str>,
) -> Result<()> {
    sqlx::query("UPDATE honeypot_events SET action_success = ?, dm_sent = ?, error = ? WHERE message_id = ?")
        .bind(action_success).bind(dm_sent).bind(error).bind(message_id as i64).execute(pool).await?;
    Ok(())
}

pub async fn list(
    pool: &SqlitePool,
    query: &str,
    filter: &str,
    order: &str,
    limit: i64,
    offset: i64,
) -> Result<(Vec<Event>, i64)> {
    let pattern = format!("%{}%", query.trim());
    let condition = "(? = 'all' OR (? = 'kick' AND action = 'kick') OR (? = 'failed' AND action_success = 0) OR (? = 'dm-sent' AND dm_sent = 1) OR (? = 'dm-failed' AND dm_sent = 0))";
    let sql = format!(
        "SELECT id, user_id, user_name, avatar_url, action, action_success, dm_sent, trigger_type, error, triggered_at FROM honeypot_events WHERE {condition} AND (? = '%%' OR user_name LIKE ? OR CAST(user_id AS TEXT) LIKE ? OR trigger_type LIKE ?) ORDER BY {order} LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query_as::<_, Event>(&sql)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?;
    let count_sql = format!(
        "SELECT COUNT(*) FROM honeypot_events WHERE {condition} AND (? = '%%' OR user_name LIKE ? OR CAST(user_id AS TEXT) LIKE ? OR trigger_type LIKE ?)"
    );
    let total = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(filter)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .fetch_one(pool)
        .await?;
    Ok((rows, total))
}
