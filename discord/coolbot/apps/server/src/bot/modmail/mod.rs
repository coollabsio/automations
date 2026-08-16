mod presentation;

use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use serenity::{
    all::{
        ActionRowComponent, ButtonStyle, ChannelId, CommandInteraction, CommandOptionType,
        ComponentInteraction, Context, CreateActionRow, CreateAllowedMentions, CreateAttachment,
        CreateButton, CreateCommand, CreateCommandOption, CreateEmbed, CreateInputText,
        CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, CreateWebhook,
        EditThread, EventHandler, ExecuteWebhook, GuildId, InputTextStyle, Interaction, Message,
        ModalInteraction, ReactionType, Ready, UserId, Webhook,
    },
    async_trait,
};
use tracing::{error, info};

use crate::{bot::State, database::modmail};

const CONFIRM: &str = "modmail:confirm";
const REPLY: &str = "modmail:reply:";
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
        self.state.set_coolmod_context(ctx.clone());
        info!(user = %ready.user.name, "coolMod is ready");
        if let Err(error) = sync_commands(&ctx, self.state.guild_id).await {
            error!(%error, "coolMod command synchronization failed");
        }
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
            Interaction::Component(interaction) => component(&ctx, &interaction, &self.state).await,
            Interaction::Modal(interaction) => modal(&ctx, &interaction, &self.state).await,
            Interaction::Command(interaction) => command(&ctx, &interaction, &self.state).await,
            _ => Ok(()),
        };
        if let Err(error) = result {
            error!(%error, "Modmail interaction failed");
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
        relay_user_message(ctx, state, &ticket, message).await?;
        message
            .react(&ctx.http, ReactionType::Unicode("📨".to_string()))
            .await?;
        return Ok(());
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

async fn component(ctx: &Context, interaction: &ComponentInteraction, state: &State) -> Result<()> {
    let id = interaction.data.custom_id.as_str();
    if id == CONFIRM {
        interaction.defer_ephemeral(&ctx.http).await?;
        let ticket = create_ticket(ctx, state, interaction.user.id).await?;
        interaction
            .edit_response(
                &ctx.http,
                serenity::all::EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .title("Message sent")
                        .description("Your message has been sent to the coolLabs moderation team. You can continue replying here to add more information.")
                        .color(0x57_F287),
                ),
            )
            .await?;
        state.notify_modmail_update();
        info!(ticket_id = ticket.id, user_id = %interaction.user.id, "Modmail ticket created");
        return Ok(());
    }
    if let Some(ticket_id) = parse_id(id, REPLY) {
        authorize(interaction, state)?;
        return interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Modal(
                    CreateModal::new(format!("{REPLY_MODAL}{ticket_id}"), "Reply anonymously")
                        .components(vec![CreateActionRow::InputText(
                            CreateInputText::new(InputTextStyle::Paragraph, "Message", TEXT_INPUT)
                                .max_length(2000),
                        )]),
                ),
            )
            .await
            .map_err(Into::into);
    }
    if let Some(ticket_id) = parse_id(id, CLOSE) {
        authorize(interaction, state)?;
        return interaction.create_response(&ctx.http, CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new().ephemeral(true).embed(CreateEmbed::new().title("Close modmail ticket?").description("The user will be notified and their next DM will create a new ticket.").color(0xF59E0B)).button(CreateButton::new(format!("{CLOSE_CONFIRM}{ticket_id}")).label("Close ticket").style(ButtonStyle::Danger)),
        )).await.map_err(Into::into);
    }
    if let Some(ticket_id) = parse_id(id, CLOSE_CONFIRM) {
        authorize(interaction, state)?;
        interaction.defer_ephemeral(&ctx.http).await?;
        close_ticket(ctx, state, ticket_id, interaction.user.id.get(), true).await?;
        interaction
            .edit_response(
                &ctx.http,
                serenity::all::EditInteractionResponse::new()
                    .embed(CreateEmbed::new().title("Ticket closed").color(0x57_F287)),
            )
            .await?;
        return Ok(());
    }
    if let Some(ticket_id) = parse_id(id, BLACKLIST) {
        authorize(interaction, state)?;
        return interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Modal(
                    CreateModal::new(
                        format!("{BLACKLIST_MODAL}{ticket_id}"),
                        "Blacklist modmail user",
                    )
                    .components(vec![CreateActionRow::InputText(
                        CreateInputText::new(
                            InputTextStyle::Paragraph,
                            "Internal reason (optional)",
                            REASON_INPUT,
                        )
                        .required(false)
                        .max_length(1000),
                    )]),
                ),
            )
            .await
            .map_err(Into::into);
    }
    Ok(())
}

