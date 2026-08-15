CREATE TABLE activity_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    summary TEXT NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('information', 'error')),
    feature TEXT NOT NULL,
    actor TEXT NOT NULL,
    context TEXT NOT NULL,
    details TEXT NOT NULL,
    url TEXT,
    occurred_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX activity_logs_occurred_at_idx ON activity_logs (occurred_at DESC);
CREATE INDEX activity_logs_level_idx ON activity_logs (level, occurred_at DESC);
