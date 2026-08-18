use anyhow::{Context as _, Result};
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateAllowedMentions, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditMessage, MessageId, RoleId,
};

use crate::{bot::State, database::self_roles};

const PREFIX: &str = "self_roles:";
const REMOVE_ALL: &str = "remove_all";
const BRAND_COLOR: u32 = 0x91_5EF9;
const ERROR_COLOR: u32 = 0xED_4245;
const SUCCESS_COLOR: u32 = 0x57_F287;

pub async fn ensure_panel(ctx: &Context, state: &State) -> Result<()> {
    if !state.config.self_roles.enabled {
        return Ok(());
    }
    let channel_id = state
        .config
        .self_roles
        .channel_id()?
        .context("self roles channel is not configured")?;
    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'self_roles_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|id| id.parse::<u64>().ok())
    .map(MessageId::new);

    if let Some(message_id) = stored {
        let edit = EditMessage::new()
            .embed(panel_embed())
            .components(panel_components(state))
            .allowed_mentions(CreateAllowedMentions::new())
            .remove_all_attachments();
        if channel_id
            .edit_message(&ctx.http, message_id, edit)
            .await
            .is_ok()
        {
            return Ok(());
        }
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
    Ok(())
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
        "select" => toggle_role(ctx, component, state, group_key).await,
        "more" => show_group(ctx, component, state, group_key, true).await,
        _ => Ok(()),
    }
}

async fn toggle_role(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
    group_key: &str,
) -> Result<()> {
    let Some(value) = selected_value(component) else {
        return reply(ctx, component, "No role was selected.", ERROR_COLOR).await;
    };
    let group = &state.config.self_roles.groups[group_key];
    let member = state
        .guild_id
        .member(&ctx.http, component.user.id)
        .await
        .context("failed to fetch self-role member")?;

    let (result, role_key, role_label, action) = if value == REMOVE_ALL {
        for role in group.roles.values() {
            let role_id = role.role_id()?;
            if member.roles.contains(&role_id) {
                member.remove_role(&ctx.http, role_id).await?;
            }
        }
        (
            format!("You no longer have any roles for **{}**.", group.label),
            None,
            None,
            "removed_all",
        )
    } else {
        let Some(role) = group.roles.get(value) else {
            return reply(
                ctx,
                component,
                "This role is no longer configured.",
                ERROR_COLOR,
            )
            .await;
        };
        let role_id = role.role_id()?;
        if member.roles.contains(&role_id) {
            member.remove_role(&ctx.http, role_id).await?;
            (
                format!("You no longer have **{}**.", role.label),
                Some(value),
                Some(role.label.as_str()),
                "removed",
            )
        } else {
            member.add_role(&ctx.http, role_id).await?;
            (
                format!("You now have **{}**.", role.label),
                Some(value),
                Some(role.label.as_str()),
                "added",
            )
        }
    };

    let avatar_url = component.user.avatar_url();
    if let Err(error) = self_roles::record(
        &state.database,
        self_roles::NewEvent {
            user_id: component.user.id,
            user_name: component.user.display_name(),
            avatar_url: avatar_url.as_deref(),
            group_key,
            group_label: &group.label,
            role_key,
            role_label,
            action,
        },
    )
    .await
    {
        tracing::error!(user_id = %component.user.id, %error, "Self-role event recording failed");
    } else {
        state.notify_self_role_update();
    }

    let member = state
        .guild_id
        .member(&ctx.http, component.user.id)
        .await
        .context("failed to refresh self-role member")?;
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(result_message(
                state,
                group_key,
                &member.roles,
                &result,
            )),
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
    let roles = role_sections(state, group_key, current_roles);
    let options = group
        .roles
        .iter()
        .map(|(key, role)| CreateSelectMenuOption::new(&role.label, key))
        .chain(std::iter::once(CreateSelectMenuOption::new(
            format!("Remove all {} roles", group.label),
            REMOVE_ALL,
        )))
        .collect();
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .description(format!(
                    "{roles}\n\nUse the dropdown below to add or remove roles."
                ))
                .color(BRAND_COLOR),
        )
        .select_menu(
            CreateSelectMenu::new(
                format!("{PREFIX}select:{group_key}"),
                CreateSelectMenuKind::String { options },
            )
            .placeholder(format!("Manage {} roles", group.label)),
        )
}

fn result_message(
    state: &State,
    group_key: &str,
    current_roles: &[RoleId],
    result: &str,
) -> CreateInteractionResponseMessage {
    let group = &state.config.self_roles.groups[group_key];
    let roles = role_sections(state, group_key, current_roles);
    CreateInteractionResponseMessage::new()
        .embed(
            CreateEmbed::new()
                .description(format!("{result}\n\n{roles}"))
                .color(SUCCESS_COLOR),
        )
        .components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("{PREFIX}more:{group_key}"))
                .label(format!("Manage more {} roles", group.label))
                .style(ButtonStyle::Secondary),
            CreateButton::new(format!("{PREFIX}categories"))
                .label("Choose another category")
                .style(ButtonStyle::Secondary),
        ])])
}

fn role_sections(state: &State, group_key: &str, current_roles: &[RoleId]) -> String {
    let group = &state.config.self_roles.groups[group_key];
    let (current, available): (Vec<_>, Vec<_>) = group
        .roles
        .values()
        .partition(|role| role.role_id().is_ok_and(|id| current_roles.contains(&id)));
    let current = if current.is_empty() {
        format!("You don't have any roles for **{}** yet.", group.label)
    } else {
        format!(
            "These are the roles you have for **{}**:\n{}",
            group.label,
            current
                .iter()
                .map(|role| format!("> - {}", role.label))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    let available = if available.is_empty() {
        format!(
            "You already have every role available for **{}**.",
            group.label
        )
    } else {
        format!(
            "These are the roles available for **{}** that you don't have:\n{}",
            group.label,
            available
                .iter()
                .map(|role| format!("> - {}", role.label))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    format!("{current}\n\n{available}")
}

fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Customize your roles\n\nChoose roles for the products you use and the updates you want to receive. You can change your selections at any time.\n\n**How it works:**\n1. Choose a product or category below.\n2. Select a role to add or remove it.\n3. Repeat for any other roles you want.")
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
            CreateSelectMenuOption::new(&group.label, key).description(format!(
                "Manage {} available {}",
                group.roles.len(),
                if group.roles.len() == 1 {
                    "role"
                } else {
                    "roles"
                }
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
                            .description(format!("### Choose another category\nThese are the available categories:\n{categories}\n\nUse the dropdown below to choose a category."))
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
