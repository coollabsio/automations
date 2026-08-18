use anyhow::Result;
use serenity::all::{
    ButtonStyle, ComponentInteraction, Context, CreateActionRow, CreateAllowedMentions,
    CreateButton, CreateEmbed, CreateInteractionResponse, CreateInteractionResponseMessage,
    CreateMessage, Message, MessageId,
};

use crate::bot::State;

const PREFIX: &str = "onboarding:";
const START: &str = "onboarding:start";
const WELCOME: &str = "onboarding:welcome";
const PRIVACY: &str = "onboarding:privacy";
const SUPPORT: &str = "onboarding:support";
const MODERATION: &str = "onboarding:moderation";
const COMMUNITY_ROLES: &str = "onboarding:community_roles";
const ROLES: &str = "onboarding:roles";
const COMPLETE: &str = "onboarding:complete";
const BRAND_COLOR: u32 = 0x91_5EF9;

pub async fn handle_message(ctx: &Context, message: &Message, state: &State) -> Result<bool> {
    if !state.config.verification.enabled {
        return Ok(false);
    }
    let Some(channel_id) = state.config.verification.onboarding_channel_id()? else {
        return Ok(false);
    };
    if message.channel_id != channel_id || message.author.bot {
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

    let stored = sqlx::query_scalar::<_, String>(
        "SELECT value FROM app_metadata WHERE key = 'onboarding_message_id'",
    )
    .fetch_optional(&state.database)
    .await?
    .and_then(|id| id.parse::<u64>().ok())
    .map(MessageId::new);
    if let Some(message_id) = stored {
        let _ = channel_id.delete_message(&ctx.http, message_id).await;
    }

    let message_id = channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .embed(panel_embed())
                .button(
                    CreateButton::new(START)
                        .label("Start onboarding")
                        .style(ButtonStyle::Success),
                )
                .allowed_mentions(CreateAllowedMentions::new()),
        )
        .await?
        .id
        .to_string();
    sqlx::query("INSERT INTO app_metadata (key, value, updated_at) VALUES ('onboarding_message_id', ?, unixepoch()) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at")
        .bind(message_id)
        .execute(&state.database)
        .await?;
    if let Err(error) = message.delete(&ctx.http).await {
        tracing::warn!(message_id = %message.id, %error, "Onboarding panel trigger cleanup failed");
    }
    Ok(true)
}

pub async fn component(
    ctx: &Context,
    component: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    if !component.data.custom_id.starts_with(PREFIX) {
        return Ok(());
    }
    let message = match component.data.custom_id.as_str() {
        START => page(welcome_embed(), navigation(None, PRIVACY, "Continue")).ephemeral(true),
        WELCOME => page(welcome_embed(), navigation(None, PRIVACY, "Continue")),
        PRIVACY => page(
            privacy_embed(),
            navigation(Some(WELCOME), SUPPORT, "Continue"),
        ),
        SUPPORT => page(
            support_embed(),
            navigation(Some(PRIVACY), MODERATION, "Continue"),
        ),
        MODERATION => page(
            moderation_embed(state)?,
            navigation(Some(SUPPORT), COMMUNITY_ROLES, "Continue"),
        ),
        COMMUNITY_ROLES => page(
            community_roles_embed(),
            navigation(Some(MODERATION), ROLES, "Continue"),
        ),
        ROLES => roles_page(state)?,
        COMPLETE => completion_page(state, component.user.id)?,
        _ => return Ok(()),
    };
    let response = if component.data.custom_id == START {
        CreateInteractionResponse::Message(message)
    } else {
        CreateInteractionResponse::UpdateMessage(message)
    };
    component.create_response(&ctx.http, response).await?;
    Ok(())
}

fn panel_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## New to the coolLabs community?\n\nGetting started in a new community can feel overwhelming, so we've created this guide to walk you through everything you need to know.\n\nIt will help you understand how the community works, stay safe, find the right place for help, and manage access to product channels and updates.\n\nClick **Start onboarding** below when you're ready.")
        .color(BRAND_COLOR)
}

fn welcome_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Welcome to the coolLabs community!\n\nThis is the official Discord community operated by the coolLabs team.\n\ncoolLabs is the company behind open-source products including **Coolify**, **Jean**, **Shoutrrr**, **Maxio**, and more. All coolLabs products share this community.\n\nAccess to product channels, resources, and notifications is managed through Discord roles. You can configure your access during this guide or update it later from the roles channel.\n\n### Stay safe\n- The coolLabs team will **never contact you through an unsolicited direct message**.\n- This is the **only official coolLabs Discord server**.\n- Anyone inviting you to another server for coolLabs help or support is attempting to scam you.\n- Never share passwords, private keys, tokens, recovery codes, or payment details with anyone.")
        .color(BRAND_COLOR)
}

fn privacy_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Protect yourself from unwanted messages\n\nScammers may impersonate team members, moderators, or helpful community members and contact you privately.\n\nWe strongly recommend disabling direct messages from server members.\n\n### Review your privacy settings\n1. Click **coolLabs** at the top of the server's channel list.\n2. Open **Privacy Settings**.\n3. Disable **Direct messages**.\n4. You may also disable **Message requests**.\n\nThis does not prevent you from contacting the moderation team through the official modmail bot. The bot cannot inspect or change these settings, so please review them yourself before continuing.")
        .color(BRAND_COLOR)
}

