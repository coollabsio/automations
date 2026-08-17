CREATE TABLE sensitive_scanner_ignores (
    scope TEXT NOT NULL CHECK (scope IN ('channel', 'user')),
    target_id INTEGER NOT NULL,
    expires_at INTEGER,
    created_by INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (scope, target_id)
);

CREATE INDEX sensitive_scanner_ignores_expiry_idx
ON sensitive_scanner_ignores (expires_at);
