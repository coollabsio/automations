# MergeCop

> [!NOTE]  
> MergeCop is not currently active or in use across the CoolLabs repositories. This repository contains the code for MergeCop, but the project is currently inactive.


A single-binary Rust GitHub App for reviewing pull requests against service-template rules and, optionally, flagging likely-duplicate issues — all statically, with feedback stored locally in SQLite.

It does not call an LLM, embedding API, or external ML service. The only learning-adjacent component is a small local Model2Vec model used for issue similarity, and even that is optional and off by default.

---

## Screenshots

<img src="/github/mergecop/.github/assets/request-changes.webp"/>

<img src="/github/mergecop/.github/assets/handoff.webp"/>

<img src="/github/mergecop/.github/assets/mergecop-ignore.webp"/>

<img src="/github/mergecop/.github/assets/autoclose.webp"/>

---

## What It Does

- Receives GitHub webhooks on a single HMAC-verified endpoint and routes them by event type.
- Reviews **service-template PRs** — those touching `templates/compose/*.yml|yaml` or generated `templates/*.json`.
- Closes PRs that target the wrong branch or break the description rules (honeypot, contributor agreement, undisclosed AI, untested).
- Posts inline change requests on Compose-file issues (unpinned images, restart policies, top-level volumes, magic-variable misuse) and edits to generated JSON.
- Recomputes the desired review state from scratch on every event, so redelivered or out-of-order webhooks are safe.
- Lets maintainers override a single finding with `!mergecop ignore`, or opt a whole PR out with the `mergecop/exempt` label.
- Hands off to human reviewers once every finding and thread is resolved — it dismisses its own review but never approves.
- Optionally comments on newly opened issues with a ranked list of likely duplicates, using static text embeddings (Model2Vec) + cosine similarity.
- Stores per-PR review state, issue embeddings, ignore overrides, and source state in SQLite.

---

## Quick Start

```sh
cp .env.example .env
```

Fill in the GitHub App values in `.env` (App ID, private key, webhook secret), then run:

```sh
DB_PATH=./mergecop.db cargo run
```

`DB_PATH` points SQLite at a local file so you don't need a `/data` mount in dev. Expose the local server to GitHub with smee so webhooks reach it:

```sh
npx smee-client --url https://smee.io/YOUR_CHANNEL --target http://localhost:8080/webhook
```

If the required GitHub App credentials are missing, the binary fails fast at startup with an explanation rather than running half-configured. `curl localhost:8080/healthz` returns `ok` once it's up.

---