fn support_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Getting product support\n\nAlways use the appropriate support forum when you need help with a coolLabs product. Official support areas are forum channels with **support** or **forum** in their names.\n\nBefore creating a post:\n- Choose the forum for the relevant product.\n- Search for an existing answer.\n- Include the information requested by the post form.\n- Remove passwords, tokens, private keys, public IP addresses, and other sensitive information.\n\nDo not directly message team members or moderators for product support, bug reports, deployment assistance, or feature requests.")
        .color(BRAND_COLOR)
}

fn moderation_embed(state: &State) -> Result<CreateEmbed> {
    let coolmod_id = state.coolmod_user_id()?;
    Ok(CreateEmbed::new()
        .description(format!("## Contacting the moderation team\n\nFor harassment, scams, community-rule violations, or another private community concern, send a direct message to <@{coolmod_id}> and use the official modmail system.\n\n### Incidents in direct messages\nModerators cannot verify the contents of Discord direct messages and generally cannot take action on conduct that happens only in DMs. Block the account and report the messages directly to Discord instead.\n\nDo not use modmail for product support, bug reports, deployment assistance, or feature requests.")).color(BRAND_COLOR))
}

fn community_roles_embed() -> CreateEmbed {
    CreateEmbed::new()
        .description("## Recognize community roles\n\nCommunity roles help you understand who someone is and whether they officially represent coolLabs.\n\n- **The Captain**\n  - The founder of coolLabs and owner of this community, Andras Bacsai.\n- **coolLabs Team**\n  - People who work on coolLabs products and officially represent the company.\n- **Admins and Moderators**\n  - People responsible for community safety and moderation. Many are also coolLabs team members.\n- **Community Experts**\n  - Knowledgeable community members who voluntarily help others with particular coolLabs products. Community Experts are not necessarily coolLabs employees.\n- **Contributors**\n  - People who have contributed to coolLabs products or made meaningful contributions to the community.\n\nRoles provide useful context, but you should never share credentials or sensitive information with anyone.")
        .color(BRAND_COLOR)
}

fn roles_page(state: &State) -> Result<CreateInteractionResponseMessage> {
    let mut components = navigation(Some(COMMUNITY_ROLES), COMPLETE, "Finish onboarding");
    if state.config.self_roles.enabled {
        if let Some(channel_id) = state.config.self_roles.channel_id()? {
            components.insert(
                0,
                CreateActionRow::Buttons(vec![
                    CreateButton::new_link(format!(
                        "https://discord.com/channels/{}/{}",
                        state.guild_id, channel_id
                    ))
                    .label("Manage your access"),
                ]),
            );
        }
    }
    Ok(page(
        CreateEmbed::new()
            .description("## Configure your access\n\nChoose the products and areas you are interested in. Your roles determine which product channels, resources, and notifications are available to you.\n\nOpen the roles channel to manage your access with the self-role system. You can return there and update your choices at any time.\n\nWhen you are ready, return here and select **Finish onboarding**.")
            .color(BRAND_COLOR),
        components,
    ))
}

fn completion_page(
    state: &State,
    user_id: serenity::all::UserId,
) -> Result<CreateInteractionResponseMessage> {
    let coolmod_id = state.coolmod_user_id()?;
    let mut components = Vec::new();
    if state.config.self_roles.enabled {
        if let Some(channel_id) = state.config.self_roles.channel_id()? {
            components.push(CreateActionRow::Buttons(vec![
                CreateButton::new_link(format!(
                    "https://discord.com/channels/{}/{}",
                    state.guild_id, channel_id
                ))
                .label("Get roles and access channels"),
            ]));
        }
    }
    Ok(page(
        CreateEmbed::new()
            .description(format!("## You're ready, <@{user_id}>!\n\nYou have finished the community guide.\n\nRemember:\n- Use the appropriate forum for product support.\n- Contact <@{coolmod_id}> for private moderation concerns.\n- The coolLabs team will not contact you through unsolicited direct messages.\n- Never share credentials, tokens, or private keys.\n- You can update your product access from the roles channel at any time."))
            .color(BRAND_COLOR),
        components,
    ))
}

fn page(embed: CreateEmbed, components: Vec<CreateActionRow>) -> CreateInteractionResponseMessage {
    CreateInteractionResponseMessage::new()
        .embed(embed)
        .components(components)
        .allowed_mentions(CreateAllowedMentions::new())
}

fn navigation(back: Option<&str>, next: &str, next_label: &str) -> Vec<CreateActionRow> {
    let mut buttons = Vec::new();
    if let Some(back) = back {
        buttons.push(
            CreateButton::new(back)
                .label("Back")
                .style(ButtonStyle::Secondary),
        );
    }
    buttons.push(
        CreateButton::new(next)
            .label(next_label)
            .style(ButtonStyle::Success),
    );
    vec![CreateActionRow::Buttons(buttons)]
}
