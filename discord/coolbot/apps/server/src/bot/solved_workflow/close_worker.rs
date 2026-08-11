use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};
use serenity::all::{Channel, Context, EditThread};
use tracing::{error, warn};

use crate::{
    bot::{State, support_post},
    database::closures,
};

pub fn start(ctx: Context, state: Arc<State>) {
    if state.closure_worker_started.swap(true, Ordering::AcqRel) {
        return;
    }
    tokio::spawn(async move {
        loop {
            if let Err(error) = close_due_posts(&ctx, &state).await {
                error!(%error, "Scheduled post closure worker failed");
                support_post::report_error(
                    &ctx,
                    &state,
                    format!("Scheduled post closure worker failed: {error:#}"),
                )
                .await;
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

async fn close_due_posts(ctx: &Context, state: &State) -> Result<()> {
    let now = unix_timestamp()?;
    for thread_id in closures::due(&state.database, now).await? {
        if let Err(error) = close_post(ctx, state, thread_id).await {
            warn!(%thread_id, %error, "Scheduled post closure failed");
            support_post::report_error(
                ctx,
                state,
                format!("Scheduled closure failed for post {thread_id}: {error:#}"),
            )
            .await;
        }
    }
    Ok(())
}

async fn close_post(
    ctx: &Context,
    state: &State,
    thread_id: serenity::all::ChannelId,
) -> Result<()> {
    let _guard = state.tag_automation_lock.lock().await;
    let channel = thread_id
        .to_channel(&ctx.http)
        .await
        .context("failed to load scheduled post")?;
    let Channel::Guild(thread) = channel else {
        closures::cancel(&state.database, thread_id).await?;
        return Ok(());
    };
    let Some(parent_id) = thread.parent_id else {
        closures::cancel(&state.database, thread_id).await?;
        return Ok(());
    };
    let Some(forum) = state.config.forum_for_channel(parent_id) else {
        closures::cancel(&state.database, thread_id).await?;
        return Ok(());
    };
    if forum.ignores_post(thread.id) || !thread.applied_tags.contains(&forum.solved_tag_id()?) {
        closures::cancel(&state.database, thread_id).await?;
        return Ok(());
    }

    thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .locked(true)
                .archived(true)
                .audit_log_reason("Automatically closed one hour after being solved"),
        )
        .await
        .context("failed to close and lock solved post")?;
    closures::cancel(&state.database, thread_id).await?;
    Ok(())
}

fn unix_timestamp() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system time is before Unix epoch")?
        .as_secs() as i64)
}
