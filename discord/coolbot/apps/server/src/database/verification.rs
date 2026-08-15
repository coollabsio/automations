use anyhow::Result;
use serenity::all::UserId;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Attempt {
    pub id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub result: String,
    pub joined_at: Option<i64>,
    pub completed_at: i64,
    pub error: Option<String>,
}

pub async fn record(
    pool: &SqlitePool,
    user_id: UserId,
    user_name: &str,
    avatar_url: Option<&str>,
    result: &str,
    joined_at: Option<i64>,
    error: Option<&str>,
) -> Result<()> {
    sqlx::query("INSERT INTO verification_attempts (user_id, user_name, avatar_url, result, joined_at, error) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(user_id.get() as i64).bind(user_name).bind(avatar_url).bind(result).bind(joined_at).bind(error).execute(pool).await?;
    Ok(())
}

pub async fn attempts(pool: &SqlitePool) -> Result<Vec<Attempt>> {
    Ok(sqlx::query_as("SELECT id, user_id, user_name, avatar_url, result, joined_at, completed_at, error FROM verification_attempts ORDER BY completed_at DESC")
        .fetch_all(pool).await?)
}
