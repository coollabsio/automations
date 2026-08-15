use anyhow::{Context as _, Result};
use serenity::all::{
    Channel, ChannelType, CommandDataOptionValue, CommandInteraction, Context, CreateEmbed,
    EditInteractionResponse, Mentionable,
};

use crate::bot::{State, post_owner};

const GREEN: u32 = 0x57F287;
const RED: u32 = 0xED4245;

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
            error("You are not authorized to set post owners."),
        )
        .await;
    }

    let owner = command
        .data
        .options
        .first()
        .and_then(|option| match option.value {
            CommandDataOptionValue::User(user) => Some(user),
            _ => None,
        })
        .context("post owner option is missing")?;
    let channel = command
        .channel_id
        .to_channel(&ctx.http)
        .await
        .context("failed to load post owner command channel")?;
    let Channel::Guild(thread) = channel else {
        return respond(
            ctx,
            command,
            error("Use this command inside a support post."),
        )
        .await;
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) || thread
        .parent_id
        .and_then(|parent| state.config.forum_for_channel(parent))
        .is_none()
    {
        return respond(
            ctx,
            command,
            error("Use this command inside a configured support post."),
        )
        .await;
    }

    post_owner::remember(&state.database, thread.id, owner).await?;
    respond(
        ctx,
        command,
        CreateEmbed::new()
            .title("Post owner updated")
            .description(format!(
                "- Post: <#{}>\n- Owner: {}",
                thread.id,
                owner.mention()
            ))
            .color(GREEN),
    )
    .await
}

async fn respond(ctx: &Context, command: &CommandInteraction, embed: CreateEmbed) -> Result<()> {
    command
        .edit_response(&ctx.http, EditInteractionResponse::new().embed(embed))
        .await?;
    Ok(())
}

fn error(description: &str) -> CreateEmbed {
    CreateEmbed::new().description(description).color(RED)
}
