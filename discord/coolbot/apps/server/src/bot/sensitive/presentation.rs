use serenity::all::{CreateAllowedMentions, CreateButton, CreateEmbed, CreateMessage, UserId};

use super::scanner::Finding;

pub fn private(findings: &[&Finding], message_url: &str) -> CreateMessage {
    let mut embed = CreateEmbed::new()
        .title("Sensitive information found")
        .description("I found information you may want to remove from your Discord message. The detected values are shown only here in your DMs.")
        .color(0xF5_A623);
    for finding in findings.iter().take(20) {
        embed = embed.field(
            finding.kind.label(),
            format!(
                "`{}`\nFound in: `{}`",
                escaped_value(&finding.value),
                finding.source
            ),
            false,
        );
    }
    embed = embed.footer(serenity::all::CreateEmbedFooter::new(
        "If this information is intentionally public, you can ignore this warning.",
    ));
    CreateMessage::new()
        .embed(embed)
        .button(CreateButton::new_link(message_url).label("View message"))
}

pub fn public(user: UserId, dm_delivered: bool) -> CreateMessage {
    let description = if dm_delivered {
        format!(
            "Hey <@{user}>, your message or one of its attachments may contain sensitive information. I've sent you a DM showing what I found so you can review and remove it if necessary."
        )
    } else {
        format!(
            "Hey <@{user}>, your message or one of its attachments may contain sensitive information. I couldn't send you the details by DM, so please review the message and its attachments and remove anything that should not be public."
        )
    };
    CreateMessage::new()
        .allowed_mentions(CreateAllowedMentions::new().users([user]))
        .embed(
            CreateEmbed::new()
                .title("Potential sensitive information detected")
                .description(description)
                .color(0xF5_A623),
        )
}

fn escaped_value(value: &str) -> String {
    let truncated = value.chars().take(500).collect::<String>();
    truncated.replace('`', "ˋ")
}
