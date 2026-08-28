use anyhow::{Context as _, Result};
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateAllowedMentions, CreateAttachment, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditMessage, Message, MessageId,
};

use crate::{bot::State, database::verification};

const VERIFY: &str = "verification:verify";
const FAQ: &str = "verification:faq";
const CONTINUE: &str = "verification:continue";
const CAPTCHA: &str = "verification:captcha";
const RESTART: &str = "verification:restart";
const BRAND_COLOR: u32 = 0x91_5EF9;
const ERROR_COLOR: u32 = 0xED_4245;
const SUCCESS_COLOR: u32 = 0x57_F287;
const CAPTCHA_IMAGE: &[u8] = include_bytes!("../../assets/verification/dog.jpg");

pub async fn handle_message(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    if !state.config.verification.enabled || message.author.bot {
        return Ok(false);
    }
    let Some(channel_id) = state.config.verification.channel_id()? else {
        return Ok(false);
    };
    if message.channel_id != channel_id {
        return Ok(false);
    }
    let Some(bot_id) = state.user_id.get().copied() else {
        return Ok(false);
    };
    let content = message.content.trim();
    if content != format!("<@{bot_id}>") && content != format!("<@!{bot_id}>") {
        return Ok(false);
    }
    let authorized_role = state.config.authorization.authorized_role_id()?;
    if !message
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role))
    {
        return Ok(true);
    }

    ensure_panel(ctx, state).await?;
    if let Err(error) = message.delete(&ctx.http).await {
        tracing::warn!(message_id = %message.id, %error, "Verification panel trigger cleanup failed");
    }
    Ok(true)
}

