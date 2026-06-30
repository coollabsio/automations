use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use hmac::{Hmac, Mac};
use secrecy::ExposeSecret;
use serde::Deserialize;
use sha2::Sha256;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;

use crate::checks::{self, InlineFinding};
use crate::config::Config;
use crate::db::{Db, Status};
use crate::dup::DupEngine;
use crate::github::{GithubClient, ReviewThread};

type HmacSha256 = Hmac<Sha256>;

/// Label applied to every service-template PR the bot handles.
const SERVICE_LABEL: &str = "⚙️ Service";
/// Label applied while we wait for the author to address requested changes.
const WAITING_LABEL: &str = "💤 Waiting for changes";
/// Opt-out label: if present on a PR, the bot ignores it entirely, even one it
/// has already acted on. A maintainer applies this to take a PR off the bot.
const EXEMPT_LABEL: &str = "mergecop/exempt";
/// Settle delay before reconciling, so GitHub's REST/GraphQL views catch up with
/// the event that triggered us (push indexing, freshly-created review threads).
const RECONCILE_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: Arc<Db>,
    /// Duplicate-issue engine; `None` when the feature is disabled or the model
    /// failed to load at startup.
    pub dup: Option<Arc<DupEngine>>,
    /// Process start time (ISO-8601 UTC). New-issue handling ignores issues
    /// created before this, so a redelivered old `opened` event can't trigger a
    /// late comment; the catch-up routine handles the downtime gap instead.
    pub startup: Arc<str>,
}

/// Subset of the `pull_request` webhook payload we need.
#[derive(Debug, Deserialize)]
struct PullRequestEvent {
    action: String,
    pull_request: PullRequest,
    repository: Repository,
    installation: Installation,
}

#[derive(Debug, Deserialize)]
struct PullRequest {
    number: u64,
    #[serde(default)]
    body: Option<String>,
    state: String,
    #[serde(default)]
    draft: bool,
    user: Owner,
    /// The author's relationship to the repo (`OWNER`/`MEMBER`/`COLLABORATOR`/
    /// `CONTRIBUTOR`/`NONE`/…). Write-access associations are treated as
    /// maintainers (they bypass checks and the target-branch rule).
    #[serde(default)]
    author_association: String,
    head: CommitRef,
    /// Base branch (name + tip SHA). A `pull_request_target` CI workflow (our
    /// quality gate) runs in the base context, so its check run is attached to
    /// this SHA, not the head's — we look here too when waiting for the gate.
    base: CommitRef,
    /// Labels currently on the PR (from the event payload). Used to honour the
    /// opt-out `mergecop/exempt` label.
    #[serde(default)]
    labels: Vec<Label>,
}

#[derive(Debug, Deserialize)]
struct Label {
    name: String,
}

#[derive(Debug, Deserialize)]
struct CommitRef {
    sha: String,
    /// Branch name (the `ref` field). Used on the base to enforce the
    /// allowed-target-branch rule.
    #[serde(default, rename = "ref")]
    branch: String,
}

#[derive(Debug, Deserialize)]
struct Repository {
    name: String,
    owner: Owner,
}

#[derive(Debug, Deserialize)]
struct Owner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct Installation {
    id: u64,
}

/// Actions worth (re)reviewing.
const REVIEWABLE: &[&str] = &["opened", "edited", "reopened", "synchronize", "ready_for_review"];

