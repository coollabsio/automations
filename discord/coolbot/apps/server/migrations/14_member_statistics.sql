CREATE TABLE member_statistics (
    day_started_at INTEGER PRIMARY KEY,
    member_count INTEGER NOT NULL,
    joins INTEGER NOT NULL DEFAULT 0,
    leaves INTEGER NOT NULL DEFAULT 0
);
