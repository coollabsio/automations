CREATE TABLE honeypot_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    message_id INTEGER NOT NULL UNIQUE,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    action TEXT NOT NULL,
    action_success INTEGER NOT NULL DEFAULT 0,
    dm_sent INTEGER,
    trigger_type TEXT NOT NULL,
    error TEXT,
    triggered_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX honeypot_events_triggered_at_idx ON honeypot_events (triggered_at DESC);
CREATE INDEX honeypot_events_user_id_idx ON honeypot_events (user_id, triggered_at DESC);
