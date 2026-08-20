use anyhow::{Context as _, Result};
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateAllowedMentions, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditInteractionResponse, Message, MessageId, ReactionType, RoleId,
};

use crate::{
    bot::{State, contributor_role},
    config::SelfRoleAccessSummaryType,
    database::self_roles,
};

const PREFIX: &str = "self_roles:";
const BRAND_COLOR: u32 = 0x91_5EF9;
const ERROR_COLOR: u32 = 0xED_4245;
const SUCCESS_COLOR: u32 = 0x57_F287;
const CONTRIBUTOR_CLAIM_VALUE: &str = "__contributor_claim";

pub async fn handle_message(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    if !state.config.self_roles.enabled {
        return Ok(false);
    }
    let channel_id = state
        .config
        .self_roles
        .channel_id()?
        .context("self roles channel is not configured")?;
    if message.channel_id != channel_id || message.author.bot {
        return Ok(false);
    }
    let Some(bot_id) = state.user_id.get().copied() else {
        return Ok(false);
    };
    let content = message.content.trim();
    if content != format!("<@{bot_id}>") && content != format!("<@!{bot_id}>") {
        return Ok(false);
    }
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !message
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        return Ok(true);
    }

    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'self_roles_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|id| id.parse::<u64>().ok())
    .map(MessageId::new);

    if let Some(message_id) = stored {
        let _ = channel_id.delete_message(&ctx.http, message_id).await;
    }

    let message_id = channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(panel_embed())
                .components(panel_components(state))
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?
        .id
        .to_string();
    sqlx::query("INSERT INTO app_metadata (key, value, updated_at) VALUES ('self_roles_message_id', ?, unixepoch()) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
        .bind(message_id)
        .execute(&state.database)
        .await?;
    if let Err(error) = message.delete(&ctx.http).await {
        tracing::warn!(message_id = %message.id, %error, "Self-role panel trigger cleanup failed");
    }
    Ok(true)
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let Some(action) = component.data.custom_id.strip_prefix(PREFIX) else {
        return Ok(());
    };
    if !state.config.self_roles.enabled {
        return reply(
            ctx,
            component,
            "Self roles are currently disabled.",
            ERROR_COLOR,
        )
        .await;
    }

    if action == "category" {
        let Some(group_key) = selected_value(component) else {
            return reply(ctx, component, "No category was selected.", ERROR_COLOR).await;
        };
        return show_group(ctx, component, state, group_key, false).await;
    }
    if action == "category_update" {
        let Some(group_key) = selected_value(component) else {
            return reply(ctx, component, "No category was selected.", ERROR_COLOR).await;
        };
        return show_group(ctx, component, state, group_key, true).await;
    }
    if action == "categories" {
        return update_categories(ctx, component, state).await;
    }

    let Some((kind, group_key)) = action.split_once(':') else {
        return reply(
            ctx,
            component,
            "This self-role control is no longer valid.",
            ERROR_COLOR,
        )
        .await;
    };
    if !state.config.self_roles.groups.contains_key(group_key) {
        return reply(
            ctx,
            component,
            "This role category is no longer configured.",
            ERROR_COLOR,
        )
        .await;
    }
    match kind {
        // Keep supporting panels published by the previous version.
        "group" => show_group(ctx, component, state, group_key, false).await,
        "select" => update_roles(ctx, component, state, group_key).await,
        "more" => show_group(ctx, component, state, group_key, true).await,
        _ => Ok(()),
    }
}

