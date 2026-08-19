use std::{fs::File, io::Read as _, sync::Arc};

use anyhow::{Context as _, Result, bail};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, Method, Request, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serenity::all::UserId;
use sha2::{Digest as _, Sha256};

use crate::{bot::State as BotState, database::dashboard_auth};

const DEV_SESSION_COOKIE: &str = "coolbot_session";
const PROD_SESSION_COOKIE: &str = "__Host-coolbot_session";
const OAUTH_STATE_COOKIE: &str = "coolbot_oauth_state";
const OAUTH_STATE_SECONDS: i64 = 600;
const AUTH_RECHECK_SECONDS: i64 = 300;

pub fn routes() -> Router<Arc<BotState>> {
    Router::new()
        .route("/api/auth/login", get(login))
        .route("/api/auth/callback", get(callback))
        .route("/api/auth/session", get(current_session))
        .route("/api/auth/logout", post(logout))
}

pub async fn require_auth(
    State(state): State<Arc<BotState>>,
    request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    if !state.config.dashboard_auth.enabled {
        return next.run(request).await;
    }
    if !valid_origin(&state, request.method(), request.headers()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match authenticate(&state, request.headers()).await {
        Ok(Some(_)) => next.run(request).await,
        Ok(None) => StatusCode::UNAUTHORIZED.into_response(),
        Err(error) => {
            tracing::error!(%error, "Dashboard session validation failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionResponse {
    enabled: bool,
    authenticated: bool,
    user: Option<SessionUser>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionUser {
    id: String,
    display_name: String,
    avatar_url: Option<String>,
}

async fn current_session(State(state): State<Arc<BotState>>, headers: HeaderMap) -> Response {
    if !state.config.dashboard_auth.enabled {
        return Json(SessionResponse {
            enabled: false,
            authenticated: true,
            user: None,
        })
        .into_response();
    }
    match authenticate(&state, &headers).await {
        Ok(session) => Json(SessionResponse {
            enabled: true,
            authenticated: session.is_some(),
            user: session,
        })
        .into_response(),
        Err(error) => {
            tracing::error!(%error, "Dashboard session lookup failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn login(State(state): State<Arc<BotState>>) -> Response {
    match begin_login(&state).await {
        Ok((url, oauth_state)) => {
            let mut response = Redirect::temporary(url.as_str()).into_response();
            append_cookie(
                &mut response,
                &cookie(
                    OAUTH_STATE_COOKIE,
                    &oauth_state,
                    OAUTH_STATE_SECONDS,
                    &state,
                ),
            );
            response
        }
        Err(error) => {
            tracing::error!(%error, "Discord OAuth login could not start");
            Redirect::temporary("/dashboard/?auth_error=configuration").into_response()
        }
    }
}

async fn begin_login(state: &BotState) -> Result<(reqwest::Url, String)> {
    if !state.config.dashboard_auth.enabled {
        bail!("dashboard authentication is disabled");
    }
    let client_id = required_secret(state.dashboard_auth.client_id.as_deref(), "OAuth client ID")?;
    let redirect_uri = state
        .config
        .dashboard_auth
        .redirect_uri
        .as_deref()
        .context("dashboard OAuth redirect URI is missing")?;
    let oauth_state = random_token()?;
    let verifier = random_token()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    dashboard_auth::save_oauth_state(
        &state.database,
        &hash_value(&oauth_state),
        &verifier,
        unix_seconds() + OAUTH_STATE_SECONDS,
    )
    .await?;
    let mut url = reqwest::Url::parse("https://discord.com/oauth2/authorize")?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "identify")
        .append_pair("state", &oauth_state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    Ok((url, oauth_state))
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

async fn callback(
    State(state): State<Arc<BotState>>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    let result = complete_login(&state, &headers, query).await;
    let mut response = match result {
        Ok(token) => {
            let mut response = Redirect::to("/dashboard/").into_response();
            append_cookie(
                &mut response,
                &cookie(
                    session_cookie_name(&state),
                    &token,
                    state.config.dashboard_auth.max_days as i64 * 86_400,
                    &state,
                ),
            );
            response
        }
        Err(error) => {
            tracing::warn!(%error, "Discord dashboard login rejected");
            Redirect::to("/dashboard/?auth_error=denied").into_response()
        }
    };
    append_cookie(&mut response, &clear_cookie(OAUTH_STATE_COOKIE, &state));
    response
}

async fn complete_login(
    state: &BotState,
    headers: &HeaderMap,
    query: CallbackQuery,
) -> Result<String> {
    if query.error.is_some() {
        bail!("Discord authorization was cancelled");
    }
    let code = query
        .code
        .context("Discord callback did not include a code")?;
    let callback_state = query
        .state
        .context("Discord callback did not include state")?;
    let cookie_state =
        cookie_value(headers, OAUTH_STATE_COOKIE).context("OAuth state cookie is missing")?;
    if hash_value(&callback_state) != hash_value(&cookie_state) {
        bail!("OAuth state did not match the browser session");
    }
    let verifier =
        dashboard_auth::consume_oauth_state(&state.database, &hash_value(&callback_state))
            .await?
            .context("OAuth state is invalid, expired, or already used")?;
    let redirect_uri = state
        .config
        .dashboard_auth
        .redirect_uri
        .as_deref()
        .context("OAuth redirect URI is missing")?;
    let client_id = required_secret(state.dashboard_auth.client_id.as_deref(), "OAuth client ID")?;
    let client_secret = required_secret(
        state.dashboard_auth.client_secret.as_deref(),
        "OAuth client secret",
    )?;
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let token = client
        .post("https://discord.com/api/v10/oauth2/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json::<DiscordToken>()
        .await?;
    let user = client
        .get("https://discord.com/api/v10/users/@me")
        .bearer_auth(&token.access_token)
        .send()
        .await?
        .error_for_status()?
        .json::<DiscordUser>()
        .await?;
    let user_id = user
        .id
        .parse::<u64>()
        .context("Discord returned an invalid user ID")?;
    ensure_authorized(state, UserId::new(user_id)).await?;
    let display_name = user.global_name.as_deref().unwrap_or(&user.username);
    let avatar_url = user.avatar.as_ref().map(|avatar| {
        format!(
            "https://cdn.discordapp.com/avatars/{}/{avatar}.webp?size=128",
            user.id
        )
    });
    let session_token = random_token()?;
    let session_secret = required_secret(
        state.dashboard_auth.session_secret.as_deref(),
        "session secret",
    )?;
    dashboard_auth::create_session(
        &state.database,
        &hash_session(&session_token, session_secret),
        &user.id,
        display_name,
        avatar_url.as_deref(),
        unix_seconds() + state.config.dashboard_auth.max_days as i64 * 86_400,
    )
    .await?;
    state.notify_access_update();
    Ok(session_token)
}

#[derive(Deserialize)]
struct DiscordToken {
    access_token: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

async fn logout(State(state): State<Arc<BotState>>, headers: HeaderMap) -> Response {
    if state.config.dashboard_auth.enabled && !valid_origin(&state, &Method::POST, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let (Some(token), Some(secret)) = (
        cookie_value(&headers, session_cookie_name(&state)),
        state.dashboard_auth.session_secret.as_deref(),
    ) {
        let _ =
            dashboard_auth::delete_session(&state.database, &hash_session(&token, secret)).await;
        state.notify_access_update();
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    append_cookie(
        &mut response,
        &clear_cookie(session_cookie_name(&state), &state),
    );
    response
}

async fn authenticate(state: &BotState, headers: &HeaderMap) -> Result<Option<SessionUser>> {
    let Some(token) = cookie_value(headers, session_cookie_name(state)) else {
        return Ok(None);
    };
    if token.len() > 128 {
        return Ok(None);
    }
    let secret = required_secret(
        state.dashboard_auth.session_secret.as_deref(),
        "session secret",
    )?;
    let token_hash = hash_session(&token, secret);
    let Some(session) = dashboard_auth::session(
        &state.database,
        &token_hash,
        state.config.dashboard_auth.idle_hours as i64 * 3_600,
    )
    .await?
    else {
        return Ok(None);
    };
    if session.auth_checked_at <= unix_seconds() - AUTH_RECHECK_SECONDS {
        let user_id = session
            .user_id
            .parse::<u64>()
            .context("session user ID is invalid")?;
        if ensure_authorized(state, UserId::new(user_id))
            .await
            .is_err()
        {
            dashboard_auth::delete_session(&state.database, &token_hash).await?;
            return Ok(None);
        }
        dashboard_auth::mark_authorized(&state.database, &token_hash).await?;
    }
    Ok(Some(SessionUser {
        id: session.user_id,
        display_name: session.display_name,
        avatar_url: session.avatar_url,
    }))
}

async fn ensure_authorized(state: &BotState, user_id: UserId) -> Result<()> {
    if !state
        .config
        .dashboard_auth
        .allowed_user_ids()?
        .contains(&user_id)
    {
        bail!("Discord user is not allowed to access the dashboard");
    }
    let member = state
        .guild_id
        .member(&state.dashboard_context()?.http, user_id)
        .await
        .context("authenticated Discord user is not a member of the configured guild")?;
    if member.user.bot {
        bail!("Discord bot accounts cannot use the dashboard");
    }
    Ok(())
}

fn valid_origin(state: &BotState, method: &Method, headers: &HeaderMap) -> bool {
    let websocket = headers
        .get(header::UPGRADE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
    if method == Method::GET && !websocket {
        return true;
    }
    let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    expected_origin(state).is_some_and(|expected| origin == expected)
}

fn expected_origin(state: &BotState) -> Option<String> {
    let url = reqwest::Url::parse(state.config.dashboard_auth.redirect_uri.as_deref()?).ok()?;
    Some(format!(
        "{}://{}{}",
        url.scheme(),
        url.host_str()?,
        url.port()
            .map(|port| format!(":{port}"))
            .unwrap_or_default()
    ))
}

fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    File::open("/dev/urandom")
        .context("failed to open the operating system random source")?
        .read_exact(&mut bytes)
        .context("failed to read secure random bytes")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn hash_value(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn hash_session(token: &str, secret: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(secret.as_bytes());
    digest.update([0]);
    digest.update(token.as_bytes());
    format!("{:x}", digest.finalize())
}

pub(super) fn current_session_hash(state: &BotState, headers: &HeaderMap) -> Option<String> {
    let token = cookie_value(headers, session_cookie_name(state))?;
    let secret = state.dashboard_auth.session_secret.as_deref()?;
    Some(hash_session(&token, secret))
}

fn required_secret<'a>(value: Option<&'a str>, name: &str) -> Result<&'a str> {
    value.with_context(|| format!("dashboard {name} is not configured"))
}

fn session_cookie_name(state: &BotState) -> &'static str {
    if state.environment == crate::config::Environment::Production {
        PROD_SESSION_COOKIE
    } else {
        DEV_SESSION_COOKIE
    }
}

fn cookie(name: &str, value: &str, max_age: i64, state: &BotState) -> String {
    let secure = if state.environment == crate::config::Environment::Production {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}")
}

fn clear_cookie(name: &str, state: &BotState) -> String {
    cookie(name, "", 0, state)
}

fn append_cookie(response: &mut Response, value: &str) {
    if let Ok(value) = value.parse() {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then(|| value.to_owned()))
}

fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
