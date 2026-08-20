use anyhow::Result;
use serenity::all::UserId;
use sqlx::{FromRow, SqlitePool};

#[derive(FromRow)]
pub struct Claim {
    pub discord_user_id: i64,
    pub discord_name: String,
    pub avatar_url: Option<String>,
    pub github_username: Option<String>,
    pub repository_count: Option<i64>,
    pub granted_through: String,
    pub granted_at: i64,
}

#[derive(FromRow)]
pub struct RepositorySync {
    pub repository: String,
    pub contributor_count: i64,
    pub status: String,
    pub last_synced_at: Option<i64>,
    pub error: Option<String>,
}

pub async fn verification_token(pool: &SqlitePool, user_id: UserId) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT token FROM contributor_verifications WHERE discord_user_id = ? AND expires_at > unixepoch()")
        .bind(user_id.get() as i64).fetch_optional(pool).await?)
}

pub async fn create_verification(
    pool: &SqlitePool,
    user_id: UserId,
    token: &str,
    expiry_minutes: u64,
) -> Result<()> {
    sqlx::query("INSERT INTO contributor_verifications (discord_user_id, token, expires_at) VALUES (?, ?, unixepoch() + ?) ON CONFLICT(discord_user_id) DO UPDATE SET token = excluded.token, expires_at = excluded.expires_at")
        .bind(user_id.get() as i64)
        .bind(token)
        .bind((expiry_minutes * 60) as i64)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn remove_verification(pool: &SqlitePool, user_id: UserId) -> Result<()> {
    sqlx::query("DELETE FROM contributor_verifications WHERE discord_user_id = ?")
        .bind(user_id.get() as i64)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn repositories_for(pool: &SqlitePool, username: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT repository FROM contributor_eligibility WHERE github_username = ? COLLATE NOCASE ORDER BY repository")
        .bind(username).fetch_all(pool).await?)
}

pub async fn replace_repository(
    pool: &SqlitePool,
    repository: &str,
    usernames: &[String],
) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM contributor_eligibility WHERE repository = ?")
        .bind(repository)
        .execute(&mut *transaction)
        .await?;
    for username in usernames {
        sqlx::query(
            "INSERT INTO contributor_eligibility (github_username, repository) VALUES (?, ?)",
        )
        .bind(username)
        .bind(repository)
        .execute(&mut *transaction)
        .await?;
    }
    sqlx::query("INSERT INTO contributor_repository_sync (repository, contributor_count, status, last_synced_at, error) VALUES (?, ?, 'synced', unixepoch(), NULL) ON CONFLICT(repository) DO UPDATE SET contributor_count = excluded.contributor_count, status = 'synced', last_synced_at = excluded.last_synced_at, error = NULL")
        .bind(repository).bind(usernames.len() as i64).execute(&mut *transaction).await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn mark_repository_failed(
    pool: &SqlitePool,
    repository: &str,
    error: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO contributor_repository_sync (repository, status, error) VALUES (?, 'failed', ?) ON CONFLICT(repository) DO UPDATE SET status = 'failed', error = excluded.error")
        .bind(repository).bind(error).execute(pool).await?;
    Ok(())
}

pub async fn record_claim(
    pool: &SqlitePool,
    user_id: UserId,
    discord_name: &str,
    avatar_url: Option<&str>,
    github_username: &str,
    repository_count: usize,
) -> Result<()> {
    sqlx::query("INSERT INTO contributor_claims (discord_user_id, discord_name, avatar_url, github_username, repository_count, granted_through) VALUES (?, ?, ?, ?, ?, 'GitHub verification') ON CONFLICT(discord_user_id) DO UPDATE SET discord_name = excluded.discord_name, avatar_url = excluded.avatar_url, github_username = excluded.github_username, repository_count = excluded.repository_count, granted_through = excluded.granted_through, granted_at = unixepoch()")
        .bind(user_id.get() as i64).bind(discord_name).bind(avatar_url).bind(github_username).bind(repository_count as i64).execute(pool).await?;
    Ok(())
}

pub async fn record_manual(
    pool: &SqlitePool,
    user_id: UserId,
    discord_name: &str,
    avatar_url: Option<&str>,
) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO contributor_claims (discord_user_id, discord_name, avatar_url, granted_through) VALUES (?, ?, ?, 'Manual')")
        .bind(user_id.get() as i64).bind(discord_name).bind(avatar_url).execute(pool).await?;
    Ok(())
}

pub async fn remove_claim(pool: &SqlitePool, user_id: UserId) -> Result<()> {
    sqlx::query("DELETE FROM contributor_claims WHERE discord_user_id = ?")
        .bind(user_id.get() as i64)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn claims(pool: &SqlitePool) -> Result<Vec<Claim>> {
    Ok(sqlx::query_as("SELECT discord_user_id, discord_name, avatar_url, github_username, repository_count, granted_through, granted_at FROM contributor_claims ORDER BY granted_at DESC")
        .fetch_all(pool).await?)
}

pub async fn repositories(pool: &SqlitePool) -> Result<Vec<RepositorySync>> {
    Ok(sqlx::query_as("SELECT repository, contributor_count, status, last_synced_at, error FROM contributor_repository_sync ORDER BY repository")
        .fetch_all(pool).await?)
}
