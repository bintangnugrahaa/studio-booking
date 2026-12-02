use std::collections::BTreeMap;

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::db;
use crate::error::AppError;
use crate::integrations::midtrans;
use crate::models::{
    BookingStatus, MidtransNotificationPayload, PaymentStatus, WebhookAckResponse,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WebhookTransition {
    Settlement,
    Pending,
    Expire,
    Cancel,
    Deny,
}

fn parse_transition(transaction_status: &str) -> Option<WebhookTransition> {
    match transaction_status {
        "settlement" => Some(WebhookTransition::Settlement),
        "pending" => Some(WebhookTransition::Pending),
        "expire" => Some(WebhookTransition::Expire),
        "cancel" => Some(WebhookTransition::Cancel),
        "deny" => Some(WebhookTransition::Deny),
        _ => None,
    }
}

fn parse_midtrans_gross_amount(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    match trimmed.split_once('.') {
        Some((whole, frac)) => {
            if whole.is_empty() || frac.is_empty() || !frac.bytes().all(|b| b == b'0') {
                return None;
            }
            whole.parse::<i32>().ok()
        }
        None => trimmed.parse::<i32>().ok(),
    }
}

fn validate_notification_fields(payload: &MidtransNotificationPayload) -> Result<(), AppError> {
    let mut fields: BTreeMap<&'static str, &'static str> = BTreeMap::new();

    if payload.order_id.trim().is_empty() {
        fields.insert("order_id", "order_id wajib diisi.");
    }
    if payload.status_code.trim().is_empty() {
        fields.insert("status_code", "status_code wajib diisi.");
    }
    if payload.gross_amount.trim().is_empty() {
        fields.insert("gross_amount", "gross_amount wajib diisi.");
    }
    if payload.transaction_status.trim().is_empty() {
        fields.insert("transaction_status", "transaction_status wajib diisi.");
    }

    if !fields.is_empty() {
        return Err(AppError::Validation {
            message: "Payload notifikasi Midtrans tidak valid.".to_string(),
            details: Some(json!({ "fields": fields })),
        });
    }

    Ok(())
}

// TODO(T4-03): Create `booking_confirmed`, `reminder_h1`, and `reminder_2h` rows in `notifications`.
fn schedule_booking_notifications_placeholder(_booking_id: Uuid) {}

/// Verify signature and idempotently apply a Midtrans HTTP notification inside a locked transaction.
pub async fn handle_midtrans_notification(
    pool: &PgPool,
    server_key: &str,
    raw_payload: Value,
) -> Result<WebhookAckResponse, AppError> {
    let payload: MidtransNotificationPayload = serde_json::from_value(raw_payload.clone())
        .map_err(|_| AppError::Validation {
            message: "Payload notifikasi Midtrans tidak valid.".to_string(),
            details: None,
        })?;
    validate_notification_fields(&payload)?;

    let signature_key = payload.signature_key.as_deref().unwrap_or("");
    if !midtrans::verify_webhook_signature(
        &payload.order_id,
        &payload.status_code,
        &payload.gross_amount,
        signature_key,
        server_key,
    ) {
        tracing::warn!(
            order_id = %payload.order_id,
            "Rejected Midtrans webhook with invalid signature"
        );
        return Err(AppError::Unauthorized(
            "Signature webhook tidak valid.".to_string(),
        ));
    }

    let Some(transition) = parse_transition(payload.transaction_status.trim()) else {
        tracing::warn!(
            order_id = %payload.order_id,
            transaction_status = %payload.transaction_status,
            "Ignoring Midtrans webhook with unhandled transaction_status"
        );
        return Ok(WebhookAckResponse { status: "ok" });
    };

    let mut tx = pool.begin().await?;

    // Lock booking first, then payment (matches `expire_overdue_bookings` lock order).
    let Some(booking) =
        db::bookings::find_state_by_order_id_for_update(&mut *tx, &payload.order_id).await?
    else {
        tracing::warn!(
            order_id = %payload.order_id,
            transaction_status = %payload.transaction_status,
            "Received Midtrans webhook for unknown order_id"
        );
        tx.commit().await?;
        return Ok(WebhookAckResponse { status: "ok" });
    };

    let Some(payment) =
        db::payments::find_by_order_id_for_update(&mut *tx, &payload.order_id).await?
    else {
        tracing::warn!(
            order_id = %payload.order_id,
            transaction_status = %payload.transaction_status,
            "Received Midtrans webhook for missing payment row"
        );
        tx.commit().await?;
        return Ok(WebhookAckResponse { status: "ok" });
    };

    if payment.status != PaymentStatus::Pending || booking.status != BookingStatus::PendingPayment {
        if transition == WebhookTransition::Settlement && booking.status != BookingStatus::Confirmed
        {
            tracing::warn!(
                order_id = %payload.order_id,
                booking_code = %booking.code,
                payment_status = ?payment.status,
                booking_status = ?booking.status,
                "Ignoring late settlement webhook for finalized non-confirmed booking"
            );
        } else {
            tracing::info!(
                order_id = %payload.order_id,
                booking_code = %booking.code,
                payment_status = ?payment.status,
                booking_status = ?booking.status,
                transaction_status = %payload.transaction_status,
                "Ignoring duplicate or finalized Midtrans webhook"
            );
        }
        tx.commit().await?;
        return Ok(WebhookAckResponse { status: "ok" });
    }

    if transition == WebhookTransition::Settlement
        && parse_midtrans_gross_amount(&payload.gross_amount) != Some(payment.gross_amount)
    {
        tracing::error!(
            order_id = %payload.order_id,
            expected_gross_amount = payment.gross_amount,
            received_gross_amount = %payload.gross_amount,
            "Midtrans settlement gross_amount does not match payment record"
        );
        return Err(AppError::Validation {
            message: "Nominal pembayaran tidak sesuai.".to_string(),
            details: None,
        });
    }

    let target_payment_status = match transition {
        WebhookTransition::Settlement => PaymentStatus::Settlement,
        WebhookTransition::Pending => PaymentStatus::Pending,
        WebhookTransition::Expire => PaymentStatus::Expire,
        WebhookTransition::Cancel => PaymentStatus::Cancel,
        WebhookTransition::Deny => PaymentStatus::Deny,
    };
    let set_paid_at = transition == WebhookTransition::Settlement;
    let tx_id = payload
        .transaction_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    db::payments::update_from_webhook(
        &mut *tx,
        payment.id,
        target_payment_status,
        tx_id,
        &raw_payload,
        set_paid_at,
    )
    .await?;

    match transition {
        WebhookTransition::Settlement => {
            let updated = db::bookings::mark_confirmed(&mut *tx, booking.id).await?;
            if updated > 0 {
                schedule_booking_notifications_placeholder(booking.id);
            }
        }
        WebhookTransition::Pending => {}
        WebhookTransition::Expire => {
            db::bookings::mark_expired(&mut *tx, booking.id).await?;
        }
        WebhookTransition::Cancel => {
            db::bookings::cancel_booking_by_system(&mut *tx, booking.id, "payment cancelled")
                .await?;
        }
        WebhookTransition::Deny => {
            db::bookings::cancel_booking_by_system(&mut *tx, booking.id, "payment denied").await?;
        }
    }

    tx.commit().await?;

    tracing::info!(
        order_id = %payload.order_id,
        booking_code = %booking.code,
        payment_status = ?target_payment_status,
        "Processed Midtrans webhook notification"
    );

    Ok(WebhookAckResponse { status: "ok" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_midtrans_gross_amount_accepts_integer_and_zero_decimal_strings() {
        assert_eq!(parse_midtrans_gross_amount("200000"), Some(200_000));
        assert_eq!(parse_midtrans_gross_amount("200000.00"), Some(200_000));
        assert_eq!(parse_midtrans_gross_amount(" 100000.0 "), Some(100_000));
        assert_eq!(parse_midtrans_gross_amount("200000.50"), None);
        assert_eq!(parse_midtrans_gross_amount("200000."), None);
        assert_eq!(parse_midtrans_gross_amount(""), None);
    }
}
