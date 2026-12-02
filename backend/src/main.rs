mod config;
mod db;
mod error;
mod integrations;
mod jobs;
mod middleware;
mod models;
mod routes;
mod services;
mod state;
mod util;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env if present; ignore missing file so production/Docker env vars work directly.
    if let Err(err) = dotenvy::dotenv()
        && !err.not_found()
    {
        return Err(err).context("Failed to read .env file");
    }

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = match Config::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            tracing::error!(error = %err, "Invalid or missing configuration");
            return Err(err);
        }
    };

    tracing::info!(
        app_env = %config.app_env,
        port = config.backend_port,
        "Connecting to PostgreSQL"
    );

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await
        .context("Failed to connect to PostgreSQL")?;

    tracing::info!("Running database migrations");
    sqlx::migrate!()
        .run(&pool)
        .await
        .context("Failed to run database migrations")?;

    let port = config.backend_port;
    let state = AppState::new(pool, config)?;
    let mut scheduler = jobs::start_scheduler(state.clone())
        .await
        .context("Failed to start background job scheduler")?;
    let app = routes::router(state)?;

    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("Failed to bind TCP listener on port {port}"))?;

    tracing::info!("Backend listening on http://0.0.0.0:{port}");
    let serve_result = axum::serve(listener, app)
        .await
        .context("HTTP server terminated with error");

    if let Err(err) = scheduler.shutdown().await {
        tracing::warn!(error = ?err, "Failed to shut down background job scheduler cleanly");
    }

    serve_result?;

    Ok(())
}
