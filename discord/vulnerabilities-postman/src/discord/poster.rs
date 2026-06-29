use reqwest::Client;
use reqwest::StatusCode;
use reqwest::header::AUTHORIZATION;
use serde_json::Value;
use std::time::Duration;

use crate::{
    advisory::Advisory,
    db::{Database, EventActivity},
    discord::{
        auth::discord_bot_authorization,
        components_v2::{
            build_advisories_channel_event_message_with_sender_and_role_ping,
            build_advisories_channel_message_with_role_ping, build_internal_review_event_message,
            build_internal_review_event_message_with_activity, build_internal_review_message,
            build_internal_review_message_with_feedback,
        },
    },
    event::{SecurityEvent, event_source_links},
};

#[cfg(test)]
mod tests {
    use super::{deferred_interaction_response_payload, interaction_response_payload};

    #[test]
    fn interaction_payloads_are_ephemeral_and_deferable() {
        let deferred = deferred_interaction_response_payload();
        assert_eq!(deferred["type"], 5);
        assert_eq!(deferred["data"]["flags"], 64);

        let response = interaction_response_payload("Sent to advisories.");
        assert_eq!(response["type"], 4);
        assert_eq!(response["data"]["content"], "Sent to advisories.");
        assert_eq!(response["data"]["flags"], 64);
    }
}

#[derive(Clone)]
pub struct DiscordPoster {
    client: Client,
    token: String,
}

