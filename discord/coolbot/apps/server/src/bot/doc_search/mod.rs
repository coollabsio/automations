mod presentation;
mod sync;

use std::sync::Arc;

use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelId, ChannelType, CommandDataOptionValue, CommandInteraction,
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, EditInteractionResponse,
    EditThread, ForumTagId, GuildChannel, UserId,
};

use crate::{
    bot::State,
    config::{ForumConfig, ProductConfig},
    database::documentation::{self, Entry},
};

pub(crate) use sync::run as sync_documentation;
pub use sync::start;

pub async fn command(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    let Some(product_name) = configured_product(ctx, state, command).await? else {
        return command_reply(
            ctx,
            command,
            error("Use this command inside a configured support post."),
        )
        .await;
    };
    let query = command
        .data
        .options
        .first()
        .and_then(|option| match &option.value {
            CommandDataOptionValue::String(value) => Some(value.as_str()),
            _ => None,
        })
        .context("documentation query is missing")?;
    let entry = documentation::entries(&state.database, product_name)
        .await?
        .into_iter()
        .find(|entry| entry.name == query);
    let Some(entry) = entry else {
        return command_reply(
            ctx,
            command,
            error("Select a documentation guide from the command suggestions."),
        )
        .await;
    };
    if !is_thread(ctx, command.channel_id).await? {
        command.defer_ephemeral(&ctx.http).await?;
        command
            .channel_id
            .send_message(&ctx.http, presentation::result(&entry, None))
            .await?;
        command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .description(format!("Documentation sent for `{product_name}`."))
                        .color(0x57_F287),
                ),
            )
            .await?;
        return Ok(());
    }
    let options = follower_options(ctx, state, command.channel_id).await?;
    let selection = command.id.get();
    state
        .document_selections
        .lock()
        .expect("document selection lock poisoned")
        .insert(selection, entry);
    command_reply(
        ctx,
        command,
        presentation::users(product_name, selection, options),
    )
    .await
}

pub async fn autocomplete(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    let query = command
        .data
        .options
        .first()
        .and_then(|option| match &option.value {
            CommandDataOptionValue::Autocomplete { value, .. } => Some(value.as_str()),
            _ => None,
        })
        .unwrap_or_default();
    let product = configured_product(ctx, state, command).await?;
    let entries = match product {
        Some(product) => documentation::entries(&state.database, product).await?,
        None => Vec::new(),
    };
    let choices = ranked(&entries, query).into_iter().take(25).fold(
        serenity::all::CreateAutocompleteResponse::new(),
        |response, entry| response.add_string_choice(entry.name.clone(), entry.name),
    );
    command
        .create_response(&ctx.http, CreateInteractionResponse::Autocomplete(choices))
        .await?;
    Ok(())
}

pub async fn sync_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    if !authorized(command.member.as_deref(), state)? {
        return command_reply(
            ctx,
            command,
            error("You are not authorized to synchronize documentation."),
        )
        .await;
    }
    command.defer_ephemeral(&ctx.http).await?;
    let trigger = command.user.display_name();
    let products = state
        .config
        .products
        .iter()
        .filter_map(|(name, product)| product.documentation.as_ref().map(|_| name.clone()))
        .collect::<Vec<_>>();
    let mut updated = 0;
    let mut documents = 0;
    for product in &products {
        let outcome = sync::run(state, product, trigger).await?;
        updated += usize::from(outcome.updated);
        documents += outcome.count;
    }
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().embed(
                CreateEmbed::new()
                    .title("Documentation Sync")
                    .description(format!(
                        "- Products: `{}`\n- Updated: `{updated}`\n- Documents: `{documents}`",
                        products.len()
                    ))
                    .color(if updated > 0 { 0x57_F287 } else { 0x58_65F2 }),
            ),
        )
        .await?;
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &Arc<State>,
) -> Result<()> {
    let id = component.data.custom_id.as_str();
    if let Some(rest) = id.strip_prefix(presentation::USER_PREFIX) {
        component
            .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
            .await?;
        let (selection, product) = rest
            .split_once(':')
            .context("invalid documentation selection")?;
        let selection = selection.parse()?;
        let entry = state
            .document_selections
            .lock()
            .expect("document selection lock poisoned")
            .remove(&selection)
            .context("documentation selection expired")?;
        let target = match selected(component)? {
            "none" => None,
            id => Some(UserId::new(id.parse()?)),
        };
        component
            .channel_id
            .send_message(&ctx.http, presentation::result(&entry, target))
            .await?;
        update_tags(ctx, state, component.channel_id).await?;
        component
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new()
                    .embed(
                        CreateEmbed::new()
                            .description(format!("Documentation sent for `{product}`."))
                            .color(0x57_F287),
                    )
                    .components(Vec::new()),
            )
            .await?;
    }
    Ok(())
}

