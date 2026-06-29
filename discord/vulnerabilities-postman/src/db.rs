use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    advisory::{Advisory, SourceKind},
    event::{EventImpact, EventLane, SecurityEvent},
    util::{now_unix, stable_token},
};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackCounts {
    pub total: usize,
    pub positive: usize,
    pub negative: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventActivity {
    pub display_name: String,
    pub action: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventPost {
    pub channel_id: String,
    pub message_id: String,
    pub created_at: i64,
}

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Ok(Self::from_connection(Connection::open(path)?))
    }

    pub fn from_connection(conn: Connection) -> Self {
        Self {
            conn: Arc::new(Mutex::new(conn)),
        }
    }

    fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let conn = self.conn.lock().expect("database mutex poisoned");
        f(&conn)
    }

    pub fn migrate(&self) -> rusqlite::Result<()> {
        self.with_conn(|conn| {
            conn.pragma_update(None, "journal_mode", "WAL")?;
            conn.pragma_update(None, "synchronous", "NORMAL")?;
            conn.pragma_update(None, "foreign_keys", "ON")?;
            conn.pragma_update(None, "temp_store", "MEMORY")?;
            conn.pragma_update(None, "cache_size", -8000)?;
            conn.execute_batch(SCHEMA)
        })
    }

    pub fn upsert_advisory(
        &self,
        advisory: &Advisory,
        rule_score: f32,
        ml_score: f32,
        final_score: f32,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                r#"
                INSERT INTO advisories (
                  advisory_id, canonical_id, source, title, summary, description,
                  cve_id, ghsa_id, osv_id, vendor, product, ecosystem, package_name,
                  severity, cvss_score, cwe, known_exploited, source_url,
                  published_at, modified_at, normalized_json, first_seen_at, last_seen_at,
                  rule_score, ml_score, final_score
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)
                ON CONFLICT(advisory_id) DO UPDATE SET
                  canonical_id = excluded.canonical_id,
                  source = excluded.source,
                  title = excluded.title,
                  summary = excluded.summary,
                  description = excluded.description,
                  cve_id = excluded.cve_id,
                  ghsa_id = excluded.ghsa_id,
                  osv_id = excluded.osv_id,
                  vendor = excluded.vendor,
                  product = excluded.product,
                  ecosystem = excluded.ecosystem,
                  package_name = excluded.package_name,
                  severity = excluded.severity,
                  cvss_score = excluded.cvss_score,
                  cwe = excluded.cwe,
                  known_exploited = excluded.known_exploited,
                  source_url = excluded.source_url,
                  published_at = excluded.published_at,
                  modified_at = excluded.modified_at,
                  normalized_json = excluded.normalized_json,
                  last_seen_at = excluded.last_seen_at,
                  rule_score = excluded.rule_score,
                  ml_score = excluded.ml_score,
                  final_score = excluded.final_score
                "#,
                params![
                    advisory.advisory_id,
                    advisory.canonical_id,
                    advisory.source.as_str(),
                    advisory.title,
                    advisory.summary,
                    advisory.description,
                    advisory.cve_id,
                    advisory.ghsa_id,
                    advisory.osv_id,
                    advisory.vendor,
                    advisory.product,
                    advisory.ecosystem,
                    advisory.package_name,
                    advisory.severity,
                    advisory.cvss_score,
                    advisory.cwe,
                    advisory.known_exploited as i64,
                    advisory.source_url,
                    advisory.published_at,
                    advisory.modified_at,
                    serde_json::to_string(&advisory.normalized_json).unwrap_or_else(|_| "{}".to_string()),
                    now,
                    now,
                    rule_score,
                    ml_score,
                    final_score,
                ],
            )?;
            Ok(())
        })
    }

    pub fn advisory(&self, advisory_id: &str) -> rusqlite::Result<Option<Advisory>> {
        self.with_conn(|conn| {
            conn.query_row(ADVISORY_SELECT_BY_ID, [advisory_id], row_to_advisory)
                .optional()
        })
    }

    pub fn ensure_token(&self, advisory_id: &str) -> rusqlite::Result<String> {
        let token = stable_token(advisory_id);
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO advisory_tokens(token, advisory_id, created_at) VALUES (?1, ?2, ?3)",
                params![token, advisory_id, now],
            )?;
            Ok(token)
        })
    }

    pub fn resolve_token(&self, token: &str) -> rusqlite::Result<Option<String>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT advisory_id FROM advisory_tokens WHERE token = ?1",
                [token],
                |row| row.get(0),
            )
            .optional()
        })
    }

    pub fn upsert_feedback(
        &self,
        advisory_id: &str,
        user_id: &str,
        label: i64,
        weight: f64,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            let old_label: Option<i64> = conn
                .query_row(
                    "SELECT label FROM feedback WHERE advisory_id = ?1 AND user_id = ?2",
                    params![advisory_id, user_id],
                    |row| row.get(0),
                )
                .optional()?;
            conn.execute(
                "INSERT INTO feedback(advisory_id, user_id, label, weight, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(advisory_id, user_id) DO UPDATE SET label = excluded.label, weight = excluded.weight, created_at = excluded.created_at",
                params![advisory_id, user_id, label, weight, now],
            )?;
            conn.execute(
                "INSERT INTO feedback_events(advisory_id, user_id, old_label, new_label, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![advisory_id, user_id, old_label, label, now],
            )?;
            Ok(())
        })
    }

    pub fn feedback_counts(&self) -> rusqlite::Result<FeedbackCounts> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN label = 1 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN label = 0 THEN 1 ELSE 0 END), 0) FROM feedback",
                [],
                |row| {
                    Ok(FeedbackCounts {
                        total: row.get::<_, i64>(0)? as usize,
                        positive: row.get::<_, i64>(1)? as usize,
                        negative: row.get::<_, i64>(2)? as usize,
                    })
                },
            )
        })
    }

    pub fn feedback_counts_for(&self, advisory_id: &str) -> rusqlite::Result<FeedbackCounts> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN label = 1 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN label = 0 THEN 1 ELSE 0 END), 0) FROM feedback WHERE advisory_id = ?1",
                [advisory_id],
                |row| {
                    Ok(FeedbackCounts {
                        total: row.get::<_, i64>(0)? as usize,
                        positive: row.get::<_, i64>(1)? as usize,
                        negative: row.get::<_, i64>(2)? as usize,
                    })
                },
            )
        })
    }

    pub fn feedback_event_count(&self) -> rusqlite::Result<usize> {
        self.with_conn(|conn| {
            conn.query_row("SELECT COUNT(*) FROM feedback_events", [], |row| {
                Ok(row.get::<_, i64>(0)? as usize)
            })
        })
    }

    pub fn save_model_blob(&self, key: &str, value: &[u8]) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO model_blobs(key, value, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![key, value, now],
            )?;
            Ok(())
        })
    }

    pub fn model_blob(&self, key: &str) -> rusqlite::Result<Option<Vec<u8>>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT value FROM model_blobs WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()
        })
    }

    pub fn save_post(
        &self,
        advisory_id: &str,
        channel_id: &str,
        message_id: &str,
        post_kind: &str,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO posts(advisory_id, channel_id, message_id, post_kind, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![advisory_id, channel_id, message_id, post_kind, now],
            )?;
            Ok(())
        })
    }

    pub fn advisories_ready_to_post(
        &self,
        post_kind: &str,
        min_score: f32,
        max_score: Option<f32>,
        limit: usize,
    ) -> rusqlite::Result<Vec<Advisory>> {
        self.with_conn(|conn| {
            if let Some(max_score) = max_score {
                let sql = format!(
                    "{} WHERE final_score >= ?1 AND final_score < ?2 AND NOT EXISTS (SELECT 1 FROM posts WHERE posts.advisory_id = advisories.advisory_id AND posts.post_kind = ?3) ORDER BY final_score DESC, last_seen_at DESC LIMIT ?4",
                    ADVISORY_SELECT_PREFIX
                );
                let mut stmt = conn.prepare(&sql)?;
                stmt.query_map(params![min_score, max_score, post_kind, limit as i64], row_to_advisory)?
                    .collect()
            } else {
                let sql = format!(
                    "{} WHERE final_score >= ?1 AND NOT EXISTS (SELECT 1 FROM posts WHERE posts.advisory_id = advisories.advisory_id AND posts.post_kind = ?2) ORDER BY final_score DESC, last_seen_at DESC LIMIT ?3",
                    ADVISORY_SELECT_PREFIX
                );
                let mut stmt = conn.prepare(&sql)?;
                stmt.query_map(params![min_score, post_kind, limit as i64], row_to_advisory)?
                    .collect()
            }
        })
    }

    pub fn update_source_state_success(
        &self,
        source: SourceKind,
        cursor: Option<&str>,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO source_state(source, last_success_at, last_attempt_at, cursor, etag, last_modified, error_count, last_error) VALUES (?1, ?2, ?2, ?3, ?4, ?5, 0, NULL)
                 ON CONFLICT(source) DO UPDATE SET last_success_at = excluded.last_success_at, last_attempt_at = excluded.last_attempt_at, cursor = excluded.cursor, etag = excluded.etag, last_modified = excluded.last_modified, error_count = 0, last_error = NULL",
                params![source.as_str(), now, cursor, etag, last_modified],
            )?;
            Ok(())
        })
    }

    pub fn upsert_security_event(&self, event: &SecurityEvent) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                r#"
                INSERT INTO security_events (
                  event_id, lane, canonical_key, title, summary, impact, confidence,
                  community_relevance, review_reason, exploration, source_url, cve_id,
                  ghsa_id, osv_id, packages_json, products_json, ecosystems_json,
                  affected_versions_json, patched_versions_json, evidence_json,
                  first_seen_at, last_seen_at, raw_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)
                ON CONFLICT(event_id) DO UPDATE SET
                  lane = excluded.lane,
                  canonical_key = excluded.canonical_key,
                  title = excluded.title,
                  summary = excluded.summary,
                  impact = excluded.impact,
                  confidence = excluded.confidence,
                  community_relevance = excluded.community_relevance,
                  review_reason = excluded.review_reason,
                  exploration = excluded.exploration,
                  source_url = excluded.source_url,
                  cve_id = excluded.cve_id,
                  ghsa_id = excluded.ghsa_id,
                  osv_id = excluded.osv_id,
                  packages_json = excluded.packages_json,
                  products_json = excluded.products_json,
                  ecosystems_json = excluded.ecosystems_json,
                  affected_versions_json = excluded.affected_versions_json,
                  patched_versions_json = excluded.patched_versions_json,
                  evidence_json = excluded.evidence_json,
                  last_seen_at = excluded.last_seen_at,
                  raw_json = excluded.raw_json
                "#,
                params![
                    event.event_id,
                    event.lane.as_str(),
                    event.canonical_key,
                    event.title,
                    event.summary,
                    event.impact.as_str(),
                    event.confidence,
                    event.community_relevance,
                    event.review_reason,
                    event.exploration as i64,
                    event.source_url,
                    event.cve_id,
                    event.ghsa_id,
                    event.osv_id,
                    to_json(&event.packages),
                    to_json(&event.products),
                    to_json(&event.ecosystems),
                    to_json(&event.affected_versions),
                    to_json(&event.patched_versions),
                    to_json(&event.evidence),
                    event.first_seen_at.unwrap_or(now),
                    event.last_seen_at.unwrap_or(now),
                    serde_json::to_string(&event.raw_json).unwrap_or_else(|_| "{}".to_string()),
                ],
            )?;
            Ok(())
        })
    }

    pub fn security_event(&self, event_id: &str) -> rusqlite::Result<Option<SecurityEvent>> {
        self.with_conn(|conn| {
            conn.query_row(
                SECURITY_EVENT_SELECT_BY_ID,
                [event_id],
                row_to_security_event,
            )
            .optional()
        })
    }

    pub fn ensure_event_token(&self, event_id: &str) -> rusqlite::Result<String> {
        let token = stable_token(event_id);
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO event_tokens(token, event_id, created_at) VALUES (?1, ?2, ?3)",
                params![token, event_id, now],
            )?;
            Ok(token)
        })
    }

    pub fn resolve_event_token(&self, token: &str) -> rusqlite::Result<Option<String>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT event_id FROM event_tokens WHERE token = ?1",
                [token],
                |row| row.get(0),
            )
            .optional()
        })
    }

    pub fn security_events_ready_to_post(
        &self,
        post_kind: &str,
        min_score: f32,
        max_score: Option<f32>,
        limit: usize,
    ) -> rusqlite::Result<Vec<SecurityEvent>> {
        self.with_conn(|conn| {
            if let Some(max_score) = max_score {
                let sql = format!(
                    "{} WHERE community_relevance >= ?1 AND community_relevance < ?2 AND NOT EXISTS (SELECT 1 FROM event_posts WHERE event_posts.event_id = security_events.event_id AND event_posts.post_kind = ?3) ORDER BY community_relevance DESC, last_seen_at DESC LIMIT ?4",
                    SECURITY_EVENT_SELECT_PREFIX
                );
                let mut stmt = conn.prepare(&sql)?;
                stmt.query_map(params![min_score, max_score, post_kind, limit as i64], row_to_security_event)?
                    .collect()
            } else {
                let sql = format!(
                    "{} WHERE community_relevance >= ?1 AND NOT EXISTS (SELECT 1 FROM event_posts WHERE event_posts.event_id = security_events.event_id AND event_posts.post_kind = ?2) ORDER BY community_relevance DESC, last_seen_at DESC LIMIT ?3",
                    SECURITY_EVENT_SELECT_PREFIX
                );
                let mut stmt = conn.prepare(&sql)?;
                stmt.query_map(params![min_score, post_kind, limit as i64], row_to_security_event)?
                    .collect()
            }
        })
    }

    pub fn security_events_ready_to_post_count(
        &self,
        post_kind: &str,
        min_score: f32,
        max_score: Option<f32>,
    ) -> rusqlite::Result<usize> {
        self.with_conn(|conn| {
            let count: i64 = if let Some(max_score) = max_score {
                conn.query_row(
                    "SELECT COUNT(*) FROM security_events WHERE community_relevance >= ?1 AND community_relevance < ?2 AND NOT EXISTS (SELECT 1 FROM event_posts WHERE event_posts.event_id = security_events.event_id AND event_posts.post_kind = ?3)",
                    params![min_score, max_score, post_kind],
                    |row| row.get(0),
                )?
            } else {
                conn.query_row(
                    "SELECT COUNT(*) FROM security_events WHERE community_relevance >= ?1 AND NOT EXISTS (SELECT 1 FROM event_posts WHERE event_posts.event_id = security_events.event_id AND event_posts.post_kind = ?2)",
                    params![min_score, post_kind],
                    |row| row.get(0),
                )?
            };
            Ok(count as usize)
        })
    }

    pub fn save_event_post(
        &self,
        event_id: &str,
        channel_id: &str,
        message_id: &str,
        post_kind: &str,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO event_posts(event_id, channel_id, message_id, post_kind, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![event_id, channel_id, message_id, post_kind, now],
            )?;
            Ok(())
        })
    }

    pub fn latest_event_post(
        &self,
        event_id: &str,
        post_kind: &str,
    ) -> rusqlite::Result<Option<EventPost>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT channel_id, message_id, created_at FROM event_posts WHERE event_id = ?1 AND post_kind = ?2 ORDER BY created_at DESC, id DESC LIMIT 1",
                params![event_id, post_kind],
                |row| {
                    Ok(EventPost {
                        channel_id: row.get(0)?,
                        message_id: row.get(1)?,
                        created_at: row.get(2)?,
                    })
                },
            )
            .optional()
        })
    }

    pub fn save_event_post_sources(
        &self,
        event_id: &str,
        post_kind: &str,
        source_urls: &[String],
    ) -> rusqlite::Result<()> {
        self.with_conn(|conn| {
            for source_url in source_urls {
                conn.execute(
                    "INSERT OR IGNORE INTO event_post_sources(event_id, post_kind, source_url) VALUES (?1, ?2, ?3)",
                    params![event_id, post_kind, source_url],
                )?;
            }
            Ok(())
        })
    }

    pub fn latest_event_post_for_sources(
        &self,
        post_kind: &str,
        source_urls: &[String],
    ) -> rusqlite::Result<Option<EventPost>> {
        self.with_conn(|conn| {
            for source_url in source_urls {
                if let Some(post) = conn
                    .query_row(
                        "SELECT event_posts.channel_id, event_posts.message_id, event_posts.created_at
                         FROM event_post_sources
                         JOIN event_posts ON event_posts.event_id = event_post_sources.event_id
                           AND event_posts.post_kind = event_post_sources.post_kind
                         WHERE event_post_sources.post_kind = ?1 AND event_post_sources.source_url = ?2
                         ORDER BY event_posts.created_at DESC, event_posts.id DESC LIMIT 1",
                        params![post_kind, source_url],
                        |row| {
                            Ok(EventPost {
                                channel_id: row.get(0)?,
                                message_id: row.get(1)?,
                                created_at: row.get(2)?,
                            })
                        },
                    )
                    .optional()?
                {
                    return Ok(Some(post));
                }
            }
            Ok(None)
        })
    }

    pub fn add_event_activity(
        &self,
        event_id: &str,
        display_name: &str,
        action: &str,
    ) -> rusqlite::Result<()> {
        let now = now_unix();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO event_activity(event_id, display_name, action, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![event_id, display_name, action, now],
            )?;
            Ok(())
        })
    }

    pub fn event_activity(&self, event_id: &str) -> rusqlite::Result<Vec<EventActivity>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT display_name, action, created_at FROM event_activity WHERE event_id = ?1 ORDER BY created_at ASC, id ASC LIMIT 20",
            )?;
            stmt.query_map([event_id], |row| {
                Ok(EventActivity {
                    display_name: row.get(0)?,
                    action: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?
            .collect()
        })
    }

    pub fn latest_event_activity_with_prefix(
        &self,
        event_id: &str,
        action_prefix: &str,
    ) -> rusqlite::Result<Option<EventActivity>> {
        let like = format!("{action_prefix}%");
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT display_name, action, created_at FROM event_activity WHERE event_id = ?1 AND action LIKE ?2 ORDER BY created_at DESC, id DESC LIMIT 1",
                params![event_id, like],
                |row| {
                    Ok(EventActivity {
                        display_name: row.get(0)?,
                        action: row.get(1)?,
                        created_at: row.get(2)?,
                    })
                },
            )
            .optional()
        })
    }
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS advisories (
  advisory_id TEXT PRIMARY KEY,
  canonical_id TEXT,
  source TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT,
  description TEXT,
  cve_id TEXT,
  ghsa_id TEXT,
  osv_id TEXT,
  vendor TEXT,
  product TEXT,
  ecosystem TEXT,
  package_name TEXT,
  severity TEXT,
  cvss_score REAL,
  cwe TEXT,
  known_exploited INTEGER NOT NULL DEFAULT 0,
  source_url TEXT,
  published_at INTEGER,
  modified_at INTEGER,
  normalized_json TEXT NOT NULL,
  first_seen_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  posted_main_at INTEGER,
  posted_review_at INTEGER,
  rule_score REAL,
  ml_score REAL,
  final_score REAL
);
CREATE INDEX IF NOT EXISTS idx_advisories_canonical_id ON advisories(canonical_id);
CREATE INDEX IF NOT EXISTS idx_advisories_cve_id ON advisories(cve_id);
CREATE INDEX IF NOT EXISTS idx_advisories_last_seen ON advisories(last_seen_at);
CREATE INDEX IF NOT EXISTS idx_advisories_final_score ON advisories(final_score);

