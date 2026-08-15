CREATE TABLE post_timeline (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread_id INTEGER NOT NULL,
    kind TEXT NOT NULL,
    description TEXT NOT NULL,
    occurred_at INTEGER NOT NULL
);

CREATE INDEX post_timeline_by_post
    ON post_timeline (thread_id, occurred_at DESC);
