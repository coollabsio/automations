use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use reqwest::header::AUTHORIZATION;
use serde_json::{Value, json};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::{
    config::Config,
    db::Database,
    discord::auth::discord_bot_authorization,
    discord::commands::ScanCommandReport,
    event::SourceTrust,
    event::event_source_links,
    ingest::{ingest_advisory_with_exploration, ingest_event_evidence_with_exploration},
    scoring::model::Model,
    sources::{
        cisa_kev, github_advisories,
        http::SourceHttpClient,
        nvd,
        rss::{IncidentFeed, parse_incident_feed},
    },
    util::now_unix,
};

#[derive(Debug, Clone, Copy)]
enum PollWindow {
    Startup,
    Scheduled,
}

#[derive(Debug, Default)]
struct GatewayRuntimeState {
    startup_poll_completed: bool,
    slash_commands_registered: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct PostReadySummary {
    selected_for_posting: usize,
    posted_to_internal_review: usize,
    remaining_eligible: usize,
}

pub async fn run(config: Config, database: Database) -> anyhow::Result<()> {
    tracing::info!(
        environment = config.environment.as_str(),
        database_path = %config.database_path.display(),
        poll_interval_minutes = config.polling.nvd_minutes,
        "{}",
        operator_log_message("startup", "Starting Discord vulnerability bot")
    );
    let token = match &config.discord_token {
        Some(token) => token.clone(),
        None => {
            tracing::warn!(
                "{}",
                operator_log_message(
                    "startup",
                    "DISCORD_TOKEN is not set; running one-shot ingestion only"
                )
            );
            poll_once(&config, &database, PollWindow::Startup).await?;
            return Ok(());
        }
    };
    config.internal_review_channel_id.clone().ok_or_else(|| {
        anyhow::anyhow!("DISCORD_INTERNAL_REVIEW_CHANNEL_ID is required when DISCORD_TOKEN is set")
    })?;
    let poster = crate::discord::poster::DiscordPoster::new(token.clone());
    let mut model = load_model(&database, &config)?;
    let started_at = Instant::now();
    let mut reconnect_attempt = 0;
    let mut runtime_state = GatewayRuntimeState::default();
    loop {
        tracing::info!(
            "{}",
            operator_log_message("discord", "Opening Discord gateway session")
        );
        match run_gateway_session(
            &token,
            &config,
            &database,
            &poster,
            &mut model,
            started_at,
            &mut runtime_state,
        )
        .await
        {
            Ok(()) => reconnect_attempt = 0,
            Err(err) => {
                let delay = gateway_reconnect_delay_seconds(reconnect_attempt);
                reconnect_attempt += 1;
                tracing::warn!(
                    error = %err,
                    delay_seconds = delay,
                    "{}",
                    operator_log_message("discord", "Gateway session ended; reconnecting")
                );
                tokio::time::sleep(Duration::from_secs(delay)).await;
            }
        }
    }
}

async fn run_gateway_session(
    token: &str,
    config: &Config,
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    model: &mut Model,
    started_at: Instant,
    runtime_state: &mut GatewayRuntimeState,
) -> anyhow::Result<()> {
    let gateway_url = discord_gateway_url(token).await?;
    let interval_duration = Duration::from_secs(config.polling.nvd_minutes * 60);
    let mut poll_interval = tokio::time::interval_at(
        tokio::time::Instant::now() + interval_duration,
        interval_duration,
    );
    let connect_url = discord_gateway_connect_url(&gateway_url)?;
    tracing::info!(
        gateway_url = %connect_url,
        "{}",
        operator_log_message("discord", "Connecting to Discord gateway")
    );
    let (mut ws, _) = connect_async(&connect_url)
        .await
        .map_err(|err| anyhow::anyhow!("Discord gateway websocket connect failed: {err}"))?;
    let hello = match ws.next().await {
        Some(Ok(Message::Text(text))) => serde_json::from_str::<Value>(&text)?,
        Some(Ok(other)) => anyhow::bail!("unexpected Discord hello frame: {other:?}"),
        Some(Err(err)) => return Err(err.into()),
        None => anyhow::bail!("Discord gateway closed before hello"),
    };
    let heartbeat_ms = hello["d"]["heartbeat_interval"].as_u64().unwrap_or(45_000);
    tracing::info!(
        heartbeat_ms,
        "{}",
        operator_log_message("discord", "Gateway connected; heartbeat configured")
    );
    ws.send(Message::Text(
        discord_identify_payload(token).to_string().into(),
    ))
    .await?;
    let mut heartbeat = tokio::time::interval(Duration::from_millis(heartbeat_ms));
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                ws.send(Message::Text(json!({"op": 1, "d": Value::Null}).to_string().into())).await?;
            }
            _ = poll_interval.tick() => {
                tracing::info!(
                    "{}",
                    operator_log_message("scheduled", "Scheduled scan queued")
                );
                spawn_poll_cycle(config.clone(), database.clone(), poster.clone(), PollWindow::Scheduled);
            }
            frame = ws.next() => {
                let Some(frame) = frame else { anyhow::bail!("Discord gateway closed"); };
                match frame? {
                    Message::Text(text) => {
                        let is_ready = serde_json::from_str::<Value>(&text)
                            .ok()
                            .and_then(|value| value["t"].as_str().map(str::to_string))
                            .as_deref() == Some("READY");
                        if let Err(err) = handle_gateway_payload(
                            database,
                            poster,
                            config,
                            model,
                            started_at,
                            &mut runtime_state.slash_commands_registered,
                            &text,
                        ).await {
                            tracing::warn!(error = %err, "Discord gateway payload handling failed");
                        }
                        if is_ready && !runtime_state.startup_poll_completed {
                            runtime_state.startup_poll_completed = true;
                            tracing::info!(
                                "{}",
                                operator_log_message("discord", "Gateway ready; startup scan queued")
                            );
                            spawn_poll_cycle(config.clone(), database.clone(), poster.clone(), PollWindow::Startup);
                        }
                    }
                    Message::Close(close) => anyhow::bail!("Discord gateway closed: {close:?}"),
                    _ => {}
                }
            }
        }
    }
}