pub async fn handle(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let event = headers
        .get("X-GitHub-Event")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let delivery = headers
        .get("X-GitHub-Delivery")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    tracing::info!(event = %event, delivery = %delivery, "webhook received");

    if !verify_signature(&state.config, &headers, &body) {
        tracing::warn!("rejected webhook: bad signature");
        return StatusCode::UNAUTHORIZED;
    }

    if event == "issues" {
        return handle_issue_event(state, body).await;
    }

    // These events all carry a `pull_request` object, so one payload type and the
    // single reconcile path serve them all. We react to:
    //  - `pull_request`                — lifecycle (opened/synchronize/…)
    //  - `pull_request_review`         — a human submitting/dismissing a review
    //    (e.g. a maintainer requesting changes on an otherwise-clean PR)
    //  - `pull_request_review_thread`  — a thread being resolved/unresolved
    //    (lets the bot hand off when the last thread is resolved without a push)
    //  - `pull_request_review_comment` — only when it carries a `!mergecop`
    //    command (a maintainer ignoring/unignoring a finding in a thread)
    if !matches!(
        event.as_str(),
        "pull_request"
            | "pull_request_review"
            | "pull_request_review_thread"
            | "pull_request_review_comment"
    ) {
        tracing::info!(event = %event, "ignoring event");
        return StatusCode::OK;
    }

    // PR reviewer can be turned off entirely (`PR_REVIEWER_ENABLED=false`).
    if !state.config.pr_reviewer_enabled {
        tracing::info!(event = %event, "PR reviewer disabled — ignoring");
        return StatusCode::OK;
    }

    let payload: PullRequestEvent = match serde_json::from_slice(&body) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("failed to parse {event} payload: {e}");
            return StatusCode::BAD_REQUEST;
        }
    };

    // Filter to the actions that actually warrant re-reconciling. Review-thread
    // events always do; a review only when freshly submitted or dismissed; a
    // review comment only when it (created/edited) carries a `!mergecop`
    // command — this keeps the bot's own auto-resolve replies from looping.
    let act = payload.action.as_str();
    let should_reconcile = match event.as_str() {
        "pull_request" => REVIEWABLE.contains(&act),
        "pull_request_review" => matches!(act, "submitted" | "dismissed"),
        "pull_request_review_thread" => true,
        "pull_request_review_comment" => {
            matches!(act, "created" | "edited") && comment_has_command(&body)
        }
        _ => false,
    };
    if !should_reconcile {
        tracing::info!(event = %event, action = %payload.action, "ignoring action");
        return StatusCode::OK;
    }
    tracing::info!(event = %event, action = %payload.action, pr = payload.pull_request.number, "reconciling PR");

    // Process asynchronously so we ACK the webhook fast. A short settle delay
    // lets GitHub finish indexing the push/review before we read PR files and
    // review threads (the GraphQL/REST views lag a beat behind the event),
    // which avoids missing a just-created thread or a just-pushed file.
    tokio::spawn(async move {
        tokio::time::sleep(RECONCILE_DELAY).await;
        if let Err(e) = reconcile(state, payload).await {
            tracing::error!("reconcile failed: {e:#}");
        }
    });

    StatusCode::OK
}

/// Hidden marker appended to each posted suggestion so the bot can re-identify
/// and match its own review threads across pushes. Renders invisibly on GitHub.
const KEY_MARKER_PREFIX: &str = "<!-- mergecop-key:";
const KEY_MARKER_SUFFIX: &str = "-->";

/// Hidden marker in the body of the bot's REQUEST_CHANGES reviews, so we can
/// find and dismiss our own change requests (and only ours) on handoff.
const REVIEW_MARKER: &str = "<!-- mergecop-review -->";

/// Whether the PR carries the opt-out label.
fn has_exempt_label(labels: &[Label]) -> bool {
    labels.iter().any(|l| l.name == EXEMPT_LABEL)
}

/// Append the hidden key marker to a finding body before posting.
fn body_with_marker(body: &str, key: &str) -> String {
    format!("{body}\n\n{KEY_MARKER_PREFIX}{key} {KEY_MARKER_SUFFIX}")
}

/// In-thread maintainer command to control a single finding.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    /// `!mergecop ignore` — stop flagging this finding on the PR.
    Ignore,
    /// `!mergecop unignore` — start flagging it again.
    Unignore,
}

/// Parse a maintainer command from a comment body (check unignore first so the
/// `ignore` substring doesn't shadow it). Case-insensitive.
fn parse_command(body: &str) -> Option<Command> {
    let b = body.to_lowercase();
    if b.contains("!mergecop unignore") {
        Some(Command::Unignore)
    } else if b.contains("!mergecop ignore") {
        Some(Command::Ignore)
    } else {
        None
    }
}

/// Cheap check on a raw `pull_request_review_comment` payload: does the comment
/// body carry a `!mergecop` command? Gates whether we bother reconciling, so
/// the bot's own (command-free) replies never trigger a reconcile loop.
fn comment_has_command(raw: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Envelope {
        comment: CommentBody,
    }
    #[derive(Deserialize)]
    struct CommentBody {
        #[serde(default)]
        body: String,
    }
    serde_json::from_slice::<Envelope>(raw)
        .map(|e| e.comment.body.to_lowercase().contains("!mergecop"))
        .unwrap_or(false)
}

/// Whether an author counts as a maintainer (write access) — i.e. their
/// `author_association` is in the configured set (default owners, org members,
/// and collaborators). Maintainers' PRs bypass checks and the target-branch
/// rule, and only they may issue `!mergecop` commands. Configurable via
/// `MAINTAINER_ASSOCIATIONS`.
fn has_write_access(author_association: &str, maintainers: &[String]) -> bool {
    maintainers.iter().any(|m| m == author_association)
}

