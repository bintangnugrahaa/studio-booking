use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payment lifecycle enum matching `payment_status` in `DATABASE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "payment_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Settlement,
    Expire,
    Cancel,
    Deny,
}

/// Database projection for reading a booking's latest payment row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentRecord {
    pub status: PaymentStatus,
    pub gross_amount: i32,
    pub qr_url: Option<String>,
    pub qr_string: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
}

/// Payment row fields locked with `FOR UPDATE` during Midtrans webhook processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentWebhookRow {
    pub id: Uuid,
    pub booking_id: Uuid,
    pub midtrans_order_id: String,
    pub gross_amount: i32,
    pub status: PaymentStatus,
}

/// Core fields expected from Midtrans Core API HTTP notification JSON.
#[derive(Debug, Clone, Deserialize)]
pub struct MidtransNotificationPayload {
    pub order_id: String,
    pub status_code: String,
    pub gross_amount: String,
    pub transaction_status: String,
    pub transaction_id: Option<String>,
    pub signature_key: Option<String>,
}

/// Standard acknowledgment returned for `POST /api/payments/midtrans/notification`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WebhookAckResponse {
    pub status: &'static str,
}

/// Public payment payload returned in `POST /api/bookings` and `GET /api/bookings/{code}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublicPaymentResponse {
    pub status: PaymentStatus,
    pub gross_amount: i32,
    pub qr_url: Option<String>,
    pub qr_string: Option<String>,
    #[serde(with = "crate::util::time::wib_iso8601")]
    pub expires_at: DateTime<Utc>,
    #[serde(with = "crate::util::time::wib_iso8601_opt")]
    pub paid_at: Option<DateTime<Utc>>,
}

impl From<PaymentRecord> for PublicPaymentResponse {
    fn from(record: PaymentRecord) -> Self {
        // API.md: `qr_url` and `qr_string` are only returned while status is `pending`.
        let (qr_url, qr_string) = if record.status == PaymentStatus::Pending {
            (record.qr_url, record.qr_string)
        } else {
            (None, None)
        };

        Self {
            status: record.status,
            gross_amount: record.gross_amount,
            qr_url,
            qr_string,
            expires_at: record.expires_at,
            paid_at: record.paid_at,
        }
    }
}
