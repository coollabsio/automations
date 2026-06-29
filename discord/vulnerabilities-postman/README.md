# vulnerabilities Postman

A single-binary Rust Discord bot for collecting public vulnerability information, filtering it for relevance, posting review-ready Discord messages, and learning from server feedback locally.

<img src="/discord/vulnerabilities-postman/.github/assets/vulnerability-review.webp"/>

<img src="/discord/vulnerabilities-postman/.github/assets/vulnerability-notification.webp"/>

It does not call an LLM, embedding API, or external ML service. The only learning component is a small local model stored in SQLite.

---

## What It Does

- Polls CISA KEV, NVD, GitHub Security Advisories, and trusted incident RSS/Atom feeds.
- Normalizes advisories and incident reports into reviewable security events.
- Merges repeated sightings of the same CVE/GHSA/OSV/event so sources enrich one record.
- Uses deterministic gates first, then a local feature-hashed logistic model after enough feedback exists.
- Posts eligible items to an internal Discord review channel with Components v2 messages.
- Lets reviewers click `Belongs Here`, `Doesn't Belong Here`, or `Send to Advisories`.
- Reposts approved items to a public advisories channel without feedback buttons.
- Optionally pings a configured Discord role above public advisories-channel messages.
- Stores advisories, events, posts, feedback, source state, and model weights in SQLite.

---

## Quick Start

```sh
cp .env.example .env
```

Fill in the Discord values in `.env`, then run:

```sh
task dev
```

`task dev` uses `cargo watch` and restarts the bot when Rust source, Cargo files, or `.env` changes.

If `DISCORD_TOKEN` is not set, the binary runs a one-shot source ingestion pass and exits without connecting to Discord.

---

## Environment Variables

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `DISCORD_TOKEN` | Required for live Discord mode | unset | Bot token used for the Discord gateway and REST API. If missing, the app runs one source-ingestion pass and exits. |
| `DISCORD_GUILD_ID` | Required for slash command registration | unset | Guild/server ID where `/ping` and `/scan` are registered. If omitted, the bot can still connect, but slash commands are not registered. |
| `DISCORD_INTERNAL_REVIEW_CHANNEL_ID` | Required when `DISCORD_TOKEN` is set | unset | Channel that receives internal review messages with feedback buttons. |
| `DISCORD_ADVISORIES_CHANNEL_ID` | Required to use `Send to Advisories` | unset | Public advisories channel. Clicking `Send to Advisories` reposts the item here without feedback buttons. |
| `DISCORD_ADVISORIES_ROLE_ID` | Optional | unset | Role ID to ping above public advisories-channel messages. The payload allowlists only this role mention. |
| `NVD_API_KEY` | Optional | unset | NVD API key. Requests still work without it, but an API key can improve quota behavior. |
| `GITHUB_TOKEN` | Optional | unset | Bearer token for GitHub Security Advisory requests. Useful for quota headroom. |
| `ENVIRONMENT` | Optional | `dev` | `dev` stores SQLite at `./vulnbot.sqlite3`; `prod` stores SQLite at `/data/vulnbot.sqlite3`. |
| `LOG_LEVEL` | Optional | `info` | Tracing log level, for example `info`, `debug`, or `warn`. |

Example:

```sh
DISCORD_TOKEN=...
DISCORD_GUILD_ID=...
DISCORD_INTERNAL_REVIEW_CHANNEL_ID=...
DISCORD_ADVISORIES_CHANNEL_ID=...
DISCORD_ADVISORIES_ROLE_ID=...
NVD_API_KEY=
GITHUB_TOKEN=
ENVIRONMENT=dev
LOG_LEVEL=error
```

---

## Discord Flow

Internal review messages are posted to `DISCORD_INTERNAL_REVIEW_CHANNEL_ID`. They include:

- a readable title and compact vulnerability/incident summary
- affected and patched versions, when known
- source links
- `Belongs Here` and `Doesn't Belong Here` feedback buttons
- `Send to Advisories`

When a reviewer clicks `Send to Advisories`, the bot reposts the item to `DISCORD_ADVISORIES_CHANNEL_ID` without feedback buttons. If `DISCORD_ADVISORIES_ROLE_ID` is set, the public post includes `<@&ROLE_ID>` above the Components v2 container. Because Discord Components v2 does not use normal top-level message content, the ping is emitted as a top-level Text Display component outside the message container.

Internal review message accent colors show feedback state:

- blue: pending or tied feedback
- green: more `Belongs Here` clicks
- red: more `Doesn't Belong Here` clicks

Public advisories-channel messages keep severity/impact colors.

---

## Slash Commands

