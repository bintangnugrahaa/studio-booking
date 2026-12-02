use axum::Json;
use axum::body::Bytes;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{
    AdminBookingDetailResponse, AdminBookingListResponse, BlockedSlotItem, BlockedSlotListResponse,
    CancelBookingRequest, CancelBookingResponse, CreateBlockedSlotRequest,
};
use crate::services;
use crate::services::admin::AdminBookingsQueryInput;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct AdminBookingsQuery {
    pub date: Option<String>,
    pub status: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BlockedSlotsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

fn parse_uuid_or_not_found(raw_id: &str, not_found_message: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw_id.trim()).map_err(|_| AppError::NotFound(not_found_message.to_string()))
}

/// List bookings for admin with optional `date`, `status`, `page`, and `per_page` (`GET /api/admin/bookings`).
pub async fn list_bookings(
    State(state): State<AppState>,
    query: Result<Query<AdminBookingsQuery>, QueryRejection>,
) -> Result<Json<AdminBookingListResponse>, AppError> {
    let Query(params) = query.map_err(|_| AppError::Validation {
        message: "Parameter query tidak valid.".to_string(),
        details: None,
    })?;

    let response = services::admin::list_bookings(
        &state.pool,
        &AdminBookingsQueryInput {
            date: params.date,
            status: params.status,
            page: params.page,
            per_page: params.per_page,
        },
    )
    .await?;

    Ok(Json(response))
}

/// Get complete booking details including payment and notifications (`GET /api/admin/bookings/{id}`).
pub async fn get_booking_detail(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<AdminBookingDetailResponse>, AppError> {
    let booking_id = parse_uuid_or_not_found(&raw_id, "Booking tidak ditemukan.")?;
    let response = services::admin::get_booking_detail(&state.pool, booking_id).await?;
    Ok(Json(response))
}

/// Cancel an active booking manually as admin (`POST /api/admin/bookings/{id}/cancel`).
pub async fn cancel_booking(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    body: Bytes,
) -> Result<Json<CancelBookingResponse>, AppError> {
    let booking_id = parse_uuid_or_not_found(&raw_id, "Booking tidak ditemukan.")?;

    let req = if body.iter().all(u8::is_ascii_whitespace) {
        CancelBookingRequest::default()
    } else {
        serde_json::from_slice::<CancelBookingRequest>(&body).map_err(|_| AppError::Validation {
            message: "Format JSON tidak valid.".to_string(),
            details: None,
        })?
    };

    let response = services::admin::cancel_booking(&state.pool, booking_id, req).await?;
    Ok(Json(response))
}

/// List blocked slots overlapping `[from, to]` (`GET /api/admin/blocked-slots`).
pub async fn list_blocked_slots(
    State(state): State<AppState>,
    query: Result<Query<BlockedSlotsQuery>, QueryRejection>,
) -> Result<Json<BlockedSlotListResponse>, AppError> {
    let Query(params) = query.map_err(|_| AppError::Validation {
        message: "Parameter query tidak valid.".to_string(),
        details: None,
    })?;

    let response = services::admin::list_blocked_slots(
        &state.pool,
        params.from.as_deref(),
        params.to.as_deref(),
        Utc::now(),
    )
    .await?;

    Ok(Json(response))
}

/// Create a new blocked slot (`POST /api/admin/blocked-slots`).
pub async fn create_blocked_slot(
    State(state): State<AppState>,
    payload: Result<Json<CreateBlockedSlotRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<BlockedSlotItem>), AppError> {
    let Json(req) = payload.map_err(|_| AppError::Validation {
        message: "Format JSON tidak valid atau field wajib belum lengkap.".to_string(),
        details: None,
    })?;

    let item = services::admin::create_blocked_slot(&state.pool, req).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

/// Delete a blocked slot by ID (`DELETE /api/admin/blocked-slots/{id}`).
pub async fn delete_blocked_slot(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let id = parse_uuid_or_not_found(&raw_id, "Blokir jadwal tidak ditemukan.")?;
    services::admin::delete_blocked_slot(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
