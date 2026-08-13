CREATE TABLE documentation_entries (
    product TEXT NOT NULL,
    name TEXT NOT NULL,
    link TEXT NOT NULL,
    PRIMARY KEY (product, name)
);

CREATE TABLE documentation_sync (
    product TEXT PRIMARY KEY NOT NULL,
    etag TEXT,
    synced_at INTEGER NOT NULL DEFAULT (unixepoch())
);
