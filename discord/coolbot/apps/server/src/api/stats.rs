use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;

use crate::bot::{State as BotState, StatsSnapshot};

#[derive(Deserialize)]
pub struct StatsQuery {
    #[serde(default = "default_hours")]
    hours: f64,
}

pub async fn snapshot(
    State(state): State<Arc<BotState>>,
    Query(query): Query<StatsQuery>,
) -> Json<StatsSnapshot> {
    Json(
        state
            .stats_snapshot(query.hours)
            .await
            .expect("failed to load dashboard statistics"),
    )
}

fn default_hours() -> f64 {
    24.0
}
