use std::sync::Arc;

use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    bot::State as BotState,
    config::{ActivityType, Environment, PresenceStatus},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    general: GeneralSettings,
    discord: DiscordSettings,
    products: Vec<ProductSettings>,
    integrations: IntegrationSettings,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneralSettings {
    environment: String,
    presence_status: String,
    activity: String,
    presence_reconcile_minutes: u64,
    command_synchronization: bool,
    database_path: String,
    foreign_keys: bool,
    busy_timeout_seconds: u64,
    synchronous_mode: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscordSettings {
    guild_id: String,
    authorized_role_id: String,
    private_details_channel_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProductSettings {
    name: String,
    forums: Vec<ForumSettings>,
    developer_review: bool,
    developer_review_user_types: Vec<String>,
    documentation: bool,
    documentation_index: Option<String>,
    documentation_sync_minutes: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForumSettings {
    name: String,
    channel_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IntegrationSettings {
    paging_enabled: bool,
    paging_base_url: String,
    paging_duplicate_cooldown_minutes: u64,
    paging_response_timeout_hours: u64,
    documentation_indexes: usize,
    logging_destinations: Vec<LoggingDestination>,
    sqlite_connected: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LoggingDestination {
    name: &'static str,
    channel_id: String,
}

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Json<SettingsSnapshot> {
    Json(
        load(&state)
            .await
            .expect("failed to load configuration snapshot"),
    )
}

async fn load(state: &BotState) -> anyhow::Result<SettingsSnapshot> {
    let config = &state.config;
    let products = config
        .products
        .iter()
        .map(|(name, product)| {
            let documentation = product.documentation.as_ref();
            Ok(ProductSettings {
                name: display_name(name),
                forums: product
                    .forums
                    .iter()
                    .map(|(name, forum)| {
                        Ok(ForumSettings {
                            name: display_name(name),
                            channel_id: forum.channel_id()?.to_string(),
                        })
                    })
                    .collect::<anyhow::Result<Vec<_>>>()?,
                developer_review: product.developer_review.is_some(),
                developer_review_user_types: product
                    .developer_review
                    .as_ref()
                    .map(|review| {
                        review
                            .user_types
                            .values()
                            .map(|item| item.label.clone())
                            .collect()
                    })
                    .unwrap_or_default(),
                documentation: documentation.is_some(),
                documentation_index: documentation.map(|settings| settings.index_url.clone()),
                documentation_sync_minutes: documentation.map(|settings| settings.sync_minutes),
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(SettingsSnapshot {
        general: GeneralSettings {
            environment: environment_name(state.environment).to_owned(),
            presence_status: presence_name(config.coolbot.presence.status).to_owned(),
            activity: format!(
                "{} {}",
                activity_name(config.coolbot.presence.activity.kind),
                config.coolbot.presence.activity.text
            ),
            presence_reconcile_minutes: config.coolbot.presence.reconcile_minutes,
            command_synchronization: config.commands.sync,
            database_path: config.database.path.display().to_string(),
            foreign_keys: pragma_bool(&state.database, "foreign_keys").await?,
            busy_timeout_seconds: 5,
            synchronous_mode: synchronous_name(
                sqlx::query_scalar::<_, i64>("PRAGMA synchronous")
                    .fetch_one(&state.database)
                    .await?,
            )
            .to_owned(),
        },
        discord: DiscordSettings {
            guild_id: config.discord.guild_id()?.to_string(),
            authorized_role_id: config.authorization.authorized_role_id()?.to_string(),
            private_details_channel_id: config.private_details.channel_id()?.to_string(),
        },
        products,
        integrations: IntegrationSettings {
            paging_enabled: config.paging.enabled,
            paging_base_url: config.paging.base_url.clone(),
            paging_duplicate_cooldown_minutes: config.paging.duplicate_cooldown_minutes,
            paging_response_timeout_hours: config.paging.response_timeout_hours,
            documentation_indexes: config
                .products
                .values()
                .filter(|product| product.documentation.is_some())
                .count(),
            logging_destinations: vec![
                LoggingDestination {
                    name: "Startup logs",
                    channel_id: config.logging.startup_thread_id()?.to_string(),
                },
                LoggingDestination {
                    name: "Post creation logs",
                    channel_id: config.logging.post_create_thread_id()?.to_string(),
                },
                LoggingDestination {
                    name: "Information logs",
                    channel_id: config.logging.info_thread_id()?.to_string(),
                },
                LoggingDestination {
                    name: "Error logs",
                    channel_id: config.logging.error_thread_id()?.to_string(),
                },
            ],
            sqlite_connected: !state.database.is_closed(),
        },
    })
}

async fn pragma_bool(database: &SqlitePool, pragma: &str) -> anyhow::Result<bool> {
    let value = sqlx::query_scalar::<_, i64>(&format!("PRAGMA {pragma}"))
        .fetch_one(database)
        .await?;
    Ok(value != 0)
}

fn display_name(value: &str) -> String {
    value
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn environment_name(environment: Environment) -> &'static str {
    match environment {
        Environment::Dev => "Development",
        Environment::Production => "Production",
    }
}

fn presence_name(status: PresenceStatus) -> &'static str {
    match status {
        PresenceStatus::Online => "Online",
        PresenceStatus::Idle => "Idle",
        PresenceStatus::DoNotDisturb => "Do not disturb",
        PresenceStatus::Invisible => "Invisible",
    }
}

fn activity_name(activity: ActivityType) -> &'static str {
    match activity {
        ActivityType::Playing => "Playing",
        ActivityType::Watching => "Watching",
        ActivityType::Listening => "Listening to",
        ActivityType::Competing => "Competing in",
    }
}

fn synchronous_name(value: i64) -> &'static str {
    match value {
        0 => "Off",
        1 => "Normal",
        2 => "Full",
        3 => "Extra",
        _ => "Unknown",
    }
}