async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if let Some(ticket_id) = parse_id(&modal.data.custom_id, REPLY_MODAL) {
        authorize_modal(modal, state)?;
        modal.defer_ephemeral(&ctx.http).await?;
        let text = modal_value(modal, TEXT_INPUT).context("reply message is missing")?;
        let ticket = ticket_by_id(&state.database, ticket_id).await?;
        UserId::new(ticket.user_id as u64)
            .direct_message(&ctx.http, presentation::moderator_reply(text))
            .await
            .context("failed to deliver moderator reply")?;
        modmail::record_message(
            &state.database,
            ticket.id,
            "outbound",
            modal.user.id.get(),
            text,
            0,
        )
        .await?;
        ChannelId::new(ticket.thread_id as u64)
            .send_message(&ctx.http, presentation::reply_record(text))
            .await?;
        state.notify_modmail_update();
        modal
            .edit_response(
                &ctx.http,
                serenity::all::EditInteractionResponse::new()
                    .embed(CreateEmbed::new().title("Reply sent").color(0x57_F287)),
            )
            .await?;
        return Ok(());
    }
    if let Some(ticket_id) = parse_id(&modal.data.custom_id, BLACKLIST_MODAL) {
        authorize_modal(modal, state)?;
        modal.defer_ephemeral(&ctx.http).await?;
        let ticket = ticket_by_id(&state.database, ticket_id).await?;
        let reason = modal_value(modal, REASON_INPUT);
        modmail::blacklist(
            &state.database,
            ticket.user_id as u64,
            &ticket.user_name,
            reason,
            modal.user.id.get(),
        )
        .await?;
        close_ticket(ctx, state, ticket_id, modal.user.id.get(), false).await?;
        modal
            .edit_response(
                &ctx.http,
                serenity::all::EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .title("User blacklisted")
                        .color(0x57_F287),
                ),
            )
            .await?;
    }
    Ok(())
}

async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    if command.data.name != "modmail-unblacklist" {
        return Ok(());
    }
    let member = command
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        bail!("moderator role is required");
    }
    let user_id = command
        .data
        .options
        .first()
        .and_then(|option| option.value.as_user_id())
        .context("user is required")?;
    modmail::unblacklist(&state.database, user_id.get()).await?;
    state.notify_modmail_update();
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .embed(
                        CreateEmbed::new()
                            .title("User removed from modmail blacklist")
                            .color(0x57_F287),
                    ),
            ),
        )
        .await?;
    Ok(())
}