fn ranked(entries: &[Entry], query: &str) -> Vec<Entry> {
    let query = query.trim().to_ascii_lowercase();
    let mut matches: Vec<_> = entries
        .iter()
        .filter_map(|entry| {
            let name = entry.name.to_ascii_lowercase();
            let score = if name == query {
                0
            } else if name.starts_with(&query) {
                1
            } else if name
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word.starts_with(&query))
            {
                2
            } else if name.contains(&query) {
                3
            } else {
                return None;
            };
            Some((score, entry.clone()))
        })
        .collect();
    matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    matches.into_iter().map(|(_, entry)| entry).collect()
}

async fn follower_options(
    ctx: &Context,
    state: &State,
    channel_id: ChannelId,
) -> Result<Vec<serenity::all::CreateSelectMenuOption>> {
    let mut options = Vec::new();
    for follower in channel_id.get_thread_members(&ctx.http).await? {
        if options.len() == 24 {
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
        options.push(serenity::all::CreateSelectMenuOption::new(
            member.nick.as_deref().unwrap_or(&member.user.name),
            member.user.id.to_string(),
        ));
    }
    options.push(
        serenity::all::CreateSelectMenuOption::new("No ping", "none")
            .description("Send without mentioning anyone"),
    );
    Ok(options)
}

async fn is_thread(ctx: &Context, channel_id: ChannelId) -> Result<bool> {
    Ok(matches!(
        channel_id.to_channel(&ctx.http).await?,
        Channel::Guild(channel)
            if matches!(
                channel.kind,
                ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
            )
    ))
}

async fn update_tags(ctx: &Context, state: &State, thread_id: ChannelId) -> Result<()> {
    let Some((_, _, forum, thread)) = configured_thread(ctx, state, thread_id).await? else {
        return Ok(());
    };
    let unanswered = forum.tag_automation.unanswered_tag_id()?;
    let waiting = forum.tag_automation.waiting_for_reply_tag_id()?;
    let was_unanswered = thread.applied_tags.contains(&unanswered);
    let mut tags: Vec<ForumTagId> = thread
        .applied_tags
        .iter()
        .copied()
        .filter(|tag| *tag != unanswered && *tag != waiting)
        .collect();
    if was_unanswered {
        let not_solved = forum.tag_automation.not_solved_tag_id()?;
        if !tags.contains(&not_solved) {
            tags.push(not_solved);
        }
    }
    if tags != thread.applied_tags {
        let _guard = state.tag_automation_lock.lock().await;
        thread_id
            .edit_thread(
                &ctx.http,
                EditThread::new()
                    .applied_tags(tags)
                    .audit_log_reason("Documentation sent to support post"),
            )
            .await?;
    }
    Ok(())
}

async fn configured_thread<'a>(
    ctx: &Context,
    state: &'a State,
    id: ChannelId,
) -> Result<Option<(&'a str, &'a ProductConfig, &'a ForumConfig, GuildChannel)>> {
    let Channel::Guild(thread) = id.to_channel(&ctx.http).await? else {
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
    Ok(state.config.products.iter().find_map(|(name, product)| {
        product
            .forums
            .values()
            .find(|forum| {
                forum.channel_id().is_ok_and(|id| id == parent)
                    && !forum.ignores_post(thread.id)
                    && product.documentation.is_some()
            })
            .map(|forum| (name.as_str(), product, forum, thread.clone()))
    }))
}

async fn configured_product<'a>(
    ctx: &Context,
    state: &'a State,
    command: &CommandInteraction,
) -> Result<Option<&'a str>> {
    if let Some(channel) = &command.channel
        && matches!(
            channel.kind,
            ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
        )
        && let Some(parent) = channel.parent_id
    {
        if let Some(product) = state.config.products.iter().find_map(|(name, product)| {
            product
                .forums
                .values()
                .any(|forum| {
                    forum.channel_id().is_ok_and(|id| id == parent)
                        && !forum.ignores_post(channel.id)
                        && product.documentation.is_some()
                })
                .then_some(name.as_str())
        }) {
            return Ok(Some(product));
        }
    }
    if let Some((name, _, _, _)) = configured_thread(ctx, state, command.channel_id).await? {
        return Ok(Some(name));
    }

    let mut documented = state
        .config
        .products
        .iter()
        .filter(|(_, product)| product.documentation.is_some())
        .map(|(name, _)| name.as_str());
    let product = documented.next();
    Ok(product.filter(|_| documented.next().is_none()))
}

fn selected(component: &ComponentInteraction) -> Result<&str> {
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        anyhow::bail!("invalid documentation selection");
    };
    values
        .first()
        .map(String::as_str)
        .context("empty documentation selection")
}

fn authorized(member: Option<&serenity::all::Member>, state: &State) -> Result<bool> {
    Ok(member.is_some_and(|member| {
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

async fn command_reply(
    ctx: &Context,
    command: &CommandInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    command
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}