async fn update_roles(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
    group_key: &str,
) -> Result<()> {
    let Some(role_key) = selected_value(component) else {
        return reply(ctx, component, "No role was selected.", ERROR_COLOR).await;
    };
    let group = &state.config.self_roles.groups[group_key];
    if role_key == CONTRIBUTOR_CLAIM_VALUE && group.contributor_claim.is_some() {
        return show_contributor_claim(ctx, component, state, group_key).await;
    }
    let Some(role) = group.roles.get(role_key) else {
        return reply(
            ctx,
            component,
            "This role is no longer configured.",
            ERROR_COLOR,
        )
        .await;
    };
    component
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    let member = state
        .guild_id
        .member(&ctx.http, component.user.id)
        .await
        .context("failed to fetch self-role member")?;
    let role_id = role.role_id()?;
    let action = if member.roles.contains(&role_id) {
        member.remove_role(&ctx.http, role_id).await?;
        "removed"
    } else {
        member.add_role(&ctx.http, role_id).await?;
        "added"
    };

    let avatar_url = component.user.avatar_url();
    match self_roles::record(
        &state.database,
        self_roles::NewEvent {
            user_id: component.user.id,
            user_name: component.user.display_name(),
            avatar_url: avatar_url.as_deref(),
            group_key,
            group_label: &group.label,
            role_key: Some(role_key),
            role_label: Some(&role.label),
            action,
        },
    )
    .await
    {
        Ok(()) => state.notify_self_role_update(),
        Err(error) => {
            tracing::error!(user_id = %component.user.id, %error, "Self-role event recording failed")
        }
    }

    let member = state
        .guild_id
        .member(&ctx.http, component.user.id)
        .await
        .context("failed to refresh self-role member")?;
    component
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .embed(result_embed(state, group_key, &member.roles))
                .components(result_components(state, group_key)),
        )
        .await?;
    Ok(())
}

async fn show_group(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
    group_key: &str,
    update_existing: bool,
) -> Result<()> {
    let member = state
        .guild_id
        .member(&ctx.http, component.user.id)
        .await
        .context("failed to fetch self-role member")?;
    let message = group_message(state, group_key, &member.roles).ephemeral(!update_existing);
    let response = if update_existing {
        CreateInteractionResponse::UpdateMessage(message)
    } else {
        CreateInteractionResponse::Message(message)
    };
    component.create_response(&ctx.http, response).await?;
    Ok(())
}

fn group_message(
    state: &State,
    group_key: &str,
    current_roles: &[RoleId],
) -> CreateInteractionResponseMessage {
    let group = &state.config.self_roles.groups[group_key];
    let mut options: Vec<CreateSelectMenuOption> = group
        .roles
        .iter()
        .map(|(key, role)| {
            let assigned = role.role_id().is_ok_and(|id| current_roles.contains(&id));
            let option = CreateSelectMenuOption::new(&role.label, key);
            if assigned {
                option.emoji(ReactionType::Unicode("✅".to_owned()))
            } else {
                option
            }
        })
        .collect();
    if let Some(claim) = &group.contributor_claim {
        let assigned = state
            .config
            .contributors
            .role_id()
            .is_ok_and(|id| current_roles.contains(&id));
        let option = CreateSelectMenuOption::new(&claim.label, CONTRIBUTOR_CLAIM_VALUE)
            .description(&claim.description);
        options.push(if assigned {
            option.emoji(ReactionType::Unicode("✅".to_owned()))
        } else {
            option
        });
    }
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .description(format!(
                    "### Manage {} access\nChoose the {} roles that match the access and updates you want.\n\n{}\n\nUse the dropdown below to update your access.",
                    group.label,
                    group.label,
                    role_sections(state, group_key, current_roles)
                ))
                .color(BRAND_COLOR),
        )
        .select_menu(
            CreateSelectMenu::new(
                format!("{PREFIX}select:{group_key}"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder(format!("Manage {} access", group.label)),
        )
}

fn result_embed(state: &State, group_key: &str, current_roles: &[RoleId]) -> CreateEmbed {
    let group = &state.config.self_roles.groups[group_key];
    CreateEmbed::new()
        .description(format!(
            "### {} access updated\n\n{}",
            group.label,
            access_summary(state, group_key, current_roles)
        ))
        .color(SUCCESS_COLOR)
}

fn result_components(state: &State, group_key: &str) -> Vec<CreateActionRow> {
    let group = &state.config.self_roles.groups[group_key];
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(format!("{PREFIX}more:{group_key}"))
            .label(format!("Manage {} access", group.label))
            .style(ButtonStyle::Secondary),
        CreateButton::new(format!("{PREFIX}categories"))
            .label("Choose another product")
            .style(ButtonStyle::Secondary),
    ])]
}

