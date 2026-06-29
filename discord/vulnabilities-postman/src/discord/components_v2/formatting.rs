use crate::advisory::Advisory;

const MAX_DESCRIPTION_SENTENCES: usize = 2;
const MAX_DESCRIPTION_CHARS: usize = 420;

pub(super) fn message_title(advisory: &Advisory) -> String {
    sanitize(&technical_title(&advisory.title), 120)
}

pub(super) fn technical_title(title: &str) -> String {
    title
        .replace("Remote Code Execution", "RCE")
        .replace("remote code execution", "RCE")
}

pub(super) fn description(advisory: &Advisory) -> String {
    if let Some(summary) = &advisory.summary
        && !summary.trim().is_empty()
        && let Some(description) = format_description(advisory, summary)
    {
        return description;
    }
    if let Some(description) = &advisory.description
        && !description.trim().is_empty()
        && let Some(description) = format_description(advisory, description)
    {
        return description;
    }
    let product = advisory
        .product
        .as_deref()
        .or(advisory.package_name.as_deref())
        .unwrap_or("the affected software");
    format!(
        "A vulnerability was published for {product}. Review the linked advisory for affected versions and remediation details."
    )
}

fn format_description(advisory: &Advisory, value: &str) -> Option<String> {
    let without_repeated_subject = remove_repeated_subject(advisory, value.trim());
    format_description_text(
        &without_repeated_subject,
        Some(MAX_DESCRIPTION_SENTENCES),
        MAX_DESCRIPTION_CHARS,
    )
}

pub(super) fn event_description_summary(value: &str) -> Option<String> {
    format_description_text(value, None, 700)
}

fn format_description_text(
    value: &str,
    max_sentences: Option<usize>,
    max_chars: usize,
) -> Option<String> {
    let without_boilerplate = remove_description_boilerplate(value.trim());
    let formatted = format_code_spans(&without_boilerplate);
    let sentences = split_sentences(&formatted);
    let filtered = sentences
        .into_iter()
        .filter(|sentence| !is_low_value_description_sentence(sentence))
        .collect::<Vec<_>>();
    let compact = if filtered.is_empty() {
        if is_low_value_description_sentence(&formatted) {
            return None;
        }
        formatted
    } else {
        let selected = match max_sentences {
            Some(limit) => filtered.into_iter().take(limit).collect::<Vec<_>>(),
            None => filtered,
        };
        selected.join("\n\n")
    };
    let sanitized = sanitize(&compact, max_chars);
    (!sanitized.trim().is_empty()).then_some(sanitized)
}

fn remove_description_boilerplate(value: &str) -> String {
    if let Some(rest) = value.strip_prefix("Contains a vulnerability that may allow ") {
        return format!("May allow {}", rest.trim_start());
    }
    for prefix in [
        "Contains a vulnerability that allows for ",
        "Contains a vulnerability that allows ",
    ] {
        if let Some(rest) = value.strip_prefix(prefix) {
            return format!("Allows {}", rest.trim_start());
        }
    }
    value.to_string()
}

fn is_low_value_description_sentence(value: &str) -> bool {
    let sentence = value.trim().trim_matches(['"', '\'']).to_lowercase();
    [
        "a flaw was found in ",
        "a vulnerability was found in ",
        "this vulnerability is fixed in ",
        "this vulnerability has been fixed in ",
        "the vulnerability is fixed in ",
        "this issue is fixed in ",
    ]
    .iter()
    .any(|prefix| sentence.starts_with(prefix))
}

fn remove_repeated_subject(advisory: &Advisory, value: &str) -> String {
    let title = advisory.title.to_lowercase();
    for subject in repeated_subject_candidates(advisory) {
        if subject.is_empty() || !title.contains(&subject.to_lowercase()) {
            continue;
        }
        if let Some(rest) = strip_case_insensitive_prefix(value, &subject) {
            let trimmed = rest.trim_start_matches([' ', '-', ':']).trim_start();
            return capitalize_first(trimmed);
        }
    }
    value.to_string()
}

fn repeated_subject_candidates(advisory: &Advisory) -> Vec<String> {
    let mut candidates = Vec::new();
    if let (Some(vendor), Some(product)) = (&advisory.vendor, &advisory.product) {
        candidates.push(format!("{vendor} {product}"));
    }
    if let Some(product) = &advisory.product {
        candidates.push(product.clone());
    }
    candidates
}

fn strip_case_insensitive_prefix<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    value
        .to_lowercase()
        .strip_prefix(&prefix.to_lowercase())
        .map(|rest| &value[value.len() - rest.len()..])
}

fn capitalize_first(value: &str) -> String {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().collect::<String>() + chars.as_str()
}

pub(super) fn split_sentences(value: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut start = 0;
    let chars = value.char_indices().collect::<Vec<_>>();
    for (position, (index, ch)) in chars.iter().copied().enumerate() {
        if matches!(ch, '.' | '!' | '?') && is_sentence_boundary(value, &chars, position) {
            let end = index + ch.len_utf8();
            let sentence = value[start..end].trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_string());
            }
            start = end;
        }
    }
    let trailing = value[start..].trim();
    if !trailing.is_empty() {
        sentences.push(trailing.to_string());
    }
    sentences
}

fn is_sentence_boundary(value: &str, chars: &[(usize, char)], position: usize) -> bool {
    let end = chars[position].0 + chars[position].1.len_utf8();
    let Some(next) = value[end..].chars().next() else {
        return true;
    };
    if !next.is_whitespace() {
        return false;
    }
    value[end..]
        .chars()
        .find(|ch| !ch.is_whitespace())
        .is_none_or(|ch| ch.is_uppercase())
}

pub(super) fn format_code_spans(value: &str) -> String {
    value
        .split_whitespace()
        .map(format_token)
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_token(token: &str) -> String {
    let trimmed = token.trim_matches([',', ';', ':', '.']);
    if token.starts_with('`') || token.ends_with('`') {
        return token.to_string();
    }
    if looks_like_code_token(trimmed) {
        token.replacen(trimmed, &format!("`{trimmed}`"), 1)
    } else {
        token.to_string()
    }
}

fn looks_like_code_token(token: &str) -> bool {
    token.contains('\\')
        || token.contains('%')
        || token.ends_with(".exe")
        || token.ends_with(".dll")
        || has_inner_camel_case(token)
}

fn has_inner_camel_case(token: &str) -> bool {
    let mut previous_lower = false;
    for ch in token.chars() {
        if previous_lower && ch.is_uppercase() {
            return true;
        }
        previous_lower = ch.is_lowercase();
    }
    false
}

pub(super) fn sanitize(value: &str, max_chars: usize) -> String {
    let cleaned = value
        .replace("@everyone", "@\u{200b}everyone")
        .replace("@here", "@\u{200b}here")
        .replace(['<', '>'], "");
    if cleaned.chars().count() <= max_chars {
        cleaned
    } else {
        let mut truncated = cleaned
            .chars()
            .take(max_chars.saturating_sub(3))
            .collect::<String>();
        truncated.push_str("...");
        truncated
    }
}
