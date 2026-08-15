CREATE TABLE command_statistics (
    command_name TEXT PRIMARY KEY,
    uses INTEGER NOT NULL DEFAULT 0,
    successes INTEGER NOT NULL DEFAULT 0,
    total_duration_ms INTEGER NOT NULL DEFAULT 0,
    last_used_at INTEGER NOT NULL
);