fn access_summary(state: &State, group_key: &str, current_roles: &[RoleId]) -> String {
    let group = &state.config.self_roles.groups[group_key];
    let mut channels = Vec::new();
    let mut notifications = Vec::new();
    let mut other_roles = Vec::new();
    for role in group
        .roles
        .values()
        .filter(|role| role.role_id().is_ok_and(|id| current_roles.contains(&id)))
    {
        match &role.access_summary {
            Some(summary) => match summary.kind {
                SelfRoleAccessSummaryType::ChannelAccess => {
                    channels.push(summary.value.trim().to_owned())
                }
                SelfRoleAccessSummaryType::Notifications => {
                    notifications.push(summary.value.trim().to_owned())
                }
            },
            None => other_roles.push(role.label.clone()),
        }
    }
    if let Some(claim) = &group.contributor_claim
        && state
            .config
            .contributors
            .role_id()
            .is_ok_and(|id| current_roles.contains(&id))
    {
        other_roles.push(claim.label.clone());
    }
    if channels.is_empty() && notifications.is_empty() && other_roles.is_empty() {
        return format!("You don't currently have any {} access roles.", group.label);
    }
    let mut clauses = Vec::new();
    if !channels.is_empty() {
        clauses.push(format!(
            "you now have access to {} channels",
            join_items(&channels)
        ));
    }
    if !notifications.is_empty() {
        clauses.push(format!(
            "you'll receive notifications for {}",
            join_items(&notifications)
        ));
    }
    if !other_roles.is_empty() {
        clauses.push(format!(
            "your active roles include {}",
            join_items(&other_roles)
        ));
    }
    let sentence = match clauses.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first}, and {second}"),
        _ => format!(
            "{}, and {}",
            clauses[..clauses.len() - 1].join(", "),
            clauses.last().expect("access clauses have a final value")
        ),
    };
    let mut characters = sentence.chars();
    match characters.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), characters.as_str()),
        None => String::new(),
    }
}

fn join_items(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        _ => format!(
            "{}, and {}",
            items[..items.len() - 1].join(", "),
            items.last().expect("joined items have a final value")
        ),
    }
}

fn role_line(role: &crate::config::SelfRoleConfig) -> String {
    match role.description.as_deref() {
        Some(description) => format!("> - **{}** — {description}", role.label),
        None => format!("> - {}", role.label),
    }
}

fn role_sections(state: &State, group_key: &str, current_roles: &[RoleId]) -> String {
    let group = &state.config.self_roles.groups[group_key];
    let (current, available): (Vec<_>, Vec<_>) = group
        .roles
        .values()
        .partition(|role| role.role_id().is_ok_and(|id| current_roles.contains(&id)));
    let contributor_assigned = group.contributor_claim.is_some()
        && state
            .config
            .contributors
            .role_id()
            .is_ok_and(|id| current_roles.contains(&id));
    let mut current_lines = current
        .iter()
        .map(|role| role_line(role))
        .collect::<Vec<_>>();
    if contributor_assigned {
        if let Some(claim) = &group.contributor_claim {
            current_lines.push(format!("> - {}", claim.label));
        }
    }
    let mut available_lines = available
        .iter()
        .map(|role| role_line(role))
        .collect::<Vec<_>>();
    if !contributor_assigned {
        if let Some(claim) = &group.contributor_claim {
            available_lines.push(format!("> - **{}** — {}", claim.label, claim.description));
        }
    }
    let mut sections = Vec::new();
    if !current_lines.is_empty() {
        sections.push(format!("**Your access:**\n{}", current_lines.join("\n")));
    }
    if available_lines.is_empty() {
        sections.push(format!(
            "You have every available {} access role.",
            group.label
        ));
    } else {
        sections.push(format!(
            "**Available roles:**\n{}",
            available_lines.join("\n")
        ));
    }
    sections.join("\n\n")
}

fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Manage your access\n\nChoose the products and areas you want access to. Your roles determine which channels, resources, and updates are available to you.\n\nYou can update your access at any time.\n\n**Select a product or category below to manage its roles.**")
        .color(BRAND_COLOR)
}

fn panel_components(state: &State) -> Vec<CreateActionRow> {
    vec![category_menu(state, "category")]
}

fn category_menu(state: &State, action: &str) -> CreateActionRow {
    let options = state
        .config
        .self_roles
        .groups
        .iter()
        .map(|(key, group)| {
            let option_count = group.roles.len() + usize::from(group.contributor_claim.is_some());
            CreateSelectMenuOption::new(&group.label, key).description(format!(
                "Manage {} available {}",
                option_count,
                if option_count == 1 { "role" } else { "roles" }
            ))
        })
        .collect();
    CreateActionRow::SelectMenu(
        CreateSelectMenu::new(
            format!("{PREFIX}{action}"),
            CreateSelectMenuKind::String { options },
        )
        .placeholder("Choose a product or category"),
    )
}

async fn show_contributor_claim(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
    group_key: &str,
) -> Result<()> {
    let member = state.guild_id.member(&ctx.http, component.user.id).await?;
    let already_assigned = member.roles.contains(&state.config.contributors.role_id()?);
    let (description, color) = if already_assigned {
        (
            "### Contributor role\nYou already have the Contributor role. Thank you for contributing to coolLabs projects or the community.".to_owned(),
            SUCCESS_COLOR,
        )
    } else {
        (
            "### Claim the Contributor role\nIf you have contributed code to a configured coolLabs repository, you can claim the Contributor role by verifying ownership of your GitHub account.\n\nCoolbot uses a short-lived token placed temporarily in your GitHub bio, then checks synchronized contributors, commits, and merged pull requests. Your GitHub password or private account access is never requested.\n\nSelect **Start GitHub verification** to continue.".to_owned(),
            BRAND_COLOR,
        )
    };
    let mut buttons = Vec::new();
    if !already_assigned {
        buttons.push(
            CreateButton::new(contributor_role::START_CLAIM)
                .label("Start GitHub verification")
                .style(ButtonStyle::Success),
        );
    }
    let group_label = &state.config.self_roles.groups[group_key].label;
    buttons.push(
        CreateButton::new(format!("{PREFIX}more:{group_key}"))
            .label(format!("Manage {group_label} access"))
            .style(ButtonStyle::Secondary),
    );
    buttons.push(
        CreateButton::new(format!("{PREFIX}categories"))
            .label("Choose another product")
            .style(ButtonStyle::Secondary),
    );
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(CreateEmbed::new().description(description).color(color))
                    .components(vec![CreateActionRow::Buttons(buttons)]),
            ),
        )
        .await?;
    Ok(())
}

async fn update_categories(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let categories = state
        .config
        .self_roles
        .groups
        .values()
        .map(|group| format!("> - {}", group.label))
        .collect::<Vec<_>>()
        .join("\n");
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description(format!("### Choose another product\nThese are the available products and categories:\n{categories}\n\nUse the dropdown below to choose a category."))
                            .color(BRAND_COLOR),
                    )
                    .components(vec![category_menu(state, "category_update")]),
            ),
        )
        .await?;
    Ok(())
}

fn selected_value(component: &ComponentInteraction) -> Option<&str> {
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        return None;
    };
    values.first().map(String::as_str)
}

async fn reply(
    ctx: &Context,
    component: &ComponentInteraction,
    description: &str,
    color: u32,
) -> Result<()> {
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .embed(CreateEmbed::new().description(description).color(color)),
            ),
        )
        .await?;
    Ok(())
}
