use serenity::all::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateMessage, UserId,
};

const SOLVED_BUTTON: &str = "post-workflow:solved";
const NOT_SOLVED_BUTTON: &str = "post-workflow:not-solved";

pub fn recognizes(custom_id: &str) -> bool {
    matches!(custom_id, SOLVED_BUTTON | NOT_SOLVED_BUTTON)
}

pub fn requests_solved(custom_id: &str) -> bool {
    custom_id == SOLVED_BUTTON
}

pub fn solved_embed(actor: UserId, close_at: i64) -> CreateEmbed {
    CreateEmbed::new()
        .title("Post Solved")
        .description(format!(
            "<@{actor}> marked this post as solved.\nIt will be automatically closed and locked <t:{close_at}:R>."
        ))
        .color(0x57F287)
}

pub fn not_solved_embed(actor: UserId) -> CreateEmbed {
    CreateEmbed::new()
        .title("Post Not Solved")
        .description(format!("<@{actor}> marked this post as not solved."))
        .color(0xFEE75C)
}

pub fn solved_message(actor: UserId, close_at: i64) -> CreateMessage {
    CreateMessage::new()
        .embed(solved_embed(actor, close_at))
        .components(not_solved_components())
}

pub fn solved_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(SOLVED_BUTTON)
            .label("Mark as Solved")
            .style(ButtonStyle::Success),
    ])]
}

pub fn not_solved_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(NOT_SOLVED_BUTTON)
            .label("Mark as Not Solved")
            .style(ButtonStyle::Secondary),
    ])]
}
