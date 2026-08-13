use serenity::all::{
    CreateActionRow, CreateAllowedMentions, CreateEmbed, CreateInteractionResponseMessage,
    CreateMessage, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, MessageFlags,
    UserId,
};

use crate::database::documentation::Entry;

pub const DOCUMENT_PREFIX: &str = "doc-search:document:";
pub const USER_PREFIX: &str = "doc-search:user:";

pub fn documents(product: &str, entries: &[Entry]) -> CreateInteractionResponseMessage {
    let options = entries
        .iter()
        .map(|entry| CreateSelectMenuOption::new(&entry.name, &entry.name))
        .collect();
    let select = CreateSelectMenu::new(
        format!("{DOCUMENT_PREFIX}{product}"),
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Choose a document");
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Documentation Search")
                .description("Choose the most relevant documentation result.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::SelectMenu(select)])
        .ephemeral(true)
}

pub fn users(
    product: &str,
    options: Vec<CreateSelectMenuOption>,
) -> serenity::all::EditInteractionResponse {
    let select = CreateSelectMenu::new(
        format!("{USER_PREFIX}{product}"),
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Choose who to notify");
    serenity::all::EditInteractionResponse::new()
        .embed(
            CreateEmbed::new()
                .title("Select User to Ping")
                .description("Choose a post follower, or select No ping.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::SelectMenu(select)])
}

pub fn result(entry: &Entry, target: Option<UserId>) -> CreateMessage {
    let prefix = target
        .map(|user| format!("Hey <@{user}>, "))
        .unwrap_or_default();
    let kind = if entry.link.to_ascii_lowercase().contains("youtube.com")
        || entry.link.to_ascii_lowercase().contains("youtu.be")
    {
        "video tutorial"
    } else {
        "guide"
    };
    let mut message = CreateMessage::new()
        .content(format!(
            "{prefix}please follow this {kind} to solve your issue: {}",
            entry.link
        ))
        .flags(MessageFlags::SUPPRESS_EMBEDS);
    if let Some(user) = target {
        message = message.allowed_mentions(CreateAllowedMentions::new().users([user]));
    } else {
        message = message.allowed_mentions(CreateAllowedMentions::new());
    }
    message
}
