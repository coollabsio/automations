# Deploy MergeCop on Coolify

The deployment is a single container that:
- runs the webhook server on port **8080**,
- reads its GitHub App private key from a mounted file, and
- persists review state and the issue corpus in a `mergecop` volume at `/data`.

---


## Step 1 — Create the GitHub App

Follow **[GitHub App Setup](../README.md#github-app-setup)** in the project README to create the App, set its permissions and event subscriptions, and generate a private key. You'll come back to GitHub once in Step 5 to set the webhook URL.

From that step, keep these handy:

- the **App ID** (numeric),
- the **webhook secret** you chose, and
- the downloaded **private key** `.pem` file.

Copy the `.pem` onto the Coolify host (e.g. `/data/coolify/secrets/mergecop.pem`) and note its absolute path — Step 4 mounts it into the container.

---

## Step 2 — Create the Coolify resource

1. In your Coolify project: **+ New** → **Docker Compose Empty**.
2. Paste the contents of [`compose.yaml`](./compose.yaml) into the compose editor.
3. Save. Don't deploy yet — set the secrets and volume mount first (Steps 3–4).

---

## Step 3 — Set the domain

The compose exposes the service via the Coolify magic variable `SERVICE_URL_MERGECOP_8080`, so Coolify generates (or lets you set) a domain that
routes to container port 8080.

- Open the service's **Domains** (or **Configuration → Domains**) and confirm a domain is assigned, e.g. `https://mergecop.your-domain.com:8080`.
- This is the public base URL. GitHub will send webhooks to **`<domain>/webhook`** (used in Step 5).

---

## Step 4 — Mount the private key and set environment variables

**Private key volume.** In `compose.yaml`, edit the host side of the key mount to the path from Step 1:

```yaml
volumes:
  - '/data/coolify/secrets/mergecop.pem:/run/secrets/mergecop.pem:ro'
  - 'mergecop:/data'
```

The container reads the key from `/run/secrets/mergecop.pem` (the default `GITHUB_APP_PRIVATE_KEY_PATH`). The `mergecop:/data` named volume persists review state across redeploys — don't remove it.

**Environment variables.** Set these in Coolify's **Environment Variables** tab.

Only the first two are required; the rest have working defaults.

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `GITHUB_APP_ID` | **Yes** | — | Numeric GitHub App ID. |
| `GITHUB_WEBHOOK_SECRET` | **Yes** | — | Secret used to verify the `X-Hub-Signature-256` HMAC on every webhook. Must match the App's webhook secret. |
| `GITHUB_APP_PRIVATE_KEY_PATH` | No | `/run/secrets/mergecop.pem` | In-container path to the mounted private key. Change only if you alter the mount target. |
| `SERVICE_MAINTAINERS` | No | `ShadowArcanist` | Comma-separated GitHub usernames asked to review once a PR is clean. |
| `ALLOWED_TARGET_BRANCH` | No | `next` | The only branch contributors may target; other non-maintainer PRs are auto-closed. |
| `MAINTAINER_ASSOCIATIONS` | No | `OWNER,MEMBER` | GitHub `author_association` values treated as maintainers. Add `COLLABORATOR` to widen. |
| `PR_REVIEWER_ENABLED` | No | `true` | Master switch for the PR reviewer. |
| `PR_GATE_CHECK` | No | `pr-quality` | CI check that must finish before the bot reviews a freshly opened PR. Requires the App's **Checks: Read** permission. |
| `RUST_LOG` | No | `info` | Log verbosity. |


The duplicate-issue finder is **off** here. To enable it, add `ISSUE_DUP_FINDER_ENABLED=true` (the image bakes the embedding model into
`/opt/model`, so no model download happens at runtime). See the [Duplicate-Issue Finder](../README.md#duplicate-issue-finder) section for tuning.

---

## Step 5 — Deploy and connect the webhook

1. Click **Deploy** in Coolify and wait for the container to become healthy.
   MergeCop logs `[ INFO ] MergeCop listening on 0.0.0.0:8080` on success.
2. Back in the GitHub App settings, set the **Webhook URL** to
   `https://<your-domain>/webhook` (the domain from Step 3) and confirm the
   **Webhook secret** matches `GITHUB_WEBHOOK_SECRET`.
3. Install (or confirm the install of) the App on your target repositories.

---

## Verify

- **Health:** `curl https://<your-domain>/healthz` → `ok`.
- **Webhook delivery:** in the GitHub App's **Advanced → Recent Deliveries**, a ping should show a `2xx` response.
- **Logs:** Coolify's log viewer shows the compact `[ LEVEL ] message` format, e.g. `[ INFO ] database at /data/mergecop.db`.

Open a test service-template PR (one touching `templates/compose/*.yml`) against the allowed branch to see the reviewer respond.

---

## Troubleshooting

| Symptom | Likely cause |
| --- | --- |
| Deploy fails immediately | `GITHUB_APP_ID` or `GITHUB_WEBHOOK_SECRET` not set (the `:?` guard). |
| Startup error about the private key | Wrong host path in the volume mount, or the `.pem` isn't readable. Verify with `openssl rsa -in mergecop.pem -check -noout`. |
| GitHub deliveries return 401/`signature` errors | `GITHUB_WEBHOOK_SECRET` doesn't match the App's webhook secret. |
| Webhooks never arrive | Webhook URL isn't `<domain>/webhook` on github, or the domain doesn't route to the container. |
| Bot never pings reviewers on a clean PR | `SERVICE_MAINTAINERS` empty/wrong, or the only candidate is the PR author (never asked to review their own PR). |
