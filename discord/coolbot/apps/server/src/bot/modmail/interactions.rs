use anyhow::{Context as _, Result, bail};
use serenity::all::{
    ActionRowComponent, ButtonStyle, ChannelId, CommandInteraction, ComponentInteraction, Context,
    CreateActionRow, CreateAttachment, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    InputTextStyle, ModalInteraction, UserId,
};

use crate::{bot::State, database::modmail};
use tracing::info;

use super::presentation;
use super::{
    ATTACH, BLACKLIST, BLACKLIST_MODAL, CLOSE, CLOSE_CONFIRM, CONFIRM, REASON_INPUT, REPLY,
    REPLY_MODAL, TEXT_INPUT,
};
pub(super) async fn component(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let id = interaction.data.custom_id.as_str();
    if id == CONFIRM {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(presentation::contacting()),
            )
            .await?;
        let ticket = super::relay::create_ticket(ctx, state, interaction.user.id).await?;
        interaction
            .edit_response(&ctx.http, presentation::contacted())
            .await?;
        state.notify_modmail_update();
        info!(ticket_id = ticket.id, user_id = %interaction.user.id, "Modmail ticket created");
        return Ok(());
    }
    if let Some(ticket_id) = parse_id(id, REPLY) {
        authorize(ctx, interaction, state).await?;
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
    if parse_id(id, ATTACH).is_some() {
        authorize(ctx, interaction, state).await?;
        return interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .ephemeral(true)
                        .embed(CreateEmbed::new().title("Send an attachment").description("Run `/modmail-attachment` in this ticket and select the file you want to send. You can also include an optional message.").color(0x91_5EF9)),
                ),
            )
            .await
            .map_err(Into::into);
    }
    if let Some(ticket_id) = parse_id(id, CLOSE) {
        authorize(ctx, interaction, state).await?;
        return interaction.create_response(&ctx.http, CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new().ephemeral(true).embed(CreateEmbed::new().title("Close modmail ticket?").description("The user will be notified and their next DM will create a new ticket.").color(0xF59E0B)).button(CreateButton::new(format!("{CLOSE_CONFIRM}{ticket_id}")).label("Close ticket").style(ButtonStyle::Danger)),
        )).await.map_err(Into::into);
    }
    if let Some(ticket_id) = parse_id(id, CLOSE_CONFIRM) {
        authorize(ctx, interaction, state).await?;
        interaction.defer_ephemeral(&ctx.http).await?;
        super::relay::close_ticket(ctx, state, ticket_id, interaction.user.id.get(), true).await?;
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
        authorize(ctx, interaction, state).await?;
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

pub(super) async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if let Some(ticket_id) = parse_id(&modal.data.custom_id, REPLY_MODAL) {
        authorize_modal(ctx, modal, state).await?;
        modal.defer_ephemeral(&ctx.http).await?;
        let text = modal_value(modal, TEXT_INPUT).context("reply message is missing")?;
        let ticket = super::relay::ticket_by_id(&state.database, ticket_id).await?;
        if ticket.status != "open" {
            bail!("modmail ticket is closed");
        }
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
        super::relay::apply_state(
            ctx,
            state,
            &ticket,
            "waiting_for_reply",
            state.config.modmail.waiting_for_reply_tag_id()?,
        )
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
        authorize_modal(ctx, modal, state).await?;
        modal
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let ticket = super::relay::ticket_by_id(&state.database, ticket_id).await?;
        let reason = modal_value(modal, REASON_INPUT);
        modmail::blacklist(
            &state.database,
            ticket.user_id as u64,
            &ticket.user_name,
            reason,
            modal.user.id.get(),
        )
        .await?;
        super::relay::close_ticket(ctx, state, ticket_id, modal.user.id.get(), false).await?;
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

pub(super) async fn command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    if command.data.name == "modmail-attachment" {
        return attachment_command(ctx, command, state).await;
    }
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
        command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(presentation::unauthorized()),
            )
            .await?;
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

async fn attachment_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    authorize_command(ctx, command, state).await?;
    command.defer_ephemeral(&ctx.http).await?;
    let ticket = modmail::ticket_for_thread(&state.database, command.channel_id.get())
        .await?
        .context("this channel is not an open modmail ticket")?;
    let attachment_id = command
        .data
        .options
        .iter()
        .find(|option| option.name == "file")
        .and_then(|option| option.value.as_attachment_id())
        .context("attachment is required")?;
    let attachment = command
        .data
        .resolved
        .attachments
        .get(&attachment_id)
        .context("attachment data is unavailable")?;
    let message = command
        .data
        .options
        .iter()
        .find(|option| option.name == "message")
        .and_then(|option| option.value.as_str())
        .unwrap_or("The moderation team sent you an attachment.");
    let bytes = attachment.download().await?;
    UserId::new(ticket.user_id as u64)
        .direct_message(
            &ctx.http,
            CreateMessage::new()
                .embed(
                    CreateEmbed::new()
                        .title("Message from the coolLabs moderation team")
                        .description(message)
                        .color(0x91_5EF9),
                )
                .add_file(CreateAttachment::bytes(bytes, &attachment.filename)),
        )
        .await
        .context("failed to deliver moderator attachment")?;
    modmail::record_message(
        &state.database,
        ticket.id,
        "outbound",
        command.user.id.get(),
        message,
        1,
    )
    .await?;
    command
        .channel_id
        .send_message(
            &ctx.http,
            presentation::attachment_record(message, &attachment.filename),
        )
        .await?;
    super::relay::apply_state(
        ctx,
        state,
        &ticket,
        "waiting_for_reply",
        state.config.modmail.waiting_for_reply_tag_id()?,
    )
    .await?;
    state.notify_modmail_update();
    command
        .edit_response(
            &ctx.http,
            serenity::all::EditInteractionResponse::new()
                .embed(CreateEmbed::new().title("Attachment sent").color(0x57_F287)),
        )
        .await?;
    Ok(())
}

async fn authorize_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    let member = command
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(presentation::unauthorized()),
            )
            .await?;
        bail!("moderator role is required");
    }
    Ok(())
}

async fn authorize(ctx: &Context, interaction: &ComponentInteraction, state: &State) -> Result<()> {
    let member = interaction
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(presentation::unauthorized()),
            )
            .await?;
        bail!("moderator role is required");
    }
    Ok(())
}

async fn authorize_modal(
    ctx: &Context,
    interaction: &ModalInteraction,
    state: &State,
) -> Result<()> {
    let member = interaction
        .member
        .as_ref()
        .context("guild member is unavailable")?;
    if !member
        .roles
        .contains(&state.config.modmail.authorized_role_id()?)
    {
        interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(presentation::unauthorized()),
            )
            .await?;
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
