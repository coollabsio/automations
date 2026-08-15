use std::sync::Arc;

use axum::{Json, extract::State};

use crate::{bot::State as BotState, database::cleanup::CleanupStatus};

pub async fn cleanup_status(State(state): State<Arc<BotState>>) -> Json<CleanupStatus> {
    Json(
        crate::database::cleanup::status(&state.database)
            .await
            .expect("failed to load database cleanup status"),
    )
}
