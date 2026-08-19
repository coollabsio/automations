mod lifecycle;
mod ping;
mod sensitive_ignore;
mod set_post_owner;

use std::collections::HashSet;

use anyhow::{Context, Result};
use serenity::{
    all::{
        Command, CommandInteraction, CommandOptionType, CommandType, Context as SerenityContext,
        GuildId,
    },
    builder::{CreateCommand, CreateCommandOption},
};
use tracing::info;

use crate::bot::State;

const MOVE_CONTEXT_COMMAND: &str = "Move to community support";
const MOVE_TO_SUPPORT_CONTEXT_COMMAND: &str = "Move to support";

pub(crate) struct CommandSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub access: &'static str,
    pub scope: &'static str,
}

pub(crate) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "ping",
        description: "Check the bot's status",
        access: "Everyone",
        scope: "Server",
    },
    CommandSpec {
        name: "lock-post",
        description: "Lock the current post",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "close-post",
        description: "Close the current post",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "lock-close",
        description: "Lock and close the current post",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "solved",
        description: "Mark the current post as solved",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "suggest-to-solve-the-post",
        description: "Suggest that the post owner marks the post as solved",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "set-post-owner",
        description: "Set the owner of the current support post",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "incomplete-post",
        description: "Request missing information from the post owner",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "move-to-community-support",
        description: "Move a Coolify post to Community Support",
        access: "Moderators",
        scope: "Coolify support",
    },
    CommandSpec {
        name: "needs-dev-review",
        description: "Escalate a post for developer review",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "request-private-details",
        description: "Request private details from a post participant",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "doc-search",
        description: "Find product documentation for a support post",
        access: "Moderators",
        scope: "Product forums",
    },
    CommandSpec {
        name: "docs-db-sync",
        description: "Synchronize product documentation",
        access: "Moderators",
        scope: "Server",
    },
    CommandSpec {
        name: "page",
        description: "Alert the developer of downtime or a critical issue",
        access: "Moderators",
        scope: "Any channel",
    },
    CommandSpec {
        name: "sensitive-ignore",
        description: "Temporarily or indefinitely exclude a post or user from sensitive scanning",
        access: "Moderators",
        scope: "Scanned channels",
    },
    CommandSpec {
        name: "contributors-db-sync",
        description: "Synchronize configured GitHub repository contributors",
        access: "Moderators",
        scope: "Server",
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

    if command.data.name == MOVE_CONTEXT_COMMAND && command.data.kind == CommandType::Message {
        return crate::bot::move_to_community::context_command(
            ctx,
            command,
            state,
            crate::bot::move_to_community::Destination::CommunitySupport,
        )
        .await;
    }
    if command.data.name == MOVE_TO_SUPPORT_CONTEXT_COMMAND
        && command.data.kind == CommandType::Message
    {
        return crate::bot::move_to_community::context_command(
            ctx,
            command,
            state,
            crate::bot::move_to_community::Destination::Support,
        )
        .await;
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
        "set-post-owner" => set_post_owner::run(ctx, command, state).await,
        "incomplete-post" => crate::bot::incomplete_post::command(ctx, command, state).await,
        "move-to-community-support" => {
            crate::bot::move_to_community::command(ctx, command, state).await
        }
        "needs-dev-review" => crate::bot::developer_review::command(ctx, command, state).await,
        "request-private-details" => {
            crate::bot::private_details::command(ctx, command, state).await
        }
        "doc-search" => crate::bot::doc_search::command(ctx, command, state).await,
        "docs-db-sync" => crate::bot::doc_search::sync_command(ctx, command, state).await,
        "page" => crate::bot::paging::command(ctx, command, state).await,
        "sensitive-ignore" => sensitive_ignore::run(ctx, command, state).await,
        "contributors-db-sync" => {
            crate::bot::contributor_role::sync_command(ctx, command, state).await
        }
        _ => Ok(()),
    }
}

