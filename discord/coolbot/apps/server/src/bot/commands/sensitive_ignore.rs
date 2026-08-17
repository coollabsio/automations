use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serenity::all::{
    CommandDataOptionValue, CommandInteraction, Context, CreateEmbed, EditInteractionResponse,
    Mentionable,
};

use crate::{bot::State, database::sensitive_detections};

pub async fn run(ctx: &Context, command: &CommandInteraction, state: &State) -> Result<()> {
    command.defer_ephemeral(&ctx.http).await?;
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !command
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        return respond(
            ctx,
            command,
            CreateEmbed::new()
                .description("You are not authorized to change sensitive scanner exclusions.")
                .color(0xED_4245),
        )
        .await;
    }
    let scope = string_option(command, "scope")?;
    let duration = string_option(command, "duration")?;
    let (target_id, target) = if scope == "channel" {
        (
            command.channel_id.get(),
            command.channel_id.mention().to_string(),
        )
    } else {
        let Some(user) = command
            .data
            .options
            .iter()
            .find_map(|option| match option.value {
                CommandDataOptionValue::User(user) if option.name == "user" => Some(user),
                _ => None,
            })
        else {
            return respond(
                ctx,
                command,
                CreateEmbed::new()
                    .description("Select a user when the ignore scope is **User**.")
                    .color(0xED_4245),
            )
            .await;
        };
        (user.get(), user.mention().to_string())
    };
    let expires_at = expiry(duration)?;
    sensitive_detections::ignore(
        &state.database,
        scope,
        target_id,
        expires_at,
        command.user.id.get(),
    )
    .await?;
    state.notify_sensitive_update();
    let duration = expires_at.map_or_else(
        || "Indefinite".to_owned(),
        |timestamp| format!("Until <t:{timestamp}:F> (<t:{timestamp}:R>)"),
    );
    respond(
        ctx,
        command,
        CreateEmbed::new()
            .title("Sensitive scanner exclusion added")
            .description(format!("- Target: {target}\n- Duration: {duration}"))
            .color(0x57_F287),
    )
    .await
}

fn string_option<'a>(command: &'a CommandInteraction, name: &str) -> Result<&'a str> {
    command
        .data
        .options
        .iter()
        .find_map(|option| match &option.value {
            CommandDataOptionValue::String(value) if option.name == name => Some(value.as_str()),
            _ => None,
        })
        .with_context(|| format!("missing {name} option"))
}

fn expiry(duration: &str) -> Result<Option<i64>> {
    let seconds = match duration {
        "indefinite" => return Ok(None),
        "1h" => 60 * 60,
        "1d" => 24 * 60 * 60,
        "7d" => 7 * 24 * 60 * 60,
        _ => anyhow::bail!("unsupported ignore duration"),
    };
    Ok(Some(now() + seconds))
}

async fn respond(ctx: &Context, command: &CommandInteraction, embed: CreateEmbed) -> Result<()> {
    command
        .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
        .await?;
    Ok(())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
