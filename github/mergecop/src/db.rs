//! Tiny SQLite-backed store for per-PR review state.
//!
//! The bot needs to react to a *transition*: a PR we previously asked for
//! changes on later passes every check. That spans separate webhook deliveries
//! (and possibly process restarts), so the prior state must be persisted.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashSet;
use std::sync::Mutex;

/// Where a PR sits in the review lifecycle, as tracked by this bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// We submitted a REQUEST_CHANGES review and applied the waiting label.
    ChangesRequested,
    /// The PR later passed all checks; we removed the label and requested a
    /// maintainer review. Terminal — prevents re-pinging on every later push.
    ReviewRequested,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::ChangesRequested => "changes_requested",
            Status::ReviewRequested => "review_requested",
        }
    }

    fn parse(s: &str) -> Option<Status> {
        match s {
            "changes_requested" => Some(Status::ChangesRequested),
            "review_requested" => Some(Status::ReviewRequested),
            _ => None,
        }
    }
}

/// Handle to the SQLite database. Cheap to clone behind an `Arc`.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Open (creating if needed) the database at `path` and ensure the schema.
    pub fn open(path: &str) -> Result<Self> {
        let conn =
            Connection::open(path).with_context(|| format!("opening sqlite db at {path}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS pr_state (
                 repo       TEXT    NOT NULL,
                 pr_number  INTEGER NOT NULL,
                 status     TEXT    NOT NULL,
                 updated_at TEXT    NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (repo, pr_number)
             );
             -- Precomputed issue embeddings for duplicate detection. `vec` is the
             -- normalized f32 embedding stored as little-endian bytes.
             CREATE TABLE IF NOT EXISTS issue_vec (
                 repo       TEXT    NOT NULL,
                 number     INTEGER NOT NULL,
                 title      TEXT    NOT NULL,
                 state      TEXT    NOT NULL,
                 vec        BLOB    NOT NULL,
                 title_vec  BLOB,
                 updated_at TEXT    NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (repo, number)
             );
             CREATE INDEX IF NOT EXISTS issue_vec_open ON issue_vec (repo, state);
             -- Issues we've already posted a duplicate comment on, so we never
             -- double-post across webhook redeliveries, restarts, and catch-up.
             CREATE TABLE IF NOT EXISTS dup_commented (
                 repo         TEXT    NOT NULL,
                 number       INTEGER NOT NULL,
                 commented_at TEXT    NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (repo, number)
             );
             -- Findings a maintainer told the bot to stop flagging on a PR
             -- (via `!mergecop ignore` in the review thread). Keyed by the
             -- finding's stable key so the bot never re-posts it for that PR.
             CREATE TABLE IF NOT EXISTS ignored_finding (
                 repo       TEXT    NOT NULL,
                 pr_number  INTEGER NOT NULL,
                 key        TEXT    NOT NULL,
                 ignored_by TEXT,
                 ignored_at TEXT    NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (repo, pr_number, key)
             );",
        )
        .context("initializing schema")?;

        // Migrate older databases that predate the separate title embedding.
        // `ADD COLUMN ... title_vec` is a no-op once present, so only run it
        // when the column is missing. Existing rows get NULL and fall back to
        // the full-text vector for the title signal until they're re-embedded.
        let has_title_vec: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('issue_vec') WHERE name = 'title_vec'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false);
        if !has_title_vec {
            conn.execute("ALTER TABLE issue_vec ADD COLUMN title_vec BLOB", [])
                .context("adding title_vec column")?;
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Current tracked status for a PR, if any. `repo` is `"owner/name"`.
    pub fn get_status(&self, repo: &str, pr: u64) -> Result<Option<Status>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let raw: Option<String> = conn
            .query_row(
                "SELECT status FROM pr_state WHERE repo = ?1 AND pr_number = ?2",
                (repo, pr as i64),
                |row| row.get(0),
            )
            .optional()
            .context("reading pr_state")?;
        Ok(raw.as_deref().and_then(Status::parse))
    }

    /// Upsert the tracked status for a PR.
    pub fn set_status(&self, repo: &str, pr: u64, status: Status) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO pr_state (repo, pr_number, status, updated_at)
                 VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(repo, pr_number)
                 DO UPDATE SET status = excluded.status, updated_at = datetime('now')",
            (repo, pr as i64, status.as_str()),
        )
        .context("writing pr_state")?;
        Ok(())
    }

    /// Forget a PR (e.g. once it is closed).
    pub fn clear(&self, repo: &str, pr: u64) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM pr_state WHERE repo = ?1 AND pr_number = ?2",
            (repo, pr as i64),
        )
        .context("clearing pr_state")?;
        Ok(())
    }

    // ----- duplicate-issue detection -------------------------------------

    /// Insert or update an issue's embedding. `repo` is `"owner/name"`.
    pub fn upsert_issue_vec(
        &self,
        repo: &str,
        number: u64,
        title: &str,
        state: &str,
        vec: &[f32],
        title_vec: &[f32],
    ) -> Result<()> {
        let blob = vec_to_blob(vec);
        let title_blob = vec_to_blob(title_vec);
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO issue_vec (repo, number, title, state, vec, title_vec, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'))
             ON CONFLICT(repo, number) DO UPDATE SET
                 title = excluded.title, state = excluded.state,
                 vec = excluded.vec, title_vec = excluded.title_vec,
                 updated_at = datetime('now')",
            rusqlite::params![repo, number as i64, title, state, blob, title_blob],
        )
        .context("writing issue_vec")?;
        Ok(())
    }

    /// Update just the open/closed state of a stored issue (no-op if absent).
    pub fn set_issue_state(&self, repo: &str, number: u64, state: &str) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "UPDATE issue_vec SET state = ?3, updated_at = datetime('now')
                 WHERE repo = ?1 AND number = ?2",
            rusqlite::params![repo, number as i64, state],
        )
        .context("updating issue state")?;
        Ok(())
    }

    /// Load every issue vector for a repo (open *and* closed) — the candidate
    /// set for cosine comparison. A strong match to a closed issue is useful: it
    /// may mean the bug was already fixed. Backfill caps the corpus at ~10k
    /// issues, so this is a few-megabyte allocation at most.
    pub fn load_corpus_vecs(&self, repo: &str) -> Result<Vec<IssueVec>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn
            .prepare("SELECT number, title, vec, title_vec, state FROM issue_vec WHERE repo = ?1")
            .context("preparing load_corpus_vecs")?;
        let rows = stmt
            .query_map([repo], |row| {
                let number: i64 = row.get(0)?;
                let title: String = row.get(1)?;
                let blob: Vec<u8> = row.get(2)?;
                // NULL for rows written before the title-vector migration.
                let title_blob: Option<Vec<u8>> = row.get(3)?;
                let state: String = row.get(4)?;
                Ok(IssueVec {
                    number: number as u64,
                    title,
                    vec: blob_to_vec(&blob),
                    title_vec: title_blob.map(|b| blob_to_vec(&b)).unwrap_or_default(),
                    is_open: state == "open",
                })
            })
            .context("querying issue_vec")?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.context("reading issue_vec row")?);
        }
        Ok(out)
    }

    /// Count stored vectors for a repo (any state). Handy for backfill progress.
    pub fn count_vecs(&self, repo: &str) -> Result<u64> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM issue_vec WHERE repo = ?1",
                [repo],
                |row| row.get(0),
            )
            .context("counting issue_vec")?;
        Ok(n as u64)
    }

    /// Record that we posted a duplicate comment on an issue.
    pub fn mark_commented(&self, repo: &str, number: u64) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT OR IGNORE INTO dup_commented (repo, number) VALUES (?1, ?2)",
            (repo, number as i64),
        )
        .context("writing dup_commented")?;
        Ok(())
    }

    /// Whether we've already posted a duplicate comment on an issue.
    pub fn has_commented(&self, repo: &str, number: u64) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM dup_commented WHERE repo = ?1 AND number = ?2",
                (repo, number as i64),
                |row| row.get(0),
            )
            .optional()
            .context("reading dup_commented")?;
        Ok(found.is_some())
    }

    // ----- maintainer-ignored findings ----------------------------------

    /// Mark a finding (`key`) as ignored on a PR — the bot stops flagging it.
    pub fn ignore_finding(&self, repo: &str, pr: u64, key: &str, by: &str) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT OR IGNORE INTO ignored_finding (repo, pr_number, key, ignored_by)
                 VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![repo, pr as i64, key, by],
        )
        .context("writing ignored_finding")?;
        Ok(())
    }

    /// Undo `ignore_finding`, so the finding is flagged again.
    pub fn unignore_finding(&self, repo: &str, pr: u64, key: &str) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM ignored_finding WHERE repo = ?1 AND pr_number = ?2 AND key = ?3",
            rusqlite::params![repo, pr as i64, key],
        )
        .context("deleting ignored_finding")?;
        Ok(())
    }

    /// The set of finding keys a maintainer has ignored on a PR.
    pub fn ignored_findings(&self, repo: &str, pr: u64) -> Result<HashSet<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn
            .prepare("SELECT key FROM ignored_finding WHERE repo = ?1 AND pr_number = ?2")
            .context("preparing ignored_findings")?;
        let rows = stmt
            .query_map(rusqlite::params![repo, pr as i64], |row| row.get::<_, String>(0))
            .context("querying ignored_finding")?;
        let mut out = HashSet::new();
        for r in rows {
            out.insert(r.context("reading ignored_finding row")?);
        }
        Ok(out)
    }
}

