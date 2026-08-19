use serenity::all::{CreateAllowedMentions, CreateAttachment, CreateEmbed, CreateMessage, UserId};

pub fn destination_starter(
    owner: UserId,
    content: String,
    attachments: Vec<CreateAttachment>,
) -> CreateMessage {
    CreateMessage::new()
        .content(content)
        .files(attachments)
        .allowed_mentions(CreateAllowedMentions::new().users([owner]))
}

pub fn guidance() -> CreateMessage {
    CreateMessage::new().embed(
        CreateEmbed::new()
            .title("Community Support")
            .description(
                "This post was moved here because it falls outside the scope of the official Support forum.\n\nEveryone in this server helps voluntarily. Please do not ping Admins, Moderators, Community Experts, Developers, or other members for attention, and do not repost your question in another channel.\n\nFailure to follow these guidelines may result in temporary exclusion from the server.\n\nWhile you wait, you can check the [Coolify documentation](https://coolify.io/docs/) for possible solutions.",
            )
            .color(0x58_65F2),
    )
}

pub fn source_notice(owner: UserId, destination: &str, destination_url: &str) -> CreateMessage {
    CreateMessage::new()
        .content(format!("Hey <@{owner}>!"))
        .allowed_mentions(CreateAllowedMentions::new().users([owner]))
        .embed(
            CreateEmbed::new()
                .title(format!("Moved to {destination}"))
                .description(format!(
                    "This post was moved to {destination}. Please continue the conversation [in the new post]({destination_url})."
                ))
                .color(0x57_F287),
        )
}
