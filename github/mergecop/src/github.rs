use anyhow::{Context, Result};
use octocrab::Octocrab;
use octocrab::models::InstallationId;
use serde::Deserialize;
use serde_json::json;

use crate::checks::InlineFinding;
use crate::config::Config;

/// An issue as returned by the REST "list issues" endpoint. The endpoint also
/// returns pull requests; they carry a `pull_request` object, which we use to
/// filter them out.
#[derive(Debug, Deserialize)]
pub struct ApiIssue {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pull_request: Option<serde_json::Value>,
}

impl ApiIssue {
    pub fn is_pr(&self) -> bool {
        self.pull_request.is_some()
    }
}

/// Page through ALL issues (open + closed) of a repo, filtering out PRs. Bounded
/// to 100 pages (10k issues) so a runaway never exhausts the rate limit.
pub async fn list_all_issues(octo: &Octocrab, owner: &str, repo: &str) -> Result<Vec<ApiIssue>> {
    let mut out = Vec::new();
    for page in 1..=100u32 {
        let route = format!(
            "/repos/{owner}/{repo}/issues?state=all&per_page=100&page={page}"
        );
        let batch: Vec<ApiIssue> = match octo.get(&route, None::<&()>).await {
            Ok(b) => b,
            Err(e) => {
                // Likely a rate limit. Keep the issues we already have rather than
                // throwing the whole corpus away; the run can be re-invoked to
                // top up once the limit resets.
                tracing::warn!("stopping at page {page} ({e}); keeping {} issues so far", out.len());
                break;
            }
        };
        let got = batch.len();
        out.extend(batch.into_iter().filter(|i| !i.is_pr()));
        if got < 100 {
            break;
        }
    }
    Ok(out)
}

/// Build an app-authenticated client (JWT) for enumerating installations.
pub fn app_client(config: &Config) -> Result<Octocrab> {
    Octocrab::builder()
        .app(config.app_id.into(), config.encoding_key.clone())
        .build()
        .context("building app-authenticated client")
}

/// List the IDs of all installations of this GitHub App.
pub async fn installation_ids(app: &Octocrab) -> Result<Vec<u64>> {
    let page = app
        .apps()
        .installations()
        .per_page(100)
        .send()
        .await
        .context("listing app installations")?;
    Ok(app
        .all_pages(page)
        .await
        .context("paginating installations")?
        .into_iter()
        .map(|i| i.id.0)
        .collect())
}

/// A changed file in a pull request, as returned by the "list files" endpoint.
#[derive(Debug, Deserialize)]
pub struct ChangedFile {
    pub filename: String,
    pub status: String,
    /// Unified-diff patch for this file. Absent for binary files.
    #[serde(default)]
    pub patch: Option<String>,
}

/// Wrapper around an installation-scoped Octocrab client plus the repo coords.
pub struct GithubClient {
    octo: Octocrab,
    pub owner: String,
    pub repo: String,
}

impl GithubClient {
    /// Build an installation-scoped client for the given installation id.
    pub async fn for_installation(
        config: &Config,
        installation_id: u64,
        owner: String,
        repo: String,
    ) -> Result<Self> {
        let app = Octocrab::builder()
            .app(config.app_id.into(), config.encoding_key.clone())
            .build()
            .context("building app-authenticated client")?;

        let octo = app
            .installation(InstallationId(installation_id))
            .context("creating installation-scoped client")?;

        Ok(Self { octo, owner, repo })
    }

    /// List the files changed by a pull request (paginated, up to 300 files).
    pub async fn list_pr_files(&self, pr_number: u64) -> Result<Vec<ChangedFile>> {
        let mut files = Vec::new();
        for page in 1..=10u8 {
            let route = format!(
                "/repos/{}/{}/pulls/{}/files?per_page=100&page={}",
                self.owner, self.repo, pr_number, page
            );
            let batch: Vec<ChangedFile> = self
                .octo
                .get(&route, None::<&()>)
                .await
                .context("listing PR files")?;
            let done = batch.len() < 100;
            files.extend(batch);
            if done {
                break;
            }
        }
        Ok(files)
    }

    /// List the repo's OPEN pull requests as raw JSON objects (paginated, up to
    /// 500). Each item has the same shape as the `pull_request` webhook payload,
    /// so the caller can deserialize it into the same type. Used by the one-shot
    /// `check-existing-prs` command to reconcile PRs opened before the bot ran.
    pub async fn list_open_prs(&self) -> Result<Vec<serde_json::Value>> {
        let mut out = Vec::new();
        for page in 1..=5u8 {
            let route = format!(
                "/repos/{}/{}/pulls?state=open&per_page=100&page={}",
                self.owner, self.repo, page
            );
            let batch: Vec<serde_json::Value> = self
                .octo
                .get(&route, None::<&()>)
                .await
                .context("listing open PRs")?;
            let done = batch.len() < 100;
            out.extend(batch);
            if done {
                break;
            }
        }
        Ok(out)
    }

