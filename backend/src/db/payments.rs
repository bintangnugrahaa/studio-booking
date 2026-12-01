use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{PaymentRecord, PaymentStatus};

/// Fetch the latest payment record for a booking, if any exists.
pub async fn find_latest_by_booking_id<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<Option<PaymentRecord>, sqlx::Error> {
    sqlx::query_as!(
        PaymentRecord,
        r#"
        SELECT
            status AS "status: PaymentStatus",
            gross_amount,
            qr_url,
            qr_string,
            expires_at,
            paid_at
        FROM payments
        WHERE booking_id = $1
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        booking_id,
    )
    .fetch_optional(executor)
    .await
}
