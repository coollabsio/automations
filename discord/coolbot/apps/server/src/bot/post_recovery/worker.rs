use std::{sync::Arc, time::Duration};

use anyhow::Result;
use serenity::all::Context;
use tracing::{error, warn};

use crate::{
    bot::{State, support_post},
    database::recovery,
};

pub fn start(ctx: Context, state: Arc<State>) {
    if state
        .recovery_worker_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    tokio::spawn(async move {
        if let Err(error) = super::remember_active_owners(&ctx, &state).await {
            warn!(%error, "Active support post owner backfill failed");
        }
        loop {
            if let Err(error) = close_due(&ctx, &state).await {
                error!(%error, "Post recovery worker failed");
                support_post::report_error(
                    &ctx,
                    &state,
                    format!("Post recovery worker failed: {error:#}"),
                )
                .await;
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

async fn close_due(ctx: &Context, state: &State) -> Result<()> {
    for task in recovery::due(&state.database, super::unix_timestamp()?).await? {
        if let Err(error) = super::close(ctx, state, &task).await {
            warn!(thread_id = %task.thread_id, %error, "Automatic post recovery closure failed");
            support_post::report_error(
                ctx,
                state,
                format!(
                    "Automatic recovery closure failed for post {}: {error:#}",
                    task.thread_id
                ),
            )
            .await;
        }
    }
    Ok(())
}
