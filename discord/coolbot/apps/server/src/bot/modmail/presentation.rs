use serenity::all::{
    ButtonStyle, CreateButton, CreateEmbed, CreateInteractionResponseMessage, CreateMessage,
    EditInteractionResponse,
};

use crate::database::modmail::Ticket;

const BRAND: u32 = 0x91_5EF9;

pub fn consent() -> CreateMessage {
    CreateMessage::new().embed(CreateEmbed::new().title("Contact the moderation team?").description("You sent a message to coolMod, but it has not been shared with the moderation team yet. Please confirm that you intended to contact the moderators.\n\n**Before continuing:**\n- Do not use modmail for product support or bug reports related to coolLabs products.\n- Use the appropriate support channels in the coolLabs community for those requests.\n\nYour message will only be forwarded after you confirm below.").color(BRAND)).button(CreateButton::new(super::CONFIRM).label("Contact moderators").style(ButtonStyle::Success))
}

pub fn contacting() -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Contacting the moderation team")
                .description("Your message is being sent to the coolLabs moderation team.")
                .color(BRAND),
        )
        .button(
            CreateButton::new(super::CONFIRM)
                .label("Contacting moderators…")
                .style(ButtonStyle::Success)
                .disabled(true),
        )
}

pub fn contacted() -> EditInteractionResponse {
    EditInteractionResponse::new()
        .embed(
            CreateEmbed::new()
                .title("Message sent")
                .description("Your message has been sent to the coolLabs moderation team. You can continue replying here to add more information.")
                .color(0x57_F287),
        )
        .button(
            CreateButton::new(super::CONFIRM)
                .label("Moderators contacted")
                .style(ButtonStyle::Success)
                .disabled(true),
        )
}

pub fn unauthorized() -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .embed(
            CreateEmbed::new()
                .title("You cannot use this control")
                .description("The configured modmail moderator role is required.")
                .color(0xED_4245),
        )
}

pub fn controls(ticket: &Ticket) -> CreateMessage {
    CreateMessage::new().embed(CreateEmbed::new().title("Modmail controls").description(format!("- User: <@{}>\n- User ID: `{}`\n- Ticket: `{}`\n\nModerator identities are never shared with the user.", ticket.user_id, ticket.user_id, ticket.id)).color(BRAND)).button(CreateButton::new(format!("{}{id}", super::REPLY, id = ticket.id)).label("Reply").style(ButtonStyle::Success)).button(CreateButton::new(format!("{}{id}", super::ATTACH, id = ticket.id)).label("Send attachment").style(ButtonStyle::Primary)).button(CreateButton::new(format!("{}{id}", super::CLOSE, id = ticket.id)).label("Close").style(ButtonStyle::Secondary)).button(CreateButton::new(format!("{}{id}", super::BLACKLIST, id = ticket.id)).label("Blacklist user").style(ButtonStyle::Danger))
}
pub fn attachment_record(message: &str, filename: &str) -> CreateMessage {
    CreateMessage::new().embed(
        CreateEmbed::new()
            .title("Anonymous moderator attachment sent")
            .description(format!("{message}\n\n- File: `{filename}`"))
            .color(0x57_F287),
    )
}

pub fn moderator_reply(message: &str) -> CreateMessage {
    CreateMessage::new().embed(
        CreateEmbed::new()
            .title("Message from the coolLabs moderation team")
            .description(message)
            .color(BRAND),
    )
}
pub fn reply_record(message: &str) -> CreateMessage {
    CreateMessage::new().embed(
        CreateEmbed::new()
            .title("Anonymous moderator reply sent")
            .description(message)
            .color(0x57_F287),
    )
}
pub fn closed() -> CreateMessage {
    CreateMessage::new().embed(CreateEmbed::new().title("Modmail ticket closed").description("The coolLabs moderation team has closed this conversation. If you need to contact the team again, send a new message to create a new modmail ticket.").color(BRAND))
}
pub fn blacklisted() -> CreateMessage {
    CreateMessage::new().embed(
        CreateEmbed::new()
            .title("Modmail unavailable")
            .description("You cannot create or continue modmail conversations at this time.")
            .color(0xED_4245),
    )
}
