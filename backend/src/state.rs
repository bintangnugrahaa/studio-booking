use std::time::Duration;

use sqlx::PgPool;

use crate::config::Config;

/// Shared application state injected into route handlers.
#[derive(Clone)]
#[allow(dead_code)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub http: reqwest::Client,
}

impl AppState {
    /// Construct a new `AppState` with a configured HTTP client.
    pub fn new(pool: PgPool, config: Config) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;

        Ok(Self { pool, config, http })
    }
}
