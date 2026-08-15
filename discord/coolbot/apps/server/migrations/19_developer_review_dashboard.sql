ALTER TABLE developer_review_requests ADD COLUMN requested_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE developer_review_alerts ADD COLUMN user_type TEXT NOT NULL DEFAULT 'unknown';
ALTER TABLE developer_review_alerts ADD COLUMN requested_at INTEGER NOT NULL DEFAULT 0;

CREATE TABLE developer_review_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    thread_id INTEGER NOT NULL,
    user_type TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('waiting', 'alerted', 'resolved')),
    requested_at INTEGER NOT NULL DEFAULT (unixepoch()),
    resolved_at INTEGER
);

CREATE INDEX developer_review_history_status_idx ON developer_review_history (status, requested_at DESC);
CREATE UNIQUE INDEX developer_review_history_active_idx ON developer_review_history (thread_id) WHERE resolved_at IS NULL;

INSERT OR IGNORE INTO developer_review_history (thread_id, user_type, status, requested_at)
SELECT thread_id, user_type, 'waiting', CASE WHEN requested_at = 0 THEN unixepoch() ELSE requested_at END FROM developer_review_requests;
INSERT OR IGNORE INTO developer_review_history (thread_id, user_type, status, requested_at)
SELECT thread_id, user_type, 'alerted', CASE WHEN requested_at = 0 THEN unixepoch() ELSE requested_at END FROM developer_review_alerts;
