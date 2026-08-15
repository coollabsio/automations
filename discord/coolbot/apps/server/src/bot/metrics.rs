use std::{
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};
use serde::Serialize;
use serenity::all::Context;
use sqlx::{Row, SqlitePool};
use tokio::sync::broadcast;
use tracing::{error, warn};

use super::State;

const MINUTE_MILLIS: u64 = 60_000;
const EMPTY: u64 = u64::MAX;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricPoint {
    timestamp: u64,
    value: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    event_processing_time: Option<u64>,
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
    event_processing_time: Vec<MetricPoint>,
    gateway_latency: Vec<MetricPoint>,
    rest_latency: Vec<MetricPoint>,
    events_received: Vec<MetricPoint>,
    errors: Vec<MetricPoint>,
    rate_limit_hits: Vec<MetricPoint>,
}

#[derive(Clone, Copy, Default)]
struct ProcessingAggregate {
    sum: u64,
    count: u64,
}

pub struct Metrics {
    database: SqlitePool,
    event_processing: Mutex<ProcessingAggregate>,
    gateway_latency: AtomicU64,
    rest_latency: AtomicU64,
    events_received: AtomicU64,
    errors: AtomicU64,
    rate_limit_hits: AtomicU64,
    updates: broadcast::Sender<()>,
}

impl Metrics {
    pub fn new(database: SqlitePool) -> Self {
        let (updates, _) = broadcast::channel(32);
        Self {
            database,
            event_processing: Mutex::new(ProcessingAggregate::default()),
            gateway_latency: AtomicU64::new(EMPTY),
            rest_latency: AtomicU64::new(EMPTY),
            events_received: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            rate_limit_hits: AtomicU64::new(0),
            updates,
        }
    }

    pub async fn snapshot(&self, state: &State, hours: f64) -> Result<StatsSnapshot> {
        let now = unix_millis();
        let cutoff = now.saturating_sub((hours.clamp(0.5, 24.0) * 3_600_000.0) as u64);
        let rows = sqlx::query(
            "SELECT metric, bucket_started_at, value, sample_count FROM metric_samples WHERE bucket_started_at >= ? ORDER BY bucket_started_at",
        )
        .bind(cutoff as i64)
        .fetch_all(&self.database)
        .await
        .context("failed to load persisted bot metrics")?;

        let mut event_processing_time = Vec::new();
        let mut gateway_latency = Vec::new();
        let mut rest_latency = Vec::new();
        let mut events_received = Vec::new();
        let mut errors = Vec::new();
        let mut rate_limit_hits = Vec::new();
        for row in rows {
            let point = MetricPoint {
                timestamp: row.get::<i64, _>("bucket_started_at") as u64,
                value: row.get::<i64, _>("value") as u64,
            };
            match row.get::<String, _>("metric").as_str() {
                "event_processing_time" => {
                    let count = row.get::<i64, _>("sample_count").max(1) as u64;
                    event_processing_time.push(MetricPoint {
                        timestamp: point.timestamp,
                        value: point.value / count,
                    });
                }
                "gateway_latency" => gateway_latency.push(point),
                "rest_latency" => rest_latency.push(point),
                "events_received" => events_received.push(point),
                "errors" => errors.push(point),
                "rate_limit_hits" => rate_limit_hits.push(point),
                _ => {}
            }
        }

        Ok(StatsSnapshot {
            generated_at: now,
            summary: StatsSummary {
                event_processing_time: latest(&event_processing_time),
                gateway_latency: latest(&gateway_latency),
                rest_latency: latest(&rest_latency),
                uptime_seconds: state.started_at.elapsed().as_secs(),
                session_age_seconds: state
                    .session_started_at
                    .read()
                    .expect("session age lock poisoned")
                    .elapsed()
                    .as_secs(),
                gateway_reconnects: state.reconnects.load(Ordering::Relaxed),
            },
            event_processing_time,
            gateway_latency,
            rest_latency,
            events_received,
            errors,
            rate_limit_hits,
        })
    }

