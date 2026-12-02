use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::Utc;

use crate::error::AppError;
use crate::models::{CreateBookingRequest, PublicBookingResponse};
use crate::services;
use crate::state::AppState;

/// Create a new `pending_payment` booking (`POST /api/bookings`).
pub async fn create_booking(
    State(state): State<AppState>,
    payload: Result<Json<CreateBookingRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<PublicBookingResponse>), AppError> {
    let Json(req) = payload.map_err(|_| AppError::Validation {
        message: "Format JSON tidak valid atau field wajib belum lengkap.".to_string(),
        details: None,
    })?;

    let response =
        services::booking::create_booking(&state.pool, &state.midtrans, req, Utc::now()).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

/// Get public booking status and payment information (`GET /api/bookings/{code}`).
pub async fn get_booking(
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<Json<PublicBookingResponse>, AppError> {
    let response = services::booking::get_booking_by_code(&state.pool, &code).await?;
    Ok(Json(response))
}
