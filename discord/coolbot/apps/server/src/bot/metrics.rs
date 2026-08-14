use std::{
    collections::VecDeque,
    sync::{Mutex, atomic::Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serenity::all::Context;
use tokio::sync::broadcast;
use tracing::warn;

use super::State;

const MINUTE_MILLIS: u64 = 60_000;
const RETENTION_MILLIS: u64 = 24 * 60 * MINUTE_MILLIS;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricPoint {
    timestamp: u64,
    value: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    client_latency: Option<u64>,
    gateway_latency: Option<u64>,
    rest_latency: Option<u64>,
    uptime_seconds: u64,
    session_age_seconds: u64,
    gateway_reconnects: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSnapshot {
    generated_at: u64,
    summary: StatsSummary,
    client_latency: Vec<MetricPoint>,
    gateway_latency: Vec<MetricPoint>,
    rest_latency: Vec<MetricPoint>,
    interactions: Vec<MetricPoint>,
    errors: Vec<MetricPoint>,
    rate_limit_hits: Vec<MetricPoint>,
}

pub struct Metrics {
    client_latency: Mutex<Series>,
    gateway_latency: Mutex<Series>,
    rest_latency: Mutex<Series>,
    interactions: Mutex<Series>,
    errors: Mutex<Series>,
    rate_limit_hits: Mutex<Series>,
    events: broadcast::Sender<()>,
}

impl Metrics {
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(32);
        Self {
            client_latency: Mutex::new(Series::default()),
            gateway_latency: Mutex::new(Series::default()),
            rest_latency: Mutex::new(Series::default()),
            interactions: Mutex::new(Series::default()),
            errors: Mutex::new(Series::default()),
            rate_limit_hits: Mutex::new(Series::default()),
            events,
        }
    }

    pub fn record_interaction(&self, latency: u64) {
        let now = unix_millis();
        self.client_latency
            .lock()
            .expect("client latency lock poisoned")
            .set(now, latency);
        self.interactions
            .lock()
            .expect("interactions lock poisoned")
            .increment(now);
        self.notify();
    }

    pub fn record_error(&self) {
        self.errors
            .lock()
            .expect("errors lock poisoned")
            .increment(unix_millis());
        self.notify();
    }

    pub fn snapshot(&self, state: &State, hours: f64) -> StatsSnapshot {
        let now = unix_millis();
        let cutoff = now.saturating_sub((hours.clamp(0.5, 24.0) * 3_600_000.0) as u64);
        StatsSnapshot {
            generated_at: now,
            summary: StatsSummary {
                client_latency: self
                    .client_latency
                    .lock()
                    .expect("client latency lock poisoned")
                    .latest(),
                gateway_latency: self
                    .gateway_latency
                    .lock()
                    .expect("gateway latency lock poisoned")
                    .latest(),
                rest_latency: self
                    .rest_latency
                    .lock()
                    .expect("REST latency lock poisoned")
                    .latest(),
                uptime_seconds: state.started_at.elapsed().as_secs(),
                session_age_seconds: state
                    .session_started_at
                    .read()
                    .expect("session age lock poisoned")
                    .elapsed()
                    .as_secs(),
                gateway_reconnects: state.reconnects.load(Ordering::Relaxed),
            },
            client_latency: self
                .client_latency
                .lock()
                .expect("client latency lock poisoned")
                .since(cutoff),
            gateway_latency: self
                .gateway_latency
                .lock()
                .expect("gateway latency lock poisoned")
                .since(cutoff),
            rest_latency: self
                .rest_latency
                .lock()
                .expect("REST latency lock poisoned")
                .since(cutoff),
            interactions: self
                .interactions
                .lock()
                .expect("interactions lock poisoned")
                .since(cutoff),
            errors: self
                .errors
                .lock()
                .expect("errors lock poisoned")
                .since(cutoff),
            rate_limit_hits: self
                .rate_limit_hits
                .lock()
                .expect("rate limit lock poisoned")
                .since(cutoff),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.events.subscribe()
    }

    fn notify(&self) {
        let _ = self.events.send(());
    }
}

pub fn start(ctx: Context, state: std::sync::Arc<State>) {
    if state.metrics_worker_started.swap(true, Ordering::AcqRel) {
        return;
    }
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let now = unix_millis();
            if let Some(latency) = gateway_latency(&ctx, &state).await {
                state
                    .metrics
                    .gateway_latency
                    .lock()
                    .expect("gateway latency lock poisoned")
                    .set(now, latency);
            }
            let started = std::time::Instant::now();
            match ctx.http.get_current_user().await {
                Ok(_) => state
                    .metrics
                    .rest_latency
                    .lock()
                    .expect("REST latency lock poisoned")
                    .set(now, started.elapsed().as_millis() as u64),
                Err(error) => {
                    state.metrics.record_error();
                    warn!(%error, "Failed to sample Discord REST latency");
                }
            }
            state.metrics.notify();
        }
    });
}

pub fn record_interaction(state: &State, interaction_id: u64) {
    const DISCORD_EPOCH_MILLIS: u64 = 1_420_070_400_000;
    let created_at = (interaction_id >> 22) + DISCORD_EPOCH_MILLIS;
    state
        .metrics
        .record_interaction(unix_millis().saturating_sub(created_at));
}

pub fn record_error(state: &State) {
    state.metrics.record_error();
}

async fn gateway_latency(ctx: &Context, state: &State) -> Option<u64> {
    let manager = state.shard_manager.get()?;
    let runners = manager.runners.lock().await;
    runners
        .get(&ctx.shard_id)
        .and_then(|runner| runner.latency)
        .map(|latency| latency.as_millis() as u64)
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Default)]
struct Series {
    points: VecDeque<MetricPoint>,
}

impl Series {
    fn set(&mut self, timestamp: u64, value: u64) {
        let timestamp = timestamp / MINUTE_MILLIS * MINUTE_MILLIS;
        if let Some(point) = self
            .points
            .back_mut()
            .filter(|point| point.timestamp == timestamp)
        {
            point.value = value;
        } else {
            self.points.push_back(MetricPoint { timestamp, value });
        }
        self.prune(timestamp);
    }

    fn increment(&mut self, timestamp: u64) {
        let timestamp = timestamp / MINUTE_MILLIS * MINUTE_MILLIS;
        if let Some(point) = self
            .points
            .back_mut()
            .filter(|point| point.timestamp == timestamp)
        {
            point.value += 1;
        } else {
            self.points.push_back(MetricPoint {
                timestamp,
                value: 1,
            });
        }
        self.prune(timestamp);
    }

    fn latest(&self) -> Option<u64> {
        self.points.back().map(|point| point.value)
    }

    fn since(&self, cutoff: u64) -> Vec<MetricPoint> {
        self.points
            .iter()
            .filter(|point| point.timestamp >= cutoff)
            .cloned()
            .collect()
    }

    fn prune(&mut self, now: u64) {
        let cutoff = now.saturating_sub(RETENTION_MILLIS);
        while self
            .points
            .front()
            .is_some_and(|point| point.timestamp < cutoff)
        {
            self.points.pop_front();
        }
    }
}