## Environment Variables

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `GITHUB_APP_ID` | Required | unset | Numeric GitHub App ID. |
| `GITHUB_APP_PRIVATE_KEY_PATH` | Required (or the inline var) | unset | Path to the RSA private key (PKCS#1 PEM). Recommended for container secret mounts. |
| `GITHUB_APP_PRIVATE_KEY` | Required (or the path var) | unset | The RSA private key inline with escaped newlines. If both this and the path are set, inline wins. |
| `GITHUB_WEBHOOK_SECRET` | Required | unset | Secret used to verify the `X-Hub-Signature-256` HMAC on every webhook. |
| `PR_REVIEWER_ENABLED` | Optional | `true` | Master switch for the PR reviewer. `false` ignores all `pull_request*` events. |
| `ISSUE_DUP_FINDER_ENABLED` | Optional | `false` | Master switch for the duplicate-issue finder. `true` loads the model and handles `issues` events. |
| `SERVICE_MAINTAINERS` | Optional | unset | Comma-separated GitHub usernames asked to review once a PR is clean. Empty still removes the waiting label but pings no one. The author is never asked to review their own PR. |
| `ALLOWED_TARGET_BRANCH` | Optional | `next` | The only branch contributors may target. A non-maintainer PR against any other branch is auto-closed. |
| `MAINTAINER_ASSOCIATIONS` | Optional | `OWNER,MEMBER` | Comma-separated GitHub `author_association` values treated as maintainers (bypass checks, may run `!mergecop` commands). Add `COLLABORATOR` to widen the set. |
| `PR_GATE_CHECK` | Optional | unset | Name (case-insensitive substring) of a CI check that must finish before the bot reviews a freshly opened PR — e.g. a spam/AI quality workflow. Requires the **Checks: Read** permission. |
| `DUP_MODEL` | Optional | `/opt/model` in Docker, else `minishlab/potion-base-2M` | Model2Vec model: local dir path (baked into the image) or a Hugging Face id. `potion-base-2M` keeps RSS ~40 MB; `potion-base-8M` is more accurate but ~84 MB. |
| `DUP_THRESHOLD` | Optional | `0.45` | Blended-similarity score at/above which an issue is flagged. Calibrate with `dup-test`. |
| `DUP_TITLE_WEIGHT` | Optional | `0.5` | Weight (0–1) of title-only vs. full title+body similarity. Higher → precision, lower → recall. |
| `DUP_TOP_K` | Optional | `5` | Max candidate duplicates listed per comment. |
| `DUP_CATCHUP_HOURS` | Optional | `4` | On startup, look back this many hours for issues opened during downtime that were never commented on. `0` disables catch-up. |
| `DB_PATH` | Optional | `/data/mergecop.db` | SQLite path. Override for local runs without a `/data` mount. |
| `RUST_LOG` | Optional | `info` | Log filter (`tracing` env-filter syntax). |

Booleans accept `true`/`1`/`yes`/`on` (case-insensitive); anything else is false. The HTTP port is hardcoded to 8080.

Example:

```sh
GITHUB_APP_ID=123456
GITHUB_APP_PRIVATE_KEY_PATH=/secrets/mergecop.pem
GITHUB_WEBHOOK_SECRET=...
SERVICE_MAINTAINERS=user1,user2
ALLOWED_TARGET_BRANCH=next
PR_REVIEWER_ENABLED=true
ISSUE_DUP_FINDER_ENABLED=false
DB_PATH=./mergecop.db
RUST_LOG=info
```

---

## GitHub App Setup

Create a GitHub App (Settings → Developer settings → GitHub Apps → New), set the **Webhook URL** to `https://YOUR_DOMAIN/webhook` and a **Webhook secret**, note the **App ID**, and **generate a private key** (`.pem`). Then install the App on the target repo(s) — this creates an *installation* whose short-lived, repo-scoped tokens the App mints per request. There are no personal access tokens anywhere.

Permissions:

| Permission | Level | Why |
| --- | --- | --- |
| Pull requests | Read & write | List files, post/dismiss reviews, request reviews, close PRs. |
| Contents | Read & write | Read changed files/patches **and** resolve review threads (`resolveReviewThread` returns `403` with read-only). |
| Issues | Read & write | Apply labels, post close/duplicate comments. |
| Checks | Read | Only if `PR_GATE_CHECK` is set — to read the gating check's status. |

Event subscriptions:

| Event | Needed for |
| --- | --- |
| Pull request | Core review lifecycle (opened/synchronize/…). |
| Pull request review | Adding the waiting label when a maintainer requests changes. |
| Pull request review thread | Handing off when the last thread is resolved without a new push. |
| Pull request review comment | Maintainer `!mergecop ignore` commands in a thread. |
| Issues | Only for the duplicate-issue finder. |

After changing an App's permissions, **each existing installation must accept the new permission** before tokens include it.

---

## CLI Commands

| Command | Purpose |
| --- | --- |
| `mergecop` | Run the webhook server (default). |
| `mergecop check-existing-prs` | Reconcile every currently-open PR across all installed repos once. Skips the quality gate, honours `mergecop/exempt`. |
| `mergecop backfill` | Embed every issue of every installed repo into SQLite. Idempotent — run once after enabling the dup finder, then nightly via cron. |
| `mergecop dup-test <owner/repo> <query…>` | Print the top similarity matches for a query against a repo's stored corpus (reads the local DB only). |

All commands read the same env/config and `DB_PATH`.

---

## PR Review Flow

The bot only touches **service-template PRs** — those that change a `templates/compose/*.yml|yaml` file or a generated `templates/*.json` file. Other PRs are ignored, except the target-branch rule, which applies to every non-maintainer PR.

On every relevant event it runs one idempotent reconcile pass, in order:

| Situation | What the bot does |
| --- | --- |
| PR has the `mergecop/exempt` label | Ignores the PR entirely — even one it already acted on. No comments, labels, resolves, or handoff. |
| PR is closed | Does nothing (an edit can't reopen a bot-close). |
| PR is a draft | Skips until it's marked ready for review. |
| Non-maintainer PR targets a branch other than `ALLOWED_TARGET_BRANCH` | Closes it with a comment explaining contributors may only target that branch. |
| PR touches no Compose template or generated JSON | Ignores it. |
| `opened`/`reopened` and `PR_GATE_CHECK` set | Waits (≤ ~3 min) for that CI check on the head **or** base SHA to complete, then re-checks state — if the gate closed the PR, skips. Later pushes don't re-wait. |
| Author is a maintainer | Adds the `maintainer` label and stops — no checks. |
| Description rule fails | Closes the PR with an explanatory comment. |
| Findings exist | For each finding without an already-open bot thread, posts an inline change request (no duplicates). Re-posts only if its previous thread was resolved. Adds **💤 Waiting for changes**. |
| A previously-flagged problem is now fixed | Replies *"implemented on `{sha}`, marking this suggestion as resolved"* and resolves that thread. |
| A maintainer replied `!mergecop ignore` in a finding's thread | Stops flagging that finding, resolves the thread with an acknowledgement, and stops counting it as outstanding. |
| No outstanding (non-ignored) findings **and** every thread resolved | Removes 💤, dismisses the bot's own change-request review (never approves), and requests a review from `SERVICE_MAINTAINERS` once. |

A maintainer's own unresolved review thread keeps the PR in "waiting" — the bot won't hand off until human threads are resolved too.

**The PR-quality gate.** If you run a workflow that closes spam/AI PRs (e.g. on `pull_request_target`), set `PR_GATE_CHECK` to its check/job name so the bot waits for it before acting. Because `pull_request_target` workflows attach their check run to the **base** SHA, the bot polls both head and base SHAs.

**Labels:**

| Label | Who sets it | Meaning |
| --- | --- | --- |
| `⚙️ Service` | bot | A service PR the bot is handling. |
| `💤 Waiting for changes` | bot | Outstanding change requests or unresolved threads. |
| `maintainer` | bot | PR authored by someone with write access; checks skipped. |
| `mergecop/exempt` | you | Opt this PR out of the bot entirely. Create the label in the repo so it's pickable in the UI. |

---

## Overriding A Finding

Sometimes a rule shouldn't apply to a particular PR (e.g. a `restart:` policy is genuinely needed). A maintainer can override a single finding by replying in that finding's review thread with:

```sh
!mergecop ignore
```

The bot stops re-posting that finding on the PR, replies *"Roger that — MergeCop will no longer monitor this suggestion on this PR"*, resolves the thread, and no longer blocks the handoff on it. Reply `!mergecop unignore` in the same thread to re-enable.

- Only authorized authors are obeyed — those whose `author_association` is in `MAINTAINER_ASSOCIATIONS` (default `OWNER`, `MEMBER`). Anyone else's command is silently ignored.
- The override is scoped to **that finding on that PR** (keyed by rule + file + value). The same problem on another PR is still flagged.
- Requires the **Pull request review comment** event subscription.

---

## Checks Reference

**Closes the PR:**

| Rule | Trigger |
| --- | --- |
| Wrong target branch | a non-maintainer PR targets a branch other than `ALLOWED_TARGET_BRANCH` |
| Honeypot | `STRAWBERRY` present in the description |
| Contributor Agreement | the agreement section is altered or removed |
| Undisclosed AI | "AI NOT used" checked **and** >5 inline `` `code` `` spans |
| Untested | Testing section uses `git diff` or bot phrases ("vendor dependencies are not installed", "could not be run in this checkout", …) |

**Inline change requests:**

| Rule | Trigger |
| --- | --- |
| Pin image | `image:` uses `:latest` or no tag |
| No restart policy | `restart:` is set |
| No top-level volumes | a top-level `volumes:` block |
| Use SERVICE_URL | a `SERVICE_FQDN_*` magic-variable **declaration** (references are fine) |
| Don't edit generated JSON | a `templates/*.json` file (auto-generated) was modified |

---

## Duplicate-Issue Finder

When `ISSUE_DUP_FINDER_ENABLED=true`, the bot embeds each new issue and compares it against the repo's own open + closed issues, posting a comment listing likely duplicates ranked by semantic similarity (closed matches are flagged as possibly already fixed). No LLM, no external API — the corpus is always the monitored repo's own issues, read with the installation token.

Behavior:

- Comments only on issues opened **after** startup; a redelivered old event won't trigger a late comment. Each issue is commented at most once.
- On boot, **catch-up** looks back `DUP_CATCHUP_HOURS` for issues opened during downtime that were never commented on. `0` disables it.
- The corpus grows as issues are opened/edited; seed it with **backfill**.

Backfill the corpus once after enabling (and nightly via cron):

```sh
mergecop backfill
```

Calibrate the threshold against a repo's real corpus:

```sh
mergecop dup-test owner/repo "websocket connection keeps dropping"
# ✓ marks matches above DUP_THRESHOLD; pick a value between real dups and noise.
```

The default `potion-base-2M` keeps the running server at ~40 MB RSS (vs ~84 MB for `potion-base-8M`) — under the project's ~50 MB ceiling — while discriminating paraphrases just as well in practice.

---

## Storage And Containers

State lives in SQLite at `DB_PATH`:

- dev: a local path such as `./mergecop.db`
- prod: `/data/mergecop.db` (the default)

For containers, mount `/data` as a persistent volume. Otherwise per-PR review state, issue embeddings, ignore overrides, and source state are lost when the container is replaced.

The image bakes the `potion-base-2M` model into `/opt/model`, so the issue duplicate finder never reaches Hugging Face at runtime:

```sh
docker build -t mergecop .
docker run -d --name mergecop \
  -p 8080:8080 \
  -e GITHUB_APP_ID=123456 \
  -e GITHUB_WEBHOOK_SECRET=... \
  -e GITHUB_APP_PRIVATE_KEY_PATH=/secrets/app.pem \
  -e SERVICE_MAINTAINERS=user1,user2 \
  -v /etc/mergecop/app.pem:/secrets/app.pem:ro \
  -v mergecop-data:/data \
  mergecop
```

Put a TLS-terminating reverse proxy in front so GitHub can reach `https://YOUR_DOMAIN/webhook`:

---

## Runtime Logs

On startup the server loads config, opens the DB, optionally loads the embedding model, runs issue catch-up, and binds `0.0.0.0:8080`. Tune verbosity with `RUST_LOG`. Logs use a compact `[ LEVEL ] message` format with no timestamp or module target:

```text
[ INFO ] database at /data/mergecop.db
[ INFO ] MergeCop listening on 0.0.0.0:8080
[ WARN ] listing open PRs for owner/repo failed: ...
```

Routing at a glance:

```text
GitHub ──webhook──▶ /webhook (8080) ──▶ verify HMAC ──▶ route by event
                                                        ├─ pull_request*  ──▶ reconcile(PR)
                                                        └─ issues         ──▶ dup detect
```

`GET /healthz` returns `ok`; the Dockerfile defines a `HEALTHCHECK` against it (20 s start period, 30 s interval). Follow container logs with `docker logs -f mergecop`.

---

## Development

| Command | Purpose |
| --- | --- |
| `cargo run` | Run the webhook server locally (set `DB_PATH` to avoid needing a `/data` mount). |
| `cargo test` | Run the Rust test suite. |
| `cargo fmt` | Format the code. |
| `cargo clippy` | Lint. |
| `cargo build --release` | Build the optimized binary. |
| `task deploy` | Deploy via the global CI/CD pipeline. |

---

## Notes

- The bot never calls an LLM, embedding API, or external AI service; issue similarity uses a small local Model2Vec model.
- Every webhook is HMAC-verified against `GITHUB_WEBHOOK_SECRET` before any work is done.
- Authentication uses short-lived, repo-scoped installation tokens only — no personal access tokens.
- Each reconcile is idempotent: the desired state is recomputed from the current diff and review threads, so redelivered or out-of-order events are safe.
- The bot dismisses its own change-request review on handoff but never approves, so it can't satisfy branch protection on its own.
- `!mergecop` commands from non-maintainers are silently ignored.
- Memory stays at ~20 MB RSS for the PR reviewer alone; ~40 MB with the duplicate-issue finder enabled.
- The single binary is ~5 MB and the HTTP port is hardcoded to 8080.
