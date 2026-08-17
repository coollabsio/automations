use std::collections::BTreeMap;

use serenity::all::{CreateAllowedMentions, CreateButton, CreateEmbed, CreateMessage, UserId};

use super::scanner::Finding;

pub fn private(findings: &[&Finding], message_url: &str, server_name: &str) -> CreateMessage {
    let mut grouped = BTreeMap::<&str, Vec<&Finding>>::new();
    for finding in findings.iter().take(8) {
        grouped.entry(&finding.source).or_default().push(finding);
    }
    let mut description = format!(
        "I found information that may be sensitive in a message you sent in **{server_name}**. Review the values below and remove them from the original message if they should not be public."
    );
    for (source, findings) in grouped {
        description.push_str(&format!(
            "\n\nInformation found on **{}**:",
            source_label(source)
        ));
        for finding in findings {
            description.push_str(&format!(
                "\n- **{}**\n  - `{}`",
                finding.kind.label(),
                escaped_value(&finding.value)
            ));
        }
    }
    if findings.len() > 8 {
        description.push_str(&format!(
            "\n\n_{} additional findings were omitted from this preview._",
            findings.len() - 8
        ));
    }
    description.push_str("\n\n**Privacy**\nThe detected values were processed locally and sent only in this DM. coolBot does not store the sensitive values; it only keeps detection metadata for moderation and operational history.");
    let embed = CreateEmbed::new()
        .title("Sensitive information found")
        .description(description)
        .color(0xF5_A623)
        .footer(serenity::all::CreateEmbedFooter::new(
            "If this information is intentionally public, you can ignore this warning.",
        ));
    CreateMessage::new()
        .embed(embed)
        .button(CreateButton::new_link(message_url).label("View message"))
}

pub fn public(user: UserId, dm_delivered: bool, source: &str) -> CreateMessage {
    let description = if dm_delivered {
        format!(
            "Your {source} may contain sensitive information. I've sent you a DM showing what I found so you can review and remove it if necessary."
        )
    } else {
        format!(
            "Your {source} may contain sensitive information. I couldn't send you the details by DM, so please review it and remove anything that should not be public."
        )
    };
    CreateMessage::new()
        .content(format!("<@{user}>"))
        .allowed_mentions(CreateAllowedMentions::new().users([user]))
        .embed(
            CreateEmbed::new()
                .title("Potential sensitive information detected")
                .description(description)
                .color(0xF5_A623),
        )
}

fn source_label(source: &str) -> String {
    if source == "message" {
        "text message".to_owned()
    } else if matches!(
        source
            .rsplit('.')
            .next()
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp")
    ) {
        format!("screenshot (`{source}`)")
    } else {
        format!("text attachment (`{source}`)")
    }
}

fn escaped_value(value: &str) -> String {
    let truncated = value.chars().take(300).collect::<String>();
    truncated.replace('`', "ˋ")
}
