use std::sync::Arc;

use anyhow::{Context as _, Result};
use regex::RegexBuilder;
use serenity::{
    all::{CreateEmbed, CreateMessage, EditMember, GetMessages, Message, Timestamp},
    prelude::{Context, Mentionable},
};

use crate::{bot::State, database::automation as database};

#[derive(Clone)]
pub(crate) struct Autoresponse {
    pub rule: database::AutoresponseRule,
    regex: regex::Regex,
}
#[derive(Clone)]
pub(crate) struct Moderation {
    pub rule: database::ModerationRule,
    regex: regex::Regex,
}

pub(crate) async fn initialize(state: &State) -> Result<()> {
    refresh(state).await
}

pub(crate) async fn refresh(state: &State) -> Result<()> {
    let autoresponses = database::autoresponse_rules(&state.database)
        .await?
        .into_iter()
        .filter(|rule| rule.enabled)
        .map(|rule| {
            Ok(Autoresponse {
                regex: compile(&rule.pattern)?,
                rule,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let moderation = database::moderation_rules(&state.database)
        .await?
        .into_iter()
        .filter(|rule| rule.enabled)
        .map(|rule| {
            Ok(Moderation {
                regex: compile(&rule.pattern)?,
                rule,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    *state
        .autoresponses
        .write()
        .expect("autoresponse cache lock poisoned") = autoresponses;
    *state
        .moderation_rules
        .write()
        .expect("moderation cache lock poisoned") = moderation;
    Ok(())
}

fn compile(pattern: &str) -> Result<regex::Regex> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .context("invalid rule pattern")
}

pub(crate) async fn handle(ctx: &Context, message: &Message, state: &Arc<State>) -> Result<()> {
    if message.guild_id != Some(state.guild_id)
        || message.author.bot
        || message.webhook_id.is_some()
        || message.content.is_empty()
        || authorized(message, state)?
    {
        return Ok(());
    }
    if state.config.moderation.enabled && moderate(ctx, message, state).await? {
        return Ok(());
    }
    if state.config.automated_messages.enabled {
        autorespond(ctx, message, state).await?;
    }
    Ok(())
}

fn authorized(message: &Message, state: &State) -> Result<bool> {
    let role = state.config.authorization.authorized_role_id()?;
    Ok(message
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&role)))
}

async fn autorespond(ctx: &Context, message: &Message, state: &State) -> Result<()> {
    let rules = state
        .autoresponses
        .read()
        .expect("autoresponse cache lock poisoned")
        .clone();
    for entry in rules {
        if !entry.regex.is_match(&message.content) {
            continue;
        }
        let channel_name = channel_name(ctx, message).await;
        if !database::claim_autoresponse(
            &state.database,
            &entry.rule,
            message.author.id.get(),
            message.channel_id.get(),
        )
        .await?
        {
            database::record_autoresponse(
                &state.database,
                &entry.rule,
                message.author.id.get(),
                message.author.display_name(),
                message.author.avatar_url().as_deref(),
                message.channel_id.get(),
                &channel_name,
                "Cooldown",
            )
            .await?;
            state.notify_message_automation_update();
            return Ok(());
        }
        let response = entry
            .rule
            .response
            .replace("${usermention}", &message.author.mention().to_string());
        message
            .reply(&ctx.http, response)
            .await
            .context("failed to send autoresponse")?;
        database::record_autoresponse(
            &state.database,
            &entry.rule,
            message.author.id.get(),
            message.author.display_name(),
            message.author.avatar_url().as_deref(),
            message.channel_id.get(),
            &channel_name,
            "Sent",
        )
        .await?;
        state.notify_message_automation_update();
        return Ok(());
    }
    Ok(())
}

async fn moderate(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    let rules = state
        .moderation_rules
        .read()
        .expect("moderation cache lock poisoned")
        .clone();
    for entry in rules {
        if !entry.regex.is_match(&message.content) {
            continue;
        }
        let result = apply_moderation(ctx, message, state, &entry.rule).await;
        let error = result.as_ref().err().map(|error| format!("{error:#}"));
        database::record_moderation(
            &state.database,
            &entry.rule,
            message.author.id.get(),
            message.author.display_name(),
            message.author.avatar_url().as_deref(),
            message.channel_id.get(),
            &channel_name(ctx, message).await,
            "Timed out",
            result.is_ok(),
            error.as_deref(),
        )
        .await?;
        state.notify_moderation_update();
        result?;
        return Ok(true);
    }
    Ok(false)
}

async fn apply_moderation(
    ctx: &Context,
    message: &Message,
    state: &State,
    rule: &database::ModerationRule,
) -> Result<()> {
    let until = Timestamp::from_unix_timestamp(
        Timestamp::now().unix_timestamp() + state.config.moderation.timeout_hours as i64 * 3_600,
    )?;
    state
        .guild_id
        .edit_member(
            &ctx.http,
            message.author.id,
            EditMember::new().disable_communication_until_datetime(until),
        )
        .await
        .context("failed to time out member")?;
    message
        .channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(CreateEmbed::new().color(0xf59e0b).description(format!(
                "{} was timed out.\n- Reason: `{}`\n- Duration: `{} hours`",
                message.author.mention(),
                rule.reason,
                state.config.moderation.timeout_hours
            ))),
        )
        .await
        .context("failed to send moderation notice")?;
    send_report(ctx, message, state, rule).await?;
    cleanup_messages(ctx, message, state.config.moderation.cleanup_minutes).await?;
    Ok(())
}

async fn send_report(
    ctx: &Context,
    message: &Message,
    state: &State,
    rule: &database::ModerationRule,
) -> Result<()> {
    let Some(channel) = state.config.moderation.report_channel_id()? else {
        return Ok(());
    };
    let content = state
        .config
        .moderation
        .report_role_id()?
        .map(|role| role.mention().to_string())
        .unwrap_or_default();
    channel
        .send_message(
            &ctx.http,
            CreateMessage::new().content(content).embed(
                CreateEmbed::new()
                    .title("Automated moderation triggered")
                    .color(0xf59e0b)
                    .field(
                        "Member",
                        format!("{} (`{}`)", message.author.mention(), message.author.id),
                        false,
                    )
                    .field("Channel", message.channel_id.mention().to_string(), false)
                    .field("Rule", &rule.name, false)
                    .field("Reason", &rule.reason, false)
                    .field("Message", truncate(&message.content, 1_024), false),
            ),
        )
        .await
        .context("failed to send moderation report")?;
    Ok(())
}

async fn cleanup_messages(ctx: &Context, message: &Message, minutes: u64) -> Result<()> {
    let cutoff = Timestamp::now().unix_timestamp() - minutes as i64 * 60;
    let messages = message
        .channel_id
        .messages(&ctx.http, GetMessages::new().limit(100))
        .await
        .context("failed to fetch recent messages")?;
    let ids = messages
        .into_iter()
        .filter(|item| {
            item.author.id == message.author.id && item.timestamp.unix_timestamp() >= cutoff
        })
        .map(|item| item.id)
        .collect::<Vec<_>>();
    if !ids.is_empty() {
        message
            .channel_id
            .delete_messages(&ctx.http, ids)
            .await
            .context("failed to delete recent messages")?;
    }
    Ok(())
}

async fn channel_name(ctx: &Context, message: &Message) -> String {
    message
        .channel_id
        .to_channel(&ctx.http)
        .await
        .ok()
        .and_then(|channel| channel.guild().map(|channel| channel.name.clone()))
        .unwrap_or_else(|| message.channel_id.to_string())
}
fn truncate(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}
