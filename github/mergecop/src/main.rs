mod backfill;
mod catchup;
mod checks;
mod config;
mod db;
mod dup;
mod embed;
mod diff;
mod github;
mod webhook;

use axum::Router;
use axum::routing::{get, post};
use std::sync::Arc;

use config::Config;
use dup::DupEngine;
use webhook::AppState;

use tracing::{Event, Subscriber};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

/// Minimal log format: `[ LEVEL ] message`, no timestamp or module target.
struct BracketFormat;

impl<S, N> FormatEvent<S, N> for BracketFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> std::fmt::Result {
        write!(writer, "[ {} ] ", event.metadata().level())?;
        ctx.field_format().format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

/// Port the HTTP server binds to.
const PORT: u16 = 8080;

/// Default SQLite path for per-PR review state + the issue-embedding corpus.
/// Lives on the container's `/data` volume so it survives restarts/redeploys.
/// Override with `DB_PATH` (e.g. for local runs without a `/data` mount).
const DEFAULT_DB_PATH: &str = "/data/mergecop.db";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .event_format(BracketFormat)
        .init();

    let config = Config::from_env()?;
    let db_path =
        std::env::var("DB_PATH").unwrap_or_else(|_| DEFAULT_DB_PATH.to_string());

    // CLI subcommands (run and exit).
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("backfill") => return backfill::backfill(&config, &db_path).await,
        Some("dup-test") => {
            let repo = args.get(2).map(String::as_str).unwrap_or("");
            let query = args.get(3..).map(|a| a.join(" ")).unwrap_or_default();
            if repo.is_empty() || query.trim().is_empty() {
                anyhow::bail!("usage: mergecop dup-test <owner/repo> <query text>");
            }
            return backfill::dup_test(&config, &db_path, repo, &query).await;
        }
        Some("check-existing-prs") => {
            return webhook::check_existing_prs(&config, &db_path).await;
        }
        Some(other) => anyhow::bail!(
            "unknown subcommand {other:?} (expected: backfill | dup-test | check-existing-prs)"
        ),
        None => {} // fall through to the server
    }

    // Persist per-PR review state and issue vectors across deliveries/restarts.
    let db = db::Db::open(&db_path)?;
    tracing::info!("database at {db_path}");

    // Load the embedding model once (memory-mapped). Best-effort: if it fails,
    // run the PR-review features without duplicate detection rather than crash.
    let dup = match &config.dup {
        None => {
            tracing::info!("duplicate-issue finder disabled (ISSUE_DUP_FINDER_ENABLED unset)");
            None
        }
        Some(cfg) => match DupEngine::new(cfg.clone()) {
            Ok(engine) => {
                tracing::info!(
                    "duplicate-issue finder enabled (corpus: each repo's own issues, threshold {:.2})",
                    cfg.threshold
                );
                Some(Arc::new(engine))
            }
            Err(e) => {
                tracing::error!("failed to load embedding model — dup finder OFF: {e:#}");
                None
            }
        },
    };
    if !config.pr_reviewer_enabled {
        tracing::info!("PR reviewer disabled (PR_REVIEWER_ENABLED=false)");
    }

    let startup: Arc<str> = Arc::from(
        chrono::Utc::now()
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
            .as_str(),
    );

    let state = AppState {
        config: Arc::new(config),
        db: Arc::new(db),
        dup,
        startup,
    };

    // Catch up on issues opened during downtime, in the background.
    if state.dup.is_some() {
        let catchup_state = state.clone();
        tokio::spawn(async move { catchup::run(catchup_state).await });
    }

    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/webhook", post(webhook::handle))
        .with_state(state);

    let addr = format!("0.0.0.0:{PORT}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("MergeCop listening on {addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
