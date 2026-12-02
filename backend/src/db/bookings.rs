use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::models::{BookingStatus, PublicBookingRecord, TimeRange};

/// Global transaction-scoped advisory lock key for serializing studio slot bookings & blocks.
const STUDIO_SLOT_LOCK_KEY: i64 = 0x5354_5544_494F_0001;

/// Parameters required to insert a new `pending_payment` booking row.
pub struct NewBookingParams<'a> {
    pub code: &'a str,
    pub customer_name: &'a str,
    pub customer_phone: &'a str,
    pub customer_email: &'a str,
    pub notes: Option<&'a str>,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub total_amount: i32,
    pub payment_expiry_minutes: i16,
}

/// Acquire the transaction-scoped advisory lock protecting studio slot checks and inserts.
pub async fn acquire_slot_lock(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query!("SELECT pg_advisory_xact_lock($1)", STUDIO_SLOT_LOCK_KEY)
        .execute(conn)
        .await?;
    Ok(())
}

/// Fetch active (`pending_payment` and `confirmed`) booking intervals overlapping `[range_start, range_end)`.
pub async fn list_active_ranges(
    pool: &PgPool,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
) -> Result<Vec<TimeRange>, sqlx::Error> {
    sqlx::query_as!(
        TimeRange,
        r#"
        SELECT start_at, end_at
        FROM bookings
        WHERE status IN ('pending_payment', 'confirmed')
          AND tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
        ORDER BY start_at
        "#,
        range_start,
        range_end,
    )
    .fetch_all(pool)
    .await
}

/// Insert a new `pending_payment` booking row with `expires_at = now() + payment_expiry_minutes`.
pub async fn insert_pending_booking<'e, E: PgExecutor<'e>>(
    executor: E,
    params: NewBookingParams<'_>,
) -> Result<PublicBookingRecord, sqlx::Error> {
    let expiry_minutes = i32::from(params.payment_expiry_minutes);

    sqlx::query_as!(
        PublicBookingRecord,
        r#"
        INSERT INTO bookings (
            code,
            customer_name,
            customer_phone,
            customer_email,
            notes,
            start_at,
            end_at,
            duration_hours,
            total_amount,
            status,
            expires_at
        )
        VALUES (
            $1,
            $2,
            $3,
            $4,
            $5,
            $6,
            $7,
            $8,
            $9,
            'pending_payment',
            now() + make_interval(mins => $10)
        )
        RETURNING
            id,
            code,
            status AS "status: BookingStatus",
            start_at,
            end_at,
            duration_hours,
            total_amount,
            customer_name,
            expires_at
        "#,
        params.code,
        params.customer_name,
        params.customer_phone,
        params.customer_email,
        params.notes,
        params.start_at,
        params.end_at,
        params.duration_hours,
        params.total_amount,
        expiry_minutes,
    )
    .fetch_one(executor)
    .await
}

/// Fetch public-safe booking fields by unique booking reference code.
pub async fn find_public_by_code<'e, E: PgExecutor<'e>>(
    executor: E,
    code: &str,
) -> Result<Option<PublicBookingRecord>, sqlx::Error> {
    sqlx::query_as!(
        PublicBookingRecord,
        r#"
        SELECT
            id,
            code,
            status AS "status: BookingStatus",
            start_at,
            end_at,
            duration_hours,
            total_amount,
            customer_name,
            expires_at
        FROM bookings
        WHERE code = $1
        "#,
        code,
    )
    .fetch_optional(executor)
    .await
}

/// Cancel a `pending_payment` booking internally (e.g. when payment provider charge fails).
pub async fn cancel_booking_by_system<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: uuid::Uuid,
    reason: &str,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE bookings
        SET
            status = 'cancelled',
            cancelled_at = now(),
            cancel_reason = $2,
            updated_at = now()
        WHERE id = $1
          AND status = 'pending_payment'
        "#,
        booking_id,
        reason,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}
