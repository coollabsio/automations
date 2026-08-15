CREATE TABLE support_posts (
    thread_id INTEGER PRIMARY KEY,
    forum_id INTEGER NOT NULL,
    product TEXT NOT NULL,
    forum TEXT NOT NULL,
    title TEXT NOT NULL,
    owner_id INTEGER,
    owner_name TEXT,
    owner_avatar_url TEXT,
    status TEXT NOT NULL,
    message_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0,
    locked INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX support_posts_by_activity
    ON support_posts (updated_at DESC);

CREATE INDEX support_posts_by_product_status
    ON support_posts (product, status);
