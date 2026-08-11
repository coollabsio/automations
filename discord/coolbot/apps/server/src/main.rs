mod config;
mod database;
mod logging;

use anyhow::Result;
use tracing::info;

use crate::config::Settings;

#[tokio::main]
async fn main() -> Result<()> {
    logging::init();

    let settings = Settings::load()?;
    let _database = database::connect(&settings.config.database.path).await?;

    info!(environment = %settings.environment, "Coolbot foundation initialized");
    Ok(())
}
