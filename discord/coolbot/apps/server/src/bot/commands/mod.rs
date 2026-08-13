mod lifecycle;
mod ping;

use anyhow::{Context, Result};
use serenity::{
    all::{Command, CommandInteraction, CommandType, Context as SerenityContext, GuildId},
    builder::CreateCommand,
};
use tracing::info;

use crate::bot::State;

struct CommandSpec {
    name: &'static str,
    description: &'static str,
}

const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "ping",
        description: "Check the bot's status",
    },
    CommandSpec {
        name: "lock-post",
        description: "Lock the current post",
    },
    CommandSpec {
        name: "close-post",
        description: "Close the current post",
    },
    CommandSpec {
        name: "lock-close",
        description: "Lock and close the current post",
    },
    CommandSpec {
        name: "solved",
        description: "Mark the current post as solved",
    },
    CommandSpec {
        name: "suggest-to-solve-the-post",
        description: "Suggest that the post owner marks the post as solved",
    },
    CommandSpec {
        name: "incomplete-post",
        description: "Request missing information from the post owner",
    },
    CommandSpec {
        name: "move-to-community-support",
        description: "Move a Coolify post to Community Support",
    },
    CommandSpec {
        name: "needs-dev-review",
        description: "Escalate a post for developer review",
    },
    CommandSpec {
        name: "request-private-details",
        description: "Request private details from a post participant",
    },
];

pub async fn handle(
    ctx: &SerenityContext,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    if command.guild_id != Some(state.guild_id) {
        return Ok(());
    }

    match command.data.name.as_str() {
        "ping" => ping::run(ctx, command, state).await,
        "lock-post" => lifecycle::run(ctx, command, state, lifecycle::Action::Lock).await,
        "close-post" => lifecycle::run(ctx, command, state, lifecycle::Action::Close).await,
        "lock-close" => lifecycle::run(ctx, command, state, lifecycle::Action::LockAndClose).await,
        "solved" => crate::bot::solved_workflow::command(ctx, command, state).await,
        "suggest-to-solve-the-post" => {
            crate::bot::suggest_solved::command(ctx, command, state).await
        }
        "incomplete-post" => crate::bot::incomplete_post::command(ctx, command, state).await,
        "move-to-community-support" => {
            crate::bot::move_to_community::command(ctx, command, state).await
        }
        "needs-dev-review" => crate::bot::developer_review::command(ctx, command, state).await,
        "request-private-details" => {
            crate::bot::private_details::command(ctx, command, state).await
        }
        _ => Ok(()),
    }
}

pub async fn sync(http: &serenity::http::Http, guild_id: GuildId) -> Result<()> {
    remove_global_commands(http).await?;

    let registered = guild_id
        .get_commands(http)
        .await
        .context("failed to fetch registered guild commands")?;

    if commands_match(&registered) {
        info!(
            count = registered.len(),
            "Discord commands are already current"
        );
        return Ok(());
    }

    let commands = COMMANDS
        .iter()
        .map(|command| CreateCommand::new(command.name).description(command.description))
        .collect();
    let updated = guild_id
        .set_commands(http, commands)
        .await
        .context("failed to update guild commands")?;
    info!(count = updated.len(), "Updated Discord guild commands");
    Ok(())
}

async fn remove_global_commands(http: &serenity::http::Http) -> Result<()> {
    let global = Command::get_global_commands(http)
        .await
        .context("failed to fetch registered global commands")?;
    if global.is_empty() {
        return Ok(());
    }

    Command::set_global_commands(http, Vec::new())
        .await
        .context("failed to remove global commands")?;
    info!(
        count = global.len(),
        "Removed legacy global Discord commands"
    );
    Ok(())
}

fn commands_match(registered: &[Command]) -> bool {
    registered.len() == COMMANDS.len()
        && COMMANDS.iter().all(|desired| {
            registered.iter().any(|existing| {
                existing.kind == CommandType::ChatInput
                    && existing.name == desired.name
                    && existing.description == desired.description
                    && existing.options.is_empty()
                    && !existing.nsfw
            })
        })
}
