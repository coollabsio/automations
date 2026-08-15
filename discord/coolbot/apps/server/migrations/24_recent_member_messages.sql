CREATE TABLE recent_member_messages (
    message_id INTEGER PRIMARY KEY,
    channel_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX recent_member_messages_user_created_idx
    ON recent_member_messages (user_id, created_at DESC);
CREATE INDEX recent_member_messages_created_idx
    ON recent_member_messages (created_at);
