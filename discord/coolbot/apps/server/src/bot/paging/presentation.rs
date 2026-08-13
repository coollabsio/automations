use serenity::all::{
    ButtonStyle, CreateActionRow, CreateAllowedMentions, CreateButton, CreateEmbed,
    CreateEmbedFooter, CreateInteractionResponseMessage, CreateMessage, EditMessage,
    MessageReference, MessageReferenceKind, UserId,
};

use crate::database::pages::Page;

pub fn pending(page: &Page) -> CreateEmbed {
    CreateEmbed::new()
        .title("Page sent")
        .description(details(page, "Waiting for acknowledgement"))
        .footer(CreateEmbedFooter::new(format!("Page ID: {}", page.id)))
        .color(0x58_65F2)
}

pub fn acknowledged(page: &Page, response: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title("Page acknowledged")
        .description(details(page, &format!("Acknowledged · {response}")))
        .footer(CreateEmbedFooter::new(format!("Page ID: {}", page.id)))
        .color(0x57_F287)
}

pub fn expired(page: &Page) -> CreateEmbed {
    CreateEmbed::new()
        .title("Page expired")
        .description(details(page, "Expired — no acknowledgement received"))
        .footer(CreateEmbedFooter::new(format!("Page ID: {}", page.id)))
        .color(0x74_7F8D)
}

pub fn acknowledgement(page: &Page, response: &str) -> CreateMessage {
    let user = UserId::new(page.requester_id as u64);
    CreateMessage::new()
        .content(format!("<@{user}>"))
        .embed(
            CreateEmbed::new()
                .title("Page acknowledged")
                .description(format!(
                    "- Page ID: `{}`\n- Response: `{response}`\n- Responded: <t:{}:R>",
                    page.id,
                    chrono_now()
                ))
                .color(0x57_F287),
        )
        .reference_message(
            MessageReference::new(
                MessageReferenceKind::Default,
                serenity::all::ChannelId::new(page.channel_id as u64),
            )
            .message_id(serenity::all::MessageId::new(
                page.message_id.expect("pending page message") as u64,
            )),
        )
        .allowed_mentions(
            CreateAllowedMentions::new()
                .users([user])
                .replied_user(false),
        )
}

pub fn duplicate(previous: &Page, draft_id: &str) -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .embed(CreateEmbed::new().title("Hold up!").description(format!(
            "A page with the same title was recently sent.\n\n- Page ID: `{}`\n- Title: `{}`\n- Priority: `{}`\n- Sent: <t:{}:R>",
            previous.id, previous.title, priority_label(previous.priority), previous.created_at
        )).color(0xFE_AA2A))
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("page:confirm:{draft_id}")).label("Send anyway").style(ButtonStyle::Danger),
            CreateButton::new(format!("page:cancel:{draft_id}")).label("Cancel").style(ButtonStyle::Secondary),
        ])])
        .ephemeral(true)
}

pub fn edit(embed: CreateEmbed) -> EditMessage {
    EditMessage::new().embed(embed)
}

fn details(page: &Page, status: &str) -> String {
    format!(
        "- Title: `{}`\n- Description: `{}`\n- Priority: `{}`\n- Requested by: <@{}>\n- Status: `{status}`\n- Sent: <t:{}:R>",
        page.title,
        page.description,
        priority_label(page.priority),
        page.requester_id,
        page.created_at
    )
}

pub fn priority_label(priority: i64) -> &'static str {
    match priority {
        4 => "Critical",
        3 => "Major",
        2 => "Minor",
        _ => "Information",
    }
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