/// An issue's stored title + embeddings, scoped to a repo.
#[derive(Debug, Clone)]
pub struct IssueVec {
    pub number: u64,
    pub title: String,
    /// Full title+body embedding.
    pub vec: Vec<f32>,
    /// Title-only embedding. Empty for rows predating the title-vector
    /// migration (callers fall back to `vec` for the title signal).
    pub title_vec: Vec<f32>,
    /// Whether the issue is currently open. Closed matches are still surfaced
    /// (a closed duplicate may already be fixed) but flagged as such.
    pub is_open: bool,
}

/// Pack an f32 vector into little-endian bytes for BLOB storage.
fn vec_to_blob(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for &x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

/// Unpack a little-endian f32 BLOB. Trailing bytes (corrupt row) are ignored.
fn blob_to_vec(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Db {
        Db::open(":memory:").unwrap()
    }

    #[test]
    fn roundtrip_and_overwrite() {
        let db = mem();
        assert_eq!(db.get_status("o/r", 1).unwrap(), None);

        db.set_status("o/r", 1, Status::ChangesRequested).unwrap();
        assert_eq!(db.get_status("o/r", 1).unwrap(), Some(Status::ChangesRequested));

        // Upsert moves it forward without creating a duplicate row.
        db.set_status("o/r", 1, Status::ReviewRequested).unwrap();
        assert_eq!(db.get_status("o/r", 1).unwrap(), Some(Status::ReviewRequested));
    }

    #[test]
    fn scoped_by_repo_and_number() {
        let db = mem();
        db.set_status("o/r", 1, Status::ChangesRequested).unwrap();
        assert_eq!(db.get_status("o/r", 2).unwrap(), None);
        assert_eq!(db.get_status("other/r", 1).unwrap(), None);
    }

    #[test]
    fn clear_forgets() {
        let db = mem();
        db.set_status("o/r", 1, Status::ChangesRequested).unwrap();
        db.clear("o/r", 1).unwrap();
        assert_eq!(db.get_status("o/r", 1).unwrap(), None);
    }

    #[test]
    fn issue_vec_roundtrip_and_open_filter() {
        let db = mem();
        db.upsert_issue_vec("o/r", 1, "open one", "open", &[0.1, 0.2, 0.3], &[0.7, 0.8, 0.9]).unwrap();
        db.upsert_issue_vec("o/r", 2, "closed one", "closed", &[0.4, 0.5, 0.6], &[0.0, 0.0, 0.0]).unwrap();
        assert_eq!(db.count_vecs("o/r").unwrap(), 2);

        // The corpus loader returns both open and closed, flagging state and
        // round-tripping the stored vectors.
        let corpus = db.load_corpus_vecs("o/r").unwrap();
        assert_eq!(corpus.len(), 2);
        let one = corpus.iter().find(|c| c.number == 1).unwrap();
        assert_eq!(one.title, "open one");
        assert_eq!(one.vec, vec![0.1, 0.2, 0.3]);
        assert_eq!(one.title_vec, vec![0.7, 0.8, 0.9]);
        assert!(one.is_open);
        assert!(!corpus.iter().find(|c| c.number == 2).unwrap().is_open);

        // Closing #1 keeps it in the corpus but flips its state flag.
        db.set_issue_state("o/r", 1, "closed").unwrap();
        let corpus = db.load_corpus_vecs("o/r").unwrap();
        assert_eq!(corpus.len(), 2);
        assert!(!corpus.iter().find(|c| c.number == 1).unwrap().is_open);
    }

    #[test]
    fn migrates_old_schema_missing_title_vec() {
        // Build a database with the pre-migration schema (no title_vec column).
        let dir = std::env::temp_dir();
        let path = dir.join(format!("mergecop_migrate_{}.db", std::process::id()));
        let p = path.to_str().unwrap();
        {
            let conn = rusqlite::Connection::open(p).unwrap();
            conn.execute_batch(
                "CREATE TABLE issue_vec (
                     repo TEXT NOT NULL, number INTEGER NOT NULL, title TEXT NOT NULL,
                     state TEXT NOT NULL, vec BLOB NOT NULL,
                     updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                     PRIMARY KEY (repo, number));
                 INSERT INTO issue_vec (repo, number, title, state, vec)
                     VALUES ('o/r', 1, 'old row', 'open', x'0000803f');",
            )
            .unwrap();
        }

        // Opening through Db must add the column and leave the old row loadable
        // with an empty title_vec (which scoring treats as a full-text fallback).
        let db = Db::open(p).unwrap();
        let corpus = db.load_corpus_vecs("o/r").unwrap();
        assert_eq!(corpus.len(), 1);
        assert_eq!(corpus[0].title, "old row");
        assert!(corpus[0].title_vec.is_empty());

        // And new upserts can now write the title vector.
        db.upsert_issue_vec("o/r", 2, "new row", "open", &[0.1, 0.2], &[0.3, 0.4])
            .unwrap();
        let corpus = db.load_corpus_vecs("o/r").unwrap();
        let new = corpus.iter().find(|r| r.number == 2).unwrap();
        assert_eq!(new.title_vec, vec![0.3, 0.4]);

        std::fs::remove_file(p).ok();
    }

    #[test]
    fn ignored_findings_roundtrip() {
        let db = mem();
        assert!(db.ignored_findings("o/r", 1).unwrap().is_empty());

        db.ignore_finding("o/r", 1, "restart:x.yml:always", "alice").unwrap();
        db.ignore_finding("o/r", 1, "restart:x.yml:always", "alice").unwrap(); // idempotent
        db.ignore_finding("o/r", 1, "image:x.yml:foo:latest", "bob").unwrap();

        let set = db.ignored_findings("o/r", 1).unwrap();
        assert_eq!(set.len(), 2);
        assert!(set.contains("restart:x.yml:always"));

        // Scoped per (repo, pr).
        assert!(db.ignored_findings("o/r", 2).unwrap().is_empty());

        db.unignore_finding("o/r", 1, "restart:x.yml:always").unwrap();
        let set = db.ignored_findings("o/r", 1).unwrap();
        assert_eq!(set.len(), 1);
        assert!(!set.contains("restart:x.yml:always"));
    }

    #[test]
    fn commented_idempotency() {
        let db = mem();
        assert!(!db.has_commented("o/r", 5).unwrap());
        db.mark_commented("o/r", 5).unwrap();
        db.mark_commented("o/r", 5).unwrap(); // idempotent
        assert!(db.has_commented("o/r", 5).unwrap());
        assert!(!db.has_commented("o/r", 6).unwrap());
    }
}
