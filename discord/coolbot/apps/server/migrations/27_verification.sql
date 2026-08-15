CREATE TABLE verification_attempts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    result TEXT NOT NULL,
    joined_at INTEGER,
    completed_at INTEGER NOT NULL DEFAULT (unixepoch()),
    error TEXT
);

CREATE INDEX verification_attempts_completed_idx ON verification_attempts (completed_at DESC);
CREATE INDEX verification_attempts_result_idx ON verification_attempts (result, completed_at DESC);
