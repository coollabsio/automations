use std::{io::Read as _, sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serenity::all::{
    ActionRowComponent, ButtonStyle, CommandInteraction, ComponentInteraction, Context,
    CreateActionRow, CreateButton, CreateEmbed, CreateInputText, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateModal, InputTextStyle, ModalInteraction,
};
use tracing::{error, info};

use crate::{bot::State, database::contributors};

const ENTER_USERNAME: &str = "contributors:username";
pub const START_CLAIM: &str = "contributors:start";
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

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    match component.data.custom_id.as_str() {
        START_CLAIM => return begin_claim(ctx, component, state).await,
        ENTER_USERNAME => {}
        _ => return Ok(()),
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

async fn begin_claim(ctx: &Context, component: &ComponentInteraction, state: &State) -> Result<()> {
    if !state.config.contributors.enabled {
        return component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new().embed(error_embed(
                        "Contributor claims are unavailable",
                        "Contributor verification is currently disabled. Please try again later.",
                    )),
                ),
            )
            .await
            .context("failed to report disabled contributor claims");
    }
    let member = state.guild_id.member(&ctx.http, component.user.id).await?;
    if member.roles.contains(&state.config.contributors.role_id()?) {
        component
            .create_response(
                &ctx.http,
                CreateInteractionResponse::UpdateMessage(
                    CreateInteractionResponseMessage::new().embed(
                        CreateEmbed::new()
                            .title("You are already a Contributor")
                            .description("Your Discord account already has the Contributor role. No verification is needed.")
                            .color(0x57_F287),
                    ),
                ),
            )
            .await?;
        return Ok(());
    }

    let token = verification_token()?;
    contributors::create_verification(
        &state.database,
        component.user.id,
        &token,
        state.config.contributors.verification_expiry_minutes,
    )
    .await?;
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description(format!(
                                "### Verify your GitHub account\nTo claim the Contributor role, verify that the GitHub account belongs to you.\n\n**1. Add this temporary token to your GitHub profile bio:**\n```\n{token}\n```\n**2. Save your GitHub profile.**\n**3. Select Enter GitHub username below and submit your username.**\n\nCoolbot checks both the synchronized contributor list and live commits or merged pull requests across configured coolLabs repositories. You can remove the token from your bio as soon as verification finishes.\n\n*This token expires in {} minutes.*",
                                state.config.contributors.verification_expiry_minutes
                            ))
                            .color(0x91_5EF9),
                    )
                    .components(vec![CreateActionRow::Buttons(vec![
                        CreateButton::new(ENTER_USERNAME)
                            .label("Enter GitHub username")
                            .style(ButtonStyle::Primary),
                        CreateButton::new_link("https://github.com/settings/profile")
                            .label("Open GitHub profile"),
                    ])]),
            ),
        )
        .await?;
    Ok(())
}

fn verification_token() -> Result<String> {
    let mut bytes = [0_u8; 6];
    std::fs::File::open("/dev/urandom")
        .context("failed to open system random source")?
        .read_exact(&mut bytes)
        .context("failed to generate contributor verification token")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub async fn modal(ctx: &Context, modal: &ModalInteraction, state: &State) -> Result<()> {
    if modal.data.custom_id != USERNAME_MODAL {
        return Ok(());
    }
    let username = modal_value(modal).context("GitHub username is missing")?;
    modal
        .create_response(
            &ctx.http,
            CreateInteractionResponse::UpdateMessage(
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description(format!(
                                "### Verifying your contribution\nChecking the GitHub account `@{username}` and its contributions to configured coolLabs repositories."
                            ))
                            .color(0x91_5EF9),
                    )
                    .components(Vec::new()),
            ),
        )
        .await?;
    let Some(token) = contributors::verification_token(&state.database, modal.user.id).await?
    else {
        return edit_modal(
            ctx,
            modal,
            error_embed(
                "Verification expired",
                "Return to **Community** in the roles panel and start the Contributor claim again.",
            ),
        )
        .await;
    };
    let profile = match github_profile(username).await {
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
    edit_modal_with_components(
        ctx,
        modal,
        CreateEmbed::new()
            .title("Welcome, Contributor!")
            .description(format!(
                "You now have the Contributor role.\n\n- GitHub account: [`@{}`](https://github.com/{})\n- Matched repositories: `{}`",
                profile.login,
                profile.login,
                repositories.len()
            ))
            .color(0x57_F287),
        vec![CreateActionRow::Buttons(vec![
            CreateButton::new("self_roles:more:community")
                .label("Manage Community access")
                .style(ButtonStyle::Secondary),
            CreateButton::new("self_roles:categories")
                .label("Choose another product")
                .style(ButtonStyle::Secondary),
        ])],
    )
    .await
}

pub fn start(state: Arc<State>) {
    if state
        .contributor_worker_started
        .swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(
                state.config.contributors.sync_hours * 3_600,
            ))
            .await;
            if let Err(error) = sync(&state).await {
                error!(%error, "Contributor synchronization failed");
            }
        }
    });
}

pub async fn sync(state: &State) -> Result<usize> {
    if !state.config.contributors.enabled {
        return Ok(0);
    }
    let client = github_client()?;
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

fn github_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("coolbot/5.0")
        .build()?)
}

async fn github_profile(username: &str) -> Result<GitHubProfile> {
    let response = github_client()?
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

async fn live_repositories(username: &str, repositories: &[String]) -> Result<Vec<String>> {
    let client = github_client()?;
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
    edit_modal_with_components(ctx, modal, embed, Vec::new()).await
}

async fn edit_modal_with_components(
    ctx: &Context,
    modal: &ModalInteraction,
    embed: CreateEmbed,
    components: Vec<CreateActionRow>,
) -> Result<()> {
    modal
        .edit_response(
            &ctx.http,
            serenity::all::EditInteractionResponse::new()
                .embed(embed)
                .components(components),
        )
        .await?;
    Ok(())
}
