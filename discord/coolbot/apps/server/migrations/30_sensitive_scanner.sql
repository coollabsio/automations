CREATE TABLE sensitive_detections (
    message_id INTEGER PRIMARY KEY,
    channel_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    categories_json TEXT NOT NULL,
    sources_json TEXT NOT NULL,
    dm_delivered INTEGER NOT NULL,
    message_url TEXT NOT NULL,
    detected_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX sensitive_detections_detected_idx
ON sensitive_detections (detected_at DESC);
