use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};

use crate::{bot::State as BotState, database::member_statistics};

#[derive(Deserialize)]
pub struct Parameters {
    days: Option<u16>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    current_members: u64,
    member_count: Vec<Point>,
    joins: Vec<Point>,
    leaves: Vec<Point>,
    growth: Vec<Point>,
}

#[derive(Serialize)]
struct Point {
    timestamp: i64,
    value: i64,
}

pub async fn snapshot(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Json<Snapshot> {
    Json(
        load(&state, parameters.days.unwrap_or(30))
            .await
            .expect("failed to load member statistics"),
    )
}

async fn load(state: &BotState, days: u16) -> anyhow::Result<Snapshot> {
    let rows = member_statistics::since(&state.database, days.clamp(7, 90)).await?;
    let points = |value: fn(&member_statistics::MemberStatistics) -> i64| {
        rows.iter()
            .map(|row| Point {
                timestamp: row.day_started_at,
                value: value(row),
            })
            .collect()
    };
    Ok(Snapshot {
        current_members: state.current_members(),
        member_count: points(|row| row.member_count),
        joins: points(|row| row.joins),
        leaves: points(|row| row.leaves),
        growth: points(|row| row.joins - row.leaves),
    })
}
