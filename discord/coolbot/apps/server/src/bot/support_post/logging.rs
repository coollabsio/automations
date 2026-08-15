use serenity::{
    all::{Context, CreateEmbed, CreateMessage, UserId},
    http::HttpError,
};
use tracing::warn;

use crate::bot::State;

pub(crate) async fn report_error(ctx: &Context, state: &State, detail: String) {
    crate::bot::metrics::record_error(state);
    if let Err(error) = state
        .record_log(crate::database::activity_logs::NewEntry {
            summary: detail.split(':').next().unwrap_or("Bot operation failed"),
            level: "error",
            feature: "Bot operation",
            actor: "System",
            context: "Discord",
            details: &detail,
            url: None,
        })
        .await
    {
        warn!(%error, "Failed to persist dashboard error log");
    }
    let Ok(channel_id) = state.config.logging.error_thread_id() else {
        return;
    };
    let http = ctx.http.clone();
    tokio::spawn(async move {
        if let Err(error) = channel_id
            .send_message(
                &http,
                CreateMessage::new().embed(
                    CreateEmbed::new()
                        .title("Support post error")
                        .description(truncate(&detail, 4_000))
                        .color(0xED4245),
                ),
            )
            .await
        {
            warn!(%error, "Failed to send support post error log");
        }
    });
}

pub(super) async fn report_dm_notice(
    ctx: &Context,
    state: &State,
    post_url: &str,
    user_id: UserId,
    error: &serenity::Error,
) {
    let Ok(channel_id) = state.config.logging.info_thread_id() else {
        return;
    };
    let code = discord_error_code(error);
    let reason = if matches!(code, Some(50_007 | 50_278)) {
        "User has server DMs disabled or otherwise cannot receive DMs from the bot."
    } else {
        "Discord rejected the direct message. Check the application logs for the raw error."
    };
    let description = format!(
        "- Post: [Open support post]({post_url})\n- User: `{user_id}`\n- Stage: `User notification`\n- Reason: `{reason}`\n- Discord code: `{}`",
        code.map_or_else(|| "unknown".to_string(), |code| code.to_string())
    );
    let user_context = user_id.to_string();
    if let Err(error) = state
        .record_log(crate::database::activity_logs::NewEntry {
            summary: "User notification could not be delivered",
            level: "information",
            feature: "Direct message",
            actor: "System",
            context: &user_context,
            details: reason,
            url: Some(post_url),
        })
        .await
    {
        warn!(%error, "Failed to persist dashboard information log");
    }
    if let Err(log_error) = channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Support post notice")
                    .description(description)
                    .color(0xFEE75C),
            ),
        )
        .await
    {
        warn!(%log_error, "Failed to send support post DM notice");
    }
    warn!(%error, user_id = %user_id, %post_url, "Support post user DM failed");
}

pub(super) async fn report_source_notification_notice(
    ctx: &Context,
    state: &State,
    post_url: &str,
    user_id: UserId,
    channel_id: serenity::all::ChannelId,
    error: &serenity::Error,
) {
    let Ok(log_channel_id) = state.config.logging.info_thread_id() else {
        return;
    };
    let code = discord_error_code(error);
    let description = format!(
        "- Post: [Open support post]({post_url})\n- User: `{user_id}`\n- Stage: `Source notification`\n- Channel: `{channel_id}`\n- Reason: `The bot could not send the post link in the source channel.`\n- Discord code: `{}`",
        code.map_or_else(|| "unknown".to_string(), |code| code.to_string())
    );
    if let Err(log_error) = log_channel_id
        .send_message(
            &ctx.http,
            CreateMessage::new().embed(
                CreateEmbed::new()
                    .title("Support post notice")
                    .description(description)
                    .color(0xFEE75C),
            ),
        )
        .await
    {
        warn!(%log_error, "Failed to send source notification notice");
    }
    warn!(%error, user_id = %user_id, %channel_id, %post_url, "Support post source notification failed");
}

fn discord_error_code(error: &serenity::Error) -> Option<isize> {
    match error {
        serenity::Error::Http(HttpError::UnsuccessfulRequest(response)) => {
            Some(response.error.code)
        }
        _ => None,
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}