pub async fn sync(http: &serenity::http::Http, guild_id: GuildId) -> Result<HashSet<String>> {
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
        return Ok(command_names(registered));
    }

    let mut commands: Vec<_> = COMMANDS
        .iter()
        .map(|spec| {
            let command = CreateCommand::new(spec.name).description(spec.description);
            if spec.name == "set-post-owner" {
                return command.add_option(
                    CreateCommandOption::new(
                        CommandOptionType::User,
                        "owner",
                        "The Discord member who owns this support post",
                    )
                    .required(true),
                );
            }
            if spec.name == "doc-search" {
                command.add_option(
                    CreateCommandOption::new(
                        CommandOptionType::String,
                        "query",
                        "Documentation to search for",
                    )
                    .required(true)
                    .set_autocomplete(true),
                )
            } else if spec.name == "page" {
                page_command(command)
            } else if spec.name == "sensitive-ignore" {
                sensitive_ignore_command(command)
            } else {
                command
            }
        })
        .collect();
    commands.push(CreateCommand::new(MOVE_CONTEXT_COMMAND).kind(CommandType::Message));
    commands.push(CreateCommand::new(MOVE_TO_SUPPORT_CONTEXT_COMMAND).kind(CommandType::Message));
    let updated = guild_id
        .set_commands(http, commands)
        .await
        .context("failed to update guild commands")?;
    info!(count = updated.len(), "Updated Discord guild commands");
    Ok(command_names(updated))
}

fn command_names(commands: Vec<Command>) -> HashSet<String> {
    commands.into_iter().map(|command| command.name).collect()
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
    registered.len() == COMMANDS.len() + 2
        && registered.iter().any(|command| {
            command.kind == CommandType::Message && command.name == MOVE_CONTEXT_COMMAND
        })
        && registered.iter().any(|command| {
            command.kind == CommandType::Message && command.name == MOVE_TO_SUPPORT_CONTEXT_COMMAND
        })
        && COMMANDS.iter().all(|desired| {
            registered.iter().any(|existing| {
                existing.kind == CommandType::ChatInput
                    && existing.name == desired.name
                    && existing.description == desired.description
                    && options_match(existing, desired)
                    && !existing.nsfw
            })
        })
}

fn options_match(existing: &Command, desired: &CommandSpec) -> bool {
    if desired.name == "page" {
        return existing.options.len() == 3
            && option_matches(existing, "title", CommandOptionType::String)
            && option_matches(existing, "description", CommandOptionType::String)
            && option_matches(existing, "priority", CommandOptionType::Integer);
    }
    if desired.name == "sensitive-ignore" {
        return existing.options.len() == 3
            && option_matches(existing, "scope", CommandOptionType::String)
            && option_matches(existing, "duration", CommandOptionType::String)
            && option_matches_optional(existing, "user", CommandOptionType::User);
    }
    if desired.name != "doc-search" {
        return existing.options.is_empty();
    }

    existing.options.len() == 1
        && existing.options[0].name == "query"
        && existing.options[0].kind == CommandOptionType::String
        && existing.options[0].required
        && existing.options[0].autocomplete
}

fn sensitive_ignore_command(command: CreateCommand) -> CreateCommand {
    command
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "scope",
                "What should be excluded from scanning",
            )
            .required(true)
            .add_string_choice("Current post or channel", "channel")
            .add_string_choice("User", "user"),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "duration",
                "How long the exclusion should remain active",
            )
            .required(true)
            .add_string_choice("Indefinite", "indefinite")
            .add_string_choice("1 hour", "1h")
            .add_string_choice("1 day", "1d")
            .add_string_choice("7 days", "7d"),
        )
        .add_option(CreateCommandOption::new(
            CommandOptionType::User,
            "user",
            "User to exclude when the scope is User",
        ))
}

fn page_command(command: CreateCommand) -> CreateCommand {
    command
        .add_option(
            CreateCommandOption::new(CommandOptionType::String, "title", "Title of the page")
                .required(true)
                .max_length(100),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::String,
                "description",
                "What happened and what needs attention",
            )
            .required(true)
            .max_length(1000),
        )
        .add_option(
            CreateCommandOption::new(
                CommandOptionType::Integer,
                "priority",
                "Severity of the incident",
            )
            .required(true)
            .add_int_choice("4 · Critical", 4)
            .add_int_choice("3 · Major", 3)
            .add_int_choice("2 · Minor", 2)
            .add_int_choice("1 · Information", 1),
        )
}

fn option_matches(existing: &Command, name: &str, kind: CommandOptionType) -> bool {
    existing
        .options
        .iter()
        .any(|option| option.name == name && option.kind == kind && option.required)
}

fn option_matches_optional(existing: &Command, name: &str, kind: CommandOptionType) -> bool {
    existing
        .options
        .iter()
        .any(|option| option.name == name && option.kind == kind && !option.required)
}
