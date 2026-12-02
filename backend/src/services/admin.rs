use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::db;
use crate::error::AppError;
use crate::models::{
    AdminBookingDetailResponse, AdminBookingListResponse, BlockedSlotItem, BlockedSlotListResponse,
    BookingStatus, CancelBookingRequest, CancelBookingResponse, CreateBlockedSlotRequest,
};
use crate::util::time;

const DEFAULT_PAGE: i64 = 1;
const DEFAULT_PER_PAGE: i64 = 20;
const MAX_PER_PAGE: i64 = 100;
const DEFAULT_BLOCKED_RANGE_DAYS: i64 = 60;
const MAX_REASON_LEN: usize = 200;

/// Raw query parameters for `GET /api/admin/bookings`.
#[derive(Debug, Clone, Default)]
pub struct AdminBookingsQueryInput {
    pub date: Option<String>,
    pub status: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}

/// Validated query parameters for listing admin bookings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAdminBookingsQuery {
    pub day_start: Option<DateTime<Utc>>,
    pub day_end: Option<DateTime<Utc>>,
    pub status: Option<BookingStatus>,
    pub page: i64,
    pub per_page: i64,
    pub offset: i64,
}

/// Validated payload for `POST /api/admin/blocked-slots`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBlockedSlotInput {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub reason: Option<String>,
}

fn non_empty_trimmed(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|s| !s.is_empty())
}

fn normalize_optional_reason(
    raw: Option<&str>,
    field_error_msg: &'static str,
) -> Result<Option<String>, AppError> {
    let Some(trimmed) = non_empty_trimmed(raw) else {
        return Ok(None);
    };
    if trimmed.chars().count() > MAX_REASON_LEN {
        return Err(AppError::Validation {
            message: "Input tidak valid.".to_string(),
            details: Some(json!({
                "fields": {
                    "reason": field_error_msg
                }
            })),
        });
    }
    Ok(Some(trimmed.to_string()))
}

fn slot_taken_error(message: &str) -> AppError {
    AppError::SlotTaken {
        message: message.to_string(),
        details: Some(json!({ "field": "start_at" })),
    }
}

fn is_blocked_slot_overlap_violation(err: &sqlx::Error) -> bool {
    err.as_database_error().is_some_and(|db_err| {
        db_err.code().as_deref() == Some("23P01")
            || db_err.constraint() == Some("blocked_slots_no_overlap")
    })
}

/// Validate and normalize query parameters for `GET /api/admin/bookings`.
pub fn validate_bookings_query(
    input: &AdminBookingsQueryInput,
) -> Result<ValidatedAdminBookingsQuery, AppError> {
    let mut fields: BTreeMap<&'static str, &'static str> = BTreeMap::new();

    let mut day_bounds = None;
    if let Some(raw_date) = non_empty_trimmed(input.date.as_deref()) {
        match time::parse_wib_date(raw_date) {
            Ok(date) => {
                day_bounds = Some(time::wib_day_bounds_utc(date)?);
            }
            Err(msg) => {
                fields.insert("date", msg);
            }
        }
    }

    let mut status = None;
    if let Some(raw_status) = non_empty_trimmed(input.status.as_deref()) {
        match BookingStatus::from_str_strict(raw_status) {
            Some(parsed) => status = Some(parsed),
            None => {
                fields.insert(
                    "status",
                    "Status harus salah satu dari: pending_payment, confirmed, expired, cancelled.",
                );
            }
        }
    }

    let page = match non_empty_trimmed(input.page.as_deref()) {
        Some(raw_page) => match raw_page.parse::<i64>() {
            Ok(val) if val >= 1 => val,
            _ => {
                fields.insert("page", "Parameter page harus berupa angka minimal 1.");
                DEFAULT_PAGE
            }
        },
        None => DEFAULT_PAGE,
    };

    let per_page = match non_empty_trimmed(input.per_page.as_deref()) {
        Some(raw_per_page) => match raw_per_page.parse::<i64>() {
            Ok(val) if (1..=MAX_PER_PAGE).contains(&val) => val,
            _ => {
                fields.insert(
                    "per_page",
                    "Parameter per_page harus berupa angka antara 1 sampai 100.",
                );
                DEFAULT_PER_PAGE
            }
        },
        None => DEFAULT_PER_PAGE,
    };

    let offset = match (page - 1).checked_mul(per_page) {
        Some(val) => val,
        None => {
            fields.insert("page", "Parameter page terlalu besar.");
            0
        }
    };

    if !fields.is_empty() {
        return Err(AppError::Validation {
            message: "Input tidak valid.".to_string(),
            details: Some(json!({ "fields": fields })),
        });
    }

    let (day_start, day_end) = match day_bounds {
        Some((start, end)) => (Some(start), Some(end)),
        None => (None, None),
    };

    Ok(ValidatedAdminBookingsQuery {
        day_start,
        day_end,
        status,
        page,
        per_page,
        offset,
    })
}

