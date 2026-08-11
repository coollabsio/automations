use serenity::all::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, EditMessage, UserId,
};

use crate::database::recovery::Reason;

const CONFIRM: &str = "post-recovery:confirm";
const CANCEL: &str = "post-recovery:cancel";

pub fn recognizes(custom_id: &str) -> bool {
    matches!(custom_id, CONFIRM | CANCEL)
}

pub fn confirms(custom_id: &str) -> bool {
    custom_id == CONFIRM
}

pub fn prompt(owner: UserId, reason: Reason, close_at: i64) -> CreateMessage {
    let (title, description) = match reason {
        Reason::StarterDeleted => (
            "First Message Deleted",
            format!(
                "<@{owner}>, the first message in this post was deleted. If no action is taken, this post will be marked as solved and closed <t:{close_at}:R>."
            ),
        ),
        Reason::OwnerLeft => (
            "Post Owner Left",
            format!(
                "The owner of this post, <@{owner}>, has left the server. This post will be marked as solved and closed <t:{close_at}:R>."
            ),
        ),
    };
    let message = CreateMessage::new().embed(
        CreateEmbed::new()
            .title(title)
            .description(description)
            .color(0xF0_9E3A),
    );
    if reason == Reason::StarterDeleted {
        message.components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(CONFIRM)
                .label("Mark as Solved")
                .style(ButtonStyle::Success),
            CreateButton::new(CANCEL)
                .label("Cancel")
                .style(ButtonStyle::Secondary),
        ])])
    } else {
        message
    }
}

pub fn cancelled(actor: UserId) -> EditMessage {
    EditMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Automatic Closure Cancelled")
                .description(format!("<@{actor}> kept this post open."))
                .color(0x57_F287),
        )
        .components(Vec::new())
}

pub fn closed(reason: Reason) -> EditMessage {
    let description = match reason {
        Reason::StarterDeleted => {
            "The first message was deleted and the recovery window expired. This post was automatically marked as solved."
        }
        Reason::OwnerLeft => {
            "The post owner left the server. This post was automatically marked as solved."
        }
    };
    EditMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Post Automatically Closed")
                .description(description)
                .color(0x57_F287),
        )
        .components(Vec::new())
}