impl DiscordPoster {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(),
            token,
        }
    }

    pub async fn post_advisory(
        &self,
        db: &Database,
        channel_id: &str,
        advisory: &Advisory,
        post_kind: &str,
    ) -> anyhow::Result<()> {
        let token = db.ensure_token(&advisory.advisory_id)?;
        let payload = build_internal_review_message(advisory, &token)?;
        self.post_payload(db, channel_id, advisory, post_kind, &payload)
            .await
    }

    pub async fn post_advisories_channel_advisory(
        &self,
        db: &Database,
        channel_id: &str,
        advisory: &Advisory,
        role_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let payload = build_advisories_channel_message_with_role_ping(advisory, role_id)?;
        self.post_payload(db, channel_id, advisory, "advisories", &payload)
            .await
    }

    pub async fn edit_advisory_review_message(
        &self,
        channel_id: &str,
        message_id: &str,
        advisory: &Advisory,
        token: &str,
        counts: &crate::db::FeedbackCounts,
    ) -> anyhow::Result<()> {
        let payload = build_internal_review_message_with_feedback(advisory, token, counts)?;
        self.edit_channel_message_payload(channel_id, message_id, &payload)
            .await
    }

    pub async fn post_security_event(
        &self,
        db: &Database,
        channel_id: &str,
        event: &SecurityEvent,
        post_kind: &str,
    ) -> anyhow::Result<()> {
        let token = db.ensure_event_token(&event.event_id)?;
        let payload = build_internal_review_event_message(event, &token)?;
        self.post_event_payload(db, channel_id, event, post_kind, &payload)
            .await
    }

    pub async fn edit_security_event_review_message(
        &self,
        channel_id: &str,
        message_id: &str,
        event: &SecurityEvent,
        token: &str,
        activity: &[EventActivity],
    ) -> anyhow::Result<()> {
        let payload = build_internal_review_event_message_with_activity(event, token, activity)?;
        self.edit_channel_message_payload(channel_id, message_id, &payload)
            .await
    }

    pub async fn post_advisories_channel_event(
        &self,
        db: &Database,
        channel_id: &str,
        event: &SecurityEvent,
        display_name: &str,
        user_id: &str,
        role_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let payload = build_advisories_channel_event_message_with_sender_and_role_ping(
            event,
            display_name,
            user_id,
            role_id,
        )?;
        self.post_event_payload(db, channel_id, event, "advisories", &payload)
            .await
    }

    async fn post_payload(
        &self,
        db: &Database,
        channel_id: &str,
        advisory: &Advisory,
        post_kind: &str,
        payload: &Value,
    ) -> anyhow::Result<()> {
        let url = format!("https://discord.com/api/v10/channels/{channel_id}/messages");
        let body = self.send_message_payload(&url, payload).await?;
        let message_id = body["id"].as_str().unwrap_or("unknown");
        db.save_post(&advisory.advisory_id, channel_id, message_id, post_kind)?;
        Ok(())
    }

    async fn post_event_payload(
        &self,
        db: &Database,
        channel_id: &str,
        event: &SecurityEvent,
        post_kind: &str,
        payload: &Value,
    ) -> anyhow::Result<()> {
        let url = format!("https://discord.com/api/v10/channels/{channel_id}/messages");
        let body = self.send_message_payload(&url, payload).await?;
        let message_id = body["id"].as_str().unwrap_or("unknown");
        db.save_event_post(&event.event_id, channel_id, message_id, post_kind)?;
        db.save_event_post_sources(&event.event_id, post_kind, &event_source_links(event))?;
        Ok(())
    }

    pub async fn interaction_response(
        &self,
        interaction_id: &str,
        interaction_token: &str,
        content: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/interactions/{interaction_id}/{interaction_token}/callback"
        );
        let payload = interaction_response_payload(content);
        let response = self.client.post(url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord interaction response failed: {status} {body}"
        );
        Ok(())
    }

    pub async fn interaction_confirmation_response(
        &self,
        interaction_id: &str,
        interaction_token: &str,
        content: &str,
        confirm_custom_id: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/interactions/{interaction_id}/{interaction_token}/callback"
        );
        let payload = confirmation_interaction_response_payload(content, confirm_custom_id);
        let response = self.client.post(url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord confirmation interaction response failed: {status} {body}"
        );
        Ok(())
    }

    pub async fn defer_interaction_response(
        &self,
        interaction_id: &str,
        interaction_token: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/interactions/{interaction_id}/{interaction_token}/callback"
        );
        let payload = deferred_interaction_response_payload();
        let response = self.client.post(url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord interaction defer failed: {status} {body}"
        );
        Ok(())
    }

    pub async fn edit_interaction_response(
        &self,
        application_id: &str,
        interaction_token: &str,
        content: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/webhooks/{application_id}/{interaction_token}/messages/@original"
        );
        let payload = edit_interaction_response_payload(content);
        let response = self.client.patch(url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord interaction edit failed: {status} {body}"
        );
        Ok(())
    }

    pub async fn edit_interaction_confirmation_response(
        &self,
        application_id: &str,
        interaction_token: &str,
        content: &str,
        confirm_custom_id: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/webhooks/{application_id}/{interaction_token}/messages/@original"
        );
        let payload = edit_interaction_confirmation_response_payload(content, confirm_custom_id);
        let response = self.client.patch(url).json(&payload).send().await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord interaction confirmation edit failed: {status} {body}"
        );
        Ok(())
    }

    pub async fn discord_api_ping_ms(&self) -> anyhow::Result<u128> {
        let started = std::time::Instant::now();
        let response = self
            .client
            .get("https://discord.com/api/v10/gateway")
            .header(AUTHORIZATION, discord_bot_authorization(&self.token))
            .send()
            .await?;
        anyhow::ensure!(
            response.status().is_success(),
            "discord API ping failed: {}",
            response.status()
        );
        Ok(started.elapsed().as_millis())
    }

    pub async fn register_guild_commands(
        &self,
        application_id: &str,
        guild_id: &str,
    ) -> anyhow::Result<()> {
        let url = format!(
            "https://discord.com/api/v10/applications/{application_id}/guilds/{guild_id}/commands"
        );
        let payload = crate::discord::commands::command_definitions();
        let response = self
            .client
            .put(url)
            .header(AUTHORIZATION, discord_bot_authorization(&self.token))
            .json(&payload)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "slash command registration failed: {status} {body}"
        );
        Ok(())
    }

    async fn send_message_payload(&self, url: &str, payload: &Value) -> anyhow::Result<Value> {
        let (mut status, mut response_body) = self.send_message_payload_once(url, payload).await?;
        if status == StatusCode::TOO_MANY_REQUESTS
            && let Some(retry_after) = response_body["retry_after"].as_f64()
        {
            tokio::time::sleep(Duration::from_secs_f64(retry_after)).await;
            (status, response_body) = self.send_message_payload_once(url, payload).await?;
        }
        anyhow::ensure!(
            status.is_success(),
            "discord post failed: {status} {response_body}"
        );
        Ok(response_body)
    }

    async fn send_message_payload_once(
        &self,
        url: &str,
        payload: &Value,
    ) -> anyhow::Result<(StatusCode, Value)> {
        let response = self
            .client
            .post(url)
            .header(AUTHORIZATION, discord_bot_authorization(&self.token))
            .json(payload)
            .send()
            .await?;
        let status = response.status();
        let body: Value = response
            .json()
            .await
            .unwrap_or_else(|_| serde_json::json!({}));
        Ok((status, body))
    }

    async fn edit_channel_message_payload(
        &self,
        channel_id: &str,
        message_id: &str,
        payload: &Value,
    ) -> anyhow::Result<()> {
        let url =
            format!("https://discord.com/api/v10/channels/{channel_id}/messages/{message_id}");
        let response = self
            .client
            .patch(url)
            .header(AUTHORIZATION, discord_bot_authorization(&self.token))
            .json(payload)
            .send()
            .await?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::ensure!(
            status.is_success(),
            "discord message edit failed: {status} {body}"
        );
        Ok(())
    }
}

fn interaction_response_payload(content: &str) -> Value {
    serde_json::json!({
        "type": 4,
        "data": {
            "content": content,
            "flags": 64,
            "allowed_mentions": {"parse": []}
        }
    })
}

fn confirmation_interaction_response_payload(content: &str, confirm_custom_id: &str) -> Value {
    serde_json::json!({
        "type": 4,
        "data": confirmation_response_data(content, confirm_custom_id)
    })
}

fn deferred_interaction_response_payload() -> Value {
    serde_json::json!({
        "type": 5,
        "data": {
            "flags": 64
        }
    })
}

fn edit_interaction_response_payload(content: &str) -> Value {
    serde_json::json!({
        "content": content,
        "allowed_mentions": {"parse": []}
    })
}

fn edit_interaction_confirmation_response_payload(content: &str, confirm_custom_id: &str) -> Value {
    confirmation_response_data(content, confirm_custom_id)
}

fn confirmation_response_data(content: &str, confirm_custom_id: &str) -> Value {
    serde_json::json!({
        "content": content,
        "flags": 64,
        "allowed_mentions": {"parse": []},
        "components": [{
            "type": 1,
            "components": [{
                "type": 2,
                "style": 1,
                "label": "Send Again",
                "custom_id": confirm_custom_id
            }]
        }]
    })
}
