use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{PaymentRecord, PaymentStatus};

/// Parameters required to insert a new `pending` payment row after Midtrans charge succeeds.
pub struct NewPaymentParams<'a> {
    pub booking_id: Uuid,
    pub midtrans_order_id: &'a str,
    pub midtrans_transaction_id: &'a str,
    pub gross_amount: i32,
    pub qr_string: Option<&'a str>,
    pub qr_url: Option<&'a str>,
    pub expires_at: DateTime<Utc>,
}

/// Insert a new `pending` payment row and return the persisted projection.
pub async fn insert_pending_payment<'e, E: PgExecutor<'e>>(
    executor: E,
    params: NewPaymentParams<'_>,
) -> Result<PaymentRecord, sqlx::Error> {
    sqlx::query_as!(
        PaymentRecord,
        r#"
        INSERT INTO payments (
            booking_id,
            midtrans_order_id,
            midtrans_transaction_id,
            gross_amount,
            status,
            qr_string,
            qr_url,
            expires_at
        )
        VALUES ($1, $2, $3, $4, 'pending', $5, $6, $7)
        RETURNING
            status AS "status: PaymentStatus",
            gross_amount,
            qr_url,
            qr_string,
            expires_at,
            paid_at
        "#,
        params.booking_id,
        params.midtrans_order_id,
        params.midtrans_transaction_id,
        params.gross_amount,
        params.qr_string,
        params.qr_url,
        params.expires_at,
    )
    .fetch_one(executor)
    .await
}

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
