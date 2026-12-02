pub mod expire_bookings;

use sqlx::PgPool;
use tokio_cron_scheduler::JobScheduler;

/// Build the background job scheduler with all recurring tasks registered.
pub async fn build_scheduler(pool: PgPool) -> anyhow::Result<JobScheduler> {
    let scheduler = JobScheduler::new().await?;
    expire_bookings::register(&scheduler, pool).await?;
    Ok(scheduler)
}

/// Start the background job scheduler and return its handle so the caller keeps it alive.
pub async fn start_scheduler(pool: PgPool) -> anyhow::Result<JobScheduler> {
    let scheduler = build_scheduler(pool).await?;
    scheduler.start().await?;
    tracing::info!("Background job scheduler started");
    Ok(scheduler)
}

#[cfg(test)]
mod tests {
    use sqlx::postgres::PgPoolOptions;

    use super::*;

    #[tokio::test]
    async fn scheduler_registers_and_starts_expire_bookings_job() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://studio:studio@localhost:5432/studio_booking")
            .expect("lazy pool should construct");

        let mut scheduler = start_scheduler(pool)
            .await
            .expect("scheduler with expire_bookings job should start");
        scheduler
            .shutdown()
            .await
            .expect("scheduler should shut down cleanly");
    }
}
