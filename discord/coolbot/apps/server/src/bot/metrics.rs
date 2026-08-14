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
    events_received: Vec<MetricPoint>,
    errors: Vec<MetricPoint>,
    rate_limit_hits: Vec<MetricPoint>,
}

pub struct Metrics {
    client_latency: Mutex<Series>,
    gateway_latency: Mutex<Series>,
    rest_latency: Mutex<Series>,
    events_received: Mutex<Series>,
    errors: Mutex<Series>,
    rate_limit_hits: Mutex<Series>,
    updates: broadcast::Sender<()>,
}

impl Metrics {
    pub fn new() -> Self {
        let (updates, _) = broadcast::channel(32);
        Self {
            client_latency: Mutex::new(Series::default()),
            gateway_latency: Mutex::new(Series::default()),
            rest_latency: Mutex::new(Series::default()),
            events_received: Mutex::new(Series::default()),
            errors: Mutex::new(Series::default()),
            rate_limit_hits: Mutex::new(Series::default()),
            updates,
        }
    }

    pub fn record_client_latency(&self, latency: u64) {
        let now = unix_millis();
        self.client_latency
            .lock()
            .expect("client latency lock poisoned")
            .push(now, latency);
        self.notify();
    }

    pub fn record_received_event(&self) {
        self.events_received
            .lock()
            .expect("received events lock poisoned")
            .increment(unix_millis());
        self.notify();
    }

    pub fn record_error(&self) {
        self.errors
            .lock()
            .expect("errors lock poisoned")
            .increment(unix_millis());
        self.notify();
    }

    pub fn record_rate_limit(&self) {
        self.rate_limit_hits
            .lock()
            .expect("rate limit lock poisoned")
            .increment(unix_millis());
        self.notify();
    }

    pub fn snapshot(&self, state: &State, hours: f64) -> StatsSnapshot {
        let now = unix_millis();
        let cutoff = now.saturating_sub((hours.clamp(0.5, 24.0) * 3_600_000.0) as u64);
        let (client_latency, latest_client_latency) = snapshot_series(&self.client_latency, cutoff);
        let (gateway_latency, latest_gateway_latency) =
            snapshot_series(&self.gateway_latency, cutoff);
        let (rest_latency, latest_rest_latency) = snapshot_series(&self.rest_latency, cutoff);
        let (events_received, _) = snapshot_series(&self.events_received, cutoff);
        let (errors, _) = snapshot_series(&self.errors, cutoff);
        let (rate_limit_hits, _) = snapshot_series(&self.rate_limit_hits, cutoff);
        StatsSnapshot {
            generated_at: now,
            summary: StatsSummary {
                client_latency: latest_client_latency,
                gateway_latency: latest_gateway_latency,
                rest_latency: latest_rest_latency,
                uptime_seconds: state.started_at.elapsed().as_secs(),
                session_age_seconds: state
                    .session_started_at
                    .read()
                    .expect("session age lock poisoned")
                    .elapsed()
                    .as_secs(),
                gateway_reconnects: state.reconnects.load(Ordering::Relaxed),
            },
            client_latency,
            gateway_latency,
            rest_latency,
            events_received,
            errors,
            rate_limit_hits,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.updates.subscribe()
    }

    fn notify(&self) {
        let _ = self.updates.send(());
    }
}

fn snapshot_series(series: &Mutex<Series>, cutoff: u64) -> (Vec<MetricPoint>, Option<u64>) {
    let series = series.lock().expect("metric series lock poisoned");
    (series.since(cutoff), series.latest())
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

pub fn record_client_latency(state: &State, interaction_id: u64) {
    const DISCORD_EPOCH_MILLIS: u64 = 1_420_070_400_000;
    let created_at = (interaction_id >> 22) + DISCORD_EPOCH_MILLIS;
    state
        .metrics
        .record_client_latency(unix_millis().saturating_sub(created_at));
}

pub fn record_received_event(state: &State) {
    state.metrics.record_received_event();
}

pub fn record_error(state: &State) {
    state.metrics.record_error();
}

pub fn record_rate_limit(state: &State) {
    state.metrics.record_rate_limit();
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
    fn push(&mut self, timestamp: u64, value: u64) {
        self.points.push_back(MetricPoint { timestamp, value });
        self.prune(timestamp);
    }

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