    async fn flush(&self) -> Result<()> {
        let bucket = unix_millis() / MINUTE_MILLIS * MINUTE_MILLIS;
        let counts = [
            (
                "events_received",
                &self.events_received,
                self.events_received.load(Ordering::Relaxed),
            ),
            ("errors", &self.errors, self.errors.load(Ordering::Relaxed)),
            (
                "rate_limit_hits",
                &self.rate_limit_hits,
                self.rate_limit_hits.load(Ordering::Relaxed),
            ),
        ];
        let event_processing = *self
            .event_processing
            .lock()
            .expect("event processing lock poisoned");
        let latencies = [
            (
                "gateway_latency",
                &self.gateway_latency,
                self.gateway_latency.load(Ordering::Relaxed),
            ),
            (
                "rest_latency",
                &self.rest_latency,
                self.rest_latency.load(Ordering::Relaxed),
            ),
        ];
        let mut transaction = self.database.begin().await?;
        if event_processing.count > 0 {
            sqlx::query("INSERT INTO metric_samples (metric, bucket_started_at, value, sample_count) VALUES ('event_processing_time', ?, ?, ?) ON CONFLICT(metric, bucket_started_at) DO UPDATE SET value = value + excluded.value, sample_count = sample_count + excluded.sample_count")
                .bind(bucket as i64).bind(event_processing.sum as i64).bind(event_processing.count as i64).execute(&mut *transaction).await?;
        }
        for (metric, _, value) in counts {
            if value > 0 {
                sqlx::query("INSERT INTO metric_samples (metric, bucket_started_at, value) VALUES (?, ?, ?) ON CONFLICT(metric, bucket_started_at) DO UPDATE SET value = value + excluded.value")
                    .bind(metric).bind(bucket as i64).bind(value as i64).execute(&mut *transaction).await?;
            }
        }
        for (metric, _, value) in latencies {
            if value != EMPTY {
                sqlx::query("INSERT INTO metric_samples (metric, bucket_started_at, value) VALUES (?, ?, ?) ON CONFLICT(metric, bucket_started_at) DO UPDATE SET value = excluded.value")
                    .bind(metric).bind(bucket as i64).bind(value as i64).execute(&mut *transaction).await?;
            }
        }
        transaction.commit().await?;
        if event_processing.count > 0 {
            let mut current = self
                .event_processing
                .lock()
                .expect("event processing lock poisoned");
            current.sum -= event_processing.sum;
            current.count -= event_processing.count;
        }
        for (_, counter, value) in counts {
            if value > 0 {
                counter.fetch_sub(value, Ordering::Relaxed);
            }
        }
        for (_, latency, value) in latencies {
            if value != EMPTY {
                let _ =
                    latency.compare_exchange(value, EMPTY, Ordering::Relaxed, Ordering::Relaxed);
            }
        }
        let _ = self.updates.send(());
        Ok(())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<()> {
        self.updates.subscribe()
    }
}

pub fn start(ctx: Context, state: std::sync::Arc<State>) {
    if state.metrics_worker_started.swap(true, Ordering::AcqRel) {
        return;
    }
    tokio::spawn(async move {
        let mut flush_interval = tokio::time::interval(Duration::from_secs(10));
        let mut latency_interval = tokio::time::interval(Duration::from_secs(60));
        latency_interval.tick().await;
        loop {
            tokio::select! {
                _ = flush_interval.tick() => {
                    if let Err(error) = state.metrics.flush().await {
                        error!(%error, "Failed to persist bot metrics");
                    }
                }
                _ = latency_interval.tick() => sample_latencies(&ctx, &state).await,
            }
        }
    });
}

async fn sample_latencies(ctx: &Context, state: &State) {
    if let Some(latency) = gateway_latency(ctx, state).await {
        state
            .metrics
            .gateway_latency
            .store(latency, Ordering::Relaxed);
    }
    let started = std::time::Instant::now();
    match ctx.http.get_current_user().await {
        Ok(_) => state
            .metrics
            .rest_latency
            .store(started.elapsed().as_millis() as u64, Ordering::Relaxed),
        Err(error) => {
            state.metrics.errors.fetch_add(1, Ordering::Relaxed);
            warn!(%error, "Failed to sample Discord REST latency");
        }
    }
}

pub fn track_event_processing(state: &State) -> EventProcessingTimer<'_> {
    EventProcessingTimer {
        metrics: &state.metrics,
        started_at: Instant::now(),
    }
}

pub struct EventProcessingTimer<'a> {
    metrics: &'a Metrics,
    started_at: Instant,
}

impl Drop for EventProcessingTimer<'_> {
    fn drop(&mut self) {
        let elapsed = self.started_at.elapsed().as_micros().div_ceil(1_000).max(1) as u64;
        let mut aggregate = self
            .metrics
            .event_processing
            .lock()
            .expect("event processing lock poisoned");
        aggregate.sum += elapsed;
        aggregate.count += 1;
    }
}

pub fn record_received_event(state: &State) {
    state
        .metrics
        .events_received
        .fetch_add(1, Ordering::Relaxed);
}
pub fn record_error(state: &State) {
    state.metrics.errors.fetch_add(1, Ordering::Relaxed);
}
pub fn record_rate_limit(state: &State) {
    state
        .metrics
        .rate_limit_hits
        .fetch_add(1, Ordering::Relaxed);
}

async fn gateway_latency(ctx: &Context, state: &State) -> Option<u64> {
    let manager = state.shard_manager.get()?;
    let runners = manager.runners.lock().await;
    runners
        .get(&ctx.shard_id)
        .and_then(|runner| runner.latency)
        .map(|latency| latency.as_millis() as u64)
}

fn latest(points: &[MetricPoint]) -> Option<u64> {
    points.last().map(|point| point.value)
}
fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
