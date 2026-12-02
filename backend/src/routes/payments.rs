use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use serde_json::Value;

use crate::error::AppError;
use crate::models::WebhookAckResponse;
use crate::services;
use crate::state::AppState;

/// Receive and process Midtrans Core API HTTP payment notifications (`POST /api/payments/midtrans/notification`).
pub async fn midtrans_notification(
    State(state): State<AppState>,
    payload: Result<Json<Value>, JsonRejection>,
) -> Result<Json<WebhookAckResponse>, AppError> {
    let Json(raw_payload) = payload.map_err(|_| AppError::Validation {
        message: "Payload notifikasi Midtrans harus berupa JSON yang valid.".to_string(),
        details: None,
    })?;

    let response = services::payment::handle_midtrans_notification(
        &state.pool,
        state.config.midtrans_webhook_secret(),
        raw_payload,
    )
    .await?;

    Ok(Json(response))
}