/// The last authorized command in a thread (chronological), with its author.
/// "Last wins" so a maintainer can ignore then later unignore.
fn last_authorized_command(
    thread: &ReviewThread,
    maintainers: &[String],
) -> Option<(Command, String)> {
    let mut last = None;
    for c in &thread.comments {
        if has_write_access(&c.author_association, maintainers)
            && let Some(cmd) = parse_command(&c.body)
        {
            last = Some((cmd, c.author.clone()));
        }
    }
    last
}

/// Extract a finding key from a review-thread comment body, if it carries our
/// marker (i.e. the thread is one the bot opened).
fn key_from_body(body: &str) -> Option<String> {
    let start = body.find(KEY_MARKER_PREFIX)? + KEY_MARKER_PREFIX.len();
    let rest = &body[start..];
    let end = rest.find(KEY_MARKER_SUFFIX)?;
    let key = rest[..end].trim();
    (!key.is_empty()).then(|| key.to_string())
}

/// How long to wait for the PR-quality gate check before giving up.
const GATE_POLL_INTERVAL: Duration = Duration::from_secs(6);
const GATE_MAX_POLLS: u32 = 30; // ~3 minutes

/// Poll the given commits' check runs until every check whose name matches
/// `gate` (case-insensitive substring) has completed. Returns `true` once at
/// least one matching check is found and all matching checks are completed, or
/// `false` on timeout. We scan multiple SHAs because a `pull_request_target`
/// workflow reports against the base SHA while a `pull_request` one reports
/// against the head.
async fn gate_completed(gh: &GithubClient, shas: &[&str], gate: &str) -> bool {
    let needle = gate.to_lowercase();
    for attempt in 0..GATE_MAX_POLLS {
        let mut found_any = false;
        let mut all_completed = true;
        let mut seen: Vec<String> = Vec::new();
        for sha in shas {
            match gh.list_check_runs(sha).await {
                Ok(runs) => {
                    for r in &runs {
                        if r.name.to_lowercase().contains(&needle) {
                            found_any = true;
                            all_completed &= r.status == "completed";
                        }
                        seen.push(r.name.clone());
                    }
                }
                Err(e) => tracing::warn!("gate: listing check runs for {sha} failed: {e:#}"),
            }
        }
        if found_any && all_completed {
            return true;
        }
        // First miss is the useful one to surface: shows whether the check name
        // is wrong, the workflow hasn't started, or we lack `checks:read`.
        if attempt == 0 && !found_any {
            tracing::info!("gate: no check matching {gate:?} yet; checks seen: {seen:?}");
        }
        tokio::time::sleep(GATE_POLL_INTERVAL).await;
    }
    false
}

