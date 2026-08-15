ALTER TABLE developer_review_requests ADD COLUMN requested_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE developer_review_alerts ADD COLUMN user_type TEXT NOT NULL DEFAULT 'unknown';
ALTER TABLE developer_review_alerts ADD COLUMN requested_at INTEGER NOT NULL DEFAULT 0;
