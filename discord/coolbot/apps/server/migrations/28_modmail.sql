CREATE TABLE modmail_tickets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    thread_id INTEGER NOT NULL UNIQUE,
    webhook_id INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'open',
    opened_at INTEGER NOT NULL DEFAULT (unixepoch()),
    closed_at INTEGER,
    closed_by INTEGER
);

CREATE UNIQUE INDEX modmail_tickets_active_user_idx
ON modmail_tickets (user_id) WHERE status = 'open';
CREATE INDEX modmail_tickets_opened_idx ON modmail_tickets (opened_at DESC);

CREATE TABLE modmail_pending_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    content TEXT NOT NULL,
    attachments_json TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX modmail_pending_user_idx ON modmail_pending_messages (user_id, created_at);

CREATE TABLE modmail_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id INTEGER NOT NULL REFERENCES modmail_tickets(id) ON DELETE CASCADE,
    direction TEXT NOT NULL,
    author_id INTEGER NOT NULL,
    content TEXT NOT NULL,
    attachment_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX modmail_messages_ticket_idx ON modmail_messages (ticket_id, created_at);

CREATE TABLE modmail_blacklist (
    user_id INTEGER PRIMARY KEY,
    user_name TEXT NOT NULL,
    reason TEXT,
    created_by INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
