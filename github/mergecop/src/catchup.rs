//! Startup catch-up: comment on issues opened while the app was down.
//!
//! The live webhook only fires for issues opened while we're running, so a
//! restart leaves a gap. On boot we look back `catchup_hours` across every repo
//! the App is installed on and process any issue we haven't commented on yet
//! (the `dup_commented` table makes this idempotent vs. webhook redeliveries).

use anyhow::Result;
use chrono::{Duration, Utc};

use crate::github::{self, GithubClient};
use crate::webhook::{self, AppState};

/// Best-effort entry point — logs and swallows errors so a catch-up failure
/// never takes down the server.
pub async fn run(state: AppState) {
    let Some(dup) = state.dup.clone() else {
        return;
    };
    let hours = dup.cfg.catchup_hours;
    if hours == 0 {
        tracing::info!("catch-up disabled (DUP_CATCHUP_HOURS=0)");
        return;
    }
    if let Err(e) = run_inner(&state, &dup, hours).await {
        tracing::error!("catch-up failed: {e:#}");
    }
}

async fn run_inner(state: &AppState, dup: &crate::dup::DupEngine, hours: u64) -> Result<()> {
    let cutoff = Utc::now() - Duration::hours(hours as i64);
    let since = cutoff.format("%Y-%m-%dT%H:%M:%SZ").to_string();

    let app = github::app_client(&state.config)?;
    let ids = github::installation_ids(&app).await?;
    tracing::info!("catch-up: scanning {} installation(s) since {since}", ids.len());

    for id in ids {
        // A throwaway client just to enumerate repos for this installation.
        let lister =
            GithubClient::for_installation(&state.config, id, String::new(), String::new()).await?;
        let repos = match lister.list_installation_repos().await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("catch-up: listing repos for installation {id} failed: {e:#}");
                continue;
            }
        };

        for (owner, name) in repos {
            let gh =
                GithubClient::for_installation(&state.config, id, owner.clone(), name.clone())
                    .await?;
            let issues = match gh.list_recent_issues(&since).await {
                Ok(i) => i,
                Err(e) => {
                    tracing::warn!("catch-up: listing issues for {owner}/{name} failed: {e:#}");
                    continue;
                }
            };

            for issue in issues {
                // `since` filters by updated time; keep only ones CREATED in the
                // window so we don't comment on old issues that merely got edited.
                if let Ok(created) = chrono::DateTime::parse_from_rfc3339(&issue.created_at)
                    && created.timestamp() < cutoff.timestamp()
                {
                    continue;
                }
                let repo_key = format!("{owner}/{name}");
                if state.db.has_commented(&repo_key, issue.number).unwrap_or(false) {
                    continue;
                }
                if let Err(e) = webhook::detect_and_comment(
                    state,
                    dup,
                    id,
                    &owner,
                    &name,
                    issue.number,
                    &issue.title,
                    issue.body.as_deref().unwrap_or(""),
                )
                .await
                {
                    tracing::warn!("catch-up: {repo_key}#{}: {e:#}", issue.number);
                }
            }
        }
    }
    tracing::info!("catch-up complete");
    Ok(())
}
