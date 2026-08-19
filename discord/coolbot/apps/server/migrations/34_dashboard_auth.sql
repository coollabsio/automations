CREATE TABLE dashboard_oauth_states (
    state_hash TEXT PRIMARY KEY,
    pkce_verifier TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE dashboard_sessions (
    token_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    avatar_url TEXT,
    created_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    auth_checked_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE INDEX dashboard_sessions_user_id_idx ON dashboard_sessions(user_id);
CREATE INDEX dashboard_sessions_expires_at_idx ON dashboard_sessions(expires_at);