async fn create_ticket(ctx: &Context, state: &State, user_id: UserId) -> Result<modmail::Ticket> {
    let _guard = state.modmail_lock.lock().await;
    if let Some(ticket) = modmail::active_ticket(&state.database, user_id.get()).await? {
        return Ok(ticket);
    }
    if modmail::is_blacklisted(&state.database, user_id.get()).await? {
        bail!("user is blacklisted from modmail");
    }
    let pending = modmail::pending(&state.database, user_id.get()).await?;
    let first = pending
        .first()
        .context("pending modmail message is missing")?;
    let forum_id = state.config.modmail.forum_channel_id()?;
    let webhook = forum_id
        .create_webhook(
            &ctx.http,
            CreateWebhook::new(format!("coolMod ticket {user_id}"))
                .audit_log_reason("Modmail ticket relay"),
        )
        .await
        .context("failed to create modmail webhook")?;
    let files = download_stored_attachments(&pending[0]).await;
    let starter = webhook
        .execute(
            &ctx.http,
            true,
            identity(
                ExecuteWebhook::new(),
                &first.user_name,
                first.avatar_url.as_deref(),
            )
            .thread_name(ticket_title(&first.user_name, user_id))
            .content(message_content(&first.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?
        .context("Discord did not return the modmail thread")?;
    let ticket = modmail::create_ticket(
        &state.database,
        user_id.get(),
        &first.user_name,
        first.avatar_url.as_deref(),
        starter.channel_id.get(),
        webhook.id.get(),
    )
    .await?;
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        user_id.get(),
        &first.content,
        serde_json::from_str::<Vec<modmail::Attachment>>(&first.attachments_json)?.len(),
    )
    .await?;
    for message in pending.iter().skip(1) {
        relay_pending(ctx, state, &ticket, message).await?;
    }
    starter
        .channel_id
        .send_message(&ctx.http, presentation::controls(&ticket))
        .await?;
    modmail::clear_pending(&state.database, user_id.get()).await?;
    Ok(ticket)
}

async fn relay_user_message(
    ctx: &Context,
    state: &State,
    ticket: &modmail::Ticket,
    message: &Message,
) -> Result<()> {
    let webhook = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await?;
    let files = download_message_attachments(message).await;
    webhook
        .execute(
            &ctx.http,
            false,
            identity(
                ExecuteWebhook::new(),
                message.author.display_name(),
                message.author.avatar_url().as_deref(),
            )
            .in_thread(ChannelId::new(ticket.thread_id as u64))
            .content(message_content(&message.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?;
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        message.author.id.get(),
        &message.content,
        message.attachments.len(),
    )
    .await?;
    state.notify_modmail_update();
    Ok(())
}

async fn relay_pending(
    ctx: &Context,
    state: &State,
    ticket: &modmail::Ticket,
    message: &modmail::PendingMessage,
) -> Result<()> {
    let webhook = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await?;
    let files = download_stored_attachments(message).await;
    webhook
        .execute(
            &ctx.http,
            false,
            identity(
                ExecuteWebhook::new(),
                &message.user_name,
                message.avatar_url.as_deref(),
            )
            .in_thread(ChannelId::new(ticket.thread_id as u64))
            .content(message_content(&message.content, files.is_empty()))
            .files(files)
            .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?;
    let count = serde_json::from_str::<Vec<modmail::Attachment>>(&message.attachments_json)?.len();
    modmail::record_message(
        &state.database,
        ticket.id,
        "inbound",
        message.user_id as u64,
        &message.content,
        count,
    )
    .await?;
    Ok(())
}

async fn close_ticket(
    ctx: &Context,
    state: &State,
    ticket_id: i64,
    moderator: u64,
    notify: bool,
) -> Result<()> {
    let ticket = ticket_by_id(&state.database, ticket_id).await?;
    modmail::close(&state.database, ticket.id, moderator).await?;
    if notify {
        let _ = UserId::new(ticket.user_id as u64)
            .direct_message(&ctx.http, presentation::closed())
            .await;
    }
    if let Ok(webhook) = Webhook::from_id(
        &ctx.http,
        serenity::all::WebhookId::new(ticket.webhook_id as u64),
    )
    .await
    {
        let _ = webhook.delete(&ctx.http).await;
    }
    ChannelId::new(ticket.thread_id as u64)
        .edit_thread(&ctx.http, EditThread::new().locked(true).archived(true))
        .await?;
    state.notify_modmail_update();
    Ok(())
}

pub(crate) async fn close_from_dashboard(state: &State, ticket_id: i64) -> Result<()> {
    close_ticket(state.coolmod_context()?, state, ticket_id, 0, true).await
}

fn authorize(interaction: &ComponentInteraction, state: &State) -> Result<()> {
    let member = interaction
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        bail!("moderator role is required");
    }
    Ok(())
}
fn authorize_modal(interaction: &ModalInteraction, state: &State) -> Result<()> {
    let member = interaction
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        bail!("moderator role is required");
    }
    Ok(())
}
fn modal_value<'a>(modal: &'a ModalInteraction, id: &str) -> Option<&'a str> {
    modal
        .data
        .components
        .iter()
        .flat_map(|row| &row.components)
        .find_map(|component| match component {
            ActionRowComponent::InputText(input) if input.custom_id == id => input
                .value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
            _ => None,
        })
}
fn parse_id(value: &str, prefix: &str) -> Option<i64> {
    value.strip_prefix(prefix)?.parse().ok()
}
fn ticket_title(name: &str, user_id: UserId) -> String {
    format!(
        "{} · {}",
        name.chars().take(60).collect::<String>(),
        user_id
    )
}
fn message_content(content: &str, no_files: bool) -> &str {
    if content.trim().is_empty() && no_files {
        "(empty message)"
    } else if content.trim().is_empty() {
        "-# Attachment from user"
    } else {
        content
    }
}
fn identity(mut builder: ExecuteWebhook, name: &str, avatar: Option<&str>) -> ExecuteWebhook {
    builder = builder.username(name);
    if let Some(avatar) = avatar {
        builder = builder.avatar_url(avatar);
    }
    builder
}

async fn download_message_attachments(message: &Message) -> Vec<CreateAttachment> {
    let mut files = Vec::new();
    for attachment in message.attachments.iter().take(10) {
        if let Ok(bytes) = attachment.download().await {
            files.push(CreateAttachment::bytes(bytes, &attachment.filename));
        }
    }
    files
}
async fn download_stored_attachments(message: &modmail::PendingMessage) -> Vec<CreateAttachment> {
    let Ok(attachments) =
        serde_json::from_str::<Vec<modmail::Attachment>>(&message.attachments_json)
    else {
        return Vec::new();
    };
    let client = reqwest::Client::new();
    let mut files = Vec::new();
    for attachment in attachments.into_iter().take(10) {
        if let Ok(response) = client.get(&attachment.url).send().await
            && let Ok(bytes) = response.bytes().await
        {
            files.push(CreateAttachment::bytes(bytes, attachment.filename));
        }
    }
    files
}
async fn ticket_by_id(pool: &sqlx::SqlitePool, id: i64) -> Result<modmail::Ticket> {
    Ok(sqlx::query_as("SELECT * FROM modmail_tickets WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?)
}

async fn sync_commands(ctx: &Context, guild_id: GuildId) -> Result<()> {
    let desired = CreateCommand::new("modmail-unblacklist")
        .description("Remove a user from the modmail blacklist")
        .add_option(
            CreateCommandOption::new(CommandOptionType::User, "user", "User to unblock")
                .required(true),
        );
    let current = guild_id.get_commands(&ctx.http).await?;
    if current.len() != 1 || current[0].name != "modmail-unblacklist" {
        guild_id.set_commands(&ctx.http, vec![desired]).await?;
    }
    Ok(())
}
