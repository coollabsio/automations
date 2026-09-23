use anyhow::{Context as _, Result, bail};
use reqwest::{StatusCode, Url};
use serde::Serialize;
use serenity::all::{
    CommandInteraction, ComponentInteraction, ComponentInteractionDataKind, Context,
    CreateActionRow, CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, EditInteractionResponse,
    MessageId, ResolvedTarget, UserId,
};

use crate::{bot::State, config::OrbitSecrets};

const GREEN: u32 = 0x57F287;
const RED: u32 = 0xED4245;
const SELECT_PREFIX: &str = "orbit:project:";

#[derive(Clone)]
pub(crate) struct Client {
    http: reqwest::Client,
    endpoint: Url,
    token: String,
    projects: Vec<crate::config::OrbitProject>,
}

#[derive(Serialize)]
struct DiscordEvent<'a> {
    event_id: String,
    message: &'a str,
    message_url: String,
    project_id: &'a str,
}

impl Client {
    pub(crate) fn new(secrets: OrbitSecrets) -> Self {
        let endpoint = secrets
            .api_url
            .join("/api/v1/integrations/discord/events")
            .expect("the validated Orbit URL must accept a relative path");
        Self {
            http: reqwest::Client::new(),
            endpoint,
            token: secrets.api_token,
            projects: secrets.projects,
        }
    }

    async fn create_task(
        &self,
        message_id: u64,
        content: &str,
        message_url: String,
        project_id: &str,
    ) -> Result<bool> {
        let response = self
            .http
            .post(self.endpoint.clone())
            .bearer_auth(&self.token)
            .json(&DiscordEvent {
                event_id: format!("discord-message-{message_id}"),
                message: content,
                message_url,
                project_id,
            })
            .send()
            .await
            .context("failed to contact Orbit")?;
        let status = response.status();
        if !matches!(status, StatusCode::OK | StatusCode::CREATED) {
            let body = response.text().await.unwrap_or_default();
            bail!("Orbit returned {status}: {}", response_summary(&body));
        }
        Ok(status == StatusCode::OK)
    }
}

pub(crate) async fn context_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    let Some(client) = &state.orbit else {
        return initial_error(ctx, command, "The Orbit integration is not configured.").await;
    };
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !command
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        return initial_error(
            ctx,
            command,
            "You are not authorized to create Orbit tasks.",
        )
        .await;
    }
    let message = match command.data.target() {
        Some(ResolvedTarget::Message(message)) => message,
        _ => return initial_error(ctx, command, "Select a Discord message first.").await,
    };
    if message.content.trim().is_empty() {
        return initial_error(ctx, command, "The selected message does not contain text.").await;
    }

    if client.projects.len() > 1 {
        let options = client
            .projects
            .iter()
            .map(|project| CreateSelectMenuOption::new(&project.name, &project.id))
            .collect();
        let select = CreateSelectMenu::new(
            format!("{SELECT_PREFIX}{}:{}", message.id, command.user.id),
            CreateSelectMenuKind::String { options },
        )
        .placeholder("Choose an Orbit project");
        command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .embed(
                            CreateEmbed::new()
                                .title("Create Orbit task")
                                .description("Choose the project for this task."),
                        )
                        .components(vec![CreateActionRow::SelectMenu(select)])
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }

    command.defer_ephemeral(&ctx.http).await?;
    let message_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, message.channel_id, message.id
    );
    let duplicate = match client
        .create_task(
            message.id.get(),
            &message.content,
            message_url,
            &client.projects[0].id,
        )
        .await
    {
        Ok(duplicate) => duplicate,
        Err(error) => {
            command
                .edit_response(
                    &ctx.http,
                    EditInteractionResponse::new().embed(
                        CreateEmbed::new()
                            .title("Orbit task was not created")
                            .description("Orbit did not accept the message. Try again later.")
                            .color(RED),
                    ),
                )
                .await?;
            return Err(error);
        }
    };
    let description = if duplicate {
        "This Discord message already has an Orbit task."
    } else {
        "The Discord message was added to Orbit."
    };
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().embed(
                CreateEmbed::new()
                    .title(if duplicate {
                        "Orbit task found"
                    } else {
                        "Orbit task created"
                    })
                    .description(description)
                    .color(GREEN),
            ),
        )
        .await?;
    Ok(())
}