fn spawn_poll_cycle(
    config: Config,
    database: Database,
    poster: crate::discord::poster::DiscordPoster,
    window: PollWindow,
) {
    tokio::spawn(async move {
        let label = poll_window_label(window);
        let phase = label;
        tracing::info!(
            poll_window = label,
            "{}",
            operator_log_message(phase, "Poll cycle started")
        );
        match poll_once(&config, &database, window).await {
            Ok(stored) => {
                let post_summary = match post_ready_advisories(&database, &poster, &config).await {
                    Ok(summary) => summary,
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            poll_window = label,
                            "{}",
                            operator_log_message("discord", "Advisory post failed")
                        );
                        PostReadySummary::default()
                    }
                };
                tracing::info!(
                    stored,
                    eligible_to_post = post_summary.selected_for_posting,
                    posted_to_internal_review = post_summary.posted_to_internal_review,
                    remaining_eligible = post_summary.remaining_eligible,
                    poll_window = label,
                    "{}",
                    operator_log_message(phase, "Poll cycle completed")
                );
                if post_summary.selected_for_posting == 0 {
                    tracing::info!(
                        poll_window = label,
                        "{}",
                        discord_idle_log_message(config.polling.nvd_minutes)
                    );
                }
            }
            Err(err) => tracing::warn!(
                error = %err,
                poll_window = label,
                "{}",
                operator_log_message(phase, "Poll cycle failed")
            ),
        }
    });
}

fn poll_window_label(window: PollWindow) -> &'static str {
    match window {
        PollWindow::Startup => "startup",
        PollWindow::Scheduled => "scheduled",
    }
}

pub fn operator_log_message(phase: &str, message: &str) -> String {
    let phase = phase.trim().replace('_', " ").to_ascii_uppercase();
    format!("[ {phase} ] {}", message.trim())
}

