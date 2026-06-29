use crate::{config::Config, event::SecurityEvent};

pub fn event_matches_watchlist(event: &SecurityEvent, config: &Config) -> bool {
    let text = searchable_event_text(event);

    config
        .interest
        .vendors
        .iter()
        .any(|term| matches_term(&text, term))
        || config
            .interest
            .coding_watchlist
            .iter()
            .any(|term| matches_term(&text, term))
}

pub fn event_matches_major_surface(event: &SecurityEvent, config: &Config) -> bool {
    let text = searchable_major_surface_text(event);
    config
        .interest
        .major_surfaces
        .iter()
        .any(|term| matches_term(&text, term))
}

fn searchable_event_text(event: &SecurityEvent) -> String {
    let text = [
        event.title.as_str(),
        event.summary.as_deref().unwrap_or(""),
        &event.packages.join(" "),
        &event.products.join(" "),
        &event.ecosystems.join(" "),
    ]
    .join(" ")
    .to_lowercase();
    normalize_search_text(&text)
}

fn searchable_major_surface_text(event: &SecurityEvent) -> String {
    let text = [
        event.title.as_str(),
        event.summary.as_deref().unwrap_or(""),
        &event.packages.join(" "),
        &event.products.join(" "),
    ]
    .join(" ")
    .to_lowercase();
    normalize_search_text(&text)
}

fn matches_term(text: &str, term: &str) -> bool {
    let term = normalize_search_text(term);
    text.contains(&term)
}

fn normalize_search_text(value: &str) -> String {
    let normalized = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>();
    format!(
        " {} ",
        normalized.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}
