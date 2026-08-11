use std::{sync::Arc, time::Duration};

use serenity::all::{ActivityData, Context};
use tracing::debug;

use crate::{bot::State, config::ActivityType};

pub fn apply(ctx: &Context, state: &State) {
    let activity = &state.config.presence.activity;
    let activity = match activity.kind {
        ActivityType::Playing => ActivityData::playing(&activity.text),
        ActivityType::Watching => ActivityData::watching(&activity.text),
        ActivityType::Listening => ActivityData::listening(&activity.text),
        ActivityType::Competing => ActivityData::competing(&activity.text),
    };

    ctx.set_presence(Some(activity), state.config.presence.online_status());
}

pub fn start_reconciler(ctx: Context, state: Arc<State>) {
    if state
        .presence_reconciler_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }

    tokio::spawn(async move {
        let duration = Duration::from_secs(state.config.presence.reconcile_minutes * 60);
        let mut interval = tokio::time::interval(duration);
        interval.tick().await;

        loop {
            interval.tick().await;
            apply(&ctx, &state);
            debug!("Reapplied configured Discord presence");
        }
    });
}
