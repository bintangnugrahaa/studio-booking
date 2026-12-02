use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::booking::BookingStatus;
use super::notification::{NotificationChannel, NotificationStatus, NotificationType};
use super::payment::PaymentStatus;

/// Booking list item returned by `GET /api/admin/bookings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminBookingListItem {
    pub id: Uuid,
    pub code: String,
    pub status: BookingStatus,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub start_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub total_amount: i32,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub created_at: DateTime<Utc>,
}

/// Paginated response payload for `GET /api/admin/bookings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminBookingListResponse {
    pub items: Vec<AdminBookingListItem>,
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
}

/// Full booking object returned in `GET /api/admin/bookings/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminBookingDetailItem {
    pub id: Uuid,
    pub code: String,
    pub status: BookingStatus,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub start_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
    pub total_amount: i32,
    pub customer_name: String,
    pub customer_phone: String,
    pub customer_email: String,
    pub notes: Option<String>,
    #[serde(with = "crate::util::time::wib_iso8601_opt")]
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancel_reason: Option<String>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub created_at: DateTime<Utc>,
}

/// Payment summary returned in `GET /api/admin/bookings/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminPaymentDetailItem {
    pub status: PaymentStatus,
    pub gross_amount: i32,
    pub midtrans_order_id: String,
    #[serde(with = "crate::util::time::wib_iso8601_opt")]
    pub paid_at: Option<DateTime<Utc>>,
}

/// Notification log item returned in `GET /api/admin/bookings/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminNotificationItem {
    pub channel: NotificationChannel,
    #[serde(rename = "type")]
    pub notification_type: NotificationType,
    pub status: NotificationStatus,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub scheduled_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601_opt")]
    pub sent_at: Option<DateTime<Utc>>,
    pub attempts: i16,
}

/// Full booking detail payload returned by `GET /api/admin/bookings/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdminBookingDetailResponse {
    pub booking: AdminBookingDetailItem,
    pub payment: Option<AdminPaymentDetailItem>,
    pub notifications: Vec<AdminNotificationItem>,
}

/// Incoming JSON payload for `POST /api/admin/bookings/{id}/cancel`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CancelBookingRequest {
    pub reason: Option<String>,
}

/// Minimal cancelled booking projection returned inside `CancelBookingResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CancelledBookingItem {
    pub id: Uuid,
    pub status: BookingStatus,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub cancelled_at: DateTime<Utc>,
}

/// Response payload for `POST /api/admin/bookings/{id}/cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CancelBookingResponse {
    pub booking: CancelledBookingItem,
}

/// Blocked slot record returned by `GET /api/admin/blocked-slots` and `POST /api/admin/blocked-slots`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockedSlotItem {
    pub id: Uuid,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub start_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub end_at: DateTime<Utc>,
    pub reason: Option<String>,
}

/// List response payload for `GET /api/admin/blocked-slots`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockedSlotListResponse {
    pub items: Vec<BlockedSlotItem>,
}

/// Incoming JSON payload for `POST /api/admin/blocked-slots`.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateBlockedSlotRequest {
    pub start_at: String,
    pub end_at: String,
    pub reason: Option<String>,
}
