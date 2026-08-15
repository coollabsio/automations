use std::{sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue};
use serde::Deserialize;
use serenity::all::{
    ActionRowComponent, CommandInteraction, ComponentInteraction, Context, CreateActionRow,
    CreateEmbed, CreateInputText, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateModal, InputTextStyle, ModalInteraction,
};
use tracing::{error, info, warn};

use crate::{bot::State, database::contributors};

const ENTER_USERNAME: &str = "contributors:username";
const USERNAME_MODAL: &str = "contributors:username-modal";
const USERNAME_INPUT: &str = "github-username";

pub async fn sync_command(
    ctx: &Context,
    command: &CommandInteraction,
    state: &State,
) -> Result<()> {
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if command
        .member
        .as_deref()
        .is_none_or(|member| !member.roles.contains(&authorized_role))
    {
        return respond(
            ctx,
            command,
            error_message("You do not have permission to synchronize contributors."),
        )
        .await;
    }
    command.defer_ephemeral(&ctx.http).await?;
    let result = sync(state).await;
    let (description, color) = match &result {
        Ok(count) => (
            format!("Synchronized {count} unique repository contributors."),
            0x57_F287,
        ),
        Err(error) => (
            format!("Contributor synchronization failed: {error:#}"),
            0xED_4245,
        ),
    };
    command
        .edit_response(
            &ctx.http,
            serenity::all::EditInteractionResponse::new().embed(
                CreateEmbed::new()
                    .title("Contributor sync")
                    .description(description)
                    .color(color),
            ),
        )
        .await?;
    result.map(|_| ())
}

pub async fn component(ctx: &Context, component: &ComponentInteraction) -> Result<()> {
    if component.data.custom_id != ENTER_USERNAME {
        return Ok(());
    }
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Modal(
                CreateModal::new(USERNAME_MODAL, "Enter GitHub username").components(vec![
                    CreateActionRow::InputText(
                        CreateInputText::new(
                            InputTextStyle::Short,
                            "GitHub username",
                            USERNAME_INPUT,
                        )
                        .placeholder("octocat")
                        .min_length(1)
                        .max_length(39),
                    ),
                ]),
            ),
        )
        .await?;
    Ok(())
}

pub async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if modal.data.custom_id != USERNAME_MODAL {
        return Ok(());
    }
    modal.defer_ephemeral(&ctx.http).await?;
    let username = modal_value(modal).context("GitHub username is missing")?;
    let Some(token) = contributors::verification_token(&state.database, modal.user.id).await?
    else {
        return edit_modal(
            ctx,
            modal,
            error_embed(
                "Verification expired",
                "Run `/claim-contributor-role` again to generate a new verification token.",
            ),
        )
        .await;
    };
    let profile = match github_profile(username, state.github_token.as_deref()).await {
        Ok(profile) => profile,
        Err(error) => {
            return edit_modal(
                ctx,
                modal,
                error_embed("GitHub account unavailable", &format!("{error:#}")),
            )
            .await;
        }
    };
    if !profile
        .bio
        .as_deref()
        .is_some_and(|bio| bio.contains(&token))
    {
        return edit_modal(ctx, modal, error_embed("Verification token not found", "Add the token exactly as shown to your GitHub profile bio, save the profile, and try again before it expires.")).await;
    }
    let mut repositories = contributors::repositories_for(&state.database, &profile.login).await?;
    if repositories.is_empty() {
        repositories = match live_repositories(
            &profile.login,
            &state.config.contributors.repositories,
            state.github_token.as_deref(),
        )
        .await
        {
            Ok(repositories) => repositories,
            Err(error) => {
                return edit_modal(
                    ctx,
                    modal,
                    error_embed(
                        "Contribution check unavailable",
                        &format!(
                            "GitHub could not complete the live contribution check: {error:#}"
                        ),
                    ),
                )
                .await;
            }
        };
    }
    if repositories.is_empty() {
        return edit_modal(ctx, modal, error_embed("No contribution found", "Your GitHub account was verified, but no commits or merged pull requests were found in the configured repositories. Recent contributions are checked live, so you do not need to wait for the scheduled sync.")).await;
    }
    let member = state.guild_id.member(&ctx.http, modal.user.id).await?;
    if let Err(error) = member
        .add_role(&ctx.http, state.config.contributors.role_id()?)
        .await
    {
        edit_modal(ctx, modal, error_embed("Role assignment failed", "Your GitHub contribution was verified, but Coolbot could not assign the Contributor role. Please contact a moderator.")).await?;
        return Err(error).context("failed to grant Contributor role");
    }
    contributors::record_claim(
        &state.database,
        modal.user.id,
        modal.user.display_name(),
        modal.user.avatar_url().as_deref(),
        &profile.login,
        repositories.len(),
    )
    .await?;
    contributors::remove_verification(&state.database, modal.user.id).await?;
    state.notify_contributor_update();
    edit_modal(ctx, modal, CreateEmbed::new().title("Welcome, Contributor!").description(format!("You now have the Contributor role.\n\n- GitHub account: [`@{}`](https://github.com/{})\n- Matched repositories: `{}`", profile.login, profile.login, repositories.len())).color(0x57_F287)).await
}

