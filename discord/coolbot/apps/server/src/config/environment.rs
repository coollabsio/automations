use std::{fmt, str::FromStr};

use anyhow::{Result, bail};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Environment {
    Dev,
    Production,
}

impl Environment {
    pub fn config_path(self) -> &'static str {
        match self {
            Self::Dev => "config/dev.json",
            Self::Production => "config/production.json",
        }
    }
}

impl fmt::Display for Environment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Dev => "dev",
            Self::Production => "production",
        })
    }
}

impl FromStr for Environment {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "dev" => Ok(Self::Dev),
            "production" => Ok(Self::Production),
            _ => bail!("APP_ENV must be either 'dev' or 'production'"),
        }
    }
}
