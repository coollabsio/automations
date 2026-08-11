use std::sync::{Arc, atomic::Ordering};

use serenity::{
    all::{Context, EventHandler, Interaction, Ready},
    async_trait,
};
use tracing::{error, info, warn};

use crate::bot::{Handler, commands, presence, startup};

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        presence::apply(&ctx, &self.state);
        presence::start_reconciler(ctx.clone(), Arc::clone(&self.state));

        if self.state.initialized.swap(true, Ordering::AcqRel) {
            self.state.reconnects.fetch_add(1, Ordering::Relaxed);
            *self
                .state
                .session_started_at
                .write()
                .expect("session age lock poisoned") = std::time::Instant::now();
            info!(user = %ready.user.name, "Discord gateway became ready again");
            return;
        }

        if !ready
            .guilds
            .iter()
            .any(|guild| guild.id == self.state.guild_id)
        {
            error!(guild_id = %self.state.guild_id, "Configured guild is unavailable to the bot");
            return;
        }

        info!(user = %ready.user.name, guild_id = %self.state.guild_id, "Discord bot is ready");

        if self.state.config.commands.sync {
            if let Err(error) = commands::sync(&ctx.http, self.state.guild_id).await {
                error!(%error, "Command synchronization failed");
            }
        } else {
            warn!("Command synchronization is disabled by configuration");
        }

        if let Err(error) = startup::send(&ctx, &ready, &self.state).await {
            error!(%error, "Startup log failed");
        }
    }

    async fn resume(&self, ctx: Context, _: serenity::all::ResumedEvent) {
        self.state.reconnects.fetch_add(1, Ordering::Relaxed);
        *self
            .state
            .session_started_at
            .write()
            .expect("session age lock poisoned") = std::time::Instant::now();
        presence::apply(&ctx, &self.state);
        info!("Discord gateway session resumed");
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Command(command) = interaction else {
            return;
        };

        if let Err(error) = commands::handle(&ctx, &command, &self.state).await {
            error!(command = %command.data.name, %error, "Command execution failed");
        }
    }
}