pub(crate) async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let Some(payload) = component.data.custom_id.strip_prefix(SELECT_PREFIX) else {
        return Ok(());
    };
    let Some((message_id, actor_id)) = payload.split_once(':') else {
        return Ok(());
    };
    let (Ok(message_id), Ok(actor_id)) = (message_id.parse::<u64>(), actor_id.parse::<u64>())
    else {
        return Ok(());
    };
    if component.guild_id != Some(state.guild_id) || component.user.id != UserId::new(actor_id) {
        return Ok(());
    }
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !component
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("You are not authorized to create Orbit tasks.")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    let Some(client) = &state.orbit else {
        return Ok(());
    };
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        return Ok(());
    };
    let Some(project) = values
        .first()
        .filter(|_| values.len() == 1)
        .and_then(|id| client.projects.iter().find(|project| project.id == *id))
    else {
        return Ok(());
    };

    component.defer(&ctx.http).await?;
    let result = async {
        let message = component
            .channel_id
            .message(&ctx.http, MessageId::new(message_id))
            .await
            .context("selected Discord message is unavailable")?;
        anyhow::ensure!(
            !message.content.trim().is_empty(),
            "selected Discord message no longer contains text"
        );
        let message_url = format!(
            "https://discord.com/channels/{}/{}/{}",
            state.guild_id, message.channel_id, message.id
        );
        client
            .create_task(message.id.get(), &message.content, message_url, &project.id)
            .await
    }
    .await;
    let embed = match &result {
        Ok(duplicate) => result_embed(*duplicate, &project.name),
        Err(_) => CreateEmbed::new()
            .title("Orbit task was not created")
            .description("Orbit did not accept the message. Try again later.")
            .color(RED),
    };
    component
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .embed(embed)
                .components(Vec::new()),
        )
        .await?;
    result.map(|_| ())
}

fn result_embed(duplicate: bool, project_name: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title(if duplicate {
            "Orbit task found"
        } else {
            "Orbit task created"
        })
        .description(if duplicate {
            "This Discord message already has an Orbit task.".to_owned()
        } else {
            format!("The Discord message was added to {project_name}.")
        })
        .color(GREEN)
}

async fn initial_error(
    ctx: &Context,
    command: &CommandInteraction,
    description: &str,
) -> Result<()> {
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(CreateEmbed::new().description(description).color(RED))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

fn response_summary(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "empty response".to_owned();
    }
    trimmed.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::{Client, DiscordEvent, response_summary};

    #[test]
    fn response_summary_is_bounded() {
        assert_eq!(response_summary("  failed  "), "failed");
        assert_eq!(response_summary(""), "empty response");
        assert_eq!(response_summary(&"x".repeat(400)).len(), 300);
    }

    #[test]
    fn discord_event_contains_the_stable_message_identity() {
        let event = DiscordEvent {
            event_id: "discord-message-123".to_owned(),
            message: "Please fix this",
            message_url: "https://discord.com/channels/1/2/123".to_owned(),
            project_id: "01900000-0000-7000-8000-000000000001",
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            serde_json::json!({
                "event_id": "discord-message-123",
                "message": "Please fix this",
                "message_url": "https://discord.com/channels/1/2/123",
                "project_id": "01900000-0000-7000-8000-000000000001"
            })
        );
    }

    #[tokio::test]
    async fn sends_the_selected_project_to_orbit() {
        use std::sync::{Arc, Mutex};

        use axum::{Json, Router, http::StatusCode, routing::post};

        let received = Arc::new(Mutex::new(None));
        let captured = Arc::clone(&received);
        let app = Router::new().route(
            "/api/v1/integrations/discord/events",
            post(move |Json(body): Json<serde_json::Value>| {
                let captured = Arc::clone(&captured);
                async move {
                    *captured.lock().unwrap() = Some(body);
                    StatusCode::CREATED
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!(
            "http://{}/api/v1/integrations/discord/events",
            listener.local_addr().unwrap()
        )
        .parse()
        .unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = Client {
            http: reqwest::Client::new(),
            endpoint,
            token: "test-token".to_owned(),
            projects: Vec::new(),
        };

        assert!(
            !client
                .create_task(
                    123,
                    "A task",
                    "https://discord.com/channels/1/2/123".to_owned(),
                    "selected-project"
                )
                .await
                .unwrap()
        );
        assert_eq!(
            received.lock().unwrap().as_ref().unwrap()["project_id"],
            "selected-project"
        );
        server.abort();
    }
}
