CREATE TABLE metric_samples_without_processing_time (
    metric TEXT NOT NULL,
    bucket_started_at INTEGER NOT NULL,
    value INTEGER NOT NULL,
    PRIMARY KEY (metric, bucket_started_at)
);

INSERT INTO metric_samples_without_processing_time (metric, bucket_started_at, value)
SELECT metric, bucket_started_at, value
FROM metric_samples
WHERE metric != 'event_processing_time';

DROP TABLE metric_samples;
ALTER TABLE metric_samples_without_processing_time RENAME TO metric_samples;

CREATE INDEX metric_samples_by_time
ON metric_samples (bucket_started_at);
