mod presentation;
mod publisher;
mod worker;

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serenity::all::{
    CommandInteraction, ComponentInteraction, Context, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, EditInteractionResponse, ResolvedValue,
};

use crate::{
    bot::State,
    database::pages::{self, Page},
};

pub use worker::start;

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    if !authorized(command, state)? {
        return reply(
            ctx,
            command,
            error("You are not authorized to send a page."),
        )
        .await;
    }
    if !state.config.paging.enabled
        || state.paging.topic.is_none()
        || state.paging.response_topic.is_none()
    {
        return reply(ctx, command, error("Paging is not configured.")).await;
    }
    let options = command.data.options();
    let title = string_option(&options, "title")?;
    let description = string_option(&options, "description")?;
    let priority = integer_option(&options, "priority")?;
    let page = new_page(
        command,
        title,
        description,
        priority,
        state.config.paging.response_timeout_hours,
    );
    let since = now() - state.config.paging.duplicate_cooldown_minutes as i64 * 60;
    let duplicate = pages::recent_matching(&state.database, title, since).await?;
    pages::insert(&state.database, &page).await?;
    state.notify_paging_update();
    if let Some(previous) = duplicate {
        return reply(ctx, command, presentation::duplicate(&previous, &page.id)).await;
    }
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(
                    CreateEmbed::new()
                        .title("Sending page…")
                        .description("Publishing the notification to Ntfy.")
                        .color(0x58_65F2),
                ),
            ),
        )
        .await?;
    let message = command.get_response(&ctx.http).await?;
    send(ctx, state, page, message).await
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let Some((action, page_id)) = component
        .data
        .custom_id
        .strip_prefix("page:")
        .and_then(|id| id.split_once(':'))
    else {
        return Ok(());
    };
    component
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    let page = pages::get(&state.database, page_id)
        .await?
        .context("page confirmation expired")?;
    if page.requester_id as u64 != component.user.id.get() {
        anyhow::bail!("only the page requester can confirm this page");
    }
    if action == "cancel" {
        pages::set_status(&state.database, page_id, "cancelled").await?;
        state.notify_paging_update();
        component
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new()
                    .content("Page cancelled.")
                    .embeds(Vec::new())
                    .components(Vec::new()),
            )
            .await?;
        return Ok(());
    }
    if action != "confirm" {
        return Ok(());
    }
    let message = component
        .channel_id
        .send_message(&ctx.http, CreateMessage::new().content("Sending page…"))
        .await?;
    component.delete_response(&ctx.http).await?;
    send(ctx, state, page, message).await
}

async fn send(
    ctx: &Context,
    state: &State,
    page: Page,
    mut message: serenity::all::Message,
) -> Result<()> {
    pages::set_status(&state.database, &page.id, "sending").await?;
    state.notify_paging_update();
    message
        .edit(
            &ctx.http,
            presentation::edit(CreateEmbed::new().title("Sending page…").color(0x58_65F2)),
        )
        .await?;
    if let Err(error) = publisher::send(state, &page, &message.link()).await {
        pages::set_status(&state.database, &page.id, "failed").await?;
        state.notify_paging_update();
        message
            .edit(
                &ctx.http,
                presentation::edit(
                    CreateEmbed::new()
                        .title("Page failed")
                        .description("The notification could not be delivered.")
                        .color(0xED_4245),
                ),
            )
            .await?;
        return Err(error);
    }
    pages::mark_pending(&state.database, &page.id, message.id.get()).await?;
    state.notify_paging_update();
    message
        .edit(&ctx.http, presentation::edit(presentation::pending(&page)))
        .await?;
    Ok(())
}

fn new_page(
    command: &CommandInteraction,
    title: &str,
    description: &str,
    priority: i64,
    timeout: u64,
) -> Page {
    let created_at = now();
    Page {
        id: format!("PG-{}", base36(command.id.get())),
        requester_id: command.user.id.get() as i64,
        requester_name: command.member.as_deref().map_or_else(
            || command.user.name.clone(),
            |member| member.display_name().to_owned(),
        ),
        requester_avatar_url: Some(
            command
                .member
                .as_deref()
                .and_then(|member| member.avatar_url())
                .unwrap_or_else(|| command.user.face()),
        ),
        channel_id: command.channel_id.get() as i64,
        message_id: None,
        title: title.trim().to_owned(),
        description: description.trim().to_owned(),
        priority,
        status: "draft".to_owned(),
        response: None,
        created_at,
        expires_at: created_at + timeout as i64 * 3600,
    }
}

fn string_option<'a>(
    options: &'a [serenity::all::ResolvedOption<'a>],
    name: &str,
) -> Result<&'a str> {
    options
        .iter()
        .find_map(|option| (option.name == name).then_some(&option.value))
        .and_then(|value| match value {
            ResolvedValue::String(value) => Some(*value),
            _ => None,
        })
        .context("missing page option")
}

fn integer_option(options: &[serenity::all::ResolvedOption<'_>], name: &str) -> Result<i64> {
    options
        .iter()
        .find_map(|option| (option.name == name).then_some(&option.value))
        .and_then(|value| match value {
            ResolvedValue::Integer(value) => Some(*value),
            _ => None,
        })
        .context("missing page priority")
}

fn authorized(command: &CommandInteraction, state: &State) -> Result<bool> {
    Ok(command.member.as_deref().is_some_and(|member| {
        state
            .config
            .authorization
            .authorized_role_id()
            .is_ok_and(|role| member.roles.contains(&role))
    }))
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
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn base36(mut value: u64) -> String {
    let mut out = Vec::new();
    while value > 0 {
        let digit = (value % 36) as u8;
        out.push(if digit < 10 {
            b'0' + digit
        } else {
            b'A' + digit - 10
        });
        value /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_else(|_| "PAGE".to_owned())
}
