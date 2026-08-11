use std::sync::{Arc, atomic::Ordering};

use serenity::{
    all::{Context, EventHandler, Interaction, Message, Ready},
    async_trait,
};
use tracing::{error, info, warn};

use crate::bot::{
    Handler, commands, presence, solved_workflow, startup, suggest_solved, support_post,
    tag_automation,
};

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        let _ = self.state.user_id.set(ready.user.id);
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
        solved_workflow::start_closure_worker(ctx.clone(), Arc::clone(&self.state));

        if self.state.config.commands.sync {
            if let Err(error) = commands::sync(&ctx.http, self.state.guild_id).await {
                error!(%error, "Command synchronization failed");
            }
        } else {
            warn!("Command synchronization is disabled by configuration");
        }

        if let Err(error) = startup::send(&ctx, &self.state).await {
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
        match interaction {
            Interaction::Command(command) => {
                if let Err(error) = commands::handle(&ctx, &command, &self.state).await {
                    error!(command = %command.data.name, %error, "Command execution failed");
                }
            }
            Interaction::Component(component) => {
                if let Err(error) =
                    support_post::handle_selection(&ctx, &component, &self.state).await
                {
                    error!(%error, "Support post selection failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Support post selection failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = solved_workflow::component(&ctx, &component, &self.state).await
                {
                    error!(%error, "Solved workflow interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Solved workflow interaction failed: {error:#}"),
                    )
                    .await;
                }
            }
            _ => {}
        }
    }

    async fn message(&self, ctx: Context, message: Message) {
        if let Err(error) = support_post::handle_message(&ctx, &message, &self.state).await {
            error!(message_id = %message.id, %error, "Support post trigger failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!("Support post trigger {} failed: {error:#}", message.id),
            )
            .await;
        }
        if let Err(error) = tag_automation::handle_message(&ctx, &message, &self.state).await {
            error!(message_id = %message.id, %error, "Support post tag automation failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Support post tag automation failed for message {}: {error:#}",
                    message.id
                ),
            )
            .await;
        }
        if let Err(error) = suggest_solved::handle_message(&ctx, &message, &self.state).await {
            error!(message_id = %message.id, %error, "Solved suggestion failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Solved suggestion failed for message {}: {error:#}",
                    message.id
                ),
            )
            .await;
        }
    }
}
