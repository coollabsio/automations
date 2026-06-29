pub fn discord_bot_authorization(token: &str) -> String {
    let token = token.trim();
    let token = token.strip_prefix("Bot ").unwrap_or(token);
    format!("Bot {token}")
}
