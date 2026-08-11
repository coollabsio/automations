CREATE TABLE support_post_owners (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    owner_id INTEGER NOT NULL
);

CREATE TABLE post_recovery_tasks (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    owner_id INTEGER NOT NULL,
    prompt_message_id INTEGER NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('starter_deleted', 'owner_left')),
    close_at INTEGER NOT NULL
);
