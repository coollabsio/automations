CREATE TABLE pages (
    id TEXT PRIMARY KEY,
    requester_id INTEGER NOT NULL,
    channel_id INTEGER NOT NULL,
    message_id INTEGER,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 4),
    status TEXT NOT NULL CHECK (status IN ('draft', 'sending', 'pending', 'acknowledging', 'acknowledged', 'failed', 'expired', 'cancelled')),
    response TEXT,
    ntfy_event_id TEXT UNIQUE,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    acknowledged_at INTEGER,
    expires_at INTEGER NOT NULL
);

CREATE INDEX pages_duplicate_lookup
    ON pages (title, created_at DESC);

CREATE TABLE paging_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
