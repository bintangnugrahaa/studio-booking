use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{AdminPaymentDetailItem, PaymentRecord, PaymentStatus, PaymentWebhookRow};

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

/// Fetch the latest payment summary for the admin booking detail endpoint.
pub async fn find_admin_detail_by_booking_id<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<Option<AdminPaymentDetailItem>, sqlx::Error> {
    sqlx::query_as!(
        AdminPaymentDetailItem,
        r#"
        SELECT
            status AS "status: PaymentStatus",
            gross_amount,
            midtrans_order_id,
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

/// Lock and fetch a payment row by its unique `midtrans_order_id`.
pub async fn find_by_order_id_for_update<'e, E: PgExecutor<'e>>(
    executor: E,
    midtrans_order_id: &str,
) -> Result<Option<PaymentWebhookRow>, sqlx::Error> {
    sqlx::query_as!(
        PaymentWebhookRow,
        r#"
        SELECT
            id,
            booking_id,
            midtrans_order_id,
            gross_amount,
            status AS "status: PaymentStatus"
        FROM payments
        WHERE midtrans_order_id = $1
        FOR UPDATE
        "#,
        midtrans_order_id,
    )
    .fetch_optional(executor)
    .await
}

/// Update a `pending` payment row from a verified Midtrans webhook notification.
pub async fn update_from_webhook<'e, E: PgExecutor<'e>>(
    executor: E,
    payment_id: Uuid,
    new_status: PaymentStatus,
    transaction_id: Option<&str>,
    raw_notification: &Value,
    set_paid_at: bool,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE payments
        SET
            status = $2,
            midtrans_transaction_id = COALESCE($3, midtrans_transaction_id),
            paid_at = CASE WHEN $5 THEN COALESCE(paid_at, now()) ELSE paid_at END,
            raw_notification = $4,
            updated_at = now()
        WHERE id = $1
          AND status = 'pending'
        "#,
        payment_id,
        new_status as PaymentStatus,
        transaction_id,
        raw_notification,
        set_paid_at,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Mark `pending` payments belonging to expired bookings as `expire`.
pub async fn expire_for_bookings<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_ids: &[Uuid],
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE payments
        SET
            status = 'expire',
            updated_at = now()
        WHERE booking_id = ANY($1)
          AND status = 'pending'
        "#,
        booking_ids,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}
