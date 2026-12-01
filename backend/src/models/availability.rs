use chrono::{DateTime, Utc};
use serde::Serialize;

/// Half-open `[start_at, end_at)` UTC interval occupied by a booking or blocked slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
}

/// Hourly slot item returned by `GET /api/availability`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvailabilitySlot {
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub start_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub end_at: DateTime<Utc>,
    pub available: bool,
}

/// Response payload for `GET /api/availability`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvailabilityResponse {
    pub date: String,
    pub slots: Vec<AvailabilitySlot>,
}
