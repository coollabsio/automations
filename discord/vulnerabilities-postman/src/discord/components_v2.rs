mod buttons;
mod colors;
mod formatting;
mod text;
mod versions;

use serde_json::{Value, json};

use crate::{
    advisory::Advisory,
    db::{EventActivity, FeedbackCounts},
    event::SecurityEvent,
};

use self::{
    buttons::{advisories_channel_buttons, internal_review_buttons, internal_review_event_buttons},
    colors::{
        accent_color, activity_review_accent_color, event_accent_color,
        feedback_review_accent_color, pending_review_accent_color,
    },
    text::{activity_text, advisory_text, event_text, sender_text, sources_text},
};

const IS_COMPONENTS_V2: u64 = 1 << 15;

pub fn build_internal_review_message(advisory: &Advisory, token: &str) -> anyhow::Result<Value> {
    build_advisory_message(
        advisory,
        internal_review_buttons(advisory, token),
        pending_review_accent_color(),
        None,
    )
}

pub fn build_internal_review_message_with_feedback(
    advisory: &Advisory,
    token: &str,
    counts: &FeedbackCounts,
) -> anyhow::Result<Value> {
    build_advisory_message(
        advisory,
        internal_review_buttons(advisory, token),
        feedback_review_accent_color(counts),
        None,
    )
}

pub fn build_advisories_channel_message(advisory: &Advisory) -> anyhow::Result<Value> {
    build_advisories_channel_message_with_role_ping(advisory, None)
}

pub fn build_advisories_channel_message_with_role_ping(
    advisory: &Advisory,
    role_id: Option<&str>,
) -> anyhow::Result<Value> {
    build_advisory_message(
        advisory,
        advisories_channel_buttons(advisory),
        accent_color(advisory),
        role_id,
    )
}

pub fn build_internal_review_event_message(
    event: &SecurityEvent,
    token: &str,
) -> anyhow::Result<Value> {
    build_event_message(
        event,
        internal_review_event_buttons(token),
        true,
        &[],
        None,
        pending_review_accent_color(),
        None,
    )
}

pub fn build_internal_review_event_message_with_activity(
    event: &SecurityEvent,
    token: &str,
    activity: &[EventActivity],
) -> anyhow::Result<Value> {
    build_event_message(
        event,
        internal_review_event_buttons(token),
        true,
        activity,
        None,
        activity_review_accent_color(activity),
        None,
    )
}

pub fn build_advisories_channel_event_message(event: &SecurityEvent) -> anyhow::Result<Value> {
    build_advisories_channel_event_message_with_role_ping(event, None)
}

pub fn build_advisories_channel_event_message_with_role_ping(
    event: &SecurityEvent,
    role_id: Option<&str>,
) -> anyhow::Result<Value> {
    build_event_message(
        event,
        Vec::new(),
        false,
        &[],
        None,
        event_accent_color(event),
        role_id,
    )
}

pub fn build_advisories_channel_event_message_with_sender(
    event: &SecurityEvent,
    display_name: &str,
    user_id: &str,
) -> anyhow::Result<Value> {
    build_advisories_channel_event_message_with_sender_and_role_ping(
        event,
        display_name,
        user_id,
        None,
    )
}

pub fn build_advisories_channel_event_message_with_sender_and_role_ping(
    event: &SecurityEvent,
    display_name: &str,
    user_id: &str,
    role_id: Option<&str>,
) -> anyhow::Result<Value> {
    build_event_message(
        event,
        Vec::new(),
        false,
        &[],
        Some((display_name, user_id)),
        event_accent_color(event),
        role_id,
    )
}

fn build_advisory_message(
    advisory: &Advisory,
    buttons: Vec<Value>,
    accent_color: u32,
    role_id: Option<&str>,
) -> anyhow::Result<Value> {
    Ok(message_payload(
        json!({
            "type": 17,
            "accent_color": accent_color,
            "components": [
                {"type": 10, "content": advisory_text(advisory)},
                {"type": 14, "divider": true, "spacing": 1},
                {"type": 1, "components": buttons}
            ]
        }),
        role_id,
    ))
}

fn build_event_message(
    event: &SecurityEvent,
    buttons: Vec<Value>,
    internal_review: bool,
    activity: &[EventActivity],
    sender: Option<(&str, &str)>,
    accent_color: u32,
    role_id: Option<&str>,
) -> anyhow::Result<Value> {
    let mut components = vec![
        json!({"type": 10, "content": event_text(event, internal_review)}),
        json!({"type": 14, "divider": true, "spacing": 1}),
    ];
    if !buttons.is_empty() {
        components.push(json!({"type": 1, "components": buttons}));
        components.push(json!({"type": 14, "divider": true, "spacing": 1}));
    }
    components.push(json!({"type": 10, "content": sources_text(event)}));
    if !activity.is_empty() {
        components.push(json!({"type": 14, "divider": true, "spacing": 1}));
        components.push(json!({"type": 10, "content": activity_text(activity)}));
    }
    if let Some((display_name, user_id)) = sender {
        components.push(json!({"type": 14, "divider": true, "spacing": 1}));
        components.push(json!({"type": 10, "content": sender_text(display_name, user_id)}));
    }
    Ok(message_payload(
        json!({
            "type": 17,
            "accent_color": accent_color,
            "components": components
        }),
        role_id,
    ))
}

fn message_payload(container: Value, role_id: Option<&str>) -> Value {
    let role_id = role_id.map(str::trim).filter(|role_id| !role_id.is_empty());
    let mut components = Vec::new();
    if let Some(role_id) = role_id {
        components.push(json!({"type": 10, "content": format!("<@&{role_id}>")}));
    }
    components.push(container);

    json!({
        "flags": IS_COMPONENTS_V2,
        "components": components,
        "allowed_mentions": allowed_mentions(role_id),
    })
}

fn allowed_mentions(role_id: Option<&str>) -> Value {
    match role_id {
        Some(role_id) => json!({"parse": [], "roles": [role_id]}),
        None => json!({"parse": []}),
    }
}
