use anyhow::{Context as _, Result};
use serenity::all::{
    ChannelId, ComponentInteraction, Context, CreateAllowedMentions, CreateEmbed,
    CreateInteractionResponse, CreateMessage, EditMessage, EditThread, UserId,
};

use crate::{bot::State, database::developer_reviews};

use super::{authorized, component_reply, error_message, presentation};

pub async fn escalate(
    ctx: &Context,
    state: &State,
    thread_id: ChannelId,
    staff: UserId,
    user_type_key: &str,
    details: Option<&[(String, String)]>,
) -> Result<()> {
    if developer_reviews::has_alert(&state.database, thread_id).await? {
        anyhow::bail!("this post already has an active developer review alert");
    }
    let Some((_, product, forum, thread)) = super::context(ctx, state, thread_id).await? else {
        anyhow::bail!("developer review is not configured for this post");
    };
    let review = product
        .developer_review
        .as_ref()
        .context("developer review configuration is missing")?;
    let user_type = review
        .user_types
        .get(user_type_key)
        .context("selected user type is not configured")?;
    let tag = forum
        .developer_review_tag_id()?
        .context("developer review tag is not configured for this forum")?;
    let mut tags = thread.applied_tags.clone();
    if !tags.contains(&tag) {
        tags.push(tag);
    }
    thread_id
        .edit_thread(
            &ctx.http,
            EditThread::new()
                .applied_tags(tags)
                .audit_log_reason("Escalated support post for developer review"),
        )
        .await?;

    let post_url = format!(
        "https://discord.com/channels/{}/{}/{}",
        state.guild_id, thread_id, thread_id
    );
    let role = user_type.alert_role_id()?;
    let alert = review
        .station_channel_id()?
        .send_message(
            &ctx.http,
            CreateMessage::new()
                .content(format!(
                    "Hey <@&{role}>, a support post needs your attention!"
                ))
                .allowed_mentions(CreateAllowedMentions::new().roles([role]))
                .embed(presentation::alert(
                    &post_url,
                    &user_type.label,
                    staff,
                    details,
                ))
                .components(presentation::resolve_components()),
        )
        .await
        .context("failed to send developer review alert")?;
    developer_reviews::save_alert(&state.database, thread_id, alert.id).await?;
    thread_id.send_message(
        &ctx.http,
        CreateMessage::new().embed(
            CreateEmbed::new()
                .description(format!("<@{staff}> escalated this post for review by the core team. A team member will assist as soon as possible. Please avoid pinging anyone in the meantime."))
                .color(0x57_F287),
        ),
    ).await?;
    Ok(())
}

pub async fn resolve_alert(
    ctx: &Context,
    interaction: &ComponentInteraction,
    state: &State,
) -> Result<()> {
    if !authorized(interaction.member.as_ref(), state)? {
        return component_reply(
            ctx,
            interaction,
            error_message("You are not authorized to resolve this alert."),
        )
        .await;
    }
    interaction
        .create_response(&ctx.http, CreateInteractionResponse::Acknowledge)
        .await?;
    let embed = interaction
        .message
        .embeds
        .first()
        .cloned()
        .context("developer review alert has no embed")?;
    interaction
        .channel_id
        .edit_message(
            &ctx.http,
            interaction.message.id,
            EditMessage::new()
                .embed(CreateEmbed::from(embed).color(0x57_F287))
                .components(Vec::new()),
        )
        .await?;
    developer_reviews::remove_alert_by_message(&state.database, interaction.message.id).await?;
    Ok(())
}