pub fn discord_idle_log_message(next_poll_minutes: u64) -> String {
    let unit = if next_poll_minutes == 1 {
        "minute"
    } else {
        "minutes"
    };
    operator_log_message(
        "info",
        &format!(
            "Nothing eligible to post to Discord; idling until next scheduled scan or interaction. Next scheduled scan in {next_poll_minutes} {unit}."
        ),
    )
}

pub fn discord_identify_payload(token: &str) -> Value {
    json!({
        "op": 2,
        "d": {
            "token": token,
            "intents": 0,
            "properties": {
                "os": std::env::consts::OS,
                "browser": "vulnerabilities-postman",
                "device": "vulnerabilities-postman"
            },
            "presence": {
                "status": "online",
                "afk": false,
                "activities": []
            }
        }
    })
}

pub fn discord_gateway_connect_url(gateway_url: &str) -> anyhow::Result<String> {
    let mut url = url::Url::parse(gateway_url)?;
    if url.path().is_empty() {
        url.set_path("/");
    }
    url.query_pairs_mut()
        .clear()
        .append_pair("v", "10")
        .append_pair("encoding", "json");
    Ok(url.to_string())
}

pub fn gateway_reconnect_delay_seconds(attempt: u32) -> u64 {
    5_u64.saturating_mul(2_u64.saturating_pow(attempt)).min(300)
}

async fn post_ready_advisories(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    config: &Config,
) -> anyhow::Result<PostReadySummary> {
    let Some(internal_review_channel) = config.internal_review_channel_id.as_deref() else {
        return Ok(PostReadySummary::default());
    };
    let internal_review_events = database.security_events_ready_to_post(
        "main",
        config.scoring.review_post_threshold,
        None,
        ready_advisory_post_limit(),
    )?;
    let selected_for_posting = internal_review_events.len();
    if !internal_review_events.is_empty() {
        tracing::info!(
            eligible_to_post = selected_for_posting,
            channel_id = internal_review_channel,
            "{}",
            operator_log_message(
                "discord",
                "Posting eligible security events to internal review"
            )
        );
    }
    let posted_to_internal_review = post_grouped_events(
        database,
        poster,
        internal_review_channel,
        &internal_review_events,
        "main",
    )
    .await;
    let remaining_eligible = database.security_events_ready_to_post_count(
        "main",
        config.scoring.review_post_threshold,
        None,
    )?;
    Ok(PostReadySummary {
        selected_for_posting,
        posted_to_internal_review,
        remaining_eligible,
    })
}

