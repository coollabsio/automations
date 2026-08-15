mod presentation;
mod workflow;

use anyhow::{Context as _, Result};
use serenity::all::{
    ActionRowComponent, Channel, ChannelId, ChannelType, CommandInteraction, ComponentInteraction,
    ComponentInteractionDataKind, Context, CreateAllowedMentions, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditInteractionResponse,
    GuildChannel, ModalInteraction, UserId,
};

use crate::{
    bot::State,
    config::{ForumConfig, ProductConfig},
    database::developer_reviews::{self, Request},
};

pub(crate) async fn dashboard(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
    user_type: &str,
) -> Result<()> {
    let actor = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    workflow::escalate(ctx, state, thread_id, actor, user_type, None).await
}

pub(crate) struct DashboardMember {
    pub id: u64,
    pub name: String,
    pub avatar_url: String,
}

pub(crate) async fn dashboard_members(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
) -> Result<Vec<DashboardMember>> {
    let members = load_thread_members(ctx, state, thread_id).await?;
    Ok(members
        .into_iter()
        .map(|member| DashboardMember {
            id: member.user.id.get(),
            name: member.display_name().to_owned(),
            avatar_url: member.user.face(),
        })
        .collect())
}

pub(crate) async fn dashboard_request_details(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
    user_type: &str,
    target: UserId,
) -> Result<()> {
    validate_type(ctx, state, thread_id, user_type).await?;
    let members = load_thread_members(ctx, state, thread_id).await?;
    if !members.iter().any(|member| member.user.id == target) {
        anyhow::bail!("selected user is not following this post");
    }
    let actor = state
        .user_id
        .get()
        .copied()
        .context("bot user ID is unavailable")?;
    let message = thread_id
        .send_message(
            &ctx.http,
            presentation::details_request(actor, target)
                .allowed_mentions(CreateAllowedMentions::new().users([target])),
        )
        .await?;
    developer_reviews::save_request(
        &state.database,
        &Request {
            thread_id,
            target_user_id: target,
            staff_user_id: actor,
            user_type: user_type.to_owned(),
            request_message_id: message.id,
        },
    )
    .await
}

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let Some((_, product, forum, thread)) = context(ctx, state, command.channel_id).await? else {
        return reply(
            ctx,
            command,
            error_message("Developer review is not configured for this post."),
        )
        .await;
    };
    if forum.ignores_post(command.channel_id) {
        return reply(
            ctx,
            command,
            error_message("This pinned conversation is not a support post."),
        )
        .await;
    }
    if !authorized(command.member.as_deref(), state)? {
        return reply(
            ctx,
            command,
            error_message("You are not authorized to escalate this post."),
        )
        .await;
    }
    let review_tag = forum
        .developer_review_tag_id()?
        .context("developer review tag is missing")?;
    if thread.applied_tags.contains(&review_tag)
        || developer_reviews::has_alert(&state.database, thread.id).await?
    {
        return reply(
            ctx,
            command,
            CreateInteractionResponseMessage::new()
                .embed(
                    CreateEmbed::new()
                        .description("This post is already marked for developer review.")
                        .color(0xF0_9E3A),
                )
                .ephemeral(true),
        )
        .await;
    }
    let review = product
        .developer_review
        .as_ref()
        .context("developer review configuration is missing")?;
    let response = if review.user_types.len() == 1 {
        let key = review
            .user_types
            .keys()
            .next()
            .context("developer review has no user types")?;
        presentation::actions(key)
    } else {
        presentation::type_selector(review.user_types.iter())
    };
    reply(ctx, command, response).await
}

pub async fn component(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let id = interaction.data.custom_id.as_str();
    if !id.starts_with("developer-review:") {
        return Ok(());
    }
    if id == presentation::RESOLVE {
        return workflow::resolve_alert(ctx, interaction, state).await;
    }
    if id == presentation::SUBMIT {
        return open_modal(ctx, interaction, state).await;
    }
    if !authorized(interaction.member.as_ref(), state)? {
        return component_reply(
            ctx,
            interaction,
            error_message("You are not authorized to use this workflow."),
        )
        .await;
    }

    if id == presentation::TYPE_SELECT {
        let selected = string_value(interaction)?;
        return interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(presentation::actions(selected)),
            )
            .await
            .map_err(Into::into);
    }
    if let Some(user_type) = id.strip_prefix(presentation::REQUEST_PREFIX) {
        validate_type(ctx, state, interaction.channel_id, user_type).await?;
        let options = thread_member_options(ctx, state, interaction.channel_id).await?;
        if options.is_empty() {
            return component_reply(
                ctx,
                interaction,
                error_message("No eligible users are following this post."),
            )
            .await;
        }
        return interaction
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(presentation::user_selector(
                    user_type, options,
                )),
            )
            .await
            .map_err(Into::into);
    }
    if let Some(user_type) = id.strip_prefix(presentation::USER_PREFIX) {
        let target = string_value(interaction)?
            .parse::<u64>()
            .context("selected developer review user is invalid")
            .map(UserId::new)?;
        return request_details(ctx, interaction, state, user_type, target).await;
    }
    if let Some(user_type) = id.strip_prefix(presentation::ALERT_PREFIX) {
        interaction
            .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
            .await?;
        workflow::escalate(
            ctx,
            state,
            interaction.channel_id,
            interaction.user.id,
            user_type,
            None,
        )
        .await?;
        interaction
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new()
                    .content("Developer review alert sent.")
                    .components(Vec::new()),
            )
            .await
            .context("failed to confirm developer review alert")?;
    }
    Ok(())
}

