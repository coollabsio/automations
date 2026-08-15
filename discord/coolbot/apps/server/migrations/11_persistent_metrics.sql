CREATE TABLE metric_samples (
    metric TEXT NOT NULL,
    bucket_started_at INTEGER NOT NULL,
    value INTEGER NOT NULL,
    PRIMARY KEY (metric, bucket_started_at)
);

CREATE INDEX metric_samples_by_time
    ON metric_samples (bucket_started_at);

CREATE TABLE database_cleanup_status (
    task TEXT PRIMARY KEY,
    status TEXT NOT NULL,
    last_started_at INTEGER,
    last_completed_at INTEGER,
    next_run_at INTEGER NOT NULL,
    rows_removed INTEGER NOT NULL DEFAULT 0,
    error TEXT
);
