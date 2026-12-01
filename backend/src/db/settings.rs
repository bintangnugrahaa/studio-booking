use sqlx::PgExecutor;

use crate::models::StudioSettings;

/// Fetch the singleton studio configuration row (`id = 1`).
pub async fn get_studio_settings<'e, E: PgExecutor<'e>>(
    executor: E,
) -> Result<StudioSettings, sqlx::Error> {
    sqlx::query_as!(
        StudioSettings,
        r#"
        SELECT
            name,
            open_hour,
            close_hour,
            price_per_hour,
            max_hours_per_booking,
            max_days_ahead,
            min_lead_minutes,
            payment_expiry_minutes
        FROM studio_settings
        WHERE id = 1
        "#
    )
    .fetch_one(executor)
    .await
}
