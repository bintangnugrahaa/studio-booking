use chrono::{DateTime, Utc};
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{
    AdminNotificationItem, BookingStatus, NotificationChannel, NotificationDueRow,
    NotificationStatus, NotificationType,
};

/// Row parameters for inserting a scheduled notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNotificationItem {
    pub booking_id: Uuid,
    pub channel: NotificationChannel,
    pub notification_type: NotificationType,
    pub recipient: String,
    pub scheduled_at: DateTime<Utc>,
}

/// Insert scheduled notifications idempotently (`ON CONFLICT (booking_id, channel, type) DO NOTHING`).
pub async fn insert_notifications_idempotent<'e, E: PgExecutor<'e>>(
    executor: E,
    items: &[NewNotificationItem],
) -> Result<u64, sqlx::Error> {
    if items.is_empty() {
        return Ok(0);
    }

    let mut booking_ids = Vec::with_capacity(items.len());
    let mut channels = Vec::with_capacity(items.len());
    let mut types = Vec::with_capacity(items.len());
    let mut recipients = Vec::with_capacity(items.len());
    let mut scheduled_ats = Vec::with_capacity(items.len());

    for item in items {
        booking_ids.push(item.booking_id);
        channels.push(item.channel.as_str().to_string());
        types.push(item.notification_type.as_str().to_string());
        recipients.push(item.recipient.clone());
        scheduled_ats.push(item.scheduled_at);
    }

    let result = sqlx::query!(
        r#"
        INSERT INTO notifications (booking_id, channel, type, recipient, scheduled_at)
        SELECT
            u.booking_id,
            u.channel::notification_channel,
            u.notification_type::notification_type,
            u.recipient,
            u.scheduled_at
        FROM UNNEST(
            $1::uuid[],
            $2::text[],
            $3::text[],
            $4::text[],
            $5::timestamptz[]
        ) AS u(booking_id, channel, notification_type, recipient, scheduled_at)
        ON CONFLICT (booking_id, channel, type) DO NOTHING
        "#,
        &booking_ids,
        &channels,
        &types,
        &recipients,
        &scheduled_ats,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Lock and fetch up to 20 due `pending` notifications (`FOR UPDATE OF n SKIP LOCKED`).
pub async fn fetch_due_for_update<'e, E: PgExecutor<'e>>(
    executor: E,
) -> Result<Vec<NotificationDueRow>, sqlx::Error> {
    sqlx::query_as!(
        NotificationDueRow,
        r#"
        SELECT
            n.id,
            n.booking_id,
            n.channel AS "channel: NotificationChannel",
            n.type AS "notification_type: NotificationType",
            n.recipient,
            n.attempts,
            b.status AS "booking_status: BookingStatus",
            b.code AS booking_code,
            b.customer_name,
            b.start_at,
            b.end_at,
            b.duration_hours
        FROM notifications n
        INNER JOIN bookings b ON b.id = n.booking_id
        WHERE n.status = 'pending'
          AND n.scheduled_at <= now()
          AND n.attempts < 3
        ORDER BY n.scheduled_at ASC
        LIMIT 20
        FOR UPDATE OF n SKIP LOCKED
        "#,
    )
    .fetch_all(executor)
    .await
}

/// Mark a notification as `sent`, incrementing `attempts` and recording `sent_at`.
pub async fn mark_sent<'e, E: PgExecutor<'e>>(
    executor: E,
    notification_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE notifications
        SET
            status = 'sent',
            attempts = attempts + 1,
            last_error = NULL,
            sent_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
        notification_id,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Record a failed send attempt, either rescheduling (`pending`) or marking `failed` after max attempts.
pub async fn mark_retry_or_failed<'e, E: PgExecutor<'e>>(
    executor: E,
    notification_id: Uuid,
    next_status: NotificationStatus,
    next_attempts: i16,
    next_scheduled_at: DateTime<Utc>,
    last_error: &str,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE notifications
        SET
            status = $2,
            attempts = $3,
            scheduled_at = $4,
            last_error = $5,
            updated_at = now()
        WHERE id = $1
        "#,
        notification_id,
        next_status as NotificationStatus,
        next_attempts,
        next_scheduled_at,
        last_error,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// Mark a notification as `failed` without incrementing `attempts` when skipped (e.g. booking no longer confirmed).
pub async fn mark_skipped_failed<'e, E: PgExecutor<'e>>(
    executor: E,
    notification_id: Uuid,
    reason: &str,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE notifications
        SET
            status = 'failed',
            last_error = $2,
            updated_at = now()
        WHERE id = $1
        "#,
        notification_id,
        reason,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}

/// List notifications for a booking ordered chronologically for admin inspection.
pub async fn list_by_booking_id<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
) -> Result<Vec<AdminNotificationItem>, sqlx::Error> {
    sqlx::query_as!(
        AdminNotificationItem,
        r#"
        SELECT
            channel AS "channel: NotificationChannel",
            type AS "notification_type: NotificationType",
            status AS "status: NotificationStatus",
            scheduled_at,
            sent_at,
            attempts
        FROM notifications
        WHERE booking_id = $1
        ORDER BY scheduled_at ASC, created_at ASC, channel ASC
        "#,
        booking_id,
    )
    .fetch_all(executor)
    .await
}

/// Cancel all remaining `pending` notifications for a booking (used when admin cancels a booking).
pub async fn cancel_pending_for_booking<'e, E: PgExecutor<'e>>(
    executor: E,
    booking_id: Uuid,
    reason: &str,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        UPDATE notifications
        SET
            status = 'failed',
            last_error = $2,
            updated_at = now()
        WHERE booking_id = $1
          AND status = 'pending'
        "#,
        booking_id,
        reason,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}