/// Idempotently bring a PR in line with the current diff and review threads.
/// Runs on every PR lifecycle event *and* on review-thread resolve/unresolve.
///
/// Flow: description gate → compute findings → auto-resolve the bot's threads
/// whose problem is now gone → post only findings without an open thread (no
/// duplicates) → hand off to the maintainer only when there are no findings and
/// every thread (bot *and* human) is resolved.
async fn reconcile(state: AppState, ev: PullRequestEvent) -> anyhow::Result<()> {
    let config = &state.config;
    let pr = ev.pull_request;

    // Opt-out: a maintainer can take any PR fully off the bot with this label,
    // even one already commented on. Checked first so nothing else runs.
    if has_exempt_label(&pr.labels) {
        tracing::info!(pr = pr.number, "{EXEMPT_LABEL:?} label present — ignoring PR");
        return Ok(());
    }

    // Never act on already-closed PRs (an edit must not reopen our close).
    if pr.state == "closed" {
        return Ok(());
    }
    // Skip drafts; the `ready_for_review` action re-triggers when undrafted.
    if pr.draft {
        tracing::info!(pr = pr.number, "skipping draft");
        return Ok(());
    }

    let gh = GithubClient::for_installation(
        config,
        ev.installation.id,
        ev.repository.owner.login.clone(),
        ev.repository.name.clone(),
    )
    .await?;
    let repo_key = format!("{}/{}", gh.owner, gh.repo);

    // Maintainers (write access) bypass the contributor rules below.
    let is_maintainer = has_write_access(&pr.author_association, &config.maintainer_associations);

    // Contributor rule: PRs may only target the allowed branch. A non-maintainer
    // PR against any other branch is closed (the same rule the quality gate
    // enforces; this is the bot's own backstop with a clear message).
    if !is_maintainer && pr.base.branch != config.allowed_target_branch {
        let reason = format!(
            "Contributors may only open pull requests against the `{allowed}` branch — this one \
             targets `{base}`. Per the contributor guidelines, closing. Please re-open your \
             changes as a PR against `{allowed}`.",
            allowed = config.allowed_target_branch,
            base = pr.base.branch,
        );
        tracing::info!(pr = pr.number, base = %pr.base.branch, "closing: wrong target branch");
        gh.close_with_comment(pr.number, &reason).await?;
        let _ = state.db.clear(&repo_key, pr.number);
        return Ok(());
    }

    let files = gh.list_pr_files(pr.number).await?;

    // The bot reviews Coolify service-template contributions: PRs touching a
    // Compose template *or* a generated `templates/*.json` file. Anything else
    // is none of its business.
    let relevant = checks::compose::is_service_pr(&files)
        || files.iter().any(|f| checks::generated::is_generated_json(&f.filename));
    if !relevant {
        tracing::info!(pr = pr.number, "not a service-template PR — ignoring");
        return Ok(());
    }

    // PR-quality gate FIRST, before we take *any* action (not even the label):
    // on a freshly opened/reopened PR an external CI workflow (spam/AI quality
    // check) may close the PR, so we wait for that check to finish before doing
    // anything. The gate only runs on opened/reopened — it doesn't re-run on
    // later pushes, so a PR still open at push time has already passed it.
    if matches!(ev.action.as_str(), "opened" | "reopened")
        && let Some(gate) = config.pr_gate_check.as_deref()
    {
        tracing::info!(pr = pr.number, "waiting for PR-quality gate {gate:?}");
        // `pull_request_target` workflows attach their check to the base SHA, a
        // plain `pull_request` workflow to the head — look on both.
        let mut shas: Vec<&str> = vec![pr.head.sha.as_str()];
        if pr.base.sha != pr.head.sha {
            shas.push(pr.base.sha.as_str());
        }
        if !gate_completed(&gh, &shas, gate).await {
            tracing::warn!(
                pr = pr.number,
                "PR-quality gate {gate:?} did not complete in time — skipping; a later push re-triggers"
            );
            return Ok(());
        }
        // The gate decided. If it rejected the PR it is now closed (the event
        // payload's state is stale), so re-check before doing anything.
        match gh.get_pr_state(pr.number).await {
            Ok(s) if s != "open" => {
                tracing::info!(pr = pr.number, "PR is {s} after the quality gate — skipping");
                return Ok(());
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!(pr = pr.number, "re-checking PR state after gate failed: {e:#}");
                return Ok(());
            }
        }
    }

    // Gate passed (or not configured) — now it's safe to act.
    gh.add_label(pr.number, SERVICE_LABEL).await?;

    // Maintainers bypass all checks and get a label instead.
    if is_maintainer {
        tracing::info!(pr = pr.number, author = pr.user.login, "maintainer — labelling");
        gh.add_label(pr.number, "maintainer").await?;
        return Ok(());
    }

    // 1. Description gate — any violation closes the PR outright.
    let body = pr.body.clone().unwrap_or_default();
    if let Some(reason) = checks::description::check(&body) {
        tracing::info!(pr = pr.number, "closing: {reason}");
        gh.close_with_comment(pr.number, &reason).await?;
        let _ = state.db.clear(&repo_key, pr.number);
        return Ok(());
    }

    // 2. Current code findings, deduplicated by stable key (one suggestion per
    //    distinct problem, regardless of how many lines triggered it).
    let mut current: Vec<InlineFinding> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let raw_findings = checks::compose::check(&files)
        .into_iter()
        .chain(checks::generated::check(&files));
    for f in raw_findings {
        if seen_keys.insert(f.key.clone()) {
            current.push(f);
        }
    }
    let current_keys: HashSet<&str> = current.iter().map(|f| f.key.as_str()).collect();

    // 3. Existing review threads (with comments — resolved state and the
    //    maintainer commands inside threads are GraphQL-only) + the set of
    //    findings a maintainer has told us to ignore on this PR.
    let threads = gh.list_review_threads(pr.number).await?;
    let mut ignored = state.db.ignored_findings(&repo_key, pr.number).unwrap_or_default();
    let short_sha: String = pr.head.sha.chars().take(7).collect();
    let mut resolved_now: HashSet<String> = HashSet::new();

    // 4. Apply maintainer `!mergecop ignore` / `unignore` commands posted in
    //    a bot thread. The last authorized command in a thread wins, and we act
    //    only on a state change, so later reconciles don't re-reply.
    for t in &threads {
        let Some(key) = key_from_body(t.first_comment_body()) else { continue };
        let Some((cmd, by)) = last_authorized_command(t, &config.maintainer_associations) else {
            continue;
        };
        match cmd {
            Command::Ignore if !ignored.contains(&key) => {
                state.db.ignore_finding(&repo_key, pr.number, &key, &by)?;
                ignored.insert(key.clone());
                let reply = format!(
                    "Roger that — MergeCop will no longer monitor this suggestion on this PR \
                     (ignored by @{by}). Reply `!mergecop unignore` to re-enable."
                );
                match gh.resolve_thread_with_reply(&t.id, &reply).await {
                    Ok(()) => {
                        resolved_now.insert(t.id.clone());
                        tracing::info!(pr = pr.number, key = %key, "ignored by @{by}");
                    }
                    Err(e) => tracing::warn!(pr = pr.number, key = %key, "ignore-resolve failed: {e:#}"),
                }
            }
            Command::Unignore if ignored.contains(&key) => {
                state.db.unignore_finding(&repo_key, pr.number, &key)?;
                ignored.remove(&key);
                let reply = format!("Re-enabled — MergeCop will flag this again (by @{by}).");
                if let Err(e) = gh.reply_to_thread(&t.id, &reply).await {
                    tracing::warn!(pr = pr.number, key = %key, "unignore reply failed: {e:#}");
                }
                tracing::info!(pr = pr.number, key = %key, "unignored by @{by}");
            }
            _ => {}
        }
    }

    // 5. Auto-resolve the bot's threads whose problem is no longer present.
    //    Ignored findings stay in `current_keys`, so they're not touched here.
    for t in &threads {
        let Some(key) = key_from_body(t.first_comment_body()) else { continue };
        if t.is_resolved || resolved_now.contains(&t.id) || current_keys.contains(key.as_str()) {
            continue;
        }
        let reply = format!(
            "This suggestion is implemented on {short_sha}, marking this suggestion as resolved."
        );
        match gh.resolve_thread_with_reply(&t.id, &reply).await {
            Ok(()) => {
                tracing::info!(pr = pr.number, key = %key, "auto-resolved addressed suggestion");
                resolved_now.insert(t.id.clone());
            }
            Err(e) => tracing::warn!(
                pr = pr.number,
                key = %key,
                "auto-resolve failed (resolving threads needs the App's `Contents: Read & write` \
                 permission, not just Pull requests): {e:#}"
            ),
        }
    }

    // 6. Effective findings = current minus the maintainer-ignored ones. We post
    //    only effective findings without an open (unresolved) bot thread — no
    //    duplicates, and ignored findings are never (re)posted. A finding whose
    //    only matching thread is *resolved* is reposted (the problem came back).
    let effective: Vec<&InlineFinding> = current.iter().filter(|f| !ignored.contains(&f.key)).collect();
    let open_bot_keys: HashSet<String> = threads
        .iter()
        .filter(|t| !t.is_resolved && !resolved_now.contains(&t.id))
        .filter_map(|t| key_from_body(t.first_comment_body()))
        .collect();
    let to_post: Vec<InlineFinding> = effective
        .iter()
        .filter(|f| !open_bot_keys.contains(&f.key))
        .map(|f| InlineFinding {
            path: f.path.clone(),
            line: f.line,
            body: body_with_marker(&f.body, &f.key),
            key: f.key.clone(),
        })
        .collect();
    if !to_post.is_empty() {
        tracing::info!(pr = pr.number, count = to_post.len(), "posting new suggestions");
        // Address the author directly, and mark the review body so we can later
        // identify and dismiss our own change request without touching anyone
        // else's review.
        let summary = format!(
            "Hey @{}, please address the requested changes. Until these are resolved, this PR \
             cannot be merged.\n\n{REVIEW_MARKER}",
            pr.user.login,
        );
        gh.request_changes(pr.number, &pr.head.sha, &summary, &to_post)
            .await?;
    }

    // 7. Decide handoff. Hand off only when there are no outstanding (non-ignored)
    //    findings AND every thread (bot + human) is resolved (counting the ones we
    //    just resolved). Otherwise keep the waiting label and stay in review.
    let any_unresolved = threads
        .iter()
        .any(|t| !t.is_resolved && !resolved_now.contains(&t.id));
    let outstanding = !effective.is_empty() || any_unresolved;

    let prior = state.db.get_status(&repo_key, pr.number).unwrap_or_else(|e| {
        tracing::error!("reading review state for {repo_key}#{}: {e:#}", pr.number);
        None
    });

    if outstanding {
        gh.add_label(pr.number, WAITING_LABEL).await?;
        state.db.set_status(&repo_key, pr.number, Status::ChangesRequested)?;
        tracing::info!(pr = pr.number, findings = effective.len(), "outstanding — waiting for changes");
    } else {
        // Clean: no findings and every thread resolved → hand off once.
        // `remove_label` is best-effort (no-op if the label isn't set).
        gh.remove_label(pr.number, WAITING_LABEL).await?;

        // Dismiss our own outstanding REQUEST_CHANGES so it no longer blocks the
        // merge. We never *approve* — that could satisfy required-review branch
        // protection and let a PR merge without human sign-off. Match only our
        // marked reviews; idempotent (already-dismissed reviews aren't listed as
        // CHANGES_REQUESTED). Best-effort on protected branches.
        match gh.list_reviews(pr.number).await {
            Ok(reviews) => {
                for r in reviews
                    .iter()
                    .filter(|r| r.state == "CHANGES_REQUESTED" && r.body.contains(REVIEW_MARKER))
                {
                    let msg = "All review threads are resolved — dismissing MergeCop's \
                               automated change request.";
                    match gh.dismiss_review(pr.number, r.id, msg).await {
                        Ok(()) => tracing::info!(pr = pr.number, review = r.id, "dismissed change request"),
                        Err(e) => tracing::warn!(pr = pr.number, review = r.id, "dismiss failed: {e:#}"),
                    }
                }
            }
            Err(e) => tracing::warn!(pr = pr.number, "listing reviews to dismiss failed: {e:#}"),
        }

        if prior != Some(Status::ReviewRequested) {
            // Request review from every configured service maintainer except the
            // PR author (you can't review your own PR).
            let reviewers: Vec<String> = config
                .service_maintainers
                .iter()
                .filter(|m| !m.eq_ignore_ascii_case(&pr.user.login))
                .cloned()
                .collect();
            if reviewers.is_empty() {
                if config.service_maintainers.is_empty() {
                    tracing::info!("SERVICE_MAINTAINERS unset; no review requested");
                } else {
                    tracing::info!("only service maintainer is the PR author; skipping review request");
                }
            } else {
                match gh.request_review(pr.number, &reviewers).await {
                    Ok(()) => tracing::info!(pr = pr.number, "requested review from {reviewers:?}"),
                    Err(e) => tracing::warn!("could not request review from {reviewers:?}: {e:#}"),
                }
            }
            state.db.set_status(&repo_key, pr.number, Status::ReviewRequested)?;
        }
    }
    Ok(())
}

