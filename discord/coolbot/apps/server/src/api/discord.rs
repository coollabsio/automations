use std::sync::Arc;

use axum::{Json, extract::State};
use serde::Serialize;

use crate::bot::State as BotState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentStatus {
    verified: bool,
    summary: &'static str,
    intents: Vec<Intent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Intent {
    name: &'static str,
    description: &'static str,
    privileged: bool,
    required: bool,
    access: &'static str,
}

pub async fn intents(State(state): State<Arc<BotState>>) -> Json<IntentStatus> {
    let verified = state.intent_access_verified();
    let access = if verified { "Available" } else { "Unverified" };
    Json(IntentStatus {
        verified,
        summary: if verified {
            "All required intents available"
        } else {
            "Intent access has not been verified"
        },
        intents: vec![
            Intent {
                name: "Guilds",
                description: "Receives server, channel, thread, and role events required by Coolbot.",
                privileged: false,
                required: true,
                access,
            },
            Intent {
                name: "Guild members",
                description: "Detects member departures and supports member-dependent recovery workflows.",
                privileged: true,
                required: true,
                access,
            },
            Intent {
                name: "Guild messages",
                description: "Receives support messages, deletions, and forum-post activity.",
                privileged: false,
                required: true,
                access,
            },
            Intent {
                name: "Message content",
                description: "Reads message text for support automation, solved suggestions, and bot mentions.",
                privileged: true,
                required: true,
                access,
            },
        ],
    })
}
