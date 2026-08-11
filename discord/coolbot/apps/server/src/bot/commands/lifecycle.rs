use anyhow::{Context, Result};
use serenity::{
    all::{
        Channel, ChannelType, CommandInteraction, Context as SerenityContext, ForumTagId,
        Mentionable,
    },
    builder::{CreateEmbed, CreateMessage, EditInteractionResponse, EditThread},
};

use crate::{bot::State, config::ForumConfig};

const GREEN: u32 = 0x57_F287;
const RED: u32 = 0xED_4245;

#[derive(Clone, Copy)]
pub enum Action {
    Lock,
    Close,
    LockAndClose,
}

impl Action {
    fn locks(self) -> bool {
        matches!(self, Self::Lock | Self::LockAndClose)
    }

    fn archives(self) -> bool {
        matches!(self, Self::Close | Self::LockAndClose)
    }

    fn marks_solved(self) -> bool {
        self.archives()
    }

    fn audit_message(self, user_mention: &str) -> String {
        match self {
            Self::Lock => format!("{user_mention} locked this post."),
            Self::Close => format!("{user_mention} closed this post."),
            Self::LockAndClose => format!("{user_mention} locked and closed this post."),
        }
    }

    fn success_message(self) -> &'static str {
        match self {
            Self::Lock => "The post has been successfully locked.",
            Self::Close => "The post has been successfully closed.",
            Self::LockAndClose => "The post has been successfully locked and closed.",
        }
    }

    fn already_complete_message(self) -> &'static str {
        match self {
            Self::Lock => "This post is already locked.",
            Self::Close => "This post is already closed.",
            Self::LockAndClose => "This post is already locked and closed.",
        }
    }
}

pub async fn run(
    ctx: &SerenityContext,
    command: &CommandInteraction,
    state: &State,
    action: Action,
) -> Result<()> {
    command
        .defer_ephemeral(&ctx.http)
        .await
        .context("failed to defer lifecycle command")?;

    let result = execute(ctx, command, state, action).await;
    if result.is_err() {
        let _ = command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().embed(
                    CreateEmbed::new()
                        .description("An error occurred while updating this post.")
                        .color(RED),
                ),
            )
            .await;
    }
    result
}

async fn execute(
    ctx: &SerenityContext,
    command: &CommandInteraction,
    state: &State,
    action: Action,
) -> Result<()> {
    let authorized_role_id = state.config.authorization.authorized_role_id()?;
    let is_authorized = command
        .member
        .as_ref()
        .is_some_and(|member| member.roles.contains(&authorized_role_id));
    if !is_authorized {
        return respond_error(
            ctx,
            command,
            format!(
                "{}, you are not allowed to use this command.",
                command.user.mention()
            ),
        )
        .await;
    }

    let channel = command
        .channel_id
        .to_channel(&ctx.http)
        .await
        .context("failed to load lifecycle command channel")?;
    let Channel::Guild(thread) = channel else {
        return respond_error(ctx, command, "This command can only be used inside a post.").await;
    };
    if !matches!(
        thread.kind,
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread
    ) {
        return respond_error(ctx, command, "This command can only be used inside a post.").await;
    }

    let Some(parent_id) = thread.parent_id else {
        return respond_error(
            ctx,
            command,
            "This post does not belong to a configured forum.",
        )
        .await;
    };
    let Some(forum) = state.config.forum_for_channel(parent_id) else {
        return respond_error(
            ctx,
            command,
            "This post does not belong to a configured forum.",
        )
        .await;
    };
    if forum.ignores_post(thread.id) {
        return respond_error(
            ctx,
            command,
            "This pinned conversation is not a support post.",
        )
        .await;
    }

    let metadata = thread
        .thread_metadata
        .as_ref()
        .context("Discord did not return thread metadata")?;
    let already_complete =
        (!action.locks() || metadata.locked) && (!action.archives() || metadata.archived);
    if already_complete {
        command
            .edit_response(
                &ctx.http,
                EditInteractionResponse::new().content(action.already_complete_message()),
            )
            .await
            .context("failed to acknowledge completed lifecycle action")?;
        return Ok(());
    }

    let audit = thread
        .id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .description(action.audit_message(&command.user.mention().to_string()))
                    .color(GREEN),
            ),
        )
        .await
        .context("failed to send lifecycle audit message")?;

    let mut edit = EditThread::new();
    if action.locks() {
        edit = edit.locked(true);
    }
    if action.archives() {
        edit = edit.archived(true);
    }
    if action.marks_solved() {
        edit = edit.applied_tags(solved_tags(&thread.applied_tags, forum)?);
    }

    if let Err(error) = thread.id.edit_thread(&ctx.http, edit).await {
        let _ = audit.delete(&ctx.http).await;
        return Err(error).context("failed to update post lifecycle state");
    }

    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new().content(action.success_message()),
        )
        .await
        .context("failed to confirm lifecycle action")?;
    Ok(())
}

fn solved_tags(existing: &[ForumTagId], forum: &ForumConfig) -> Result<Vec<ForumTagId>> {
    let removable = forum.remove_when_solved_tag_ids()?;
    let solved = forum.solved_tag_id()?;
    let mut tags: Vec<_> = existing
        .iter()
        .copied()
        .filter(|tag| !removable.contains(tag) && *tag != solved)
        .collect();
    tags.push(solved);
    Ok(tags)
}

async fn respond_error(
    ctx: &SerenityContext,
    command: &CommandInteraction,
    message: impl Into<String>,
) -> Result<()> {
    command
        .edit_response(
            &ctx.http,
            EditInteractionResponse::new()
                .embed(CreateEmbed::new().description(message.into()).color(RED)),
        )
        .await
        .context("failed to send lifecycle command error")?;
    Ok(())
}