/// One-shot: reconcile every open PR across all installations. The bot only
/// reacts to live events, so a PR opened before it started (or while it was
/// down) is never reviewed; this command sweeps them once. Invoked by the
/// `check-existing-prs` CLI subcommand.
pub async fn check_existing_prs(config: &Config, db_path: &str) -> anyhow::Result<()> {
    if !config.pr_reviewer_enabled {
        anyhow::bail!("PR reviewer is disabled (PR_REVIEWER_ENABLED=false)");
    }
    let db = crate::db::Db::open(db_path)?;
    let startup: Arc<str> = Arc::from(
        chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string().as_str(),
    );
    let state = AppState {
        config: Arc::new(config.clone()),
        db: Arc::new(db),
        dup: None,
        startup,
    };

    let app = crate::github::app_client(config)?;
    let ids = crate::github::installation_ids(&app).await?;
    tracing::info!("check-existing-prs: scanning {} installation(s)", ids.len());

    let mut total = 0usize;
    for id in ids {
        let lister =
            GithubClient::for_installation(config, id, String::new(), String::new()).await?;
        let repos = match lister.list_installation_repos().await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("listing repos for installation {id} failed: {e:#}");
                continue;
            }
        };
        for (owner, name) in repos {
            let gh =
                GithubClient::for_installation(config, id, owner.clone(), name.clone()).await?;
            let prs = match gh.list_open_prs().await {
                Ok(p) => p,
                Err(e) => {
                    tracing::warn!("listing open PRs for {owner}/{name} failed: {e:#}");
                    continue;
                }
            };
            for pr_json in prs {
                let pull_request: PullRequest = match serde_json::from_value(pr_json) {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::warn!("parsing a PR for {owner}/{name} failed: {e}");
                        continue;
                    }
                };
                let number = pull_request.number;
                let ev = PullRequestEvent {
                    // Not opened/reopened, so reconcile skips the PR-quality gate
                    // (these PRs already passed it when they were opened).
                    action: "synchronize".to_string(),
                    pull_request,
                    repository: Repository {
                        name: name.clone(),
                        owner: Owner { login: owner.clone() },
                    },
                    installation: Installation { id },
                };
                if let Err(e) = reconcile(state.clone(), ev).await {
                    tracing::warn!("reconcile {owner}/{name}#{number} failed: {e:#}");
                }
                total += 1;
            }
        }
    }
    tracing::info!("check-existing-prs: reconciled {total} open PR(s)");
    Ok(())
}

