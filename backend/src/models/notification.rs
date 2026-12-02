use serde::{Deserialize, Serialize};

/// Delivery channel enum matching `notification_channel` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_channel", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)] // Consumed across notification scheduling and delivery tasks (T4-03, T4-04).
pub enum NotificationChannel {
    Whatsapp,
    Email,
}

/// Notification template/category enum matching `notification_type` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_type")]
#[allow(dead_code)] // Consumed across notification scheduling and delivery tasks (T4-03, T4-04).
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

/// Notification delivery status enum matching `notification_status` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "notification_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)] // Consumed across notification scheduling and delivery tasks (T4-03, T4-04).
pub enum NotificationStatus {
    Pending,
    Sent,
    Failed,
}
