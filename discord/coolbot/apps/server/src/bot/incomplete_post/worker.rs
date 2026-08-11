use std::{sync::Arc, time::Duration};

use anyhow::Result;
use serenity::all::Context;
use tracing::{error, warn};

use crate::{
    bot::{State, support_post},
    database::incomplete_posts,
};

pub fn start(ctx: Context, state: Arc<State>) {
    if state
        .incomplete_worker_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    tokio::spawn(async move {
        loop {
            if let Err(error) = close_due(&ctx, &state).await {
                error!(%error, "Incomplete post worker failed");
                support_post::report_error(
                    &ctx,
                    &state,
                    format!("Incomplete post worker failed: {error:#}"),
                )
                .await;
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

async fn close_due(ctx: &Context, state: &State) -> Result<()> {
    for task in incomplete_posts::due(&state.database, super::unix_timestamp()?).await? {
        if let Err(error) = super::close(ctx, state, &task).await {
            warn!(thread_id = %task.thread_id, %error, "Incomplete post closure failed");
            support_post::report_error(
                ctx,
                state,
                format!(
                    "Incomplete post closure failed for post {}: {error:#}",
                    task.thread_id
                ),
            )
            .await;
        }
    }
    Ok(())
}