// --------------------------- issues (duplicate finder) --------------------

/// Subset of the `issues` webhook payload we need.
#[derive(Debug, Deserialize)]
struct IssuesEvent {
    action: String,
    issue: IssuePayload,
    repository: Repository,
    installation: Installation,
}

#[derive(Debug, Deserialize)]
struct IssuePayload {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    created_at: String,
}

async fn handle_issue_event(state: AppState, body: Bytes) -> StatusCode {
    // No dup engine → feature disabled; nothing to do for issue events.
    let Some(dup) = state.dup.clone() else {
        return StatusCode::OK;
    };

    let ev: IssuesEvent = match serde_json::from_slice(&body) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("failed to parse issues payload: {e}");
            return StatusCode::BAD_REQUEST;
        }
    };
    tracing::info!(action = %ev.action, issue = ev.issue.number, "processing issue event");

    tokio::spawn(async move {
        if let Err(e) = process_issue(state, dup, ev).await {
            tracing::error!("issue processing failed: {e:#}");
        }
    });
    StatusCode::OK
}

async fn process_issue(state: AppState, dup: Arc<DupEngine>, ev: IssuesEvent) -> anyhow::Result<()> {
    let repo_key = format!("{}/{}", ev.repository.owner.login, ev.repository.name);
    let number = ev.issue.number;

    match ev.action.as_str() {
        "opened" => {
            // Ignore issues created before this process started — a redelivered
            // old `opened` event must not produce a late comment. The startup
            // catch-up routine covers issues genuinely missed during downtime.
            if !ev.issue.created_at.is_empty() && ev.issue.created_at.as_str() < &*state.startup {
                tracing::info!(issue = number, "skipping issue created before startup");
                return Ok(());
            }
            detect_and_comment(
                &state,
                &dup,
                ev.installation.id,
                &ev.repository.owner.login,
                &ev.repository.name,
                number,
                &ev.issue.title,
                ev.issue.body.as_deref().unwrap_or(""),
            )
            .await?;
        }
        "edited" => {
            // Re-embed so the corpus reflects the new text (matters when the
            // monitored repo IS the corpus, for self-dedup).
            let body = ev.issue.body.as_deref().unwrap_or("");
            let vec = dup.embedder().embed_issue(&ev.issue.title, body);
            let title_vec = dup.embedder().embed_title(&ev.issue.title);
            state
                .db
                .upsert_issue_vec(&repo_key, number, &ev.issue.title, "open", &vec, &title_vec)?;
        }
        "closed" | "deleted" => {
            state.db.set_issue_state(&repo_key, number, "closed")?;
        }
        "reopened" => {
            state.db.set_issue_state(&repo_key, number, "open")?;
        }
        other => {
            tracing::info!(action = other, "ignoring issue action");
        }
    }
    Ok(())
}

