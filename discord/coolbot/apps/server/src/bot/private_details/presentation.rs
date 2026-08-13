use serenity::all::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponseMessage, CreateMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle, UserId,
};

pub const USER_SELECT: &str = "private-details:user";
pub const SUBMIT: &str = "private-details:submit";
pub const MODAL: &str = "private-details:modal";

pub fn user_selector(options: Vec<CreateSelectMenuOption>) -> CreateInteractionResponseMessage {
    let select = CreateSelectMenu::new(USER_SELECT, CreateSelectMenuKind::String { options })
        .placeholder("Select a user");
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Request Private Details")
                .description("Select the user to request private details from.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::SelectMenu(select)])
        .ephemeral(true)
}

pub fn request(staff: UserId, target: UserId) -> CreateMessage {
    CreateMessage::new()
        .content(format!("Hey <@{target}>!"))
        .embed(
            CreateEmbed::new()
                .description(format!(
                    "<@{staff}> needs some private details from you. Please use the button below to submit them securely."
                ))
                .color(0xFE_E75C),
        )
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(SUBMIT)
                .label("Submit Information")
                .style(ButtonStyle::Primary),
        ])])
}

pub fn modal() -> CreateModal {
    CreateModal::new(MODAL, "Provide Private Details").components(vec![CreateActionRow::InputText(
        CreateInputText::new(InputTextStyle::Paragraph, "Details", "details")
            .placeholder("Type your response here…")
            .max_length(4_000),
    )])
}

pub fn submission(submitter: UserId, post_url: &str, details: &str) -> CreateEmbed {
    CreateEmbed::new()
        .description(format!(
            "- From: <@{submitter}>\n- Submission:\n```\n{}\n```\n- Post: {post_url}",
            details.replace("```", "``\u{200B}`")
        ))
        .color(0x58_65F2)
}
