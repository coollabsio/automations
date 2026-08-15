CREATE TABLE documentation_sync_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('updated', 'unchanged', 'failed')),
    entry_count INTEGER NOT NULL DEFAULT 0,
    triggered_by TEXT NOT NULL,
    detail TEXT,
    synced_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX documentation_sync_history_synced_at_idx ON documentation_sync_history (synced_at DESC);