    /// Submit a REQUEST_CHANGES review with inline comments on the given commit.
    pub async fn request_changes(
        &self,
        pr_number: u64,
        commit_sha: &str,
        summary: &str,
        findings: &[InlineFinding],
    ) -> Result<()> {
        let comments: Vec<_> = findings
            .iter()
            .map(|f| {
                json!({
                    "path": f.path,
                    "line": f.line,
                    "side": "RIGHT",
                    "body": f.body,
                })
            })
            .collect();

        let route = format!("/repos/{}/{}/pulls/{}/reviews", self.owner, self.repo, pr_number);
        let body = json!({
            "commit_id": commit_sha,
            "body": summary,
            "event": "REQUEST_CHANGES",
            "comments": comments,
        });
        let _: serde_json::Value = self
            .octo
            .post(route, Some(&body))
            .await
            .context("creating REQUEST_CHANGES review")?;
        Ok(())
    }

    /// Add a label to the PR (issues and PRs share the labels API).
    pub async fn add_label(&self, pr_number: u64, label: &str) -> Result<()> {
        self.octo
            .issues(&self.owner, &self.repo)
            .add_labels(pr_number, &[label.to_string()])
            .await
            .context("adding label")?;
        Ok(())
    }

    /// Remove a label from the PR. Best-effort: a missing label (the common
    /// case when it was never applied) is logged, not propagated as an error.
    pub async fn remove_label(&self, pr_number: u64, label: &str) -> Result<()> {
        if let Err(e) = self
            .octo
            .issues(&self.owner, &self.repo)
            .remove_label(pr_number, label)
            .await
        {
            tracing::warn!("removing label {label:?} from #{pr_number} failed (likely not set): {e}");
        }
        Ok(())
    }

    /// Request a review from one or more GitHub users (the service maintainers).
    pub async fn request_review(&self, pr_number: u64, reviewers: &[String]) -> Result<()> {
        if reviewers.is_empty() {
            return Ok(());
        }
        let route = format!(
            "/repos/{}/{}/pulls/{}/requested_reviewers",
            self.owner, self.repo, pr_number
        );
        let _: serde_json::Value = self
            .octo
            .post(route, Some(&json!({ "reviewers": reviewers })))
            .await
            .with_context(|| format!("requesting review from {reviewers:?}"))?;
        Ok(())
    }

    /// Post a plain comment on an issue (or PR — they share the comments API).
    pub async fn comment_issue(&self, number: u64, body: &str) -> Result<()> {
        self.octo
            .issues(&self.owner, &self.repo)
            .create_comment(number, body)
            .await
            .context("posting issue comment")?;
        Ok(())
    }

    /// Page through ALL issues (open + closed) of this client's own repo, using
    /// its installation token. For corpus backfill when the App is installed on
    /// the source repo (no PAT needed).
    pub async fn list_all_repo_issues(&self) -> Result<Vec<ApiIssue>> {
        list_all_issues(&self.octo, &self.owner, &self.repo).await
    }

    /// List issues opened in `repo` updated since the given ISO-8601 timestamp,
    /// newest first. Used by startup catch-up. Pull requests are filtered out.
    pub async fn list_recent_issues(&self, since: &str) -> Result<Vec<ApiIssue>> {
        let route = format!(
            "/repos/{}/{}/issues?state=open&sort=created&direction=desc&per_page=100&since={}",
            self.owner, self.repo, since
        );
        let batch: Vec<ApiIssue> = self
            .octo
            .get(&route, None::<&()>)
            .await
            .context("listing recent issues")?;
        Ok(batch.into_iter().filter(|i| !i.is_pr()).collect())
    }

    /// Repos accessible to this installation, as `(owner, name)` pairs.
    pub async fn list_installation_repos(&self) -> Result<Vec<(String, String)>> {
        #[derive(Deserialize)]
        struct Repos {
            repositories: Vec<RepoRef>,
        }
        #[derive(Deserialize)]
        struct RepoRef {
            name: String,
            owner: Owner,
        }
        #[derive(Deserialize)]
        struct Owner {
            login: String,
        }
        let mut out = Vec::new();
        for page in 1..=10u8 {
            let route = format!("/installation/repositories?per_page=100&page={page}");
            let resp: Repos = self
                .octo
                .get(&route, None::<&()>)
                .await
                .context("listing installation repositories")?;
            let done = resp.repositories.len() < 100;
            out.extend(resp.repositories.into_iter().map(|r| (r.owner.login, r.name)));
            if done {
                break;
            }
        }
        Ok(out)
    }

