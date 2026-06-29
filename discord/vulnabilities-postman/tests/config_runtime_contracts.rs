mod common;
use common::*;

#[test]
fn config_has_safe_defaults() {
    let cfg = Config::default_for_test();
    assert_eq!(cfg.scoring.min_labels_before_ml_weight, 100);
    assert_eq!(cfg.ml.n_features, 16_384);
    assert_eq!(cfg.polling.nvd_minutes, 60);
    assert_eq!(cfg.polling.startup_nvd_lookback_hours, 24);
    assert_eq!(cfg.polling.scheduled_nvd_lookback_hours, 2);
    assert!(cfg.discord.disable_mentions);
    assert!(cfg.interest.vendors.iter().any(|term| term == "nginx"));
    assert!(
        cfg.interest
            .coding_watchlist
            .iter()
            .any(|term| term == "tanstack")
    );
    assert!(
        cfg.interest
            .major_surfaces
            .iter()
            .any(|term| term == "@tanstack/start")
    );
    assert!(
        cfg.incident_feeds
            .iter()
            .any(|feed| feed.url == "https://socket.dev/api/blog/feed.atom")
    );
}

#[test]
fn config_can_load_dotenv_file() {
    let dir = tempfile::tempdir().unwrap();
    let env_path = dir.path().join(".env");
    fs::write(
        &env_path,
        [
            "DISCORD_TOKEN=discord-token",
            "DISCORD_GUILD_ID=123",
            "DISCORD_INTERNAL_REVIEW_CHANNEL_ID=456",
            "DISCORD_ADVISORIES_CHANNEL_ID=789",
            "DISCORD_ADVISORIES_ROLE_ID=987",
            "NVD_API_KEY=nvd-key",
            "GITHUB_TOKEN=github-key",
            "ENVIRONMENT=prod",
            "DATABASE_PATH=./ignored.sqlite3",
            "LOG_LEVEL=debug",
        ]
        .join("\n"),
    )
    .unwrap();

    let cfg = Config::from_dotenv_path(&env_path).unwrap();

    assert_eq!(cfg.discord_token.as_deref(), Some("discord-token"));
    assert_eq!(cfg.guild_id.as_deref(), Some("123"));
    assert_eq!(cfg.internal_review_channel_id.as_deref(), Some("456"));
    assert_eq!(cfg.advisories_channel_id.as_deref(), Some("789"));
    assert_eq!(cfg.advisories_role_id.as_deref(), Some("987"));
    assert_eq!(cfg.nvd_api_key.as_deref(), Some("nvd-key"));
    assert_eq!(cfg.github_token.as_deref(), Some("github-key"));
    assert_eq!(cfg.environment.as_str(), "prod");
    assert_eq!(cfg.database_path, PathBuf::from("/data/vulnbot.sqlite3"));
    assert_eq!(cfg.log_level, "debug");
    assert!(
        cfg.incident_feeds
            .iter()
            .any(|feed| feed.url == "https://socket.dev/api/blog/feed.atom")
    );
}

#[test]
fn config_uses_fixed_database_path_by_environment() {
    let dir = tempfile::tempdir().unwrap();
    let prod_path = dir.path().join(".env.prod");
    fs::write(
        &prod_path,
        ["ENVIRONMENT=prod", "DATABASE_PATH=./ignored.sqlite3"].join("\n"),
    )
    .unwrap();
    let prod = Config::from_dotenv_path(&prod_path).unwrap();
    assert_eq!(prod.database_path, PathBuf::from("/data/vulnbot.sqlite3"));

    let dev_path = dir.path().join(".env.dev");
    fs::write(
        &dev_path,
        ["ENVIRONMENT=dev", "DATABASE_PATH=./ignored.sqlite3"].join("\n"),
    )
    .unwrap();
    let dev = Config::from_dotenv_path(&dev_path).unwrap();
    assert_eq!(dev.database_path, PathBuf::from("./vulnbot.sqlite3"));
}