CREATE TABLE IF NOT EXISTS posts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  advisory_id TEXT NOT NULL,
  channel_id TEXT NOT NULL,
  message_id TEXT NOT NULL,
  post_kind TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE(advisory_id, channel_id, post_kind)
);

CREATE TABLE IF NOT EXISTS feedback (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  advisory_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  label INTEGER NOT NULL,
  weight REAL NOT NULL DEFAULT 1.0,
  created_at INTEGER NOT NULL,
  UNIQUE(advisory_id, user_id)
);

CREATE TABLE IF NOT EXISTS feedback_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  advisory_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  old_label INTEGER,
  new_label INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS model_blobs (
  key TEXT PRIMARY KEY,
  value BLOB NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS source_state (
  source TEXT PRIMARY KEY,
  last_success_at INTEGER,
  last_attempt_at INTEGER,
  cursor TEXT,
  etag TEXT,
  last_modified TEXT,
  error_count INTEGER NOT NULL DEFAULT 0,
  last_error TEXT
);

CREATE TABLE IF NOT EXISTS audit_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  event_type TEXT NOT NULL,
  entity_id TEXT,
  message TEXT,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS advisory_tokens (
  token TEXT PRIMARY KEY,
  advisory_id TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS security_events (
  event_id TEXT PRIMARY KEY,
  lane TEXT NOT NULL,
  canonical_key TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT,
  impact TEXT NOT NULL,
  confidence REAL NOT NULL,
  community_relevance REAL NOT NULL,
  review_reason TEXT NOT NULL,
  exploration INTEGER NOT NULL DEFAULT 0,
  source_url TEXT,
  cve_id TEXT,
  ghsa_id TEXT,
  osv_id TEXT,
  packages_json TEXT NOT NULL,
  products_json TEXT NOT NULL,
  ecosystems_json TEXT NOT NULL,
  affected_versions_json TEXT NOT NULL,
  patched_versions_json TEXT NOT NULL,
  evidence_json TEXT NOT NULL,
  first_seen_at INTEGER NOT NULL,
  last_seen_at INTEGER NOT NULL,
  raw_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_security_events_canonical_key ON security_events(canonical_key);
CREATE INDEX IF NOT EXISTS idx_security_events_lane ON security_events(lane);
CREATE INDEX IF NOT EXISTS idx_security_events_relevance ON security_events(community_relevance);

CREATE TABLE IF NOT EXISTS event_posts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL,
  channel_id TEXT NOT NULL,
  message_id TEXT NOT NULL,
  post_kind TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS event_post_sources (
  event_id TEXT NOT NULL,
  post_kind TEXT NOT NULL,
  source_url TEXT NOT NULL,
  UNIQUE(post_kind, source_url)
);
CREATE INDEX IF NOT EXISTS idx_event_post_sources_event_id ON event_post_sources(event_id, post_kind);

CREATE TABLE IF NOT EXISTS event_tokens (
  token TEXT PRIMARY KEY,
  event_id TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS event_activity (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  action TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_event_activity_event_id ON event_activity(event_id, created_at);
"#;

const ADVISORY_SELECT_PREFIX: &str = "SELECT advisory_id, canonical_id, source, title, summary, description, cve_id, ghsa_id, osv_id, vendor, product, ecosystem, package_name, severity, cvss_score, cwe, known_exploited, source_url, published_at, modified_at, normalized_json FROM advisories";
const ADVISORY_SELECT_BY_ID: &str = "SELECT advisory_id, canonical_id, source, title, summary, description, cve_id, ghsa_id, osv_id, vendor, product, ecosystem, package_name, severity, cvss_score, cwe, known_exploited, source_url, published_at, modified_at, normalized_json FROM advisories WHERE advisory_id = ?1";
const SECURITY_EVENT_SELECT_PREFIX: &str = "SELECT event_id, lane, canonical_key, title, summary, impact, confidence, community_relevance, review_reason, exploration, source_url, cve_id, ghsa_id, osv_id, packages_json, products_json, ecosystems_json, affected_versions_json, patched_versions_json, evidence_json, first_seen_at, last_seen_at, raw_json FROM security_events";
const SECURITY_EVENT_SELECT_BY_ID: &str = "SELECT event_id, lane, canonical_key, title, summary, impact, confidence, community_relevance, review_reason, exploration, source_url, cve_id, ghsa_id, osv_id, packages_json, products_json, ecosystems_json, affected_versions_json, patched_versions_json, evidence_json, first_seen_at, last_seen_at, raw_json FROM security_events WHERE event_id = ?1";

fn row_to_advisory(row: &Row<'_>) -> rusqlite::Result<Advisory> {
    let source: String = row.get(2)?;
    let normalized_json: String = row.get(20)?;
    Ok(Advisory {
        advisory_id: row.get(0)?,
        canonical_id: row.get(1)?,
        source: source
            .parse()
            .map_err(|e: String| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
        title: row.get(3)?,
        summary: row.get(4)?,
        description: row.get(5)?,
        cve_id: row.get(6)?,
        ghsa_id: row.get(7)?,
        osv_id: row.get(8)?,
        vendor: row.get(9)?,
        product: row.get(10)?,
        ecosystem: row.get(11)?,
        package_name: row.get(12)?,
        severity: row.get(13)?,
        cvss_score: row.get(14)?,
        cwe: row.get(15)?,
        known_exploited: row.get::<_, i64>(16)? != 0,
        source_url: row.get(17)?,
        published_at: row.get(18)?,
        modified_at: row.get(19)?,
        normalized_json: serde_json::from_str(&normalized_json)
            .unwrap_or_else(|_| serde_json::json!({})),
    })
}

fn row_to_security_event(row: &Row<'_>) -> rusqlite::Result<SecurityEvent> {
    let lane: String = row.get(1)?;
    let impact: String = row.get(5)?;
    let raw_json: String = row.get(22)?;
    Ok(SecurityEvent {
        event_id: row.get(0)?,
        lane: parse_sql_str::<EventLane>(&lane)?,
        canonical_key: row.get(2)?,
        title: row.get(3)?,
        summary: row.get(4)?,
        impact: parse_sql_str::<EventImpact>(&impact)?,
        confidence: row.get(6)?,
        community_relevance: row.get(7)?,
        review_reason: row.get(8)?,
        exploration: row.get::<_, i64>(9)? != 0,
        source_url: row.get(10)?,
        cve_id: row.get(11)?,
        ghsa_id: row.get(12)?,
        osv_id: row.get(13)?,
        packages: from_json(row.get(14)?)?,
        products: from_json(row.get(15)?)?,
        ecosystems: from_json(row.get(16)?)?,
        affected_versions: from_json(row.get(17)?)?,
        patched_versions: from_json(row.get(18)?)?,
        evidence: from_json(row.get(19)?)?,
        first_seen_at: row.get(20)?,
        last_seen_at: row.get(21)?,
        raw_json: serde_json::from_str(&raw_json).unwrap_or_else(|_| serde_json::json!({})),
    })
}

fn parse_sql_str<T>(value: &str) -> rusqlite::Result<T>
where
    T: std::str::FromStr<Err = String>,
{
    value
        .parse()
        .map_err(|err: String| rusqlite::Error::ToSqlConversionFailure(err.into()))
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_string())
}

fn from_json<T: serde::de::DeserializeOwned>(value: String) -> rusqlite::Result<T> {
    serde_json::from_str(&value).map_err(|err| rusqlite::Error::ToSqlConversionFailure(err.into()))
}
