use anyhow::{Context, Result};
use serde::Serialize;

use crate::{bot::State, database::pages::Page};

#[derive(Serialize)]
struct Notification<'a> {
    topic: &'a str,
    title: String,
    message: &'a str,
    priority: u8,
    tags: [&'static str; 1],
    click: &'a str,
    actions: Vec<Action>,
}

#[derive(Serialize)]
struct Action {
    action: &'static str,
    label: &'static str,
    url: String,
    headers: Headers,
    clear: bool,
}

#[derive(Serialize)]
struct Headers {
    title: &'static str,
    message: String,
    #[serde(rename = "Authorization", skip_serializing_if = "Option::is_none")]
    authorization: Option<String>,
}

pub async fn send(state: &State, page: &Page, jump_url: &str) -> Result<()> {
    let topic = state
        .paging
        .topic
        .as_deref()
        .context("NTFY_TOPIC is not configured")?;
    let response_topic = state
        .paging
        .response_topic
        .as_deref()
        .context("NTFY_RESPONSE_TOPIC is not configured")?;
    let response_url = format!(
        "{}/{}",
        state.config.paging.base_url.trim_end_matches('/'),
        response_topic
    );
    let actions = [
        ("On it", "On it"),
        ("Within 30 minutes", "Within 30 minutes"),
        ("More than 1 hour", "More than 1 hour"),
    ]
    .into_iter()
    .map(|(label, title)| Action {
        action: "http",
        label,
        url: response_url.clone(),
        headers: Headers {
            title,
            message: page.id.clone(),
            authorization: state
                .paging
                .access_token
                .as_ref()
                .map(|token| format!("Bearer {token}")),
        },
        clear: true,
    })
    .collect();
    let notification = Notification {
        topic,
        title: format!("{} | Sent by {}", page.title, page.requester_name),
        message: &page.description,
        priority: if page.priority == 4 { 5 } else { 3 },
        tags: [match page.priority {
            4 => "red_circle",
            3 => "orange_circle",
            2 => "yellow_circle",
            _ => "green_circle",
        }],
        click: jump_url,
        actions,
    };
    let client = reqwest::Client::new();
    let mut request = client
        .post(&state.config.paging.base_url)
        .json(&notification);
    if let Some(token) = &state.paging.access_token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.context("failed to publish page")?;
    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("ntfy rejected page with HTTP {status}: {body}");
    }
    Ok(())
}
