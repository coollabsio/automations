use serenity::all::CreateEmbed;

const DESCRIPTION: &str = "Please remember that everyone in this community helps others voluntarily.\n\nDo not ping anyone (including Admins, Mods, Community Experts, or Developers) for attention, and avoid posting your question or request in any other channel.\n\nFailure to follow these guidelines may result in temporary exclusion from the community.\n\nWhile you wait, you can refer to our [documentation](https://coolify.io/docs/) for potential solutions to your issue.";

pub fn embed() -> CreateEmbed {
    CreateEmbed::new()
        .title("Note")
        .description(DESCRIPTION)
        .color(0xFEE75C)
}
