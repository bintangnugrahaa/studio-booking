use chrono::{DateTime, Utc};
use sqlx::PgPool;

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
