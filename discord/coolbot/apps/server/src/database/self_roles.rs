use anyhow::Result;
use serenity::all::UserId;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Event {
    pub id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub group_label: String,
    pub role_label: Option<String>,
    pub action: String,
    pub created_at: i64,
}

pub struct NewEvent<'a> {
    pub user_id: UserId,
    pub user_name: &'a str,
    pub avatar_url: Option<&'a str>,
    pub group_key: &'a str,
    pub group_label: &'a str,
    pub role_key: Option<&'a str>,
    pub role_label: Option<&'a str>,
    pub action: &'a str,
}

pub async fn record(pool: &SqlitePool, event: NewEvent<'_>) -> Result<()> {
    sqlx::query("INSERT INTO self_role_events (user_id, user_name, avatar_url, group_key, group_label, role_key, role_label, action) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(event.user_id.get() as i64)
        .bind(event.user_name)
        .bind(event.avatar_url)
        .bind(event.group_key)
        .bind(event.group_label)
        .bind(event.role_key)
        .bind(event.role_label)
        .bind(event.action)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn events(pool: &SqlitePool) -> Result<Vec<Event>> {
    Ok(sqlx::query_as("SELECT id, user_id, user_name, avatar_url, group_label, role_label, action, created_at FROM self_role_events ORDER BY created_at DESC, id DESC")
        .fetch_all(pool)
        .await?)
}
