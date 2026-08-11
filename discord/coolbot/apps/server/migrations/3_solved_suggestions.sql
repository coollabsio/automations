CREATE TABLE solved_suggestions (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    suggested_at INTEGER NOT NULL DEFAULT (unixepoch())
);
