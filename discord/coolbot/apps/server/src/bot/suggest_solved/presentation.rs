use serenity::all::{CreateAllowedMentions, CreateEmbed, CreateMessage, Message, UserId};

use crate::bot::solved_workflow;

pub fn message(owner: UserId, reply: Option<&Message>) -> CreateMessage {
    let mut message = CreateMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Mark as Solved?")
                .description(
                    "It looks like your issue might be solved. If that’s the case, use the button below to mark this post as solved.",
                )
                .color(0x57F287),
        )
        .components(solved_workflow::solved_button_components())
        .allowed_mentions(
            CreateAllowedMentions::new()
                .users([owner])
                .replied_user(reply.is_some()),
        );
    if let Some(reply) = reply {
        message = message.reference_message(reply);
    } else {
        message = message.content(format!("Hey <@{owner}>!"));
    }
    message
}
