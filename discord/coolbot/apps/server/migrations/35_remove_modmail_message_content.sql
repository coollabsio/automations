CREATE TABLE modmail_messages_without_content (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id INTEGER NOT NULL REFERENCES modmail_tickets(id) ON DELETE CASCADE,
    direction TEXT NOT NULL,
    author_id INTEGER NOT NULL,
    attachment_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

INSERT INTO modmail_messages_without_content (
    id,
    ticket_id,
    direction,
    author_id,
    attachment_count,
    created_at
)
SELECT
    id,
    ticket_id,
    direction,
    author_id,
    attachment_count,
    created_at
FROM modmail_messages;

DROP TABLE modmail_messages;
ALTER TABLE modmail_messages_without_content RENAME TO modmail_messages;

CREATE INDEX modmail_messages_ticket_idx
ON modmail_messages (ticket_id, created_at);