async fn post_grouped_events(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    channel_id: &str,
    events: &[crate::event::SecurityEvent],
    post_kind: &str,
) -> usize {
    let mut posted = 0;
    for (index, event) in events.iter().enumerate() {
        if let Err(err) = poster
            .post_security_event(database, channel_id, event, post_kind)
            .await
        {
            tracing::warn!(
                event_id = %event.event_id,
                post_kind,
                error = %err,
                "security event post failed"
            );
        } else {
            posted += 1;
        }
        let delay = post_delay_seconds_after(index, events.len());
        if delay > 0 {
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
    }
    posted
}

pub fn post_delay_seconds_after(index: usize, total: usize) -> u64 {
    if index + 1 < total { 5 } else { 0 }
}

pub fn ready_advisory_post_limit() -> usize {
    5
}

async fn poll_once(
    config: &Config,
    database: &Database,
    window: PollWindow,
) -> anyhow::Result<usize> {
    tracing::info!(
        poll_window = poll_window_label(window),
        "{}",
        operator_log_message("sources", "Fetching vulnerability sources")
    );
    let mut allowed_hosts = vec![
        "www.cisa.gov".to_string(),
        "services.nvd.nist.gov".to_string(),
        "api.github.com".to_string(),
    ];
    for feed in &config.incident_feeds {
        if let Ok(url) = url::Url::parse(&feed.url)
            && let Some(host) = url.host_str()
            && !allowed_hosts.iter().any(|allowed| allowed == host)
        {
            allowed_hosts.push(host.to_string());
        }
    }
    let client = SourceHttpClient::new(allowed_hosts)?;
    let model = load_model(database, config)?;
    let mut stored = 0;
    let mut exploration_used = 0;
    let nvd_lookback_hours = match window {
        PollWindow::Startup => config.polling.startup_nvd_lookback_hours,
        PollWindow::Scheduled => config.polling.scheduled_nvd_lookback_hours,
    };

    tracing::info!(
        poll_window = poll_window_label(window),
        "{}",
        operator_log_message("sources", "Polling CISA KEV")
    );
    match client.get_json(cisa_kev::CISA_KEV_JSON, None).await {
        Ok(value) => {
            let advisories = cisa_kev::parse(&value)?;
            for advisory in &advisories {
                if !advisory_within_poll_window(advisory, now_unix(), nvd_lookback_hours) {
                    continue;
                }
                let outcome = ingest_advisory_with_exploration(
                    database,
                    advisory,
                    &model,
                    config,
                    exploration_used,
                )?;
                if outcome.used_exploration {
                    exploration_used = exploration_used.saturating_add(1);
                }
            }
            stored += advisories.len();
            database.update_source_state_success(
                crate::advisory::SourceKind::CisaKev,
                None,
                None,
                None,
            )?;
            tracing::info!(
                items = advisories.len(),
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "CISA KEV poll completed")
            );
        }
        Err(err) => {
            tracing::warn!(
                error = %err,
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "CISA KEV poll failed")
            );
        }
    }

    let nvd_url = nvd::cve_api_url_for_window(now_unix(), nvd_lookback_hours)?;
    tracing::info!(
        poll_window = poll_window_label(window),
        lookback_hours = nvd_lookback_hours,
        "{}",
        operator_log_message("sources", "Polling NVD")
    );
    match client
        .get_json(&nvd_url, config.nvd_api_key.as_deref())
        .await
    {
        Ok(value) => {
            let advisories = nvd::parse_response(&value)?;
            for advisory in &advisories {
                if !advisory_within_poll_window(advisory, now_unix(), nvd_lookback_hours) {
                    continue;
                }
                let outcome = ingest_advisory_with_exploration(
                    database,
                    advisory,
                    &model,
                    config,
                    exploration_used,
                )?;
                if outcome.used_exploration {
                    exploration_used = exploration_used.saturating_add(1);
                }
            }
            stored += advisories.len();
            database.update_source_state_success(
                crate::advisory::SourceKind::Nvd,
                None,
                None,
                None,
            )?;
            tracing::info!(
                items = advisories.len(),
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "NVD poll completed")
            );
        }
        Err(err) => {
            tracing::warn!(
                error = %err,
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "NVD poll failed")
            );
        }
    }
    tracing::info!(
        poll_window = poll_window_label(window),
        "{}",
        operator_log_message("sources", "Polling GitHub advisories")
    );
    match client
        .get_json(
            github_advisories::GITHUB_ADVISORIES_URL,
            config.github_token.as_deref(),
        )
        .await
    {
        Ok(value) => {
            let advisories = github_advisories::parse_response(&value)?;
            for advisory in &advisories {
                if !advisory_within_poll_window(advisory, now_unix(), nvd_lookback_hours) {
                    continue;
                }
                let outcome = ingest_advisory_with_exploration(
                    database,
                    advisory,
                    &model,
                    config,
                    exploration_used,
                )?;
                if outcome.used_exploration {
                    exploration_used = exploration_used.saturating_add(1);
                }
            }
            stored += advisories.len();
            database.update_source_state_success(
                crate::advisory::SourceKind::Github,
                None,
                None,
                None,
            )?;
            tracing::info!(
                items = advisories.len(),
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "GitHub advisories poll completed")
            );
        }
        Err(err) => {
            tracing::warn!(
                error = %err,
                poll_window = poll_window_label(window),
                "{}",
                operator_log_message("sources", "GitHub advisories poll failed")
            );
        }
    }
    for feed in &config.incident_feeds {
        tracing::info!(
            feed_name = feed.name,
            feed_url = %feed.url,
            poll_window = poll_window_label(window),
            "{}",
            operator_log_message("sources", "Polling incident feed")
        );
        match client.get_text(&feed.url, None).await {
            Ok(xml) => {
                let incident_feed = IncidentFeed {
                    name: feed.name.clone(),
                    url: feed.url.clone(),
                    trust: SourceTrust::TrustedIncidentReport,
                };
                let items = parse_incident_feed(&xml, &incident_feed)?;
                for evidence in &items {
                    let outcome = ingest_event_evidence_with_exploration(
                        database,
                        evidence,
                        &model,
                        config,
                        exploration_used,
                    )?;
                    if outcome.used_exploration {
                        exploration_used = exploration_used.saturating_add(1);
                    }
                }
                stored += items.len();
                database.update_source_state_success(
                    crate::advisory::SourceKind::VendorRss,
                    Some(&feed.url),
                    None,
                    None,
                )?;
                tracing::info!(
                    items = items.len(),
                    feed_name = feed.name,
                    feed_url = %feed.url,
                    poll_window = poll_window_label(window),
                    "{}",
                    operator_log_message("sources", "Incident feed poll completed")
                );
            }
            Err(err) => {
                tracing::warn!(
                    feed_url = %feed.url,
                    error = %err,
                    poll_window = poll_window_label(window),
                    "{}",
                    operator_log_message("sources", "Incident feed poll failed")
                );
            }
        }
    }
    Ok(stored)
}

