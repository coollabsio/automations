CREATE TABLE autoresponse_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    pattern TEXT NOT NULL,
    response TEXT NOT NULL,
    cooldown_minutes INTEGER NOT NULL DEFAULT 10 CHECK (cooldown_minutes >= 0),
    enabled INTEGER NOT NULL DEFAULT 1,
    match_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE autoresponse_cooldowns (
    rule_id INTEGER NOT NULL REFERENCES autoresponse_rules(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL,
    channel_id INTEGER NOT NULL,
    triggered_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (rule_id, user_id, channel_id)
);

CREATE TABLE autoresponse_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER REFERENCES autoresponse_rules(id) ON DELETE SET NULL,
    rule_name TEXT NOT NULL,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    channel_id INTEGER NOT NULL,
    channel_name TEXT NOT NULL,
    result TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX autoresponse_activity_created_idx ON autoresponse_activity(created_at DESC);

CREATE TABLE moderation_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    pattern TEXT NOT NULL,
    reason TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    match_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE moderation_activity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER REFERENCES moderation_rules(id) ON DELETE SET NULL,
    rule_name TEXT NOT NULL,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    channel_id INTEGER NOT NULL,
    channel_name TEXT NOT NULL,
    action TEXT NOT NULL,
    reason TEXT NOT NULL,
    success INTEGER NOT NULL,
    error TEXT,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX moderation_activity_created_idx ON moderation_activity(created_at DESC);
