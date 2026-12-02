pub mod expire_bookings;
pub mod send_notifications;

use tokio_cron_scheduler::JobScheduler;

use crate::state::AppState;

/// Build the background job scheduler with all recurring tasks registered.
pub async fn build_scheduler(state: AppState) -> anyhow::Result<JobScheduler> {
    let scheduler = JobScheduler::new().await?;
    expire_bookings::register(&scheduler, state.pool.clone()).await?;
    send_notifications::register(&scheduler, state).await?;
    Ok(scheduler)
}

/// Start the background job scheduler and return its handle so the caller keeps it alive.
pub async fn start_scheduler(state: AppState) -> anyhow::Result<JobScheduler> {
    let scheduler = build_scheduler(state).await?;
    scheduler.start().await?;
    tracing::info!("Background job scheduler started");
    Ok(scheduler)
}

#[cfg(test)]
mod tests {
    use sqlx::postgres::PgPoolOptions;

    use super::*;
    use crate::config::Config;

    #[tokio::test]
    async fn scheduler_registers_and_starts_background_jobs() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://studio:studio@localhost:5432/studio_booking")
            .expect("lazy pool should construct");
        let config = Config {
            app_env: "test".to_string(),
            backend_port: 8080,
            frontend_origin: "http://localhost:5173".to_string(),
            public_base_url: "http://localhost:5173".to_string(),
            admin_token: "test-admin-token".to_string(),
            database_url: "postgres://studio:studio@localhost:5432/studio_booking".to_string(),
            midtrans_server_key: "test-midtrans-key".to_string(),
            midtrans_signature_key: None,
            midtrans_is_production: false,
            fonnte_token: "test-fonnte-token".to_string(),
            resend_api_key: "test-resend-key".to_string(),
            email_from: "Studio <no-reply@example.com>".to_string(),
        };
        let state = AppState::new(pool, config).expect("state should construct");

        let mut scheduler = start_scheduler(state)
            .await
            .expect("scheduler with background jobs should start");
        scheduler
            .shutdown()
            .await
            .expect("scheduler should shut down cleanly");
    }
}
