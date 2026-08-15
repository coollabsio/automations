use anyhow::Result;
use serenity::all::{ChannelId, User};
use sqlx::SqlitePool;

pub struct SupportPost<'a> {
    pub thread_id: ChannelId,
    pub forum_id: ChannelId,
    pub product: &'a str,
    pub forum: &'a str,
    pub title: &'a str,
    pub owner_id: Option<u64>,
    pub owner: Option<&'a User>,
    pub status: &'a str,
    pub message_count: u64,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived: bool,
    pub locked: bool,
}

pub async fn upsert(database: &SqlitePool, post: &SupportPost<'_>) -> Result<()> {
    let previous =
        sqlx::query_scalar::<_, String>("SELECT status FROM support_posts WHERE thread_id = ?")
            .bind(post.thread_id.get() as i64)
            .fetch_optional(database)
            .await?;
    let owner_name = post.owner.map(|user| user.name.as_str());
    let owner_avatar = post.owner.map(User::face);
    sqlx::query("INSERT INTO support_posts (thread_id, forum_id, product, forum, title, owner_id, owner_name, owner_avatar_url, status, message_count, created_at, updated_at, archived, locked) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(thread_id) DO UPDATE SET forum_id = excluded.forum_id, product = excluded.product, forum = excluded.forum, title = excluded.title, owner_id = COALESCE(excluded.owner_id, support_posts.owner_id), owner_name = COALESCE(excluded.owner_name, support_posts.owner_name), owner_avatar_url = COALESCE(excluded.owner_avatar_url, support_posts.owner_avatar_url), status = excluded.status, message_count = MAX(excluded.message_count, support_posts.message_count), updated_at = MAX(excluded.updated_at, support_posts.updated_at), archived = excluded.archived, locked = excluded.locked")
        .bind(post.thread_id.get() as i64)
        .bind(post.forum_id.get() as i64)
        .bind(post.product)
        .bind(post.forum)
        .bind(post.title)
        .bind(post.owner_id.map(|id| id as i64))
        .bind(owner_name)
        .bind(owner_avatar)
        .bind(post.status)
        .bind(post.message_count as i64)
        .bind(post.created_at)
        .bind(post.updated_at)
        .bind(post.archived)
        .bind(post.locked)
        .execute(database)
        .await?;
    if previous.is_none() {
        super::post_timeline::record(
            database,
            post.thread_id,
            "created",
            "Support post was created and indexed.",
            post.created_at,
        )
        .await?;
    } else if previous.as_deref() != Some(post.status) {
        let kind = format!("status:{}", post.status.to_lowercase().replace(' ', "-"));
        super::post_timeline::record(
            database,
            post.thread_id,
            &kind,
            &format!("Post status changed to {}.", post.status),
            post.updated_at,
        )
        .await?;
    }
    Ok(())
}

pub async fn record_message(
    database: &SqlitePool,
    thread_id: ChannelId,
    author: &User,
    occurred_at: i64,
) -> Result<bool> {
    let result = sqlx::query("UPDATE support_posts SET message_count = message_count + 1, updated_at = MAX(updated_at, ?), owner_name = CASE WHEN owner_id = ? THEN ? ELSE owner_name END, owner_avatar_url = CASE WHEN owner_id = ? THEN ? ELSE owner_avatar_url END WHERE thread_id = ?")
        .bind(occurred_at)
        .bind(author.id.get() as i64)
        .bind(&author.name)
        .bind(author.id.get() as i64)
        .bind(author.face())
        .bind(thread_id.get() as i64)
        .execute(database)
        .await?;
    Ok(result.rows_affected() > 0)
}
