use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, FromRow)]
pub struct AutoresponseRule {
    pub id: i64,
    pub name: String,
    pub pattern: String,
    pub response: String,
    pub cooldown_minutes: i64,
    pub enabled: bool,
    pub match_count: i64,
}
#[derive(Clone, FromRow)]
pub struct ModerationRule {
    pub id: i64,
    pub name: String,
    pub pattern: String,
    pub reason: String,
    pub enabled: bool,
    pub match_count: i64,
}
#[derive(FromRow)]
pub struct AutoresponseActivity {
    pub id: i64,
    pub rule_name: String,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub channel_id: i64,
    pub channel_name: String,
    pub result: String,
    pub created_at: i64,
}
#[derive(FromRow)]
pub struct ModerationActivity {
    pub id: i64,
    pub rule_name: String,
    pub user_id: i64,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub channel_id: i64,
    pub channel_name: String,
    pub action: String,
    pub reason: String,
    pub success: bool,
    pub error: Option<String>,
    pub created_at: i64,
}

pub async fn autoresponse_rules(pool: &SqlitePool) -> Result<Vec<AutoresponseRule>> {
    Ok(sqlx::query_as("SELECT id, name, pattern, response, cooldown_minutes, enabled, match_count FROM autoresponse_rules ORDER BY name COLLATE NOCASE").fetch_all(pool).await?)
}
pub async fn moderation_rules(pool: &SqlitePool) -> Result<Vec<ModerationRule>> {
    Ok(sqlx::query_as("SELECT id, name, pattern, reason, enabled, match_count FROM moderation_rules ORDER BY name COLLATE NOCASE").fetch_all(pool).await?)
}

pub async fn claim_autoresponse(
    pool: &SqlitePool,
    rule: &AutoresponseRule,
    user_id: u64,
    channel_id: u64,
) -> Result<bool> {
    let result = sqlx::query("INSERT INTO autoresponse_cooldowns (rule_id, user_id, channel_id) VALUES (?, ?, ?) ON CONFLICT(rule_id, user_id, channel_id) DO UPDATE SET triggered_at = unixepoch() WHERE autoresponse_cooldowns.triggered_at + (? * 60) <= unixepoch()")
        .bind(rule.id).bind(user_id as i64).bind(channel_id as i64).bind(rule.cooldown_minutes).execute(pool).await?;
    Ok(result.rows_affected() == 1)
}
pub async fn record_autoresponse(
    pool: &SqlitePool,
    rule: &AutoresponseRule,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    channel_id: u64,
    channel_name: &str,
    result: &str,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO autoresponse_activity (rule_id, rule_name, user_id, user_name, avatar_url, channel_id, channel_name, result) VALUES (?, ?, ?, ?, ?, ?, ?, ?)").bind(rule.id).bind(&rule.name).bind(user_id as i64).bind(user_name).bind(avatar_url).bind(channel_id as i64).bind(channel_name).bind(result).execute(&mut *tx).await?;
    if result == "Sent" {
        sqlx::query("UPDATE autoresponse_rules SET match_count = match_count + 1, updated_at = unixepoch() WHERE id = ?").bind(rule.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn record_moderation(
    pool: &SqlitePool,
    rule: &ModerationRule,
    user_id: u64,
    user_name: &str,
    avatar_url: Option<&str>,
    channel_id: u64,
    channel_name: &str,
    action: &str,
    success: bool,
    error: Option<&str>,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO moderation_activity (rule_id, rule_name, user_id, user_name, avatar_url, channel_id, channel_name, action, reason, success, error) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)").bind(rule.id).bind(&rule.name).bind(user_id as i64).bind(user_name).bind(avatar_url).bind(channel_id as i64).bind(channel_name).bind(action).bind(&rule.reason).bind(success).bind(error).execute(&mut *tx).await?;
    sqlx::query("UPDATE moderation_rules SET match_count = match_count + 1, updated_at = unixepoch() WHERE id = ?").bind(rule.id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn autoresponse_activity(pool: &SqlitePool) -> Result<Vec<AutoresponseActivity>> {
    Ok(sqlx::query_as("SELECT id, rule_name, user_id, user_name, avatar_url, channel_id, channel_name, result, created_at FROM autoresponse_activity ORDER BY created_at DESC LIMIT 500").fetch_all(pool).await?)
}
pub async fn moderation_activity(pool: &SqlitePool) -> Result<Vec<ModerationActivity>> {
    Ok(sqlx::query_as("SELECT id, rule_name, user_id, user_name, avatar_url, channel_id, channel_name, action, reason, success, error, created_at FROM moderation_activity ORDER BY created_at DESC LIMIT 500").fetch_all(pool).await?)
}