pub async fn ensure_panel(ctx: &Context, state: &State) -> Result<()> {
    if !state.config.verification.enabled {
        return Ok(());
    }
    let channel_id = state
        .config
        .verification
        .channel_id()?
        .context("verification channel is not configured")?;
    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'verification_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|id| id.parse::<u64>().ok())
    .map(MessageId::new);
    if let Some(message_id) = stored {
        let edit = EditMessage::new()
            .embed(panel_embed())
            .components(panel_components())
            .allowed_mentions(CreateAllowedMentions::new())
            .remove_all_attachments();
        if channel_id
            .edit_message(&ctx.http, message_id, edit)
            .await
            .is_ok()
        {
            return Ok(());
        }
        let _ = channel_id.delete_message(&ctx.http, message_id).await;
    }
    let message_id = channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(panel_embed())
                .components(panel_components())
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?
        .id
        .to_string();
    sqlx::query("INSERT INTO app_metadata (key, value, updated_at) VALUES ('verification_message_id', ?, unixepoch()) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
        .bind(message_id).execute(&state.database).await?;
    Ok(())
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    if !matches!(
        component.data.custom_id.as_str(),
        VERIFY | FAQ | CONTINUE | CAPTCHA | RESTART
    ) {
        return Ok(());
    }
    if !state.config.verification.enabled {
        return reply(
            ctx,
            component,
            "Verification is currently disabled.",
            ERROR_COLOR,
        )
        .await;
    }
    match component.data.custom_id.as_str() {
        VERIFY => show_rules(ctx, component, false).await,
        FAQ => show_faq(ctx, component).await,
        CONTINUE => show_captcha(ctx, component).await,
        RESTART => show_rules(ctx, component, true).await,
        CAPTCHA => handle_captcha(ctx, component, state).await,
        _ => Ok(()),
    }
}

async fn handle_captcha(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    let ComponentInteractionDataKind::StringSelect { values } = &component.data.kind else {
        return Ok(());
    };
    let Some(answer) = values.first() else {
        return reply(ctx, component, "No option selected.", ERROR_COLOR).await;
    };
    if answer != "dog" {
        record_attempt(
            ctx,
            component,
            state,
            "failed",
            Some("Incorrect captcha answer"),
        )
        .await?;
        return update(
            ctx,
            component,
            CreateInteractionResponseMessage::new()
                .embed(
                    CreateEmbed::new()
                        .description(
                            "### Verification failed\nSomething went wrong during verification. Please try again.",
                        )
                        .color(ERROR_COLOR),
                )
                .button(CreateButton::new(RESTART).label("Restart Verification")),
        )
        .await;
    }

    let role_id = state.config.verification.role_id()?;
    let member = state.guild_id.member(&ctx.http, component.user.id).await?;
    if member.roles.contains(&role_id) {
        return update(
            ctx,
            component,
            CreateInteractionResponseMessage::new()
                .embed(
                    CreateEmbed::new()
                        .description("### You are already verified!\nYou already have full access to the server.")
                        .color(SUCCESS_COLOR),
                )
                .components(Vec::new()),
        )
        .await;
    }
    let joined_at = member.joined_at.map(|timestamp| timestamp.unix_timestamp());
    match member.add_role(&ctx.http, role_id).await {
        Ok(()) => {
            verification::record(
                &state.database,
                component.user.id,
                component.user.display_name(),
                component.user.avatar_url().as_deref(),
                "verified",
                joined_at,
                None,
            )
            .await?;
            state.notify_verification_update();
            let onboarding_channel = state.config.verification.onboarding_channel_id()?;
            let self_roles_channel = state.config.self_roles.channel_id()?;
            let description = match onboarding_channel {
                Some(_) => self_roles_channel.map_or_else(
                    || format!(
                        "### Verification complete!\n\nYou have passed verification, <@{}>. You now have full access to the server.\n\nOur onboarding guide will help you get settled in the community.\n\nClick the button below to begin.",
                        component.user.id
                    ),
                    |channel| format!(
                        "### Verification complete!\n\nYou have passed verification, <@{}>. You now have full access to the server.\n\nSome channels require additional roles. Our onboarding guide will walk you through choosing the ones you need in <#{}> and getting settled in the community.\n\nClick the button below to begin.",
                        component.user.id, channel
                    ),
                ),
                None => self_roles_channel.map_or_else(
                    || format!(
                        "### Verification complete!\n\nWelcome, <@{}>! You now have full access to the server.",
                        component.user.id
                    ),
                    |channel| format!(
                        "### Verification complete!\n\nWelcome, <@{}>! You now have full access to the server. Some channels require additional roles, which you can choose in <#{}>.",
                        component.user.id, channel
                    ),
                ),
            };
            let mut response = CreateInteractionResponseMessage::new()
                .embed(
                    CreateEmbed::new()
                        .description(description)
                        .color(SUCCESS_COLOR),
                )
                .components(Vec::new());
            if let Some(channel_id) = onboarding_channel {
                response = response.button(
                    CreateButton::new_link(format!(
                        "https://discord.com/channels/{}/{}",
                        state.guild_id, channel_id
                    ))
                    .label("Start onboarding"),
                );
            }
            update(ctx, component, response).await
        }
        Err(error) => {
            verification::record(
                &state.database,
                component.user.id,
                component.user.display_name(),
                component.user.avatar_url().as_deref(),
                "failed",
                joined_at,
                Some(&error.to_string()),
            )
            .await?;
            state.notify_verification_update();
            update(
                ctx,
                component,
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description("### Verification Error\nYou passed the captcha, but we couldn't assign your role. Please try again or contact a staff member.")
                            .color(ERROR_COLOR),
                    )
                    .components(Vec::new()),
            ).await
        }
    }
}

fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Welcome to coolLabs Community!\n\nTo access the rest of the server, you'll need to complete a quick verification process.\n\n**To continue:**\n- Click the **Start verification** button below to start verification.\n- Click the **FAQ** button below for more information.\n\n**Note:**\n- The verification process does *not* need any personal details and does *not* redirect to external sites.")
        .color(BRAND_COLOR)
}

fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(VERIFY)
            .label("Start verification")
            .style(ButtonStyle::Success),
        CreateButton::new(FAQ)
            .label("FAQ")
            .style(ButtonStyle::Secondary),
    ])]
}

