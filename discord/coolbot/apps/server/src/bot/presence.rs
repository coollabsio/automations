use std::{sync::Arc, time::Duration};

use serenity::all::{ActivityData, Context};
use tracing::debug;

use crate::{
    bot::State,
    config::{ActivityType, PresenceConfig},
};

pub fn apply(ctx: &Context, state: &State) {
    apply_config(ctx, &state.config.coolbot.presence);
}

pub fn apply_modmail(ctx: &Context, state: &State) {
    apply_config(ctx, &state.config.modmail.presence);
}

fn apply_config(ctx: &Context, presence: &PresenceConfig) {
    let activity = &presence.activity;
    let activity = match activity.kind {
        ActivityType::Playing => ActivityData::playing(&activity.text),
        ActivityType::Watching => ActivityData::watching(&activity.text),
        ActivityType::Listening => ActivityData::listening(&activity.text),
        ActivityType::Competing => ActivityData::competing(&activity.text),
    };

    ctx.set_presence(Some(activity), presence.online_status());
}

pub fn start_modmail_reconciler(ctx: Context, state: Arc<State>) {
    if state
        .modmail_presence_reconciler_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }

    tokio::spawn(async move {
        let duration = Duration::from_secs(state.config.modmail.presence.reconcile_minutes * 60);
        let mut interval = tokio::time::interval(duration);
        interval.tick().await;

        loop {
            interval.tick().await;
            apply_modmail(&ctx, &state);
            debug!("Reapplied configured Modmail presence");
        }
    });
}

pub fn start_reconciler(ctx: Context, state: Arc<State>) {
    if state
        .presence_reconciler_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }

    tokio::spawn(async move {
        let duration = Duration::from_secs(state.config.coolbot.presence.reconcile_minutes * 60);
        let mut interval = tokio::time::interval(duration);
        interval.tick().await;

        loop {
            interval.tick().await;
            apply(&ctx, &state);
            debug!("Reapplied configured Discord presence");
        }
    });
}
