mod presentation;

use anyhow::{Context as _, Result};
use serenity::all::{
    ActionRowComponent, Channel, ChannelType, CommandInteraction, ComponentInteraction,
    ComponentInteractionDataKind, Context, CreateAllowedMentions, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, EditMessage,
    GuildChannel, ModalInteraction, UserId,
};

use crate::{
    bot::State,
    database::private_details::{self, Request},
};

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    if !authorized(command.member.as_deref(), state)? {
        return reply(
            ctx,
            command,
            error("You do not have permission to use this command."),
        )
        .await;
    }
    let Some(thread) = configured_thread(ctx, command.channel_id, state).await? else {
        return reply(
            ctx,
            command,
            error("This command can only be used in a configured support post."),
        )
        .await;
    };
    let options = member_options(ctx, state, thread.id).await?;
    if options.is_empty() {
        return reply(
            ctx,
            command,
            error("No eligible users are following this post."),
        )
        .await;
    }
    reply(ctx, command, presentation::user_selector(options)).await
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    match component.data.custom_id.as_str() {
        presentation::USER_SELECT => select_user(ctx, component, state).await,
        presentation::SUBMIT => open_modal(ctx, component, state).await,
        _ => Ok(()),
    }
}

pub async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if modal.data.custom_id != presentation::MODAL {
        return Ok(());
    }
    let request = private_details::find(&state.database, modal.channel_id)
        .await?
        .context("private details request is no longer active")?;
    if modal.user.id != request.target_user_id {
        return Ok(());
    }
    let details = modal_value(modal).context("private details submission is empty")?;
    let post_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, request.thread_id, request.thread_id
    );
    state
        .config
        .private_details
        .channel_id()?
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(format!(
                    "Hey <@{}>, you received a private submission.",
                    request.staff_user_id
                ))
                .allowed_mentions(
                    CreateAllowedMentions::new().users([request.staff_user_id, modal.user.id]),
                )
                .embed(presentation::submission(modal.user.id, &post_url, details)),
        )
        .await
        .context("failed to forward private details")?;
    modal.defer(&ctx.http).await?;
    request
        .thread_id
        .edit_message(
            &ctx.http,
            request.request_message_id,
            EditMessage::new()
                .content("")
                .embed(
                    CreateEmbed::new()
                        .description(format!(
                            "<@{}> received your submission.",
                            request.staff_user_id
                        ))
                        .color(0x57_F287),
                )
                .components(Vec::new()),
        )
        .await
        .context("failed to complete private details request")?;
    private_details::remove(&state.database, request.thread_id).await?;
    Ok(())
}

async fn select_user(ctx: &Context, component: &ComponentInteraction, state: &State) -> Result<()> {
    if !authorized(component.member.as_ref(), state)? {
        return component_reply(
            ctx,
            component,
            error("You are not authorized to request private details."),
        )
        .await;
    }
    configured_thread(ctx, component.channel_id, state)
        .await?
        .context("private details selector is not in a configured support post")?;
    let target = string_value(component)?
        .parse::<u64>()
        .context("selected private details user is invalid")
        .map(UserId::new)?;
    let followers = component.channel_id.get_thread_members(&ctx.http).await?;
    if !followers.iter().any(|member| member.user_id == target) {
        anyhow::bail!("selected user is no longer following this post");
    }
    if let Some(existing) = private_details::find(&state.database, component.channel_id).await? {
        let _ = component
            .channel_id
            .delete_message(&ctx.http, existing.request_message_id)
            .await;
    }
    let message = component
        .channel_id
        .send_message(
            &ctx.http,
            presentation::request(component.user.id, target)
                .allowed_mentions(CreateAllowedMentions::new().users([target])),
        )
        .await
        .context("failed to send private details request")?;
    private_details::save(
        &state.database,
        &Request {
            thread_id: component.channel_id,
            target_user_id: target,
            staff_user_id: component.user.id,
            request_message_id: message.id,
        },
    )
    .await?;
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description("Private details request sent.")
                            .color(0x57_F287),
                    )
                    .components(Vec::new()),
            ),
        )
        .await?;
    Ok(())
}

async fn open_modal(ctx: &Context, component: &ComponentInteraction, state: &State) -> Result<()> {
    let request = private_details::find(&state.database, component.channel_id).await?;
    if request
        .as_ref()
        .is_none_or(|request| request.target_user_id != component.user.id)
    {
        return component_reply(
            ctx,
            component,
            error("You are not authorized to submit this information."),
        )
        .await;
    }
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Modal(presentation::modal()),
        )
        .await?;
    Ok(())
}

async fn configured_thread(
    ctx: &Context,
    channel_id: serenity::all::ChannelId,
    state: &State,
) -> Result<Option<GuildChannel>> {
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
    let Some(forum) = state.config.forum_for_channel(parent) else {
        return Ok(None);
    };
    Ok((!forum.ignores_post(thread.id)).then_some(thread))
}

async fn member_options(
    ctx: &Context,
    state: &State,
    thread_id: serenity::all::ChannelId,
) -> Result<Vec<serenity::all::CreateSelectMenuOption>> {
    let mut options = Vec::new();
    for follower in thread_id.get_thread_members(&ctx.http).await? {
        if options.len() == 25 {
            break;
        }
        let member = match follower.member {
            Some(member) => member,
            None => match ctx.http.get_member(state.guild_id, follower.user_id).await {
                Ok(member) => member,
                Err(_) => continue,
            },
        };
        if member.user.bot {
            continue;
        }
        let label = member
            .nick
            .as_deref()
            .unwrap_or(&member.user.name)
            .chars()
            .take(100)
            .collect::<String>();
        options.push(serenity::all::CreateSelectMenuOption::new(
            label,
            member.user.id.to_string(),
        ));
    }
    Ok(options)
}

fn authorized(member: Option<&serenity::all::Member>, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(member.is_some_and(|member| member.roles.contains(&role)))
}

fn string_value(component: &ComponentInteraction) -> Result<&str> {
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        anyhow::bail!("private details selection is invalid");
    };
    values
        .first()
        .map(String::as_str)
        .context("private details selection is empty")
}

fn modal_value(modal: &ModalInteraction) -> Option<&str> {
    modal
        .data
        .components
        .iter()
        .flat_map(|row| &row.components)
        .find_map(|component| {
            let ActionRowComponent::InputText(input) = component else {
                return None;
            };
            (input.custom_id == "details")
                .then_some(input.value.as_deref())
                .flatten()
        })
}

fn error(description: &str) -> CreateInteractionResponseMessage {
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

async fn component_reply(
    ctx: &Context,
    component: &ComponentInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    component
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}