/// List bookings for admin with optional date/status filtering and pagination.
pub async fn list_bookings(
    pool: &PgPool,
    input: &AdminBookingsQueryInput,
) -> Result<AdminBookingListResponse, AppError> {
    let query = validate_bookings_query(input)?;

    let (total, items) = tokio::try_join!(
        db::bookings::count_admin_bookings(pool, query.day_start, query.day_end, query.status),
        db::bookings::list_admin_bookings(
            pool,
            query.day_start,
            query.day_end,
            query.status,
            query.per_page,
            query.offset,
        ),
    )?;

    Ok(AdminBookingListResponse {
        items,
        page: query.page,
        per_page: query.per_page,
        total,
    })
}

/// Fetch full booking detail (`booking`, `payment`, `notifications`) by booking UUID.
pub async fn get_booking_detail(
    pool: &PgPool,
    booking_id: Uuid,
) -> Result<AdminBookingDetailResponse, AppError> {
    let booking = db::bookings::find_admin_detail_by_id(pool, booking_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Booking tidak ditemukan.".to_string()))?;

    let (payment, notifications) = tokio::try_join!(
        db::payments::find_admin_detail_by_booking_id(pool, booking_id),
        db::notifications::list_by_booking_id(pool, booking_id),
    )?;

    Ok(AdminBookingDetailResponse {
        booking,
        payment,
        notifications,
    })
}

/// Cancel a `pending_payment` or `confirmed` booking as admin and abort pending notifications.
pub async fn cancel_booking(
    pool: &PgPool,
    booking_id: Uuid,
    req: CancelBookingRequest,
) -> Result<CancelBookingResponse, AppError> {
    let reason = normalize_optional_reason(
        req.reason.as_deref(),
        "Alasan pembatalan maksimal 200 karakter.",
    )?;

    let mut tx = pool.begin().await?;

    let status = db::bookings::find_status_for_update(&mut *tx, booking_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Booking tidak ditemukan.".to_string()))?;

    if !matches!(
        status,
        BookingStatus::PendingPayment | BookingStatus::Confirmed
    ) {
        return Err(AppError::InvalidState(
            "Booking dengan status saat ini tidak dapat dibatalkan.".to_string(),
        ));
    }

    let booking =
        db::bookings::cancel_booking_by_admin(&mut *tx, booking_id, reason.as_deref()).await?;
    let cancelled_notifications = db::notifications::cancel_pending_for_booking(
        &mut *tx,
        booking_id,
        "Booking dibatalkan oleh admin.",
    )
    .await?;

    tx.commit().await?;

    tracing::info!(
        booking_id = %booking_id,
        cancelled_notifications,
        "Admin cancelled booking"
    );

    Ok(CancelBookingResponse { booking })
}

/// Validate `from`/`to` WIB dates and list overlapping blocked slots.
pub async fn list_blocked_slots(
    pool: &PgPool,
    from_raw: Option<&str>,
    to_raw: Option<&str>,
    now_utc: DateTime<Utc>,
) -> Result<BlockedSlotListResponse, AppError> {
    let mut fields: BTreeMap<&'static str, &'static str> = BTreeMap::new();
    let default_from = time::today_wib(now_utc);

    let from_date = match non_empty_trimmed(from_raw) {
        Some(raw) => match time::parse_wib_date(raw) {
            Ok(parsed) => parsed,
            Err(msg) => {
                fields.insert("from", msg);
                default_from
            }
        },
        None => default_from,
    };

    let to_date = match non_empty_trimmed(to_raw) {
        Some(raw) => match time::parse_wib_date(raw) {
            Ok(parsed) => parsed,
            Err(msg) => {
                fields.insert("to", msg);
                from_date + Duration::days(DEFAULT_BLOCKED_RANGE_DAYS)
            }
        },
        None => from_date + Duration::days(DEFAULT_BLOCKED_RANGE_DAYS),
    };

    if !fields.contains_key("from") && !fields.contains_key("to") && to_date < from_date {
        fields.insert("to", "Tanggal akhir harus sama atau setelah tanggal awal.");
    }

    if !fields.is_empty() {
        return Err(AppError::Validation {
            message: "Input tidak valid.".to_string(),
            details: Some(json!({ "fields": fields })),
        });
    }

    let (range_start, _) = time::wib_day_bounds_utc(from_date)?;
    let (_, range_end) = time::wib_day_bounds_utc(to_date)?;

    let items = db::blocked_slots::list_blocked_slots(pool, range_start, range_end).await?;
    Ok(BlockedSlotListResponse { items })
}

/// Validate input for `POST /api/admin/blocked-slots`.
pub fn validate_create_blocked_slot(
    req: &CreateBlockedSlotRequest,
) -> Result<ValidatedBlockedSlotInput, AppError> {
    let mut fields: BTreeMap<&'static str, &'static str> = BTreeMap::new();

    let start_at = match time::parse_rfc3339_wib_round_hour(&req.start_at) {
        Ok(dt) => Some(dt),
        Err(msg) => {
            fields.insert("start_at", msg);
            None
        }
    };

    let end_at = match time::parse_rfc3339_wib_round_hour(&req.end_at) {
        Ok(dt) => Some(dt),
        Err(msg) => {
            fields.insert("end_at", msg);
            None
        }
    };

    if let (Some(start), Some(end)) = (start_at, end_at)
        && end <= start
    {
        fields.insert("end_at", "Waktu selesai harus setelah waktu mulai.");
    }

    let reason = match non_empty_trimmed(req.reason.as_deref()) {
        Some(trimmed) => {
            if trimmed.chars().count() > MAX_REASON_LEN {
                fields.insert("reason", "Alasan blokir maksimal 200 karakter.");
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => None,
    };

    if !fields.is_empty() {
        return Err(AppError::Validation {
            message: "Input tidak valid.".to_string(),
            details: Some(json!({ "fields": fields })),
        });
    }

    Ok(ValidatedBlockedSlotInput {
        start_at: start_at
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing start_at")))?,
        end_at: end_at.ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing end_at")))?,
        reason,
    })
}

/// Create a blocked slot inside a transaction serialized by the studio slot advisory lock.
pub async fn create_blocked_slot(
    pool: &PgPool,
    req: CreateBlockedSlotRequest,
) -> Result<BlockedSlotItem, AppError> {
    let input = validate_create_blocked_slot(&req)?;

    let mut tx = pool.begin().await?;
    db::bookings::acquire_slot_lock(&mut tx).await?;

    if db::bookings::has_active_overlap(&mut *tx, input.start_at, input.end_at).await? {
        return Err(slot_taken_error(
            "Rentang waktu ini bertabrakan dengan booking aktif.",
        ));
    }

    if db::blocked_slots::has_overlap(&mut *tx, input.start_at, input.end_at).await? {
        return Err(slot_taken_error(
            "Rentang waktu ini bertabrakan dengan blokir jadwal lain.",
        ));
    }

    let created = match db::blocked_slots::insert_blocked_slot(
        &mut *tx,
        input.start_at,
        input.end_at,
        input.reason.as_deref(),
    )
    .await
    {
        Ok(item) => item,
        Err(err) if is_blocked_slot_overlap_violation(&err) => {
            return Err(slot_taken_error(
                "Rentang waktu ini bertabrakan dengan blokir jadwal lain.",
            ));
        }
        Err(err) => return Err(err.into()),
    };

    tx.commit().await?;

    tracing::info!(
        blocked_slot_id = %created.id,
        start_at = %created.start_at,
        end_at = %created.end_at,
        "Admin created blocked slot"
    );

    Ok(created)
}

/// Delete a blocked slot by ID (`404 NOT_FOUND` if missing).
pub async fn delete_blocked_slot(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    let deleted = db::blocked_slots::delete_blocked_slot(pool, id).await?;
    if deleted == 0 {
        return Err(AppError::NotFound(
            "Blokir jadwal tidak ditemukan.".to_string(),
        ));
    }

    tracing::info!(blocked_slot_id = %id, "Admin deleted blocked slot");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_bookings_query_accepts_defaults_and_rejects_invalid_params() {
        let defaults = validate_bookings_query(&AdminBookingsQueryInput::default())
            .expect("empty query should use defaults");
        assert_eq!(defaults.page, 1);
        assert_eq!(defaults.per_page, 20);
        assert_eq!(defaults.offset, 0);
        assert_eq!(defaults.status, None);
        assert_eq!(defaults.day_start, None);
        assert_eq!(defaults.day_end, None);

        let filtered = validate_bookings_query(&AdminBookingsQueryInput {
            date: Some("2026-12-10".to_string()),
            status: Some("confirmed".to_string()),
            page: Some("2".to_string()),
            per_page: Some("10".to_string()),
        })
        .expect("valid filter query should pass");
        assert_eq!(filtered.status, Some(BookingStatus::Confirmed));
        assert_eq!(filtered.page, 2);
        assert_eq!(filtered.per_page, 10);
        assert_eq!(filtered.offset, 10);
        assert_eq!(
            time::format_wib_iso8601(filtered.day_start.expect("day_start")),
            "2026-12-10T00:00:00+07:00"
        );
        assert_eq!(
            time::format_wib_iso8601(filtered.day_end.expect("day_end")),
            "2026-12-11T00:00:00+07:00"
        );

        let err = validate_bookings_query(&AdminBookingsQueryInput {
            date: Some("2026-12-1".to_string()),
            status: Some("paid".to_string()),
            page: Some("0".to_string()),
            per_page: Some("101".to_string()),
        })
        .expect_err("invalid query params must fail");
        match err {
            AppError::Validation {
                details: Some(details),
                ..
            } => {
                let fields = details["fields"].as_object().expect("fields map");
                assert!(fields.contains_key("date"));
                assert!(fields.contains_key("status"));
                assert!(fields.contains_key("page"));
                assert!(fields.contains_key("per_page"));
            }
            other => panic!("expected Validation error, got {other:?}"),
        }
    }

    #[test]
    fn validate_create_blocked_slot_enforces_round_hours_order_and_reason_length() {
        let valid = validate_create_blocked_slot(&CreateBlockedSlotRequest {
            start_at: "2026-12-25T20:00:00+07:00".to_string(),
            end_at: "2026-12-26T10:00:00+07:00".to_string(),
            reason: Some("  Libur Natal  ".to_string()),
        })
        .expect("cross-day round-hour blocked slot should pass");
        assert_eq!(valid.reason.as_deref(), Some("Libur Natal"));

        let invalid = validate_create_blocked_slot(&CreateBlockedSlotRequest {
            start_at: "2026-12-25T10:30:00+07:00".to_string(),
            end_at: "2026-12-25T09:00:00+07:00".to_string(),
            reason: Some("x".repeat(201)),
        })
        .expect_err("non-round hour and overlong reason must fail");
        match invalid {
            AppError::Validation {
                details: Some(details),
                ..
            } => {
                let fields = details["fields"].as_object().expect("fields map");
                assert!(fields.contains_key("start_at"));
                assert!(fields.contains_key("reason"));
            }
            other => panic!("expected Validation error, got {other:?}"),
        }

        let reversed = validate_create_blocked_slot(&CreateBlockedSlotRequest {
            start_at: "2026-12-25T12:00:00+07:00".to_string(),
            end_at: "2026-12-25T12:00:00+07:00".to_string(),
            reason: None,
        })
        .expect_err("end_at <= start_at must fail");
        match reversed {
            AppError::Validation {
                details: Some(details),
                ..
            } => {
                assert!(details["fields"]["end_at"].is_string());
            }
            other => panic!("expected Validation error, got {other:?}"),
        }
    }
}
