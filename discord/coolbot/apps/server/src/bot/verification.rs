use anyhow::{Context as _, Result};
use serenity::all::{
    ButtonStyle, ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateAllowedMentions, CreateAttachment, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, CreateSelectMenu, CreateSelectMenuKind,
    CreateSelectMenuOption, EditMessage, MessageId,
};

use crate::{bot::State, database::verification};

const VERIFY: &str = "verification:verify";
const FAQ: &str = "verification:faq";
const CONTINUE: &str = "verification:continue";
const CAPTCHA: &str = "verification:captcha";
const RESTART: &str = "verification:restart";
const PANEL_IMAGE: &str =
    "https://cdn.shadowarcanist.com/synergy-discord/5bc8ee03-bd7c-4b18-9b0e-73a1ccd203e4.png";

pub async fn ensure_panel(ctx: &Context, state: &State) -> Result<()> {
    if !state.config.verification.enabled {
        return Ok(());
    }
    let channel_id = state
        .config
        .verification
        .channel_id()?
        .context("verification channel is not configured")?;
    let attachment = CreateAttachment::url(&ctx.http, PANEL_IMAGE)
        .await
        .context("failed to download verification panel image")?;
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
            .new_attachment(attachment.clone());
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
                .allowed_mentions(CreateAllowedMentions::new())
                .add_file(attachment),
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
            0xED_4245,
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
        return reply(ctx, component, "No option selected.", 0xED_4245).await;
    };
    if answer != "wolf" {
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
                            "### Verification Failed\nPlease try again by clicking the button below.",
                        )
                        .color(0x27_2727),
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
                        .color(0x27_2727),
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
            update(
                ctx,
                component,
                CreateInteractionResponseMessage::new()
                    .embed(
                        CreateEmbed::new()
                            .description(
                                "### You have been verified!\nYou now have full access to the server!",
                            )
                            .color(0x27_2727),
                    )
                    .components(Vec::new()),
            )
            .await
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
                            .color(0x27_2727),
                    )
                    .components(Vec::new()),
            ).await
        }
    }
}

fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("### 👋 Welcome to the coolLabs community!\n\nTo access the rest of the server, you'll need to complete a quick verification process.\n\n🔹 Click the **Verify** button below to get started.\n\n🔹 Need help? Click the **FAQ** button for more information.")
        .color(0x27_2727)
}

fn panel_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new(VERIFY).label("Verify"),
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
        .embed(CreateEmbed::new().description("### 1. Read the Rules\n\nTo continue, please read and agree to the server rules.\n\n1. All conversations in every channel should be in English.\n\n2. Keep all content and messages SFW (Safe For Work).\n\n3. All support requests and communications must occur within the server's support channels.\n\n4. Avoid controversial topics such as politics.\n\n5. Self-promotion and advertisements are not allowed.\n\n6. No trolling, drama, intentionally provoking, annoying, or harassing others.\n\n7. Treat others in the same considerate manner you wish to be treated.\n\n8. Follow Discord's Terms of Service and Community Guidelines.\n\n**Note:** This is not a complete list. Rely on common sense.\n\nClick **Continue** if you agree to the rules.").color(0x27_2727))
        .button(CreateButton::new(CONTINUE).label("Continue"));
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
        CreateInteractionResponseMessage::new().ephemeral(true).embed(CreateEmbed::new().description("### Frequently Asked Questions\n\n1. **Why do you have a verification system?**\n   - To prevent spam bots from entering the server.\n\n2. **Do I need to link my Discord account for verification?**\n   - No account linking is required.\n\n3. **What happens if I don't verify?**\n   - You won't have full access to the server.\n\n4. **Can I rejoin if removed?**\n   - Yes, you can rejoin and complete verification.\n\n5. **Is the verification process automated?**\n   - Yes.").color(0x27_2727)),
    )).await?;
    Ok(())
}

async fn show_captcha(ctx: &Context, component: &ComponentInteraction) -> Result<()> {
    let options = vec![
        CreateSelectMenuOption::new("An apple", "apple"),
        CreateSelectMenuOption::new("A football", "football"),
        CreateSelectMenuOption::new("A wolf", "wolf"),
        CreateSelectMenuOption::new("A laptop", "laptop"),
    ];
    let select = CreateSelectMenu::new(CAPTCHA, CreateSelectMenuKind::String { options })
        .placeholder("Choose an option");
    update(
        ctx,
        component,
        CreateInteractionResponseMessage::new()
            .embed(CreateEmbed::new().description("### 2. Are you a human?\n\nSelect the option that best matches the image below.").image("https://cdn.shadowarcanist.com/synergy-discord/776699fb-deb0-42b3-aab1-6605760a789b.png").color(0x27_2727))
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