fn advisory_within_poll_window(
    advisory: &crate::advisory::Advisory,
    now: i64,
    lookback_hours: u64,
) -> bool {
    let newest = advisory.modified_at.or(advisory.published_at);
    newest
        .map(|timestamp| now.saturating_sub(timestamp) <= (lookback_hours as i64 * 3_600))
        .unwrap_or(false)
}

async fn discord_gateway_url(token: &str) -> anyhow::Result<String> {
    let client = reqwest::Client::new();
    let response = client
        .get("https://discord.com/api/v10/gateway/bot")
        .header(AUTHORIZATION, discord_bot_authorization(token))
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    anyhow::ensure!(
        status.is_success(),
        "Discord gateway URL request failed: {status} {body}"
    );
    let value: Value = serde_json::from_str(&body).map_err(|err| {
        anyhow::anyhow!("Discord gateway URL response was not JSON: {err}; body: {body}")
    })?;
    value["url"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow::anyhow!("Discord gateway response did not include url"))
}

async fn handle_gateway_payload(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    config: &Config,
    model: &mut Model,
    started_at: Instant,
    slash_commands_registered: &mut bool,
    text: &str,
) -> anyhow::Result<()> {
    let value: Value = serde_json::from_str(text)?;
    if value["op"].as_i64() == Some(11) {
        return Ok(());
    }
    if value["t"].as_str() != Some("INTERACTION_CREATE") {
        if should_register_slash_commands(
            slash_commands_registered,
            value["t"].as_str() == Some("READY"),
        ) && let (Some(application_id), Some(guild_id)) = (
            value["d"]["application"]["id"].as_str(),
            config.guild_id.as_deref(),
        ) && let Err(err) = poster
            .register_guild_commands(application_id, guild_id)
            .await
        {
            tracing::warn!(error = %err, "slash command registration failed");
        }
        return Ok(());
    }
    let data = &value["d"];
    if let Some(command) = crate::discord::commands::parse_slash_command(data) {
        if crate::discord::commands::slash_command_requires_defer(command) {
            handle_deferred_slash_command(database, poster, config, started_at, data, command)
                .await?;
            return Ok(());
        }
        let content = match command {
            "ping" => {
                let ping_ms = match poster.discord_api_ping_ms().await {
                    Ok(ms) => Some(ms),
                    Err(err) => {
                        tracing::warn!(error = %err, "Discord API ping failed");
                        None
                    }
                };
                crate::discord::commands::command_response_content(
                    "ping",
                    ping_ms,
                    started_at.elapsed().as_secs(),
                    None,
                )
            }
            _ => crate::discord::commands::command_response_content(
                command,
                None,
                started_at.elapsed().as_secs(),
                None,
            ),
        };
        if let (Some(id), Some(token)) = (data["id"].as_str(), data["token"].as_str())
            && let Err(err) = poster.interaction_response(id, token, &content).await
        {
            tracing::warn!(error = %err, "slash-command interaction response failed");
        }
        return Ok(());
    }
    let Some(custom_id) = data["data"]["custom_id"].as_str() else {
        return Ok(());
    };
    if custom_id.starts_with("send:") {
        handle_send_to_advisories_interaction(database, poster, config, data, custom_id).await?;
        return Ok(());
    }
    let user_id = data["member"]["user"]["id"]
        .as_str()
        .or_else(|| data["user"]["id"].as_str())
        .unwrap_or("unknown");
    let display_name = interaction_display_name(data);
    let content = match crate::discord::interactions::apply_feedback(
        database, model, config, custom_id, user_id, 1.0,
    ) {
        Ok(message) => {
            if let Err(err) = record_feedback_activity_and_update_message(
                database,
                poster,
                data,
                custom_id,
                &display_name,
            )
            .await
            {
                tracing::warn!(error = %err, "feedback activity update failed");
            }
            message
        }
        Err(err) => {
            tracing::warn!(error = %err, "feedback interaction failed");
            "Feedback could not be saved.".to_string()
        }
    };
    if let (Some(id), Some(token)) = (data["id"].as_str(), data["token"].as_str())
        && let Err(err) = poster.interaction_response(id, token, &content).await
    {
        tracing::warn!(error = %err, "feedback interaction response failed");
    }
    Ok(())
}

