mod interactions;
mod presentation;
mod relay;

use std::sync::Arc;

use anyhow::Result;
use serenity::{
    all::{
        CommandOptionType, Context, CreateCommand, CreateCommandOption, EventHandler, GuildId,
        Interaction, Message, ReactionType, Ready, ResumedEvent,
    },
    async_trait,
};
use tracing::{error, info};

use crate::{bot::State, database::modmail};

const CONFIRM: &str = "modmail:confirm";
const REPLY: &str = "modmail:reply:";
const ATTACH: &str = "modmail:attach:";
const REPLY_MODAL: &str = "modmail:reply-modal:";
const CLOSE: &str = "modmail:close:";
const CLOSE_CONFIRM: &str = "modmail:close-confirm:";
const BLACKLIST: &str = "modmail:blacklist:";
const BLACKLIST_MODAL: &str = "modmail:blacklist-modal:";
const TEXT_INPUT: &str = "message";
const REASON_INPUT: &str = "reason";

pub struct Handler {
    state: Arc<State>,
}

impl Handler {
    pub fn new(state: Arc<State>) -> Self {
        Self { state }
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        self.state.set_modmail_context(ctx.clone());
        self.state.set_modmail_user_id(ready.user.id);
        super::presence::apply_modmail(&ctx, &self.state);
        super::presence::start_modmail_reconciler(ctx.clone(), Arc::clone(&self.state));
        info!(user = %ready.user.name, "Modmail is ready");
        if let Err(error) = sync_commands(&ctx, self.state.guild_id).await {
            error!(%error, "Modmail command synchronization failed");
        }
    }

    async fn resume(&self, ctx: Context, _: ResumedEvent) {
        super::presence::apply_modmail(&ctx, &self.state);
    }

    async fn message(&self, ctx: Context, message: Message) {
        if message.author.bot || message.guild_id.is_some() || !self.state.config.modmail.enabled {
            return;
        }
        if let Err(error) = handle_dm(&ctx, &message, &self.state).await {
            error!(user_id = %message.author.id, %error, "Modmail DM handling failed");
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let result = match interaction {
            Interaction::Component(interaction) => {
                interactions::component(&ctx, &interaction, &self.state).await
            }
            Interaction::Modal(interaction) => {
                interactions::modal(&ctx, &interaction, &self.state).await
            }
            Interaction::Command(interaction) => {
                interactions::command(&ctx, &interaction, &self.state).await
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            error!(%error, "Modmail interaction failed");
            if error.to_string() != "moderator role is required"
                && let Ok(coolbot_ctx) = self.state.dashboard_context()
            {
                super::support_post::report_error(
                    coolbot_ctx,
                    &self.state,
                    format!("Modmail interaction failed: {error}"),
                )
                .await;
            }
        }
    }
}

async fn handle_dm(ctx: &Context, message: &Message, state: &State) -> Result<()> {
    if modmail::is_blacklisted(&state.database, message.author.id.get()).await? {
        message
            .author
            .direct_message(&ctx.http, presentation::blacklisted())
            .await?;
        return Ok(());
    }
    let attachments = message
        .attachments
        .iter()
        .map(|file| modmail::Attachment {
            filename: file.filename.clone(),
            url: file.url.clone(),
        })
        .collect::<Vec<_>>();
    if let Some(ticket) = modmail::active_ticket(&state.database, message.author.id.get()).await? {
        match relay::relay_user_message(ctx, state, &ticket, message).await {
            Ok(()) => {
                message
                    .react(&ctx.http, ReactionType::Unicode("📨".to_string()))
                    .await?;
                return Ok(());
            }
            Err(error) if relay::is_unknown_channel(&error) => {
                modmail::close(&state.database, ticket.id, 0).await?;
                modmail::set_workflow_state(&state.database, ticket.id, "solved").await?;
                state.notify_modmail_update();
            }
            Err(error) => return Err(error),
        }
    }
    let first = modmail::add_pending(
        &state.database,
        message.author.id.get(),
        message.author.display_name(),
        message.author.avatar_url().as_deref(),
        &message.content,
        &attachments,
    )
    .await?;
    if first {
        message
            .author
            .direct_message(&ctx.http, presentation::consent())
            .await?;
    } else {
        message
            .react(&ctx.http, ReactionType::Unicode("⏳".to_string()))
            .await?;
    }
    Ok(())
}

pub(crate) use relay::close_blacklisted_from_dashboard;
pub(crate) use relay::close_from_dashboard;

async fn sync_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let unblacklist = CreateCommand::new("modmail-unblacklist")
        .description("Remove a user from the modmail blacklist")
        .add_option(
            CreateCommandOption::new(CommandOptionType::User, "user", "User to unblock")
                .required(true),
        );
    let attachment = CreateCommand::new("modmail-attachment")
        .description("Send an attachment anonymously from the current modmail ticket")
        .add_option(
            CreateCommandOption::new(CommandOptionType::Attachment, "file", "File to send")
                .required(true),
        )
        .add_option(CreateCommandOption::new(
            CommandOptionType::String,
            "message",
            "Optional message to include",
        ));
    let current = guild_id.get_commands(&ctx.http).await?;
    let commands_match = current.len() == 2
        && ["modmail-unblacklist", "modmail-attachment"]
            .iter()
            .all(|name| current.iter().any(|command| command.name == *name));
    if !commands_match {
        guild_id
            .set_commands(&ctx.http, vec![unblacklist, attachment])
            .await?;
    }
    Ok(())
}