    /// Close a pull request, leaving an explanatory comment first. The comment
    /// always ends with an appeal line so a contributor can flag a false positive.
    pub async fn close_with_comment(&self, pr_number: u64, reason: &str) -> Result<()> {
        let body = format!("{reason}\n\nIf you believe this is a mistake please let us know.");
        self.octo
            .issues(&self.owner, &self.repo)
            .create_comment(pr_number, &body)
            .await
            .context("posting close comment")?;

        let route = format!("/repos/{}/{}/pulls/{}", self.owner, self.repo, pr_number);
        let _: serde_json::Value = self
            .octo
            .patch(route, Some(&json!({ "state": "closed" })))
            .await
            .context("closing pull request")?;
        Ok(())
    }

    /// Check runs reported against a commit (the PR head). Used to wait for a
    /// gating CI workflow (e.g. spam/AI quality) before reviewing. Default
    /// `filter=latest` returns the most recent run per check name.
    pub async fn list_check_runs(&self, sha: &str) -> Result<Vec<CheckRun>> {
        #[derive(Deserialize)]
        struct Resp {
            check_runs: Vec<CheckRun>,
        }
        let route = format!(
            "/repos/{}/{}/commits/{}/check-runs?per_page=100",
            self.owner, self.repo, sha
        );
        let resp: Resp = self
            .octo
            .get(&route, None::<&()>)
            .await
            .context("listing check runs")?;
        Ok(resp.check_runs)
    }

    /// Current state of a PR (`open` / `closed`). Used to re-check whether a
    /// gating workflow has closed the PR before we spend effort reviewing it.
    pub async fn get_pr_state(&self, pr_number: u64) -> Result<String> {
        #[derive(Deserialize)]
        struct Pr {
            state: String,
        }
        let route = format!("/repos/{}/{}/pulls/{}", self.owner, self.repo, pr_number);
        let pr: Pr = self
            .octo
            .get(&route, None::<&()>)
            .await
            .context("fetching PR state")?;
        Ok(pr.state)
    }

    /// List the PR's reviews (id, state, body). Used to find the bot's own
    /// outstanding REQUEST_CHANGES reviews so they can be dismissed on handoff.
    pub async fn list_reviews(&self, pr_number: u64) -> Result<Vec<PrReview>> {
        let mut out = Vec::new();
        for page in 1..=5u8 {
            let route = format!(
                "/repos/{}/{}/pulls/{}/reviews?per_page=100&page={}",
                self.owner, self.repo, pr_number, page
            );
            let batch: Vec<PrReview> =
                self.octo.get(&route, None::<&()>).await.context("listing PR reviews")?;
            let done = batch.len() < 100;
            out.extend(batch);
            if done {
                break;
            }
        }
        Ok(out)
    }

    /// Dismiss a review, clearing its CHANGES_REQUESTED block. Best-effort: on a
    /// protected branch the App may lack dismissal rights, which is logged by the
    /// caller rather than fatal.
    pub async fn dismiss_review(&self, pr_number: u64, review_id: u64, message: &str) -> Result<()> {
        let route = format!(
            "/repos/{}/{}/pulls/{}/reviews/{}/dismissals",
            self.owner, self.repo, pr_number, review_id
        );
        let _: serde_json::Value = self
            .octo
            .put(route, Some(&json!({ "message": message, "event": "DISMISS" })))
            .await
            .context("dismissing review")?;
        Ok(())
    }

