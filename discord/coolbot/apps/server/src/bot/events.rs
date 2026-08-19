use std::sync::{Arc, atomic::Ordering};

use serenity::{
    all::{
        ChannelId, Context, EventHandler, Guild, GuildId, Interaction, Member, Message, MessageId,
        MessageUpdateEvent, Ready, User,
    },
    async_trait,
    http::RatelimitInfo,
};
use tracing::{error, info, warn};

use crate::bot::{
    Handler, automation, commands, contributor_role, developer_review, doc_search, honeypot,
    incomplete_post, metrics, onboarding, paging, post_recovery, presence, private_details,
    self_roles, sensitive, solved_workflow, startup, suggest_solved, support_index, support_post,
    tag_automation, verification,
};

#[async_trait]
impl EventHandler for Handler {
    async fn guild_create(&self, _: Context, guild: Guild, _: Option<bool>) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if guild.id != self.state.guild_id {
            return;
        }
        self.state.set_guild_name(guild.name.clone());
        self.state.set_current_members(guild.member_count);
        match crate::database::member_statistics::set_count(
            &self.state.database,
            guild.member_count,
        )
        .await
        {
            Ok(()) => self.state.notify_member_update(),
            Err(error) => error!(%error, "Initial member count update failed"),
        }
    }

    async fn guild_member_addition(&self, _: Context, new_member: Member) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if new_member.guild_id != self.state.guild_id {
            return;
        }
        let count = self.state.member_joined();
        match crate::database::member_statistics::record_join(&self.state.database, count).await {
            Ok(()) => self.state.notify_member_update(),
            Err(error) => {
                error!(user_id = %new_member.user.id, %error, "Member join statistics update failed")
            }
        }
    }

    async fn guild_member_update(
        &self,
        _: Context,
        _: Option<Member>,
        _: Option<Member>,
        event: serenity::all::GuildMemberUpdateEvent,
    ) {
        metrics::record_received_event(&self.state);
        if event.guild_id != self.state.guild_id || !self.state.config.contributors.enabled {
            return;
        }
        let Ok(role_id) = self.state.config.contributors.role_id() else {
            return;
        };
        let result = if event.roles.contains(&role_id) {
            crate::database::contributors::record_manual(
                &self.state.database,
                event.user.id,
                event.user.display_name(),
                event.user.avatar_url().as_deref(),
            )
            .await
        } else {
            crate::database::contributors::remove_claim(&self.state.database, event.user.id).await
        };
        if let Err(error) = result {
            error!(user_id = %event.user.id, %error, "Contributor role holder update failed");
        } else {
            self.state.notify_contributor_update();
        }
    }

    async fn ratelimit(&self, data: RatelimitInfo) {
        metrics::record_received_event(&self.state);
        metrics::record_rate_limit(&self.state);
        warn!(path = %data.path, timeout_ms = data.timeout.as_millis(), global = data.global, "Discord REST rate limit reached");
    }

    async fn ready(&self, ctx: Context, ready: Ready) {
        metrics::record_received_event(&self.state);
        let _ = self.state.user_id.set(ready.user.id);
        self.state.set_dashboard_context(ctx.clone());
        presence::apply(&ctx, &self.state);
        presence::start_reconciler(ctx.clone(), Arc::clone(&self.state));
        metrics::start(ctx.clone(), Arc::clone(&self.state));
        if let Err(error) = sensitive::initialize(&ctx, Arc::clone(&self.state)).await {
            error!(%error, "Sensitive scanner initialization failed");
        }
        if let Err(error) = automation::initialize(&self.state).await {
            error!(%error, "Message automation initialization failed");
        }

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
        incomplete_post::start(ctx.clone(), Arc::clone(&self.state));
        post_recovery::start(ctx.clone(), Arc::clone(&self.state));
        doc_search::start(ctx.clone(), Arc::clone(&self.state));
        paging::start(ctx.clone(), Arc::clone(&self.state));
        contributor_role::start(Arc::clone(&self.state));
        if let Err(error) = honeypot::ensure_warning(&ctx, &self.state).await {
            error!(%error, "Honeypot warning message update failed");
        }
        if let Err(error) = verification::ensure_panel(&ctx, &self.state).await {
            error!(%error, "Verification panel update failed");
        }
        support_post::validate_webhooks(&ctx, &self.state).await;
        if let Err(error) = support_index::backfill_active(&ctx, &self.state).await {
            error!(%error, "Active support post backfill failed");
        }

        if self.state.config.commands.sync {
            match commands::sync(&ctx.http, self.state.guild_id).await {
                Ok(registered) => self.state.set_registered_commands(registered),
                Err(error) => error!(%error, "Command synchronization failed"),
            }
        } else {
            warn!("Command synchronization is disabled by configuration");
        }

        if let Err(error) = startup::send(&ctx, &self.state).await {
            error!(%error, "Startup log failed");
        }
    }

    async fn resume(&self, ctx: Context, _: serenity::all::ResumedEvent) {
        metrics::record_received_event(&self.state);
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
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        match interaction {
            Interaction::Command(command) => {
                let started_at = std::time::Instant::now();
                let result = commands::handle(&ctx, &command, &self.state).await;
                if let Err(error) = crate::database::command_statistics::record(
                    &self.state.database,
                    &command.data.name,
                    result.is_ok(),
                    started_at.elapsed().as_millis() as u64,
                )
                .await
                {
                    error!(command = %command.data.name, %error, "Command statistics update failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!(
                            "Command /{} statistics update failed: {error:#}",
                            command.data.name
                        ),
                    )
                    .await;
                } else {
                    self.state.notify_command_update();
                }
                if result.is_ok() {
                    self.state.notify_post_update();
                }
                if let Err(error) = result {
                    error!(command = %command.data.name, %error, "Command execution failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Command /{} failed: {error:#}", command.data.name),
                    )
                    .await;
                }
            }
            Interaction::Autocomplete(command) => {
                if let Err(error) = doc_search::autocomplete(&ctx, &command, &self.state).await {
                    error!(%error, "Documentation autocomplete failed");
                }
            }
            Interaction::Component(component) => {
                if let Err(error) = verification::component(&ctx, &component, &self.state).await {
                    error!(%error, "Verification interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Verification interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = onboarding::component(&ctx, &component, &self.state).await {
                    error!(%error, "Onboarding interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Onboarding interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = self_roles::component(&ctx, &component, &self.state).await {
                    error!(%error, "Self-role interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Self-role interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = contributor_role::component(&ctx, &component).await {
                    error!(%error, "Contributor role interaction failed");
                }
                if let Err(error) = honeypot::component(&ctx, &component).await {
                    error!(%error, "Honeypot counter interaction failed");
                }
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
                if let Err(error) = post_recovery::component(&ctx, &component, &self.state).await {
                    error!(%error, "Post recovery interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Post recovery interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = incomplete_post::component(&ctx, &component, &self.state).await
                {
                    error!(%error, "Incomplete post interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Incomplete post interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = developer_review::component(&ctx, &component, &self.state).await
                {
                    error!(%error, "Developer review interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Developer review interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = private_details::component(&ctx, &component, &self.state).await
                {
                    error!(%error, "Private details interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Private details interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = doc_search::component(&ctx, &component, &self.state).await {
                    error!(%error, "Documentation search interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Documentation search interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = paging::component(&ctx, &component, &self.state).await {
                    error!(%error, "Paging interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Paging interaction failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) =
                    crate::bot::move_to_community::component(&ctx, &component, &self.state).await
                {
                    error!(%error, "Move-to-community interaction failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Move-to-community interaction failed: {error:#}"),
                    )
                    .await;
                }
                self.state.notify_post_update();
            }
            Interaction::Modal(modal) => {
                if let Err(error) = contributor_role::modal(&ctx, &modal, &self.state).await {
                    error!(%error, "Contributor role verification failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Contributor role verification failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = developer_review::modal(&ctx, &modal, &self.state).await {
                    error!(%error, "Developer review submission failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Developer review submission failed: {error:#}"),
                    )
                    .await;
                }
                if let Err(error) = private_details::modal(&ctx, &modal, &self.state).await {
                    error!(%error, "Private details submission failed");
                    support_post::report_error(
                        &ctx,
                        &self.state,
                        format!("Private details submission failed: {error:#}"),
                    )
                    .await;
                }
                self.state.notify_post_update();
            }
            _ => {}
        }
    }

    async fn message(&self, ctx: Context, message: Message) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        match honeypot::handle_message(&ctx, &message, &self.state).await {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                error!(message_id = %message.id, %error, "Honeypot moderation failed");
                support_post::report_error(
                    &ctx,
                    &self.state,
                    format!(
                        "Honeypot moderation failed for message {}: {error:#}",
                        message.id
                    ),
                )
                .await;
                return;
            }
        }
        match self_roles::handle_message(&ctx, &message, &self.state).await {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                error!(message_id = %message.id, %error, "Self-role panel publishing failed");
                support_post::report_error(
                    &ctx,
                    &self.state,
                    format!("Self-role panel publishing failed: {error:#}"),
                )
                .await;
                return;
            }
        }
        match onboarding::handle_message(&ctx, &message, &self.state).await {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                error!(message_id = %message.id, %error, "Onboarding panel publishing failed");
                support_post::report_error(
                    &ctx,
                    &self.state,
                    format!("Onboarding panel publishing failed: {error:#}"),
                )
                .await;
                return;
            }
        }
        if let Err(error) = sensitive::enqueue(&ctx, &self.state, message.clone()).await {
            error!(message_id = %message.id, %error, "Sensitive message enqueue failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Sensitive scanner could not enqueue message {}: {error:#}",
                    message.id
                ),
            )
            .await;
        }
        if let Err(error) = automation::handle(&ctx, &message, &self.state).await {
            error!(message_id = %message.id, %error, "Message automation failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Message automation failed for message {}: {error:#}",
                    message.id
                ),
            )
            .await;
        }
        if let Err(error) = support_index::message(&self.state, &message).await {
            error!(message_id = %message.id, %error, "Support post index update failed");
        }
        match support_post::handle_message(&ctx, &message, &self.state).await {
            Ok(()) => {}
            Err(error) => {
                error!(message_id = %message.id, %error, "Support post trigger failed");
                support_post::report_error(
                    &ctx,
                    &self.state,
                    format!("Support post trigger {} failed: {error:#}", message.id),
                )
                .await;
            }
        }
        match tag_automation::handle_message(&ctx, &message, &self.state).await {
            Ok(()) => {}
            Err(error) => {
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
        if let Err(error) = incomplete_post::handle_message(&ctx, &message, &self.state).await {
            error!(message_id = %message.id, %error, "Incomplete post response failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Incomplete post response failed for message {}: {error:#}",
                    message.id
                ),
            )
            .await;
        }
    }

    async fn message_update(
        &self,
        ctx: Context,
        _: Option<Message>,
        new: Option<Message>,
        event: MessageUpdateEvent,
    ) {
        metrics::record_received_event(&self.state);
        let message = match new {
            Some(message) => Ok(message),
            None => event.channel_id.message(&ctx.http, event.id).await,
        };
        match message {
            Ok(message) => {
                if let Err(error) = sensitive::enqueue(&ctx, &self.state, message).await {
                    error!(message_id = %event.id, %error, "Sensitive message edit enqueue failed");
                }
            }
            Err(error) => {
                warn!(message_id = %event.id, %error, "Could not fetch edited message for sensitive scan")
            }
        }
    }

    async fn thread_create(&self, _: Context, thread: serenity::all::GuildChannel) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if let Err(error) = support_index::thread_changed(&self.state, &thread).await {
            error!(thread_id = %thread.id, %error, "Support post creation index failed");
        }
    }

    async fn thread_update(
        &self,
        _: Context,
        _: Option<serenity::all::GuildChannel>,
        thread: serenity::all::GuildChannel,
    ) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if let Err(error) = support_index::thread_changed(&self.state, &thread).await {
            error!(thread_id = %thread.id, %error, "Support post index refresh failed");
        }
    }

    async fn message_delete(
        &self,
        ctx: Context,
        channel_id: ChannelId,
        deleted_message_id: MessageId,
        guild_id: Option<GuildId>,
    ) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if let Err(error) = post_recovery::starter_deleted(
            &ctx,
            &self.state,
            channel_id,
            deleted_message_id,
            guild_id,
        )
        .await
        {
            error!(%error, "Deleted starter message recovery failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!("Deleted starter message recovery failed for post {channel_id}: {error:#}"),
            )
            .await;
        }
    }

    async fn message_delete_bulk(
        &self,
        ctx: Context,
        channel_id: ChannelId,
        deleted_message_ids: Vec<MessageId>,
        guild_id: Option<GuildId>,
    ) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if deleted_message_ids
            .iter()
            .any(|id| id.get() == channel_id.get())
        {
            if let Err(error) = post_recovery::starter_deleted(
                &ctx,
                &self.state,
                channel_id,
                MessageId::new(channel_id.get()),
                guild_id,
            )
            .await
            {
                error!(%error, "Deleted starter message recovery failed");
                support_post::report_error(
                    &ctx,
                    &self.state,
                    format!(
                        "Deleted starter message recovery failed for post {channel_id}: {error:#}"
                    ),
                )
                .await;
            }
        }
    }

    async fn guild_member_removal(
        &self,
        ctx: Context,
        guild_id: GuildId,
        user: User,
        _: Option<serenity::all::Member>,
    ) {
        let _processing = metrics::track_event_processing(&self.state);
        metrics::record_received_event(&self.state);
        if guild_id == self.state.guild_id {
            let count = self.state.member_left();
            match crate::database::member_statistics::record_leave(&self.state.database, count)
                .await
            {
                Ok(()) => self.state.notify_member_update(),
                Err(error) => {
                    error!(user_id = %user.id, %error, "Member leave statistics update failed")
                }
            }
        }
        if let Err(error) = post_recovery::owner_left(&ctx, &self.state, guild_id, &user).await {
            error!(user_id = %user.id, %error, "Departed owner post recovery failed");
            support_post::report_error(
                &ctx,
                &self.state,
                format!(
                    "Departed owner recovery failed for user {}: {error:#}",
                    user.id
                ),
            )
            .await;
        }
    }
}