#[test]
fn config_can_load_relevance_policy_file() {
    let dir = tempfile::tempdir().unwrap();
    let config_dir = dir.path().join("config");
    fs::create_dir_all(&config_dir).unwrap();
    let policy_path = config_dir.join("relevance-policy.json");
    fs::write(
        &policy_path,
        json!({
            "interest_vendors": ["custom server"],
            "coding_watchlist": ["custom framework"],
            "major_surface_categories": [
                {
                    "name": "custom infrastructure",
                    "terms": ["custom server"]
                }
            ],
            "keywords_positive": ["custom impact"],
            "keywords_negative": ["custom low priority"],
            "incident_feeds": [
                {
                    "name": "Custom Feed",
                    "url": "https://example.com/feed.xml"
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let env_path = dir.path().join(".env");
    fs::write(&env_path, "").unwrap();

    let cfg = Config::from_dotenv_path(&env_path).unwrap();

    assert_eq!(cfg.interest.vendors, vec!["custom server"]);
    assert_eq!(cfg.interest.coding_watchlist, vec!["custom framework"]);
    assert_eq!(cfg.interest.major_surfaces, vec!["custom server"]);
    assert_eq!(cfg.interest.keywords_positive, vec!["custom impact"]);
    assert_eq!(cfg.interest.keywords_negative, vec!["custom low priority"]);
    assert_eq!(cfg.incident_feeds.len(), 1);
    assert_eq!(cfg.incident_feeds[0].name, "Custom Feed");
    assert_eq!(cfg.incident_feeds[0].url, "https://example.com/feed.xml");

    let mut watchlisted = sample_event();
    watchlisted.products = vec!["Custom Framework".to_string()];
    assert!(event_matches_watchlist(&watchlisted, &cfg));

    let mut major = sample_event();
    major.products = vec!["Custom Server".to_string()];
    assert!(event_matches_major_surface(&major, &cfg));
}

#[test]
fn slash_commands_are_registered_and_parsed() {
    let commands = command_definitions();
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0]["name"], "ping");
    assert_eq!(commands[1]["name"], "scan");

    let ping = json!({"data": {"type": 1, "name": "ping"}});
    let scan = json!({"data": {"type": 1, "name": "scan"}});
    let button = json!({"data": {"custom_id": "fb:v1:yes:abc123"}});

    assert_eq!(parse_slash_command(&ping), Some("ping"));
    assert_eq!(parse_slash_command(&scan), Some("scan"));
    assert_eq!(parse_slash_command(&button), None);
    assert!(!slash_command_requires_defer("ping"));
    assert!(slash_command_requires_defer("scan"));
}

#[test]
fn slash_command_registration_runs_once_per_process() {
    let mut registered = false;
    assert!(should_register_slash_commands(&mut registered, true));
    assert!(registered);
    assert!(!should_register_slash_commands(&mut registered, true));
    assert!(!should_register_slash_commands(&mut registered, false));
}

#[test]
fn ping_and_scan_responses_are_stable() {
    let ping = command_response_content("ping", Some(42), 125, None);
    assert!(ping.contains("Discord API ping: 42 ms"));
    assert!(ping.contains("Uptime: 2m 5s"));

    let scan = command_response_content(
        "scan",
        None,
        3600,
        Some(ScanCommandReport {
            scanned_source_items: 12,
            posted_to_internal_review: 3,
            remaining_eligible: 2,
        }),
    );
    assert!(scan.contains("Scan complete."));
    assert!(scan.contains("Scanned source items: 12"));
    assert!(scan.contains("Posted to internal review: 3"));
    assert!(scan.contains("Still eligible after this run: 2"));
    assert!(scan.contains("They will be picked up by later scans."));
    assert!(!scan.contains("Stored advisories"));
}

#[test]
fn discord_bot_authorization_uses_bot_scheme() {
    assert_eq!(discord_bot_authorization("abc.def.ghi"), "Bot abc.def.ghi");
    assert_eq!(
        discord_bot_authorization(" Bot abc.def.ghi "),
        "Bot abc.def.ghi"
    );
}

#[test]
fn discord_gateway_identify_sets_online_presence() {
    let payload = discord_identify_payload("discord-token");

    assert_eq!(payload["op"], 2);
    assert_eq!(payload["d"]["token"], "discord-token");
    assert_eq!(payload["d"]["presence"]["status"], "online");
    assert_eq!(payload["d"]["presence"]["afk"], false);
    assert!(payload["d"]["presence"]["activities"].is_array());
}

#[test]
fn discord_gateway_connect_url_uses_root_path() {
    assert_eq!(
        discord_gateway_connect_url("wss://gateway.discord.gg").unwrap(),
        "wss://gateway.discord.gg/?v=10&encoding=json"
    );
    assert_eq!(
        discord_gateway_connect_url("wss://gateway.discord.gg/").unwrap(),
        "wss://gateway.discord.gg/?v=10&encoding=json"
    );
}

#[test]
fn gateway_reconnect_backoff_is_bounded() {
    assert_eq!(gateway_reconnect_delay_seconds(0), 5);
    assert_eq!(gateway_reconnect_delay_seconds(1), 10);
    assert_eq!(gateway_reconnect_delay_seconds(4), 80);
    assert_eq!(gateway_reconnect_delay_seconds(8), 300);
}

#[test]
fn gateway_operator_logs_have_clear_phase_labels() {
    assert_eq!(
        operator_log_message("startup", "Starting Discord vulnerability bot"),
        "[ STARTUP ] Starting Discord vulnerability bot"
    );
    assert_eq!(
        operator_log_message("discord", "Gateway ready; startup scan queued"),
        "[ DISCORD ] Gateway ready; startup scan queued"
    );
    assert_eq!(
        discord_idle_log_message(60),
        "[ INFO ] Nothing eligible to post to Discord; idling until next scheduled scan or interaction. Next scheduled scan in 60 minutes."
    );
    assert_eq!(
        discord_idle_log_message(1),
        "[ INFO ] Nothing eligible to post to Discord; idling until next scheduled scan or interaction. Next scheduled scan in 1 minute."
    );
}

#[test]
fn nvd_window_urls_match_startup_and_scheduled_policy() {
    let end = 1_782_454_500;

    let startup = nvd::cve_api_url_for_window(end, 24).unwrap();
    let startup_url = url::Url::parse(&startup).unwrap();
    let startup_params = startup_url.query_pairs().collect::<Vec<_>>();
    assert!(startup_params.contains(&("resultsPerPage".into(), "50".into())));
    assert!(
        startup_params.contains(&("lastModStartDate".into(), "2026-06-25T06:15:00.000".into()))
    );
    assert!(startup_params.contains(&("lastModEndDate".into(), "2026-06-26T06:15:00.000".into())));

    let scheduled = nvd::cve_api_url_for_window(end, 2).unwrap();
    let scheduled_url = url::Url::parse(&scheduled).unwrap();
    let scheduled_params = scheduled_url.query_pairs().collect::<Vec<_>>();
    assert!(
        scheduled_params.contains(&("lastModStartDate".into(), "2026-06-26T04:15:00.000".into()))
    );
    assert!(
        scheduled_params.contains(&("lastModEndDate".into(), "2026-06-26T06:15:00.000".into()))
    );
}