async fn handle_deferred_slash_command(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    config: &Config,
    started_at: Instant,
    data: &Value,
    command: &str,
) -> anyhow::Result<()> {
    let (Some(interaction_id), Some(interaction_token), Some(application_id)) = (
        data["id"].as_str(),
        data["token"].as_str(),
        data["application_id"].as_str(),
    ) else {
        tracing::warn!(
            command,
            "{}",
            operator_log_message("discord", "Slash command missing Discord identifiers")
        );
        return Ok(());
    };
    poster
        .defer_interaction_response(interaction_id, interaction_token)
        .await?;
    tracing::info!(
        command,
        "{}",
        operator_log_message("discord", "Slash command deferred")
    );
    let database = database.clone();
    let poster = poster.clone();
    let config = config.clone();
    let application_id = application_id.to_string();
    let interaction_token = interaction_token.to_string();
    let command = command.to_string();
    tokio::spawn(async move {
        let scan_report = match command.as_str() {
            "scan" => match poll_once(&config, &database, PollWindow::Scheduled).await {
                Ok(stored) => {
                    let post_summary = match post_ready_advisories(&database, &poster, &config)
                        .await
                    {
                        Ok(summary) => summary,
                        Err(err) => {
                            tracing::warn!(error = %err, "post after slash-command scan failed");
                            PostReadySummary::default()
                        }
                    };
                    Some(ScanCommandReport {
                        scanned_source_items: stored,
                        posted_to_internal_review: post_summary.posted_to_internal_review,
                        remaining_eligible: post_summary.remaining_eligible,
                    })
                }
                Err(err) => {
                    tracing::warn!(error = %err, "slash-command scan failed");
                    None
                }
            },
            _ => None,
        };
        let content = crate::discord::commands::command_response_content(
            &command,
            None,
            started_at.elapsed().as_secs(),
            scan_report,
        );
        if let Err(err) = poster
            .edit_interaction_response(&application_id, &interaction_token, &content)
            .await
        {
            tracing::warn!(command, error = %err, "deferred slash-command edit failed");
        }
    });
    Ok(())
}

pub fn should_register_slash_commands(registered: &mut bool, is_ready: bool) -> bool {
    if !is_ready || *registered {
        return false;
    }
    *registered = true;
    true
}