    /// List the PR's review threads with their resolved state and their comments
    /// (body + author + association). Resolved state and thread IDs are only
    /// exposed by the GraphQL API (REST can neither read nor set them). The
    /// comments let us spot the bot's marker (first comment) and maintainer
    /// `!mergecop ignore` commands (any comment). Capped at 100 threads ×
    /// 30 comments — far more than any service PR has.
    pub async fn list_review_threads(&self, pr_number: u64) -> Result<Vec<ReviewThread>> {
        const QUERY: &str = r#"
            query($owner:String!, $repo:String!, $num:Int!) {
              repository(owner:$owner, name:$repo) {
                pullRequest(number:$num) {
                  reviewThreads(first:100) {
                    nodes {
                      id
                      isResolved
                      comments(first:30) {
                        nodes { body author { login } authorAssociation }
                      }
                    }
                  }
                }
              }
            }"#;
        let payload = json!({
            "query": QUERY,
            "variables": { "owner": self.owner, "repo": self.repo, "num": pr_number },
        });
        let resp: serde_json::Value = self
            .octo
            .graphql(&payload)
            .await
            .context("querying review threads")?;
        if let Some(errors) = resp.get("errors").filter(|e| !e.is_null()) {
            anyhow::bail!("review-threads GraphQL errors: {errors}");
        }
        let nodes = resp
            .pointer("/data/repository/pullRequest/reviewThreads/nodes")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for n in nodes {
            let Some(id) = n.get("id").and_then(|v| v.as_str()) else { continue };
            let comments = n
                .pointer("/comments/nodes")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|c| ThreadComment {
                            body: c.get("body").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
                            author: c
                                .pointer("/author/login")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                            author_association: c
                                .get("authorAssociation")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(ReviewThread {
                id: id.to_string(),
                is_resolved: n.get("isResolved").and_then(|v| v.as_bool()).unwrap_or(false),
                comments,
            });
        }
        Ok(out)
    }

    /// Post a reply into a review thread (without resolving it).
    pub async fn reply_to_thread(&self, thread_id: &str, body: &str) -> Result<()> {
        const REPLY: &str = r#"
            mutation($tid:ID!, $body:String!) {
              addPullRequestReviewThreadReply(input:{ pullRequestReviewThreadId:$tid, body:$body }) {
                comment { id }
              }
            }"#;
        let payload = json!({ "query": REPLY, "variables": { "tid": thread_id, "body": body } });
        let r: serde_json::Value = self
            .octo
            .graphql(&payload)
            .await
            .context("replying to review thread")?;
        if let Some(errors) = r.get("errors").filter(|e| !e.is_null()) {
            anyhow::bail!("thread-reply GraphQL errors: {errors}");
        }
        Ok(())
    }

    /// Post `reply` into a review thread, then mark the thread resolved. Used to
    /// auto-close a suggestion once a push addresses it (or a maintainer ignores
    /// it). Reply failure is non-fatal; the resolve still runs.
    pub async fn resolve_thread_with_reply(&self, thread_id: &str, reply: &str) -> Result<()> {
        if let Err(e) = self.reply_to_thread(thread_id, reply).await {
            tracing::warn!("thread reply failed (continuing to resolve): {e:#}");
        }

        const RESOLVE: &str = r#"
            mutation($tid:ID!) {
              resolveReviewThread(input:{ threadId:$tid }) {
                thread { id isResolved }
              }
            }"#;
        let resolve_payload = json!({ "query": RESOLVE, "variables": { "tid": thread_id } });
        let r: serde_json::Value = self
            .octo
            .graphql(&resolve_payload)
            .await
            .context("resolving review thread")?;
        if let Some(errors) = r.get("errors").filter(|e| !e.is_null()) {
            anyhow::bail!("resolve-thread GraphQL errors: {errors}");
        }
        Ok(())
    }
}

/// A CI check run on a commit (subset of fields we need).
#[derive(Debug, Clone, Deserialize)]
pub struct CheckRun {
    pub name: String,
    /// `queued`, `in_progress`, or `completed`.
    pub status: String,
}

/// A submitted pull-request review (subset of fields we need).
#[derive(Debug, Clone, Deserialize)]
pub struct PrReview {
    pub id: u64,
    /// e.g. `CHANGES_REQUESTED`, `APPROVED`, `COMMENTED`, `DISMISSED`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub body: String,
}

/// A pull-request review thread, as needed for dedup, auto-resolve, and the
/// maintainer `!mergecop ignore` command.
#[derive(Debug, Clone)]
pub struct ReviewThread {
    /// GraphQL node ID (needed to resolve/reply).
    pub id: String,
    pub is_resolved: bool,
    /// Comments in chronological order. The first carries the bot's hidden key
    /// marker (for bot-opened threads); later ones may carry maintainer commands.
    pub comments: Vec<ThreadComment>,
}

impl ReviewThread {
    /// Body of the thread's first comment (empty if none).
    pub fn first_comment_body(&self) -> &str {
        self.comments.first().map(|c| c.body.as_str()).unwrap_or("")
    }
}

/// A single comment within a review thread.
#[derive(Debug, Clone)]
pub struct ThreadComment {
    pub body: String,
    pub author: String,
    /// `OWNER` / `MEMBER` / `COLLABORATOR` / `CONTRIBUTOR` / `NONE` / …
    pub author_association: String,
}
