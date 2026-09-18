use anyhow::{Context as _, Result, bail};
use reqwest::{StatusCode, Url};
use serde::Serialize;
use serenity::all::{
    CommandInteraction, Context, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, EditInteractionResponse, ResolvedTarget,
};

use crate::{bot::State, config::OrbitSecrets};

const GREEN: u32 = 0x57F287;
const RED: u32 = 0xED4245;

#[derive(Clone)]
pub(crate) struct Client {
    http: reqwest::Client,
    endpoint: Url,
    token: String,
    project_id: String,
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
            project_id: secrets.project_id,
        }
    }

    async fn create_task(
        &self,
        message_id: u64,
        content: &str,
        message_url: String,
    ) -> Result<bool> {
        let response = self
            .http
            .post(self.endpoint.clone())
            .bearer_auth(&self.token)
            .json(&DiscordEvent {
                event_id: format!("discord-message-{message_id}"),
                message: content,
                message_url,
                project_id: &self.project_id,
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

    command.defer_ephemeral(&ctx.http).await?;
    let message_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, message.channel_id, message.id
    );
    let duplicate = match client
        .create_task(message.id.get(), &message.content, message_url)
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
    use super::{DiscordEvent, response_summary};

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
}