async fn handle_send_to_advisories_interaction(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    config: &Config,
    data: &Value,
    custom_id: &str,
) -> anyhow::Result<()> {
    let (Some(interaction_id), Some(interaction_token), Some(application_id)) = (
        data["id"].as_str(),
        data["token"].as_str(),
        data["application_id"].as_str(),
    ) else {
        tracing::warn!("send-to-advisories interaction missing Discord identifiers");
        return Ok(());
    };
    let display_name = interaction_display_name(data);
    let user_id = interaction_user_id(data);
    let content = match send_to_advisories(
        database,
        poster,
        config,
        data,
        custom_id,
        &display_name,
        &user_id,
    )
    .await
    {
        Ok(SendResult::Sent(message)) => message,
        Ok(SendResult::NeedsConfirmation {
            message,
            confirm_custom_id,
        }) => {
            if let Err(err) = poster
                .interaction_confirmation_response(
                    interaction_id,
                    interaction_token,
                    &message,
                    &confirm_custom_id,
                )
                .await
            {
                tracing::warn!(error = %err, "send-to-advisories confirmation response failed");
            }
            return Ok(());
        }
        Err(err) => {
            tracing::warn!(error = %err, "send-to-advisories interaction failed");
            "Could not send to advisories.".to_string()
        }
    };
    if let Err(err) = poster
        .interaction_response(interaction_id, interaction_token, &content)
        .await
    {
        tracing::warn!(application_id, error = %err, "send-to-advisories response failed");
    }
    Ok(())
}

enum SendResult {
    Sent(String),
    NeedsConfirmation {
        message: String,
        confirm_custom_id: String,
    },
}

async fn send_to_advisories(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    config: &Config,
    data: &Value,
    custom_id: &str,
    display_name: &str,
    user_id: &str,
) -> anyhow::Result<SendResult> {
    let parsed: crate::discord::interactions::SendToAdvisoriesCustomId = custom_id.parse()?;
    if let Some(event_id) = database.resolve_event_token(&parsed.token)? {
        let event = database
            .security_event(&event_id)?
            .ok_or_else(|| anyhow::anyhow!("unknown security event"))?;
        if !parsed.force
            && let Some(post) = database
                .latest_event_post(&event_id, "advisories")?
                .or(database
                    .latest_event_post_for_sources("advisories", &event_source_links(&event))?)
        {
            let sender = database
                .latest_event_activity_with_prefix(&event_id, "sent this report")
                .ok()
                .flatten()
                .map(|activity| activity.display_name);
            return Ok(SendResult::NeedsConfirmation {
                message: duplicate_send_confirmation_message(
                    sender.as_deref(),
                    &relative_time(post.created_at, crate::util::now_unix()),
                ),
                confirm_custom_id: format!("send:v1:advisories_force:{}", parsed.token),
            });
        }
        let channel_id = config
            .advisories_channel_id
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("DISCORD_ADVISORIES_CHANNEL_ID is required"))?;
        poster
            .post_advisories_channel_event(
                database,
                channel_id,
                &event,
                display_name,
                user_id,
                config.advisories_role_id.as_deref(),
            )
            .await?;
        database.add_event_activity(
            &event_id,
            display_name,
            "sent this report to advisories channel",
        )?;
        update_event_review_message(database, poster, data, &event_id, &parsed.token).await?;
        return Ok(SendResult::Sent("Sent to advisories.".to_string()));
    }
    let advisory_id = database
        .resolve_token(&parsed.token)?
        .ok_or_else(|| anyhow::anyhow!("unknown advisory token"))?;
    let advisory = database
        .advisory(&advisory_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown advisory"))?;
    let channel_id = config
        .advisories_channel_id
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("DISCORD_ADVISORIES_CHANNEL_ID is required"))?;
    poster
        .post_advisories_channel_advisory(
            database,
            channel_id,
            &advisory,
            config.advisories_role_id.as_deref(),
        )
        .await?;
    Ok(SendResult::Sent("Sent to advisories.".to_string()))
}

