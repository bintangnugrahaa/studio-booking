use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::booking::BookingStatus;

/// Delivery channel enum matching `notification_channel` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_channel", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum NotificationChannel {
    Whatsapp,
    Email,
}

impl NotificationChannel {
    /// Return the PostgreSQL enum string representation for this channel.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Whatsapp => "whatsapp",
            Self::Email => "email",
        }
    }
}

/// Notification template/category enum matching `notification_type` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_type")]
pub enum NotificationType {
    #[sqlx(rename = "booking_confirmed")]
    #[serde(rename = "booking_confirmed")]
    BookingConfirmed,
    #[sqlx(rename = "reminder_h1")]
    #[serde(rename = "reminder_h1")]
    ReminderH1,
    #[sqlx(rename = "reminder_2h")]
    #[serde(rename = "reminder_2h")]
    Reminder2h,
}

impl NotificationType {
    /// Return the PostgreSQL enum string representation for this notification type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BookingConfirmed => "booking_confirmed",
            Self::ReminderH1 => "reminder_h1",
            Self::Reminder2h => "reminder_2h",
        }
    }
}

/// Notification delivery status enum matching `notification_status` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum NotificationStatus {
    Pending,
    Sent,
    Failed,
}

/// Due notification joined with its booking context, locked for delivery processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationDueRow {
    pub id: Uuid,
    pub booking_id: Uuid,
    pub channel: NotificationChannel,
    pub notification_type: NotificationType,
    pub recipient: String,
    pub attempts: i16,
    pub booking_status: BookingStatus,
    pub booking_code: String,
    pub customer_name: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub duration_hours: i16,
}
