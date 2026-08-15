use anyhow::{Context, Result};
use sqlx::{FromRow, Sqlite, SqlitePool, Transaction};

#[derive(Clone, Debug, FromRow)]
pub struct Entry {
    pub name: String,
    pub link: String,
}

pub async fn entries(pool: &SqlitePool, product: &str) -> Result<Vec<Entry>> {
    sqlx::query_as::<_, Entry>(
        "SELECT name, link FROM documentation_entries WHERE product = ? ORDER BY name",
    )
    .bind(product)
    .fetch_all(pool)
    .await
    .context("failed to load documentation entries")
}

pub async fn etag(pool: &SqlitePool, product: &str) -> Result<Option<String>> {
    sqlx::query_scalar("SELECT etag FROM documentation_sync WHERE product = ?")
        .bind(product)
        .fetch_optional(pool)
        .await
        .context("failed to load documentation ETag")
        .map(Option::flatten)
}

pub async fn replace(
    pool: &SqlitePool,
    product: &str,
    entries: &[Entry],
    etag: Option<&str>,
) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM documentation_entries WHERE product = ?")
        .bind(product)
        .execute(&mut *transaction)
        .await?;
    for entry in entries {
        insert(&mut transaction, product, entry).await?;
    }
    sqlx::query(
        "INSERT INTO documentation_sync (product, etag, synced_at) VALUES (?, ?, unixepoch()) \
         ON CONFLICT(product) DO UPDATE SET etag = excluded.etag, synced_at = excluded.synced_at",
    )
    .bind(product)
    .bind(etag)
    .execute(&mut *transaction)
    .await?;
    transaction
        .commit()
        .await
        .context("failed to commit documentation sync")
}

async fn insert(
    transaction: &mut Transaction<'_, Sqlite>,
    product: &str,
    entry: &Entry,
) -> Result<()> {
    sqlx::query("INSERT INTO documentation_entries (product, name, link) VALUES (?, ?, ?)")
        .bind(product)
        .bind(&entry.name)
        .bind(&entry.link)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

#[derive(FromRow)]
pub struct SyncRecord {
    pub id: i64,
    pub product: String,
    pub status: String,
    pub entry_count: i64,
    pub triggered_by: String,
    pub detail: Option<String>,
    pub synced_at: i64,
}

pub async fn record_sync(
    pool: &SqlitePool,
    product: &str,
    status: &str,
    entry_count: usize,
    triggered_by: &str,
    detail: Option<&str>,
) -> Result<()> {
    sqlx::query("INSERT INTO documentation_sync_history (product, status, entry_count, triggered_by, detail) VALUES (?, ?, ?, ?, ?)")
        .bind(product).bind(status).bind(entry_count as i64).bind(triggered_by).bind(detail).execute(pool).await?;
    Ok(())
}

pub async fn history(
    pool: &SqlitePool,
    query: &str,
    status: &str,
    limit: i64,
    offset: i64,
) -> Result<(Vec<SyncRecord>, i64)> {
    let pattern = format!("%{}%", query.trim());
    let rows = sqlx::query_as::<_, SyncRecord>("SELECT id, product, status, entry_count, triggered_by, detail, synced_at FROM documentation_sync_history WHERE (? = 'all' OR status = ?) AND (? = '%%' OR product LIKE ? OR triggered_by LIKE ? OR COALESCE(detail, '') LIKE ?) ORDER BY synced_at DESC, id DESC LIMIT ? OFFSET ?")
        .bind(status).bind(status).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).bind(limit).bind(offset).fetch_all(pool).await?;
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM documentation_sync_history WHERE (? = 'all' OR status = ?) AND (? = '%%' OR product LIKE ? OR triggered_by LIKE ? OR COALESCE(detail, '') LIKE ?)")
        .bind(status).bind(status).bind(&pattern).bind(&pattern).bind(&pattern).bind(&pattern).fetch_one(pool).await?;
    Ok((rows, total))
}