async fn show_rules(
    ctx: &Context,
    component: &ComponentInteraction,
    update_existing: bool,
) -> Result<()> {
    let message = CreateInteractionResponseMessage::new()
        .ephemeral(!update_existing)
        .embed(CreateEmbed::new().description("### Review the server rules.\nPlease review the rules below before continuing.\n\n1. [All Conversations Should Be in English](https://discord.com/channels/459365938081431553/1539992192100081705)\n\n2. [Keep All Content and Messages SFW (Safe For Work)](https://discord.com/channels/459365938081431553/1539992346458857522)\n\n3. [Support Requests Must Be Made in the Support Channel](https://discord.com/channels/459365938081431553/1539992444639387668)\n\n4. [Avoid Sensitive Topics such as Politics, LGBTAQ+, and Related Topics](https://discord.com/channels/459365938081431553/1540024813828051074)\n\n5. [No Advertising or Self-Promotion](https://discord.com/channels/459365938081431553/1540024892194430986)\n\n6. [No Trolling or Creating Drama](https://discord.com/channels/459365938081431553/1540024981038309446)\n\n7. [Treat Others with Respect and Consideration](https://discord.com/channels/459365938081431553/1540025060654321704)\n\n8. [Follow Discord’s Terms of Service and Guidelines](https://discord.com/channels/459365938081431553/1540025157328834620)\n\n**Note:**\n- These are the main server rules. Click a rule above to read its full details.\n- Not every possible situation can be listed, so please use good judgment and be respectful.\n\n**To continue:**\n- Click **I understand and agree to the rules** below to continue verification.").color(BRAND_COLOR))
        .button(
            CreateButton::new(CONTINUE)
                .label("I understand and agree to the rules")
                .style(ButtonStyle::Success),
        );
    if update_existing {
        update(ctx, component, message).await
    } else {
        component
            .create_response(&ctx.http, CreateInteractionResponse::Message(message))
            .await?;
        Ok(())
    }
}

async fn show_faq(ctx: &Context, component: &ComponentInteraction) -> Result<()> {
    component.create_response(&ctx.http, CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new().ephemeral(true).embed(CreateEmbed::new().description("## Frequently Asked Questions\n\n1. **Why do you have a verification system?**\n   - To reduce spam and automated accounts from entering the server.\n\n2. **Do I need to link or authorize my Discord account?**\n   - No. No account linking or external authorization is required.\n\n3. **What happens if I don't verify?**\n   - You won't have access to the rest of the server.\n\n4. **What if verification doesn't work?**\n   - Try verification again.\n   - If it continues to fail, contact a moderator for help.\n\n5. **Can I rejoin if I'm removed?**\n   - Yes. You can rejoin and complete verification again.").color(BRAND_COLOR)),
    )).await?;
    Ok(())
}

async fn show_captcha(ctx: &Context, component: &ComponentInteraction) -> Result<()> {
    let options = vec![
        CreateSelectMenuOption::new("An apple", "apple"),
        CreateSelectMenuOption::new("A football", "football"),
        CreateSelectMenuOption::new("A Dog", "dog"),
        CreateSelectMenuOption::new("A laptop", "laptop"),
    ];
    let select = CreateSelectMenu::new(CAPTCHA, CreateSelectMenuKind::String { options })
        .placeholder("Choose an option");
    update(
        ctx,
        component,
        CreateInteractionResponseMessage::new()
            .embed(CreateEmbed::new().description("### Human verification\n\nSelect the option that best matches the image below.").image("attachment://dog.jpg").color(BRAND_COLOR))
            .add_file(CreateAttachment::bytes(CAPTCHA_IMAGE, "dog.jpg"))
            .components(vec![CreateActionRow::SelectMenu(select)]),
    ).await
}

async fn record_attempt(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
    status: &str,
    error: Option<&str>,
) -> Result<()> {
    let member = state.guild_id.member(&ctx.http, component.user.id).await?;
    verification::record(
        &state.database,
        component.user.id,
        component.user.display_name(),
        component.user.avatar_url().as_deref(),
        status,
        member.joined_at.map(|timestamp| timestamp.unix_timestamp()),
        error,
    )
    .await?;
    state.notify_verification_update();
    Ok(())
}

async fn update(
    ctx: &Context,
    component: &ComponentInteraction,
    message: CreateInteractionResponseMessage,
) -> Result<()> {
    component
        .create_response(&ctx.http, CreateInteractionResponse::UpdateMessage(message))
        .await?;
    Ok(())
}

async fn reply(
    ctx: &Context,
    component: &ComponentInteraction,
    description: &str,
    color: u32,
) -> Result<()> {
    component
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .ephemeral(true)
                    .embed(CreateEmbed::new().description(description).color(color)),
            ),
        )
        .await?;
    Ok(())
}