pub async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if modal.data.custom_id != presentation::MODAL {
        return Ok(());
    }
    let request = developer_reviews::request(&state.database, modal.channel_id)
        .await?
        .context("developer review request is no longer active")?;
    if modal.user.id != request.target_user_id {
        return Ok(());
    }
    let details = modal_values(modal);
    modal
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description(
                                "Thank you. Your information was submitted to the core team.",
                            )
                            .color(0x57_F287),
                    )
                    .ephemeral(true),
            ),
        )
        .await?;
    workflow::escalate(
        ctx,
        state,
        request.thread_id,
        request.staff_user_id,
        &request.user_type,
        Some(&details),
    )
    .await?;
    let _ = request
        .thread_id
        .delete_message(&ctx.http, request.request_message_id)
        .await;
    developer_reviews::remove_request(&state.database, request.thread_id).await?;
    Ok(())
}

async fn request_details(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &State,
    user_type: &str,
    target: UserId,
) -> Result<()> {
    validate_type(ctx, state, interaction.channel_id, user_type).await?;
    let message = interaction
        .channel_id
        .send_message(
            &ctx.http,
            presentation::details_request(interaction.user.id, target)
                .allowed_mentions(CreateAllowedMentions::new().users([target])),
        )
        .await
        .context("failed to request developer review details")?;
    developer_reviews::save_request(
        &state.database,
        &Request {
            thread_id: interaction.channel_id,
            target_user_id: target,
            staff_user_id: interaction.user.id,
            user_type: user_type.to_string(),
            request_message_id: message.id,
        },
    )
    .await?;
    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description("Information request sent.")
                            .color(0x57_F287),
                    )
                    .components(Vec::new()),
            ),
        )
        .await?;
    Ok(())
}

async fn open_modal(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let request = developer_reviews::request(&state.database, interaction.channel_id).await?;
    if request
        .as_ref()
        .is_none_or(|request| request.target_user_id != interaction.user.id)
    {
        return component_reply(
            ctx,
            interaction,
            error_message("Only the selected user can submit this information."),
        )
        .await;
    }
    interaction
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Modal(presentation::details_modal()),
        )
        .await?;
    Ok(())
}

async fn context<'a>(
    ctx: &Context,
    state: &'a State,
    channel_id: ChannelId,
) -> Result<Option<(&'a str, &'a ProductConfig, &'a ForumConfig, GuildChannel)>> {
    let Channel::Guild(thread) = channel_id.to_channel(&ctx.http).await? else {
        return Ok(None);
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) {
        return Ok(None);
    }
    let Some(parent) = thread.parent_id else {
        return Ok(None);
    };
    Ok(state
        .config
        .developer_review_for_channel(parent)
        .and_then(|(name, product, forum)| {
            (product.developer_review.is_some()
                && forum.developer_review_tag_id().ok().flatten().is_some())
            .then_some((name, product, forum, thread))
        }))
}

async fn validate_type(
    ctx: &Context,
    state: &State,
    channel_id: ChannelId,
    key: &str,
) -> Result<()> {
    let (_, product, _, _) = context(ctx, state, channel_id)
        .await?
        .context("developer review is not configured for this post")?;
    if !product
        .developer_review
        .as_ref()
        .is_some_and(|review| review.user_types.contains_key(key))
    {
        anyhow::bail!("selected developer review user type is invalid");
    }
    Ok(())
}

pub(super) fn authorized(member: Option<&serenity::all::Member>, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(member.is_some_and(|member| member.roles.contains(&role)))
}

fn string_value(interaction: &ComponentInteraction) -> Result<&str> {
    let ComponentInteractionDataKind::StringSelect { values } = &interaction.data.kind else {
        anyhow::bail!("developer review selection is invalid");
    };
    values
        .first()
        .map(String::as_str)
        .context("developer review selection is empty")
}

async fn thread_member_options(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
) -> Result<Vec<serenity::all::CreateSelectMenuOption>> {
    let members = load_thread_members(ctx, state, thread_id).await?;
    Ok(members
        .into_iter()
        .take(25)
        .map(|member| {
            serenity::all::CreateSelectMenuOption::new(
                member.display_name().chars().take(100).collect::<String>(),
                member.user.id.to_string(),
            )
        })
        .collect())
}

async fn load_thread_members(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
) -> Result<Vec<serenity::all::Member>> {
    let members = thread_id
        .get_thread_members(&ctx.http)
        .await
        .context("failed to load users following the post")?;
    let mut resolved = Vec::new();
    for thread_member in members {
        if resolved.len() == 25 {
            break;
        }
        let member = match thread_member.member {
            Some(member) => member,
            None => match ctx
                .http
                .get_member(state.guild_id, thread_member.user_id)
                .await
            {
                Ok(member) => member,
                Err(_) => continue,
            },
        };
        if member.user.bot {
            continue;
        }
        resolved.push(member);
    }
    Ok(resolved)
}

fn modal_values(modal: &ModalInteraction) -> Vec<(String, String)> {
    let label = |id: &str| match id {
        "email" => "Email Address",
        "started" => "Issue Start Time",
        "accessible" => "Deployed Apps Accessible",
        "urgency" => "Urgency",
        "actions" => "Actions Before Issue",
        _ => "Details",
    };
    modal
        .data
        .components
        .iter()
        .flat_map(|row| &row.components)
        .filter_map(|component| {
            let ActionRowComponent::InputText(input) = component else {
                return None;
            };
            input
                .value
                .as_ref()
                .map(|value| (label(&input.custom_id).to_string(), value.clone()))
        })
        .collect()
}

pub(super) fn error_message(description: &str) -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .embed(CreateEmbed::new().description(description).color(0xED_4245))
        .ephemeral(true)
}

async fn reply(
    ctx: &Context,
    command: &CommandInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    command
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}

pub(super) async fn component_reply(
    ctx: &Context,
    interaction: &ComponentInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}
