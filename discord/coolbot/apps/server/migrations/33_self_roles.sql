CREATE TABLE self_role_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    user_name TEXT NOT NULL,
    avatar_url TEXT,
    group_key TEXT NOT NULL,
    group_label TEXT NOT NULL,
    role_key TEXT,
    role_label TEXT,
    action TEXT NOT NULL CHECK (action IN ('added', 'removed', 'removed_all')),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX idx_self_role_events_created_at ON self_role_events(created_at);
CREATE INDEX idx_self_role_events_user_id ON self_role_events(user_id);
