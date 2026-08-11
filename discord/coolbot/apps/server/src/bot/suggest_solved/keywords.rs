const POSITIVE: &[&str] = &[
    "solved",
    "resolved",
    "fixed",
    "thanks",
    "thank you",
    "thx",
    "tysm",
    "appreciate",
    "appreciated",
    "success",
    "successfully",
    "cheers",
    "woohoo",
    "helped",
];

const NEGATIVE: &[&str] = &[
    "not",
    "no",
    "never",
    "wrong",
    "unfortunately",
    "regrettably",
    "sadly",
    "still",
    "yet",
    "nope",
    "but",
    "before",
    "doesn't",
    "doesnt",
    "doesn t",
    "isn't",
    "isnt",
    "isn t",
    "can't",
    "cant",
    "can t",
    "cannot",
    "won't",
    "wont",
    "won t",
    "didn't",
    "didnt",
    "didn t",
    "having trouble",
    "issue persists",
];

pub fn suggests_success(content: &str) -> bool {
    let normalized = normalize(content);
    !has_negative(&normalized) && POSITIVE.iter().any(|term| contains(&normalized, term))
}

pub fn suggests_failure(content: &str) -> bool {
    has_negative(&normalize(content))
}

fn has_negative(content: &str) -> bool {
    NEGATIVE.iter().any(|term| contains(content, term))
}

fn normalize(content: &str) -> String {
    let words = content
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character == '\'' {
                character
            } else {
                ' '
            }
        })
        .collect::<String>();
    format!(
        " {} ",
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn contains(content: &str, term: &str) -> bool {
    content.contains(&format!(" {term} "))
}
