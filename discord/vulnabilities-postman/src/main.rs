use anyhow::Context;
use vulnabilities_postman::{config::Config, db::Database};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(config.log_level.clone())
        .init();

    let database = Database::open(&config.database_path).context("open SQLite database")?;
    database.migrate().context("run SQLite migrations")?;

    vulnabilities_postman::discord::gateway::run(config, database).await
}