async fn record_feedback_activity_and_update_message(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    data: &Value,
    custom_id: &str,
    display_name: &str,
) -> anyhow::Result<()> {
    let parsed: crate::discord::interactions::FeedbackCustomId = custom_id.parse()?;
    if let Some(event_id) = database.resolve_event_token(&parsed.token)? {
        let action = if parsed.label == 1 {
            "clicked Belongs Here button"
        } else {
            "clicked Doesn't Belong Here button"
        };
        database.add_event_activity(&event_id, display_name, action)?;
        update_event_review_message(database, poster, data, &event_id, &parsed.token).await?;
        return Ok(());
    }
    if let Some(advisory_id) = database.resolve_token(&parsed.token)? {
        update_advisory_review_message(database, poster, data, &advisory_id, &parsed.token).await?;
    }
    Ok(())
}

async fn update_advisory_review_message(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    data: &Value,
    advisory_id: &str,
    token: &str,
) -> anyhow::Result<()> {
    let Some(channel_id) = data["message"]["channel_id"].as_str() else {
        return Ok(());
    };
    let Some(message_id) = data["message"]["id"].as_str() else {
        return Ok(());
    };
    let advisory = database
        .advisory(advisory_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown advisory"))?;
    let counts = database.feedback_counts_for(advisory_id)?;
    poster
        .edit_advisory_review_message(channel_id, message_id, &advisory, token, &counts)
        .await
}

async fn update_event_review_message(
    database: &Database,
    poster: &crate::discord::poster::DiscordPoster,
    data: &Value,
    event_id: &str,
    token: &str,
) -> anyhow::Result<()> {
    let Some(channel_id) = data["message"]["channel_id"].as_str() else {
        return Ok(());
    };
    let Some(message_id) = data["message"]["id"].as_str() else {
        return Ok(());
    };
    let event = database
        .security_event(event_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown security event"))?;
    let activity = database.event_activity(event_id)?;
    poster
        .edit_security_event_review_message(channel_id, message_id, &event, token, &activity)
        .await
}

fn interaction_display_name(data: &Value) -> String {
    data["member"]["nick"]
        .as_str()
        .or_else(|| data["member"]["user"]["global_name"].as_str())
        .or_else(|| data["member"]["user"]["username"].as_str())
        .or_else(|| data["user"]["global_name"].as_str())
        .or_else(|| data["user"]["username"].as_str())
        .unwrap_or("Someone")
        .to_string()
}

fn interaction_user_id(data: &Value) -> String {
    data["member"]["user"]["id"]
        .as_str()
        .or_else(|| data["user"]["id"].as_str())
        .unwrap_or("unknown")
        .to_string()
}

pub fn duplicate_send_confirmation_message(sender: Option<&str>, age: &str) -> String {
    match sender {
        Some(sender) if !sender.trim().is_empty() => format!(
            "{sender} already sent this advisory to the advisories channel {age} ago. Do you want to send it again?"
        ),
        _ => format!(
            "This advisory was already sent to the advisories channel {age} ago. Do you want to send it again?"
        ),
    }
}

fn relative_time(then: i64, now: i64) -> String {
    let seconds = now.saturating_sub(then);
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3_600 {
        format!("{}m", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h", seconds / 3_600)
    } else {
        format!("{}d", seconds / 86_400)
    }
}

fn load_model(database: &Database, config: &Config) -> anyhow::Result<Model> {
    match database.model_blob("model:v1:weights")? {
        Some(blob) => {
            Model::from_blob(&blob, config.ml.learning_rate, config.ml.l2).or_else(|err| {
                tracing::warn!(error = %err, "model blob is corrupt; starting fresh");
                Ok(Model::new(
                    config.ml.n_features,
                    config.ml.learning_rate,
                    config.ml.l2,
                ))
            })
        }
        None => Ok(Model::new(
            config.ml.n_features,
            config.ml.learning_rate,
            config.ml.l2,
        )),
    }
}