- `/ping` shows Discord API latency and bot uptime.
- `/scan` runs an immediate source scan and posts currently eligible items to internal review.

`/scan` is deferred so Discord does not time out while sources are fetched. The response reports scanned source items, how many were posted to internal review, and how many eligible items remain for later scans.

---

## Source Windows

- Startup scan: full CISA KEV feed, NVD CVEs modified in the last 24 hours, recent GitHub Security Advisories, and trusted incident feeds.
- Scheduled scan: every 60 minutes, using the full CISA KEV feed, NVD CVEs modified in the last 2 hours, recent GitHub Security Advisories, and trusted incident feeds.
- Manual `/scan`: uses the same 2-hour NVD window as the scheduled scan.
- Trusted incident feeds: only entries published/updated in the last 2 days are accepted.

Each posting pass is capped at 5 internal-review messages, with a 5-second delay between messages except after the final message.

---

## Relevance Policy

Editable relevance policy lives in [config/relevance-policy.json](config/relevance-policy.json). The binary reads that file at startup when it exists, and falls back to the embedded default if it does not.

The policy controls:

- self-hosted and infrastructure interest terms used by rule scoring
- coding/framework watchlist terms
- major-surface terms required for very popular known-exploited or supply-chain items
- positive and negative scoring keywords
- trusted incident feeds

Default focus is self-hosted applications and infrastructure such as Confluence, GitLab, NGINX, Apache, WordPress, Kubernetes, Docker, Grafana, Keycloak, MinIO, databases, and network/security appliances. Broad client/browser vulnerabilities are capped below the review threshold unless they match this focus.

Normal high-impact vulnerabilities usually need corroboration from at least two distinct source domains before they appear in internal review. Single-source exceptions are limited to known-exploited major-surface vulnerabilities and trusted major-surface supply-chain incident reports.

---

## Local ML And Feedback

The bot uses rules before ML. The local ML model only helps ranking after enough feedback exists.

The model is a feature-hashed logistic regression:

- Features come from title, summary, description, source, severity, CVSS bucket, vendor/product/package fields, event lane, impact, and evidence trust.
- Feedback buttons write labels to SQLite.
- Each click immediately updates model weights.
- Weights are stored in SQLite table `model_blobs` under key `model:v1:weights`.
- Feedback history is stored in `feedback`, `feedback_events`, and event activity tables.

The model learns what this Discord server considers relevant. It does not learn whether a vulnerability is real, severe, or exploitable.

---

## Storage And Containers

`ENVIRONMENT` controls the database location:

- `dev`: `./vulnbot.sqlite3`
- `prod`: `/data/vulnbot.sqlite3`

For containers, mount `/data` as a persistent volume. Otherwise feedback labels, model weights, posted-message history, source state, and advisory/event tokens are lost when the container is replaced.

If you customize `config/relevance-policy.json` in a container, mount that file into the container working directory too:

```sh
docker run \
  -v /srv/vulnbot/data:/data \
  -v /srv/vulnbot/relevance-policy.json:/app/config/relevance-policy.json:ro \
  -e ENVIRONMENT=prod \
  -w /app \
  vulnerabilities-postman
```

---

## Runtime Logs

Logs use phase labels so normal idle behavior is easy to recognize:

```text
[ STARTUP ] Starting Discord vulnerability bot
[ DISCORD ] Gateway ready; startup scan queued
[ SOURCES ] Polling NVD
[ INFO ] Nothing eligible to post to Discord; idling until next scheduled scan or interaction.
```

`eligible_to_post=0` is not an error. It means the bot scanned sources and found nothing that passed the relevance gates.

---

## Development

Useful tasks:

| Command | Purpose |
| --- | --- |
| `task dev` | Run locally with `cargo watch`. |
| `task test` | Run the Rust test suite. |
| `task fmt` | Check Rust formatting. |
| `task clippy` | Run clippy with warnings denied. |
| `task build` | Build the binary. |
| `task check` | Run format, tests, clippy, and build. |

For a codebase map and contributor guide, see [docs/architecture.md](docs/architecture.md).

---

## Notes

- The bot never calls an LLM, embedding model, or external AI service.
- Discord messages use Components v2 payloads.
- Public role pings are only enabled when `DISCORD_ADVISORIES_ROLE_ID` is set.
- `allowed_mentions` disables broad parsing and only allowlists the configured advisories role on public advisories-channel posts.
- Advisory text is cleaned, capped, and protected from obvious mass mentions.
- Raw CPE strings are converted into readable product names where possible.
- Affected/patched version numbers render as inline code.
- Source fetching requires HTTPS and allowlisted hostnames.
- Source response bodies are capped to avoid large accidental downloads.
- NVD polling is bounded and does not load the full CVE database into memory.
