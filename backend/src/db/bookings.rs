use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::{
    AdminBookingDetailItem, AdminBookingListItem, BookingStateRow, BookingStatus,
    CancelledBookingItem, PublicBookingRecord, TimeRange,
};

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
    booking_id: Uuid,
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

/// Lock and fetch the booking row associated with a `midtrans_order_id`.
///
/// Acquiring the booking lock before the payment lock keeps lock order identical to
/// `expire_overdue_bookings` and prevents deadlocks.
pub async fn find_state_by_order_id_for_update<'e, E: PgExecutor<'e>>(
    executor: E,
    midtrans_order_id: &str,
) -> Result<Option<BookingStateRow>, sqlx::Error> {
    sqlx::query_as!(
        BookingStateRow,
        r#"
        SELECT
            b.id,
            b.code,
            b.status AS "status: BookingStatus",
            b.start_at,
            b.customer_phone,
            b.customer_email
        FROM bookings b
        INNER JOIN payments p ON p.booking_id = b.id
        WHERE p.midtrans_order_id = $1
        FOR UPDATE OF b
        "#,
        midtrans_order_id,
    )
    .fetch_optional(executor)
    .await
}

/// Transition a `pending_payment` booking to `confirmed`.
pub async fn mark_confirmed<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE bookings
        SET
            status = 'confirmed',
            updated_at = now()
        WHERE id = $1
          AND status = 'pending_payment'
        "#,
        booking_id,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Transition a `pending_payment` booking to `expired`.
pub async fn mark_expired<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE bookings
        SET
            status = 'expired',
            updated_at = now()
        WHERE id = $1
          AND status = 'pending_payment'
        "#,
        booking_id,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Expire all overdue `pending_payment` bookings (`expires_at < now()`), returning their IDs.
pub async fn expire_overdue_bookings<'e, E: PgExecutor<'e>>(
    executor: E,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        UPDATE bookings
        SET
            status = 'expired',
            updated_at = now()
        WHERE id IN (
            SELECT id
            FROM bookings
            WHERE status = 'pending_payment'
              AND expires_at < now()
            FOR UPDATE SKIP LOCKED
        )
        RETURNING id
        "#,
    )
    .fetch_all(executor)
    .await
}

/// Check whether any active (`pending_payment` or `confirmed`) booking overlaps `[start_at, end_at)`.
pub async fn has_active_overlap<'e, E: PgExecutor<'e>>(
    executor: E,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM bookings
            WHERE status IN ('pending_payment', 'confirmed')
              AND tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
        ) AS "occupied!"
        "#,
        start_at,
        end_at,
    )
    .fetch_one(executor)
    .await
}

/// Count bookings matching optional WIB day bounds and status filter for admin pagination.
pub async fn count_admin_bookings<'e, E: PgExecutor<'e>>(
    executor: E,
    day_start: Option<DateTime<Utc>>,
    day_end: Option<DateTime<Utc>>,
    status: Option<BookingStatus>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "total!"
        FROM bookings
        WHERE ($1::timestamptz IS NULL OR start_at >= $1)
          AND ($2::timestamptz IS NULL OR start_at < $2)
          AND ($3::booking_status IS NULL OR status = $3)
        "#,
        day_start,
        day_end,
        status as Option<BookingStatus>,
    )
    .fetch_one(executor)
    .await
}

/// List bookings matching optional WIB day bounds and status filter, ordered by `start_at DESC`.
pub async fn list_admin_bookings<'e, E: PgExecutor<'e>>(
    executor: E,
    day_start: Option<DateTime<Utc>>,
    day_end: Option<DateTime<Utc>>,
    status: Option<BookingStatus>,
    limit: i64,
    offset: i64,
) -> Result<Vec<AdminBookingListItem>, sqlx::Error> {
    sqlx::query_as!(
        AdminBookingListItem,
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
            customer_phone,
            customer_email,
            created_at
        FROM bookings
        WHERE ($1::timestamptz IS NULL OR start_at >= $1)
          AND ($2::timestamptz IS NULL OR start_at < $2)
          AND ($3::booking_status IS NULL OR status = $3)
        ORDER BY start_at DESC, created_at DESC
        LIMIT $4 OFFSET $5
        "#,
        day_start,
        day_end,
        status as Option<BookingStatus>,
        limit,
        offset,
    )
    .fetch_all(executor)
    .await
}

/// Fetch full booking fields by primary key ID for the admin detail view.
pub async fn find_admin_detail_by_id<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<Option<AdminBookingDetailItem>, sqlx::Error> {
    sqlx::query_as!(
        AdminBookingDetailItem,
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
            customer_phone,
            customer_email,
            notes,
            cancelled_at,
            cancel_reason,
            created_at
        FROM bookings
        WHERE id = $1
        "#,
        booking_id,
    )
    .fetch_optional(executor)
    .await
}

/// Lock a booking row by ID and return its current status (`FOR UPDATE`).
pub async fn find_status_for_update<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<Option<BookingStatus>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT status AS "status: BookingStatus"
        FROM bookings
        WHERE id = $1
        FOR UPDATE
        "#,
        booking_id,
    )
    .fetch_optional(executor)
    .await
}

/// Cancel a `pending_payment` or `confirmed` booking as admin and return the updated summary.
pub async fn cancel_booking_by_admin<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
    reason: Option<&str>,
) -> Result<CancelledBookingItem, sqlx::Error> {
    sqlx::query_as!(
        CancelledBookingItem,
        r#"
        UPDATE bookings
        SET
            status = 'cancelled',
            cancelled_at = now(),
            cancel_reason = $2,
            updated_at = now()
        WHERE id = $1
        RETURNING
            id,
            status AS "status: BookingStatus",
            cancelled_at AS "cancelled_at!"
        "#,
        booking_id,
        reason,
    )
    .fetch_one(executor)
    .await
}
