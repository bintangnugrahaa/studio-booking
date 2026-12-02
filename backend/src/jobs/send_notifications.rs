use std::sync::Arc;

use tokio::sync::Mutex;
use tokio_cron_scheduler::{Job, JobScheduler};

use crate::services;
use crate::state::AppState;

/// 6-field cron expression matching every minute (`sec min hour day month dow`).
pub const SEND_NOTIFICATIONS_CRON: &str = "0 * * * * *";

/// Register the `send_notifications` job that delivers due WhatsApp and email notifications.
pub async fn register(scheduler: &JobScheduler, state: AppState) -> anyhow::Result<()> {
    let run_guard = Arc::new(Mutex::new(()));

    let job = Job::new_async(SEND_NOTIFICATIONS_CRON, move |_uuid, _lock| {
        let state = state.clone();
        let run_guard = Arc::clone(&run_guard);
        Box::pin(async move {
            let Ok(_permit) = run_guard.try_lock() else {
                tracing::debug!(
                    "Skipping send_notifications tick because previous run is still active"
                );
                return;
            };

            match services::notification::process_due_notifications(
                &state.pool,
                &state.fonnte,
                &state.resend,
                &state.config.public_base_url,
            )
            .await
            {
                Ok(stats) if stats.picked == 0 => {}
                Ok(stats) => {
                    tracing::info!(
                        picked = stats.picked,
                        sent = stats.sent,
                        retried = stats.retried,
                        failed = stats.failed,
                        skipped = stats.skipped,
                        "Completed send_notifications batch"
                    );
                }
                Err(err) => {
                    tracing::error!(error = ?err, "Failed running send_notifications job");
                }
            }
        })
    })?;

    scheduler.add(job).await?;
    Ok(())
}
