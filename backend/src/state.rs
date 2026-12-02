use std::time::Duration;

use sqlx::PgPool;

use crate::config::Config;
use crate::integrations::midtrans::MidtransClient;

/// Shared application state injected into route handlers.
#[derive(Clone)]
#[allow(dead_code)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub http: reqwest::Client,
    pub midtrans: MidtransClient,
}

impl AppState {
    /// Construct a new `AppState` with a configured HTTP client.
    pub fn new(pool: PgPool, config: Config) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;
        let midtrans = MidtransClient::from_config(http.clone(), &config);

        Ok(Self {
            pool,
            config,
            http,
            midtrans,
        })
    }

    #[cfg(test)]
    pub fn with_midtrans(mut self, midtrans: MidtransClient) -> Self {
        self.midtrans = midtrans;
        self
    }
}
