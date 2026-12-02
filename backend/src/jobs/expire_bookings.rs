use sqlx::PgPool;
use tokio_cron_scheduler::{Job, JobScheduler};

use crate::services;

/// 6-field cron expression matching every minute (`sec min hour day month dow`).
pub const EXPIRE_BOOKINGS_CRON: &str = "0 * * * * *";

/// Register the `expire_bookings` job that transitions overdue `pending_payment` bookings to `expired`.
pub async fn register(scheduler: &JobScheduler, pool: PgPool) -> anyhow::Result<()> {
    let job = Job::new_async(EXPIRE_BOOKINGS_CRON, move |_uuid, _lock| {
        let pool = pool.clone();
        Box::pin(async move {
            match services::booking::expire_overdue_bookings(&pool).await {
                Ok(0) => {}
                Ok(expired_count) => {
                    tracing::info!(expired_count, "Expired overdue pending_payment bookings");
                }
                Err(err) => {
                    tracing::error!(error = ?err, "Failed running expire_bookings job");
                }
            }
        })
    })?;

    scheduler.add(job).await?;
    Ok(())
}
