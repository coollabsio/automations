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
    let mut events = state.stats_events();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(30));
    heartbeat.tick().await;
    let mut subscribed = false;
    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(message) = serde_json::from_str::<ClientMessage>(&text) {
                        subscribed = message.action == "subscribe" && message.topics.iter().any(|topic| topic == "stats");
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            event = events.recv(), if subscribed => {
                if event.is_err() || send_update(&mut socket).await.is_err() {
                    break;
                }
            },
            _ = heartbeat.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
        }
    }
}

async fn send_update(socket: &mut WebSocket) -> Result<(), axum::Error> {
    let event = ServerEvent {
        version: 1,
        topic: "stats",
        kind: "stats.updated",
    };
    socket
        .send(Message::Text(
            serde_json::to_string(&event)
                .expect("stats event serialization failed")
                .into(),
        ))
        .await
}
