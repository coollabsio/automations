CREATE TABLE incomplete_post_tasks (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    owner_id INTEGER NOT NULL,
    notice_message_id INTEGER NOT NULL,
    close_at INTEGER NOT NULL
);
