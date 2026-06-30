//! One-off CLI subcommands for the duplicate-issue finder:
//! - `backfill`  — embed every issue of every repo the App is installed on.
//! - `dup-test`  — score a query string against one repo's corpus to calibrate
//!   the similarity threshold.
//!
//! Both use the App's installation token — no personal token, no external
//! source repo. The corpus is always the monitored repos' own issues.

use anyhow::{Context, Result};

use crate::config::{Config, DupConfig};
use crate::db::Db;
use crate::dup::DupEngine;
use crate::{embed, github};

fn dup_cfg(config: &Config) -> Result<DupConfig> {
    config
        .dup
        .clone()
        .context("duplicate-issue finder is disabled — set ISSUE_DUP_FINDER_ENABLED=true")
}

/// Embed every issue (open + closed) of every repo the App is installed on into
/// the SQLite corpus, keyed by `owner/name`. Run once after enabling, and
/// nightly to keep fresh.
pub async fn backfill(config: &Config, db_path: &str) -> Result<()> {
    let engine = DupEngine::new(dup_cfg(config)?)?;
    let db = Db::open(db_path)?;

    let app = github::app_client(config)?;
    let ids = github::installation_ids(&app).await?;
    tracing::info!("backfill: scanning {} installation(s)", ids.len());

    let mut grand_total = 0usize;
    for id in ids {
        // A throwaway client just to enumerate this installation's repos.
        let lister =
            github::GithubClient::for_installation(config, id, String::new(), String::new())
                .await?;
        let repos = match lister.list_installation_repos().await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("backfill: listing repos for installation {id} failed: {e:#}");
                continue;
            }
        };

        for (owner, name) in repos {
            let key = format!("{owner}/{name}");
            let gh =
                github::GithubClient::for_installation(config, id, owner.clone(), name.clone())
                    .await?;
            tracing::info!("backfill: fetching all issues from {key} …");
            let issues = match gh.list_all_repo_issues().await {
                Ok(i) => i,
                Err(e) => {
                    tracing::warn!("backfill: listing issues for {key} failed: {e:#}");
                    continue;
                }
            };
            for issue in &issues {
                let body = issue.body.as_deref().unwrap_or("");
                let vec = engine.embedder().embed_issue(&issue.title, body);
                let title_vec = engine.embedder().embed_title(&issue.title);
                db.upsert_issue_vec(&key, issue.number, &issue.title, &issue.state, &vec, &title_vec)?;
            }
            tracing::info!(
                "backfill: {key} — embedded {} issues ({} vectors stored)",
                issues.len(),
                db.count_vecs(&key)?
            );
            grand_total += issues.len();
        }
    }

    tracing::info!("backfill complete: {grand_total} issues across all repos");
    Ok(())
}

/// Score a free-text query against one repo's corpus and print the top matches
/// with their scores — handy for picking `DUP_THRESHOLD`. Reads only the local
/// DB (run `backfill` first), so it needs no GitHub access.
pub async fn dup_test(config: &Config, db_path: &str, repo: &str, query: &str) -> Result<()> {
    let cfg = dup_cfg(config)?;
    let engine = DupEngine::new(cfg.clone())?;
    let db = Db::open(db_path)?;

    let q = engine.embedder().embed(query);
    // The calibration query is a single string; treat it as both the full-text
    // and title signal so the blended score matches the live path's shape.
    let q_title = engine.embedder().embed_title(query);
    let q_informative = embed::is_informative_title(query);
    let scored = engine.score_all(&db, repo, &q, &q_title, q_informative, None)?;
    if scored.is_empty() {
        println!("No issue vectors stored for {repo}. Run `backfill` first.");
        return Ok(());
    }

    println!(
        "Top matches for {:?} among {} issues (open + closed) in {repo} (threshold {:.2}):\n",
        query,
        scored.len(),
        cfg.threshold
    );
    for m in scored.iter().take(15) {
        let flag = if m.score >= cfg.threshold { "✓" } else { " " };
        let state = if m.is_open { "" } else { " [closed]" };
        println!("  {flag} {:.3}  #{}{}  {}", m.score, m.number, state, m.title);
    }
    Ok(())
}
