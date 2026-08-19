use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use serde::{Deserialize, Serialize};

use crate::bot::State as BotState;

#[derive(Deserialize)]
struct ClientMessage {
    action: String,
    topics: Vec<String>,
}

#[derive(Serialize)]
struct ServerEvent<'a> {
    version: u8,
    topic: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
}

pub async fn upgrade(State(state): State<Arc<BotState>>, websocket: WebSocketUpgrade) -> Response {
    websocket.on_upgrade(move |socket| run(socket, state))
}

async fn run(mut socket: WebSocket, state: Arc<BotState>) {
    let mut stats_events = state.stats_events();
    let mut command_events = state.command_events();
    let mut contributor_events = state.contributor_events();
    let mut documentation_events = state.documentation_events();
    let mut member_events = state.member_events();
    let mut modmail_events = state.modmail_events();
    let mut honeypot_events = state.honeypot_events();
    let mut log_events = state.log_events();
    let mut paging_events = state.paging_events();
    let mut post_events = state.post_events();
    let mut verification_events = state.verification_events();
    let mut sensitive_events = state.sensitive_events();
    let mut self_role_events = state.self_role_events();
    let mut automation_events = state.automation_events();
    let mut access_events = state.access_events();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(30));
    heartbeat.tick().await;
    let mut stats_subscribed = false;
    let mut commands_subscribed = false;
    let mut contributors_subscribed = false;
    let mut documentation_subscribed = false;
    let mut members_subscribed = false;
    let mut modmail_subscribed = false;
    let mut honeypot_subscribed = false;
    let mut logs_subscribed = false;
    let mut paging_subscribed = false;
    let mut posts_subscribed = false;
    let mut verification_subscribed = false;
    let mut sensitive_subscribed = false;
    let mut self_roles_subscribed = false;
    let mut messages_subscribed = false;
    let mut moderation_subscribed = false;
    let mut access_subscribed = false;
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(message) = serde_json::from_str::<ClientMessage>(&text) {
                        let subscribing = message.action == "subscribe";
                        stats_subscribed = subscribing && message.topics.iter().any(|topic| topic == "stats");
                        commands_subscribed = subscribing && message.topics.iter().any(|topic| topic == "commands");
                        contributors_subscribed = subscribing && message.topics.iter().any(|topic| topic == "contributors");
                        documentation_subscribed = subscribing && message.topics.iter().any(|topic| topic == "knowledge-base");
                        members_subscribed = subscribing && message.topics.iter().any(|topic| topic == "members");
                        modmail_subscribed = subscribing && message.topics.iter().any(|topic| topic == "modmail");
                        honeypot_subscribed = subscribing && message.topics.iter().any(|topic| topic == "honeypot");
                        logs_subscribed = subscribing && message.topics.iter().any(|topic| topic == "logs");
                        paging_subscribed = subscribing && message.topics.iter().any(|topic| topic == "paging");
                        posts_subscribed = subscribing && message.topics.iter().any(|topic| topic == "posts");
                        verification_subscribed = subscribing && message.topics.iter().any(|topic| topic == "verification");
                        sensitive_subscribed = subscribing && message.topics.iter().any(|topic| topic == "sensitive-scanner");
                        self_roles_subscribed = subscribing && message.topics.iter().any(|topic| topic == "self-roles");
                        messages_subscribed = subscribing && message.topics.iter().any(|topic| topic == "messages");
                        moderation_subscribed = subscribing && message.topics.iter().any(|topic| topic == "moderation");
                        access_subscribed = subscribing && message.topics.iter().any(|topic| topic == "access");
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            event = stats_events.recv(), if stats_subscribed => {
                if event.is_err() || send_update(&mut socket, "stats", "stats.updated").await.is_err() {
                    break;
                }
            },
            event = command_events.recv(), if commands_subscribed => {
                if event.is_err() || send_update(&mut socket, "commands", "commands.updated").await.is_err() {
                    break;
                }
            },
            event = contributor_events.recv(), if contributors_subscribed => {
                if event.is_err() || send_update(&mut socket, "contributors", "contributors.updated").await.is_err() { break; }
            },
            event = documentation_events.recv(), if documentation_subscribed => {
                if event.is_err() || send_update(&mut socket, "knowledge-base", "knowledge-base.updated").await.is_err() {
                    break;
                }
            },
            event = member_events.recv(), if members_subscribed => {
                if event.is_err() || send_update(&mut socket, "members", "members.updated").await.is_err() {
                    break;
                }
            },
            event = modmail_events.recv(), if modmail_subscribed => {
                if event.is_err() || send_update(&mut socket, "modmail", "modmail.updated").await.is_err() { break; }
            },
            event = honeypot_events.recv(), if honeypot_subscribed => {
                if event.is_err() || send_update(&mut socket, "honeypot", "honeypot.updated").await.is_err() {
                    break;
                }
            },
            event = log_events.recv(), if logs_subscribed => {
                if event.is_err() || send_update(&mut socket, "logs", "logs.updated").await.is_err() {
                    break;
                }
            },
            event = paging_events.recv(), if paging_subscribed => {
                if event.is_err() || send_update(&mut socket, "paging", "paging.updated").await.is_err() {
                    break;
                }
            },
            event = post_events.recv(), if posts_subscribed => {
                if event.is_err() || send_update(&mut socket, "posts", "posts.updated").await.is_err() {
                    break;
                }
            },
            event = verification_events.recv(), if verification_subscribed => {
                if event.is_err() || send_update(&mut socket, "verification", "verification.updated").await.is_err() { break; }
            },
            event = sensitive_events.recv(), if sensitive_subscribed => {
                if event.is_err() || send_update(&mut socket, "sensitive-scanner", "sensitive-scanner.updated").await.is_err() { break; }
            },
            event = self_role_events.recv(), if self_roles_subscribed => {
                if event.is_err() || send_update(&mut socket, "self-roles", "self-roles.updated").await.is_err() { break; }
            },
            event = automation_events.recv(), if messages_subscribed || moderation_subscribed => {
                if event.is_err() { break; }
                if messages_subscribed && send_update(&mut socket, "messages", "messages.updated").await.is_err() { break; }
                if moderation_subscribed && send_update(&mut socket, "moderation", "moderation.updated").await.is_err() { break; }
            },
            event = access_events.recv(), if access_subscribed => {
                if event.is_err() || send_update(&mut socket, "access", "access.updated").await.is_err() { break; }
            },
            _ = heartbeat.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
        }
    }
}

async fn send_update(
    socket: &mut WebSocket,
    topic: &'static str,
    kind: &'static str,
) -> Result<(), axum::Error> {
    let event = ServerEvent {
        version: 1,
        topic,
        kind,
    };
    socket
        .send(Message::Text(
            serde_json::to_string(&event)
                .expect("realtime event serialization failed")
                .into(),
        ))
        .await
}
