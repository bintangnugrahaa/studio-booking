use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::payment::PublicPaymentResponse;

/// Booking lifecycle enum matching `booking_status` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "booking_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum BookingStatus {
    PendingPayment,
    Confirmed,
    Expired,
    Cancelled,
}

impl BookingStatus {
    /// Parse a canonical `booking_status` query parameter value.
    pub fn from_str_strict(raw: &str) -> Option<Self> {
        match raw {
            "pending_payment" => Some(Self::PendingPayment),
            "confirmed" => Some(Self::Confirmed),
            "expired" => Some(Self::Expired),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// Incoming JSON payload for `POST /api/bookings`.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateBookingRequest {
    pub start_at: String,
    pub duration_hours: i16,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub notes: Option<String>,
}

/// Sanitized and format-validated booking input prior to business-rule checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBookingInput {
    pub start_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub notes: Option<String>,
}

/// Public-safe database projection of a booking row (`id` stays internal for payment lookup).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicBookingRecord {
    pub id: Uuid,
    pub code: String,
    pub status: BookingStatus,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub total_amount: i32,
    pub customer_name: String,
    pub expires_at: DateTime<Utc>,
}

/// Minimal booking details locked during webhook processing and notification scheduling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingStateRow {
    pub id: Uuid,
    pub code: String,
    pub status: BookingStatus,
    pub start_at: DateTime<Utc>,
    pub customer_phone: String,
    pub customer_email: String,
}

/// Public booking payload matching `API.md` (excludes phone, email, notes, and internal ID).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublicBookingItem {
    pub code: String,
    pub status: BookingStatus,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub start_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub total_amount: i32,
    pub customer_name: String,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub expires_at: DateTime<Utc>,
}

impl From<PublicBookingRecord> for PublicBookingItem {
    fn from(record: PublicBookingRecord) -> Self {
        Self {
            code: record.code,
            status: record.status,
            start_at: record.start_at,
            end_at: record.end_at,
            duration_hours: record.duration_hours,
            total_amount: record.total_amount,
            customer_name: record.customer_name,
            expires_at: record.expires_at,
        }
    }
}

/// Combined response payload for `POST /api/bookings` (`201`) and `GET /api/bookings/{code}` (`200`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublicBookingResponse {
    pub booking: PublicBookingItem,
    pub payment: Option<PublicPaymentResponse>,
}
