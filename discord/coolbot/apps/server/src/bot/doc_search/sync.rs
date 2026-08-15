use std::{sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use reqwest::header::{ETAG, IF_NONE_MATCH};
use serde::Deserialize;
use serenity::all::Context;
use tracing::{error, info};

use crate::{
    bot::{State, support_post},
    database::documentation::{self, Entry},
};

#[derive(Deserialize)]
struct RemoteEntry {
    name: String,
    link: String,
}

pub struct Outcome {
    pub updated: bool,
    pub count: usize,
    pub status: u16,
    pub etag: Option<String>,
}

pub fn start(ctx: Context, state: Arc<State>) {
    if state
        .documentation_worker_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    for (product, config) in &state.config.products {
        let Some(docs) = &config.documentation else {
            continue;
        };
        let product = product.clone();
        let interval = Duration::from_secs(docs.sync_minutes * 60);
        let ctx = ctx.clone();
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                if let Err(error) = run(&state, &product, "Scheduled sync").await {
                    error!(product = %product, %error, "Documentation synchronization failed");
                    support_post::report_error(
                        &ctx,
                        &state,
                        format!("Documentation sync failed for {product}: {error:#}"),
                    )
                    .await;
                }
                tokio::time::sleep(interval).await;
            }
        });
    }
}

pub async fn run(state: &State, product: &str, triggered_by: &str) -> Result<Outcome> {
    let result = run_inner(state, product).await;
    let (status, count, detail) = match &result {
        Ok(outcome) => (
            if outcome.updated {
                "updated"
            } else {
                "unchanged"
            },
            outcome.count,
            None,
        ),
        Err(error) => ("failed", 0, Some(format!("{error:#}"))),
    };
    documentation::record_sync(
        &state.database,
        product,
        status,
        count,
        triggered_by,
        detail.as_deref(),
    )
    .await?;
    state.notify_documentation_update();
    result
}

async fn run_inner(state: &State, product: &str) -> Result<Outcome> {
    let config = state
        .config
        .products
        .get(product)
        .and_then(|product| product.documentation.as_ref())
        .context("documentation is not configured for this product")?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(format!("coolbot/{}", env!("CARGO_PKG_VERSION")))
        .build()?;
    let current_etag = documentation::etag(&state.database, product).await?;
    let mut request = client.get(&config.index_url);
    if let Some(etag) = &current_etag {
        request = request.header(IF_NONE_MATCH, etag);
    }
    let response = request
        .send()
        .await
        .context("documentation request failed")?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(Outcome {
            updated: false,
            count: documentation::entries(&state.database, product)
                .await?
                .len(),
            status: status.as_u16(),
            etag: current_etag,
        });
    }
    let response = response
        .error_for_status()
        .context("documentation endpoint returned an error")?;
    let etag = response
        .headers()
        .get(ETAG)
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned);
    let remote: Vec<RemoteEntry> = response
        .json()
        .await
        .context("documentation index is invalid JSON")?;
    let mut entries = Vec::with_capacity(remote.len());
    for entry in remote {
        let name = entry.name.trim();
        let link = entry.link.trim();
        if name.is_empty() || !(link.starts_with("https://") || link.starts_with("http://")) {
            anyhow::bail!("documentation index contains an invalid entry");
        }
        if name.chars().count() > 100 {
            anyhow::bail!("documentation index contains a title longer than 100 characters");
        }
        entries.push(Entry {
            name: name.to_string(),
            link: link.to_string(),
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries.dedup_by(|a, b| a.name == b.name);
    documentation::replace(&state.database, product, &entries, etag.as_deref()).await?;
    info!(
        product,
        count = entries.len(),
        "Documentation index updated"
    );
    Ok(Outcome {
        updated: true,
        count: entries.len(),
        status: status.as_u16(),
        etag,
    })
}
