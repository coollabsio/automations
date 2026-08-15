CREATE TABLE contributor_eligibility (
    github_username TEXT COLLATE NOCASE NOT NULL,
    repository TEXT NOT NULL,
    synced_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (github_username, repository)
);

CREATE TABLE contributor_verifications (
    discord_user_id INTEGER PRIMARY KEY,
    token TEXT NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE contributor_claims (
    discord_user_id INTEGER PRIMARY KEY,
    discord_name TEXT NOT NULL,
    avatar_url TEXT,
    github_username TEXT COLLATE NOCASE,
    repository_count INTEGER,
    granted_through TEXT NOT NULL,
    granted_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE contributor_repository_sync (
    repository TEXT PRIMARY KEY,
    contributor_count INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    last_synced_at INTEGER,
    error TEXT
);

CREATE INDEX contributor_claims_granted_at_idx ON contributor_claims (granted_at DESC);
CREATE INDEX contributor_verifications_expires_at_idx ON contributor_verifications (expires_at);
