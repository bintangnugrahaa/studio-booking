use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgPool};

use crate::models::TimeRange;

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