/// Embed a new issue, find corpus duplicates, post a comment if any, and store
/// the issue's own vector (so the monitored repo's corpus grows over time).
/// Shared by the live webhook path and the startup catch-up routine.
#[allow(clippy::too_many_arguments)]
pub async fn detect_and_comment(
    state: &AppState,
    dup: &DupEngine,
    installation_id: u64,
    owner: &str,
    name: &str,
    number: u64,
    title: &str,
    body: &str,
) -> anyhow::Result<()> {
    let repo_key = format!("{owner}/{name}");

    if state.db.has_commented(&repo_key, number).unwrap_or(false) {
        tracing::info!(issue = number, "already commented — skipping");
        return Ok(());
    }

    let vec = dup.embedder().embed_issue(title, body);
    let title_vec = dup.embedder().embed_title(title);
    let title_informative = crate::embed::is_informative_title(title);

    // The corpus is this repo's own issues; always exclude the issue itself.
    let outcome =
        dup.find_by_vec(&state.db, &repo_key, &vec, &title_vec, title_informative, Some(number))?;

    if let Some(comment) = dup.comment_body(&outcome, owner, name) {
        let gh = GithubClient::for_installation(
            &state.config,
            installation_id,
            owner.to_string(),
            name.to_string(),
        )
        .await?;
        gh.comment_issue(number, &comment).await?;
        state.db.mark_commented(&repo_key, number)?;
        tracing::info!(issue = number, count = outcome.matches.len(), "posted duplicate comment");
    } else {
        tracing::info!(issue = number, "no duplicates above threshold");
    }

    // Grow this repo's own corpus regardless of whether we commented.
    state
        .db
        .upsert_issue_vec(&repo_key, number, title, "open", &vec, &title_vec)?;
    Ok(())
}

