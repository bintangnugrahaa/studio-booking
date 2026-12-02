use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::{BlockedSlotItem, TimeRange};

/// Fetch admin-blocked intervals overlapping `[range_start, range_end)`.
pub async fn list_ranges(
    pool: &PgPool,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
) -> Result<Vec<TimeRange>, sqlx::Error> {
    sqlx::query_as!(
        TimeRange,
        r#"
        SELECT start_at, end_at
        FROM blocked_slots
        WHERE tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
        ORDER BY start_at
        "#,
        range_start,
        range_end,
    )
    .fetch_all(pool)
    .await
}

/// List blocked slot records overlapping `[range_start, range_end)` for admin management.
pub async fn list_blocked_slots<'e, E: PgExecutor<'e>>(
    executor: E,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
) -> Result<Vec<BlockedSlotItem>, sqlx::Error> {
    sqlx::query_as!(
        BlockedSlotItem,
        r#"
        SELECT id, start_at, end_at, reason
        FROM blocked_slots
        WHERE tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
        ORDER BY start_at ASC
        "#,
        range_start,
        range_end,
    )
    .fetch_all(executor)
    .await
}

/// Check whether any admin-blocked interval overlaps `[start_at, end_at)`.
pub async fn has_overlap<'e, E: PgExecutor<'e>>(
    executor: E,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM blocked_slots
            WHERE tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
        ) AS "blocked!"
        "#,
        start_at,
        end_at,
    )
    .fetch_one(executor)
    .await
}

/// Insert a new blocked slot row and return the persisted projection.
pub async fn insert_blocked_slot<'e, E: PgExecutor<'e>>(
    executor: E,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    reason: Option<&str>,
) -> Result<BlockedSlotItem, sqlx::Error> {
    sqlx::query_as!(
        BlockedSlotItem,
        r#"
        INSERT INTO blocked_slots (start_at, end_at, reason)
        VALUES ($1, $2, $3)
        RETURNING id, start_at, end_at, reason
        "#,
        start_at,
        end_at,
        reason,
    )
    .fetch_one(executor)
    .await
}

/// Delete a blocked slot row by ID, returning the number of affected rows (`0` or `1`).
pub async fn delete_blocked_slot<'e, E: PgExecutor<'e>>(
    executor: E,
    id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"
        DELETE FROM blocked_slots
        WHERE id = $1
        "#,
        id,
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected())
}
