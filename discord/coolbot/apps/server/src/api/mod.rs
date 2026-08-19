mod access;
mod auth;
mod automation;
mod commands;
mod contributors;
mod database;
mod developer_reviews;
mod discord;
mod honeypot;
mod knowledge_base;
mod logs;
mod members;
mod modmail;
mod overview;
mod paging;
mod posts;
mod proxy;
mod realtime;
mod self_roles;
mod sensitive_scanner;
mod settings;
mod stats;
mod verification;
mod workflows;

use std::sync::Arc;

use anyhow::{Context, Result};
use axum::{
    Router, middleware,
    routing::{get, post},
};
use tower_http::services::{ServeDir, ServeFile};
use tracing::info;

use crate::bot::State;

pub async fn serve(state: Arc<State>) -> Result<()> {
    let trusted_proxy_hops = state.trusted_proxy_hops;
    let protected = Router::new()
        .route("/api/access", get(access::snapshot))
        .route(
            "/api/access/sessions/{id}/revoke",
            post(access::revoke_session),
        )
        .route(
            "/api/access/users/{id}/revoke-sessions",
            post(access::revoke_user_sessions),
        )
        .route("/api/stats", get(stats::snapshot))
        .route("/api/overview", get(overview::snapshot))
        .route("/api/messages", get(automation::messages))
        .route("/api/messages/rules", post(automation::create_message))
        .route(
            "/api/messages/rules/{id}",
            post(automation::update_message).delete(automation::delete_message),
        )
        .route("/api/moderation", get(automation::moderation))
        .route("/api/moderation/rules", post(automation::create_moderation))
        .route(
            "/api/moderation/rules/{id}",
            post(automation::update_moderation).delete(automation::delete_moderation),
        )
        .route("/api/workflows/{kind}", get(workflows::list))
        .route(
            "/api/workflows/scheduled/{id}/cancel",
            post(workflows::cancel_closure),
        )
        .route("/api/sensitive-scanner", get(sensitive_scanner::snapshot))
        .route("/api/self-roles", get(self_roles::snapshot))
        .route("/api/verification", get(verification::snapshot))
        .route("/api/commands", get(commands::list))
        .route("/api/contributors", get(contributors::snapshot))
        .route("/api/contributors/sync", post(contributors::sync))
        .route("/api/developer-reviews", get(developer_reviews::list))
        .route("/api/members", get(members::snapshot))
        .route("/api/modmail", get(modmail::snapshot))
        .route("/api/modmail/tickets/{id}/close", post(modmail::close))
        .route(
            "/api/modmail/blacklist/{id}/remove",
            post(modmail::unblacklist),
        )
        .route("/api/modmail/blacklist", post(modmail::blacklist))
        .route("/api/logs", get(logs::list))
        .route("/api/honeypot", get(honeypot::snapshot))
        .route("/api/honeypot/events", get(honeypot::events))
        .route("/api/knowledge-base/entries", get(knowledge_base::entries))
        .route("/api/knowledge-base/history", get(knowledge_base::history))
        .route(
            "/api/knowledge-base/configuration",
            get(knowledge_base::configuration),
        )
        .route("/api/knowledge-base/sync", post(knowledge_base::sync))
        .route("/api/paging/pages", get(paging::pages))
        .route("/api/paging/configuration", get(paging::configuration))
        .route("/api/posts", get(posts::list))
        .route("/api/posts/{id}", get(posts::detail))
        .route("/api/posts/{id}/actions", post(posts::action))
        .route(
            "/api/posts/{id}/developer-review-users",
            get(posts::review_members),
        )
        .route("/api/settings", get(settings::snapshot))
        .route("/api/discord/intents", get(discord::intents))
        .route("/api/database", get(database::snapshot))
        .route("/api/database/integrity", post(database::integrity))
        .route(
            "/api/database/cleanup",
            get(database::cleanup_status).post(database::run_cleanup),
        )
        .route("/api/realtime", get(realtime::upgrade))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            auth::require_auth,
        ));
    let dashboard =
        ServeDir::new("public/dashboard").fallback(ServeFile::new("public/dashboard/index.html"));
    let website = ServeDir::new("public/site").fallback(ServeFile::new("public/site/_shell.html"));
    let app = Router::new()
        .route(
            "/health",
            get(|| async { axum::http::StatusCode::NO_CONTENT }),
        )
        .merge(auth::routes())
        .merge(protected)
        .nest_service("/dashboard", dashboard)
        .fallback_service(website)
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            proxy::resolve_client_ip,
        ))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .context("failed to bind Coolbot HTTP server to 0.0.0.0:3000")?;
    info!(
        address = "0.0.0.0:3000",
        trusted_proxy_hops, "Coolbot HTTP server listening"
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .context("dashboard API server failed")
}
