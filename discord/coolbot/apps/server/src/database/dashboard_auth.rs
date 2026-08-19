use anyhow::Result;
use sqlx::{FromRow, SqlitePool};

#[derive(Clone, FromRow)]
pub struct Session {
    pub user_id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub auth_checked_at: i64,
}

#[derive(FromRow)]
pub struct ManagedSession {
    pub token_hash: String,
    pub user_id: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub created_at: i64,
    pub last_seen_at: i64,
    pub expires_at: i64,
}

pub async fn save_oauth_state(
    database: &SqlitePool,
    state_hash: &str,
    verifier: &str,
    expires_at: i64,
) -> Result<()> {
    sqlx::query("DELETE FROM dashboard_oauth_states WHERE expires_at <= unixepoch()")
        .execute(database)
        .await?;
    sqlx::query("INSERT INTO dashboard_oauth_states (state_hash, pkce_verifier, expires_at) VALUES (?, ?, ?)")
        .bind(state_hash)
        .bind(verifier)
        .bind(expires_at)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn consume_oauth_state(
    database: &SqlitePool,
    state_hash: &str,
) -> Result<Option<String>> {
    let mut transaction = database.begin().await?;
    let verifier = sqlx::query_scalar::<_, String>(
        "SELECT pkce_verifier FROM dashboard_oauth_states WHERE state_hash = ? AND expires_at > unixepoch()",
    )
    .bind(state_hash)
    .fetch_optional(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM dashboard_oauth_states WHERE state_hash = ?")
        .bind(state_hash)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(verifier)
}

pub async fn create_session(
    database: &SqlitePool,
    token_hash: &str,
    user_id: &str,
    display_name: &str,
    avatar_url: Option<&str>,
    expires_at: i64,
) -> Result<()> {
    sqlx::query("INSERT INTO dashboard_sessions (token_hash, user_id, display_name, avatar_url, created_at, last_seen_at, auth_checked_at, expires_at) VALUES (?, ?, ?, ?, unixepoch(), unixepoch(), unixepoch(), ?)")
        .bind(token_hash)
        .bind(user_id)
        .bind(display_name)
        .bind(avatar_url)
        .bind(expires_at)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn session(
    database: &SqlitePool,
    token_hash: &str,
    idle_seconds: i64,
) -> Result<Option<Session>> {
    let session = sqlx::query_as::<_, Session>("SELECT user_id, display_name, avatar_url, auth_checked_at FROM dashboard_sessions WHERE token_hash = ? AND expires_at > unixepoch() AND last_seen_at > unixepoch() - ?")
        .bind(token_hash)
        .bind(idle_seconds)
        .fetch_optional(database)
        .await?;
    if session.is_some() {
        sqlx::query(
            "UPDATE dashboard_sessions SET last_seen_at = unixepoch() WHERE token_hash = ?",
        )
        .bind(token_hash)
        .execute(database)
        .await?;
    }
    Ok(session)
}

pub async fn mark_authorized(database: &SqlitePool, token_hash: &str) -> Result<()> {
    sqlx::query("UPDATE dashboard_sessions SET auth_checked_at = unixepoch() WHERE token_hash = ?")
        .bind(token_hash)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn delete_session(database: &SqlitePool, token_hash: &str) -> Result<()> {
    sqlx::query("DELETE FROM dashboard_sessions WHERE token_hash = ?")
        .bind(token_hash)
        .execute(database)
        .await?;
    Ok(())
}

pub async fn active_sessions(database: &SqlitePool) -> Result<Vec<ManagedSession>> {
    Ok(sqlx::query_as::<_, ManagedSession>("SELECT token_hash, user_id, display_name, avatar_url, created_at, last_seen_at, expires_at FROM dashboard_sessions WHERE expires_at > unixepoch() ORDER BY last_seen_at DESC")
        .fetch_all(database)
        .await?)
}

pub async fn delete_user_sessions(
    database: &SqlitePool,
    user_id: &str,
    except_token_hash: Option<&str>,
) -> Result<u64> {
    Ok(sqlx::query(
        "DELETE FROM dashboard_sessions WHERE user_id = ? AND (? IS NULL OR token_hash != ?)",
    )
    .bind(user_id)
    .bind(except_token_hash)
    .bind(except_token_hash)
    .execute(database)
    .await?
    .rows_affected())
}
