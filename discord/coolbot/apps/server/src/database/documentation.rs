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
