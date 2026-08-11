use serenity::all::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage, UserId,
};

const CANCEL: &str = "incomplete-post:cancel";

pub fn recognizes(custom_id: &str) -> bool {
    custom_id == CANCEL
}

pub fn request(owner: UserId, close_at: i64) -> CreateMessage {
    CreateMessage::new()
        .content(format!("Hey <@{owner}>!"))
        .embed(request_embed(close_at))
        .components(cancel_components())
}

pub fn refresh(close_at: i64) -> EditMessage {
    EditMessage::new()
        .embed(request_embed(close_at))
        .components(cancel_components())
}

pub fn answered() -> EditMessage {
    EditMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Details Received")
                .description(
                    "Thanks for providing the requested details! This post will not be closed automatically.",
                )
                .color(0x57_F287),
        )
        .components(Vec::new())
}

pub fn cancelled(actor: UserId) -> EditMessage {
    EditMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Information Request Cancelled")
                .description(format!("<@{actor}> cancelled the automatic closure."))
                .color(0x57_F287),
        )
        .components(Vec::new())
}

pub fn closed() -> EditMessage {
    EditMessage::new()
        .embed(closed_embed())
        .components(Vec::new())
}

pub fn closed_message() -> CreateMessage {
    CreateMessage::new().embed(closed_embed())
}

fn request_embed(close_at: i64) -> CreateEmbed {
    CreateEmbed::new()
        .title("Incomplete Support Post")
        .description(format!(
            "We’re happy to help, but we need more information first.\n\nPlease provide the requested details before <t:{close_at}:R>. The post will close automatically if you do not respond."
        ))
        .color(0xF0_9E3A)
}

fn closed_embed() -> CreateEmbed {
    CreateEmbed::new()
        .title("Post Automatically Closed")
        .description(
            "The requested information was not provided, so this post was marked as solved.",
        )
        .color(0x57_F287)
}

fn cancel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(CANCEL)
            .label("Cancel Request")
            .style(ButtonStyle::Secondary),
    ])]
}
