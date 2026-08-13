use serenity::all::{
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateMessage,
    CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption, InputTextStyle,
    UserId,
};

use crate::config::DeveloperReviewUserType;

pub const TYPE_SELECT: &str = "developer-review:type";
pub const ALERT_PREFIX: &str = "developer-review:alert:";
pub const REQUEST_PREFIX: &str = "developer-review:request:";
pub const USER_PREFIX: &str = "developer-review:user:";
pub const SUBMIT: &str = "developer-review:submit";
pub const MODAL: &str = "developer-review:modal";
pub const RESOLVE: &str = "developer-review:resolve";

pub fn type_selector<'a>(
    types: impl Iterator<Item = (&'a String, &'a DeveloperReviewUserType)>,
) -> serenity::all::CreateInteractionResponseMessage {
    let options = types
        .map(|(key, user_type)| CreateSelectMenuOption::new(&user_type.label, key))
        .collect();
    let select = CreateSelectMenu::new(TYPE_SELECT, CreateSelectMenuKind::String { options })
        .placeholder("Choose the user type");
    serenity::all::CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Needs Developer Review")
                .description("Choose the type of user who needs assistance.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::SelectMenu(select)])
        .ephemeral(true)
}

pub fn actions(user_type: &str) -> serenity::all::CreateInteractionResponseMessage {
    serenity::all::CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .title("Needs Developer Review")
                .description("Choose how to escalate this post.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("{ALERT_PREFIX}{user_type}"))
                .label("Alert Developers Now")
                .style(ButtonStyle::Primary),
            CreateButton::new(format!("{REQUEST_PREFIX}{user_type}"))
                .label("Request Details First")
                .style(ButtonStyle::Secondary),
        ])])
        .ephemeral(true)
}

pub fn user_selector(
    user_type: &str,
    options: Vec<CreateSelectMenuOption>,
) -> serenity::all::CreateInteractionResponseMessage {
    let select = CreateSelectMenu::new(
        format!("{USER_PREFIX}{user_type}"),
        CreateSelectMenuKind::String { options },
    )
    .placeholder("Choose the user who should provide details");
    serenity::all::CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .description("Select the user to request more information from.")
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::SelectMenu(select)])
        .ephemeral(true)
}

pub fn details_request(staff: UserId, target: UserId) -> CreateMessage {
    CreateMessage::new()
        .content(format!("Hey <@{target}>!"))
        .embed(
            CreateEmbed::new()
                .description(format!(
                    "<@{staff}> needs more details before escalating this post to the core team. Please use the button below to provide them."
                ))
                .color(0x58_65F2),
        )
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(SUBMIT)
                .label("Submit Information")
                .style(ButtonStyle::Primary),
        ])])
}

pub fn details_modal() -> CreateModal {
    let input = |style, label, id, placeholder, max_length| {
        CreateActionRow::InputText(
            CreateInputText::new(style, label, id)
                .placeholder(placeholder)
                .max_length(max_length),
        )
    };
    CreateModal::new(MODAL, "coolLabs Support").components(vec![
        input(
            InputTextStyle::Short,
            "Email",
            "email",
            "Enter your Coolify Cloud account email",
            200,
        ),
        input(
            InputTextStyle::Short,
            "When did this issue start?",
            "started",
            "Example: Feb 29 at 5:22 PM GMT+1",
            200,
        ),
        input(
            InputTextStyle::Short,
            "Are your deployed apps accessible?",
            "accessible",
            "Example: Yes",
            200,
        ),
        input(
            InputTextStyle::Short,
            "How soon do you need a fix?",
            "urgency",
            "Example: Tomorrow is okay",
            200,
        ),
        input(
            InputTextStyle::Paragraph,
            "What actions led to this issue?",
            "actions",
            "Example: I changed the proxy labels for Traefik",
            1_000,
        ),
    ])
}

pub fn alert(
    post_url: &str,
    user_type: &str,
    staff: UserId,
    details: Option<&[(String, String)]>,
) -> CreateEmbed {
    let mut description =
        format!("**Basic Information**\n- Post: {post_url}\n- User Type: `{user_type}`");
    if let Some(details) = details {
        description.push_str("\n\n**Information from User**");
        for (label, value) in details {
            let value = value.replace(['`', '\r', '\n'], " ");
            description.push_str(&format!("\n- {label}: `{value}`"));
        }
    }
    CreateEmbed::new()
        .description(description)
        .footer(serenity::all::CreateEmbedFooter::new(format!(
            "Invoked by {staff}"
        )))
        .color(0xF0_9E3A)
}

pub fn resolve_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(RESOLVE)
            .label("Mark as Resolved")
            .style(ButtonStyle::Success),
    ])]
}