pub fn start(state: Arc<State>) {
    if state
        .contributor_worker_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    if state.github_token.is_none() {
        warn!("Contributor synchronization is disabled because GITHUB_TOKEN is not configured");
        return;
    }
    tokio::spawn(async move {
        loop {
            if let Err(error) = sync(&state).await {
                error!(error = %format!("{error:#}"), "Contributor synchronization failed");
            }
            tokio::time::sleep(Duration::from_secs(
                state.config.contributors.sync_hours * 3_600,
            ))
            .await;
        }
    });
}

pub async fn sync(state: &State) -> Result<usize> {
    if !state.config.contributors.enabled {
        return Ok(0);
    }
    let token = state.github_token.as_deref().context(
        "GITHUB_TOKEN is required to synchronize contributors without GitHub API rate limits",
    )?;
    let client = github_client(Some(token))?;
    let mut unique = std::collections::HashSet::new();
    for repository in &state.config.contributors.repositories {
        match fetch_contributors(&client, repository).await {
            Ok(usernames) => {
                unique.extend(usernames.iter().map(|username| username.to_lowercase()));
                contributors::replace_repository(&state.database, repository, &usernames).await?;
            }
            Err(error) => {
                contributors::mark_repository_failed(
                    &state.database,
                    repository,
                    &format!("{error:#}"),
                )
                .await?;
                return Err(error).with_context(|| format!("failed to synchronize {repository}"));
            }
        }
    }
    state.notify_contributor_update();
    info!(
        contributors = unique.len(),
        "Contributor repositories synchronized"
    );
    Ok(unique.len())
}

#[derive(Deserialize)]
struct GitHubProfile {
    login: String,
    bio: Option<String>,
}
#[derive(Deserialize)]
struct GitHubUser {
    login: String,
}
#[derive(Deserialize)]
struct SearchResult {
    total_count: u64,
}

fn github_client(token: Option<&str>) -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    headers.insert(
        "x-github-api-version",
        HeaderValue::from_static("2022-11-28"),
    );
    if let Some(token) = token {
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}"))
                .context("GITHUB_TOKEN contains invalid header characters")?,
        );
    }
    Ok(reqwest::Client::builder()
        .user_agent("coolbot/5.0")
        .default_headers(headers)
        .build()?)
}

async fn github_profile(username: &str, token: Option<&str>) -> Result<GitHubProfile> {
    let response = github_client(token)?
        .get(format!("https://api.github.com/users/{username}"))
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        anyhow::bail!("GitHub user `{username}` was not found");
    }
    Ok(response.error_for_status()?.json().await?)
}

async fn fetch_contributors(client: &reqwest::Client, repository: &str) -> Result<Vec<String>> {
    let mut usernames = Vec::new();
    for page in 1..=100 {
        let response = client
            .get(format!(
                "https://api.github.com/repos/{repository}/contributors"
            ))
            .query(&[("per_page", 100), ("page", page)])
            .send()
            .await?
            .error_for_status()?;
        let users: Vec<GitHubUser> = response.json().await?;
        let count = users.len();
        usernames.extend(users.into_iter().map(|user| user.login));
        if count < 100 {
            break;
        }
    }
    Ok(usernames)
}

async fn live_repositories(
    username: &str,
    repositories: &[String],
    token: Option<&str>,
) -> Result<Vec<String>> {
    let client = github_client(token)?;
    let mut matched = Vec::new();
    for repository in repositories {
        let commits: Vec<serde_json::Value> = client
            .get(format!("https://api.github.com/repos/{repository}/commits"))
            .query(&[("author", username), ("per_page", "1")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let query = format!("repo:{repository} is:pr is:merged author:{username}");
        let pulls: SearchResult = client
            .get("https://api.github.com/search/issues")
            .query(&[("q", query.as_str()), ("per_page", "1")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        if !commits.is_empty() || pulls.total_count > 0 {
            matched.push(repository.clone());
        }
    }
    Ok(matched)
}

fn modal_value(modal: &ModalInteraction) -> Option<&str> {
    modal
        .data
        .components
        .iter()
        .flat_map(|row| &row.components)
        .find_map(|component| match component {
            ActionRowComponent::InputText(input) if input.custom_id == USERNAME_INPUT => input
                .value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
            _ => None,
        })
}

fn error_embed(title: &str, description: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title(title)
        .description(description)
        .color(0xED_4245)
}
fn error_message(description: &str) -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .ephemeral(true)
        .embed(error_embed("Contributor role", description))
}
async fn respond(
    ctx: &Context,
    command: &CommandInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    command
        .create_response(&ctx.http, CreateInteractionResponse::Message(message))
        .await?;
    Ok(())
}
async fn edit_modal(ctx: &Context, modal: &ModalInteraction, embed: CreateEmbed) -> Result<()> {
    modal
        .edit_response(
            &ctx.http,
            serenity::all::EditInteractionResponse::new().embed(embed),
        )
        .await?;
    Ok(())
}