/// Verify the `X-Hub-Signature-256` HMAC over the raw body.
fn verify_signature(config: &Config, headers: &HeaderMap, body: &[u8]) -> bool {
    let Some(sig) = headers
        .get("X-Hub-Signature-256")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("sha256="))
    else {
        return false;
    };
    let Ok(sig_bytes) = hex::decode(sig) else {
        return false;
    };

    let mut mac = HmacSha256::new_from_slice(config.webhook_secret.expose_secret().as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(body);
    let expected = mac.finalize().into_bytes();

    expected.ct_eq(&sig_bytes).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(body: &str, assoc: &str) -> crate::github::ThreadComment {
        crate::github::ThreadComment {
            body: body.to_string(),
            author: "alice".to_string(),
            author_association: assoc.to_string(),
        }
    }

    #[test]
    fn parses_ignore_commands_case_insensitively() {
        assert_eq!(parse_command("please `!mergecop ignore` this"), Some(Command::Ignore));
        assert_eq!(parse_command("!MERGECOP IGNORE"), Some(Command::Ignore));
        assert_eq!(parse_command("!mergecop unignore"), Some(Command::Unignore));
        // "unignore" must not be read as "ignore".
        assert_ne!(parse_command("!mergecop unignore"), Some(Command::Ignore));
        assert_eq!(parse_command("looks good to me"), None);
    }

    /// Default maintainer association set (matches `Config`'s default).
    fn default_maintainers() -> Vec<String> {
        ["OWNER", "MEMBER"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_write_access_authors_are_authorized() {
        let m = default_maintainers();
        assert!(has_write_access("OWNER", &m));
        assert!(has_write_access("MEMBER", &m));
        assert!(!has_write_access("COLLABORATOR", &m));
        assert!(!has_write_access("CONTRIBUTOR", &m));
        assert!(!has_write_access("NONE", &m));

        // A custom set redefines who's a maintainer.
        let custom = vec!["OWNER".to_string(), "COLLABORATOR".to_string()];
        assert!(has_write_access("OWNER", &custom));
        assert!(has_write_access("COLLABORATOR", &custom));
        assert!(!has_write_access("MEMBER", &custom));
    }

    #[test]
    fn last_authorized_command_wins() {
        let thread = ReviewThread {
            id: "T".into(),
            is_resolved: false,
            comments: vec![
                comment("the bot finding <!-- mergecop-key:x -->", "NONE"),
                comment("!mergecop ignore", "MEMBER"),         // authorized
                comment("!mergecop unignore", "CONTRIBUTOR"),  // NOT authorized → ignored
            ],
        };
        // Last *authorized* command is the MEMBER's ignore.
        let m = default_maintainers();
        assert_eq!(
            last_authorized_command(&thread, &m).map(|(c, _)| c),
            Some(Command::Ignore)
        );

        let none = ReviewThread {
            id: "T".into(),
            is_resolved: false,
            comments: vec![comment("!mergecop ignore", "NONE")],
        };
        assert_eq!(last_authorized_command(&none, &m), None);
    }

    #[test]
    fn marker_round_trips_the_key() {
        let key = "image:templates/compose/x.yml:nginx:latest";
        let posted = body_with_marker("Please pin this image.", key);
        assert!(posted.starts_with("Please pin this image."));
        assert_eq!(key_from_body(&posted).as_deref(), Some(key));
    }

    fn label(name: &str) -> Label {
        Label { name: name.to_string() }
    }

    #[test]
    fn exempt_label_detected() {
        assert!(has_exempt_label(&[label("bug"), label(EXEMPT_LABEL)]));
        assert!(!has_exempt_label(&[label("bug"), label("⚙️ Service")]));
        assert!(!has_exempt_label(&[]));
        // Exact match only — a near-miss does not exempt.
        assert!(!has_exempt_label(&[label("mergecop/exempted")]));
    }

    #[test]
    fn key_absent_in_plain_comment() {
        assert_eq!(key_from_body("just a human reply, no marker"), None);
        // Malformed marker (no closing) → no key.
        assert_eq!(key_from_body("<!-- mergecop-key:foo"), None);
    }

    #[test]
    fn compose_finding_keys_are_distinct_and_line_independent() {
        use crate::checks::compose;
        use crate::github::ChangedFile;

        // Two services, two different unpinned images → two distinct keys.
        let patch = "@@ -0,0 +1,4 @@\n\
                     +services:\n\
                     +  a:\n\
                     +    image: foo:latest\n\
                     +    image: bar:latest\n";
        let file = ChangedFile {
            filename: "templates/compose/svc.yml".into(),
            status: "modified".into(),
            patch: Some(patch.into()),
        };
        let findings = compose::check(std::slice::from_ref(&file));
        let keys: Vec<&str> = findings.iter().map(|f| f.key.as_str()).collect();
        assert!(keys.contains(&"image:templates/compose/svc.yml:foo:latest"));
        assert!(keys.contains(&"image:templates/compose/svc.yml:bar:latest"));
        assert_eq!(keys.len(), 2, "distinct images must yield distinct keys");
    }
}
