use std::collections::BTreeMap;

use chrono::{DateTime, Duration, Timelike, Utc};
use serde_json::json;
use sqlx::{Acquire, PgPool};

use crate::db;
use crate::db::bookings::NewBookingParams;
use crate::db::payments::NewPaymentParams;
use crate::error::AppError;
use crate::integrations::midtrans::{MidtransClient, QrisChargeInput};
use crate::models::{
    CreateBookingRequest, PublicBookingResponse, PublicPaymentResponse, StudioSettings,
    ValidatedBookingInput,
};
use crate::services::availability::validate_booking_date_for_field;
use crate::util;
use crate::util::time;

const MAX_CODE_GENERATION_ATTEMPTS: usize = 5;

/// Computed booking interval and backend-calculated total price after passing studio rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookingSchedule {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub total_amount: i32,
}

fn slot_taken_error() -> AppError {
    AppError::SlotTaken {
        message: "Slot yang dipilih sudah tidak tersedia.".to_string(),
        details: Some(json!({ "field": "start_at" })),
    }
}

fn is_slot_overlap_violation(err: &sqlx::Error) -> bool {
    err.as_database_error().is_some_and(|db_err| {
        db_err.code().as_deref() == Some("23P01")
            || db_err.constraint() == Some("bookings_no_overlap")
    })
}

fn is_code_collision(err: &sqlx::Error) -> bool {
    err.as_database_error().is_some_and(|db_err| {
        db_err.code().as_deref() == Some("23505")
            && db_err.constraint() == Some("bookings_code_key")
    })
}

fn validate_email(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Email wajib diisi.");
    }
    if trimmed.len() > 254 {
        return Err("Email maksimal 254 karakter.");
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Format email tidak valid.");
    }

    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err("Format email tidak valid.");
    };
    if domain.contains('@') {
        return Err("Format email tidak valid.");
    }

    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&b))
    {
        return Err("Format email tidak valid.");
    }

    if domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return Err("Format email tidak valid.");
    }

    let labels: Vec<&str> = domain.split('.').collect();
    for label in &labels {
        let bytes = label.as_bytes();
        if bytes.is_empty()
            || bytes.len() > 63
            || !bytes[0].is_ascii_alphanumeric()
            || !bytes[bytes.len() - 1].is_ascii_alphanumeric()
            || !bytes
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
        {
            return Err("Format email tidak valid.");
        }
    }

    let tld = labels.last().copied().unwrap_or_default();
    if tld.len() < 2 || !tld.bytes().any(|b| b.is_ascii_alphabetic()) {
        return Err("Format email tidak valid.");
    }

    Ok(trimmed.to_string())
}

/// Validate and normalize booking request fields (`400 VALIDATION_ERROR` on failure).
pub fn validate_booking_input(
    req: &CreateBookingRequest,
) -> Result<ValidatedBookingInput, AppError> {
    let mut fields: BTreeMap<&'static str, &'static str> = BTreeMap::new();

    let start_at = match time::parse_rfc3339_wib_round_hour(&req.start_at) {
        Ok(dt) => Some(dt),
        Err(msg) => {
            fields.insert("start_at", msg);
            None
        }
    };

    if req.duration_hours < 1 {
        fields.insert("duration_hours", "Durasi pemesanan minimal 1 jam.");
    }

    let trimmed_name = req.customer_name.trim();
    let name_len = trimmed_name.chars().count();
    if !(2..=100).contains(&name_len) {
        fields.insert(
            "customer_name",
            "Nama pelanggan harus antara 2 sampai 100 karakter.",
        );
    } else if trimmed_name.chars().any(char::is_control) {
        fields.insert(
            "customer_name",
            "Nama pelanggan tidak boleh mengandung karakter kontrol.",
        );
    }

    let phone = match util::phone::normalize_whatsapp_phone(&req.customer_phone) {
        Ok(normalized) => Some(normalized),
        Err(msg) => {
            fields.insert("customer_phone", msg);
            None
        }
    };

    let email = match validate_email(&req.customer_email) {
        Ok(valid) => Some(valid),
        Err(msg) => {
            fields.insert("customer_email", msg);
            None
        }
    };

    let notes = match req.notes.as_deref() {
        Some(raw_notes) => {
            let trimmed = raw_notes.trim();
            if trimmed.is_empty() {
                None
            } else if trimmed.chars().count() > 500 {
                fields.insert("notes", "Catatan maksimal 500 karakter.");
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

    Ok(ValidatedBookingInput {
        start_at: start_at
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing start_at")))?,
        duration_hours: req.duration_hours,
        customer_name: trimmed_name.to_string(),
        customer_phone: phone
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing phone")))?,
        customer_email: email
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing email")))?,
        notes,
    })
}

/// Validate studio business rules against `StudioSettings` (`422 OUTSIDE_RULES` on failure).
pub fn validate_booking_rules(
    input: &ValidatedBookingInput,
    settings: &StudioSettings,
    now_utc: DateTime<Utc>,
) -> Result<BookingSchedule, AppError> {
    if settings.open_hour < 0
        || settings.close_hour > 24
        || settings.close_hour <= settings.open_hour
        || settings.max_hours_per_booking < 1
        || settings.max_days_ahead < 0
        || settings.min_lead_minutes < 0
        || settings.price_per_hour <= 0
        || settings.payment_expiry_minutes < 1
    {
        return Err(AppError::Internal(anyhow::anyhow!(
            "Invalid studio settings configuration"
        )));
    }

    if input.duration_hours < 1 {
        return Err(AppError::Validation {
            message: "Input tidak valid.".to_string(),
            details: Some(json!({
                "fields": { "duration_hours": "Durasi pemesanan minimal 1 jam." }
            })),
        });
    }

    if input.duration_hours > settings.max_hours_per_booking {
        return Err(AppError::OutsideRules {
            message: format!(
                "Durasi pemesanan maksimal {} jam.",
                settings.max_hours_per_booking
            ),
            details: Some(json!({ "field": "duration_hours" })),
        });
    }

    let start_wib = time::to_wib(input.start_at);
    let start_date_wib = start_wib.date_naive();
    validate_booking_date_for_field(start_date_wib, now_utc, settings.max_days_ahead, "start_at")?;

    if input.start_at < now_utc {
        return Err(AppError::OutsideRules {
            message: "Waktu mulai sudah lewat dan tidak dapat dipilih.".to_string(),
            details: Some(json!({ "field": "start_at" })),
        });
    }

    let min_start_utc = now_utc + Duration::minutes(i64::from(settings.min_lead_minutes));
    if input.start_at < min_start_utc {
        return Err(AppError::OutsideRules {
            message: format!(
                "Pemesanan minimal dilakukan {} menit sebelum waktu mulai.",
                settings.min_lead_minutes
            ),
            details: Some(json!({ "field": "start_at" })),
        });
    }

    let start_hour =
        i32::try_from(start_wib.hour()).map_err(|err| AppError::Internal(err.into()))?;
    let open_hour = i32::from(settings.open_hour);
    let close_hour = i32::from(settings.close_hour);

    if start_hour < open_hour || start_hour >= close_hour {
        return Err(AppError::OutsideRules {
            message: format!(
                "Jam mulai harus berada dalam jam operasional ({:02}:00–{:02}:00 WIB).",
                settings.open_hour, settings.close_hour
            ),
            details: Some(json!({ "field": "start_at" })),
        });
    }

    let end_hour = start_hour + i32::from(input.duration_hours);
    if end_hour > close_hour {
        return Err(AppError::OutsideRules {
            message: format!(
                "Waktu selesai melebihi jam tutup studio ({:02}:00 WIB).",
                settings.close_hour
            ),
            details: Some(json!({ "field": "duration_hours" })),
        });
    }

    let end_hour_u32 = u32::try_from(end_hour).map_err(|err| AppError::Internal(err.into()))?;
    let end_at = time::wib_date_hour_to_utc(start_date_wib, end_hour_u32)?;
    let total_amount = settings
        .price_per_hour
        .checked_mul(i32::from(input.duration_hours))
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("Booking total_amount overflow")))?;

    Ok(BookingSchedule {
        start_at: input.start_at,
        end_at,
        total_amount,
    })
}

/// Create a `pending_payment` booking, charge Midtrans QRIS, and persist the `pending` payment.
pub async fn create_booking(
    pool: &PgPool,
    midtrans: &MidtransClient,
    req: CreateBookingRequest,
    now_utc: DateTime<Utc>,
) -> Result<PublicBookingResponse, AppError> {
    let input = validate_booking_input(&req)?;

    let mut tx = pool.begin().await?;
    db::bookings::acquire_slot_lock(&mut tx).await?;

    let settings = db::settings::get_studio_settings(&mut *tx).await?;
    let schedule = validate_booking_rules(&input, &settings, now_utc)?;

    if db::blocked_slots::has_overlap(&mut *tx, schedule.start_at, schedule.end_at).await? {
        return Err(slot_taken_error());
    }

    let mut created_record = None;
    for _ in 0..MAX_CODE_GENERATION_ATTEMPTS {
        let code = util::code::generate_booking_code();
        // Use a SAVEPOINT so an ultra-rare code collision does not abort the outer transaction.
        let mut savepoint = tx.begin().await?;
        let insert_res = db::bookings::insert_pending_booking(
            &mut *savepoint,
            NewBookingParams {
                code: &code,
                customer_name: &input.customer_name,
                customer_phone: &input.customer_phone,
                customer_email: &input.customer_email,
                notes: input.notes.as_deref(),
                start_at: schedule.start_at,
                end_at: schedule.end_at,
                duration_hours: input.duration_hours,
                total_amount: schedule.total_amount,
                payment_expiry_minutes: settings.payment_expiry_minutes,
            },
        )
        .await;

        match insert_res {
            Ok(record) => {
                savepoint.commit().await?;
                created_record = Some(record);
                break;
            }
            Err(err) if is_slot_overlap_violation(&err) => {
                return Err(slot_taken_error());
            }
            Err(err) if is_code_collision(&err) => {
                savepoint.rollback().await?;
            }
            Err(err) => return Err(err.into()),
        }
    }

    let record = created_record.ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!(
            "Failed to generate unique booking code after {MAX_CODE_GENERATION_ATTEMPTS} attempts"
        ))
    })?;

    tx.commit().await?;

    let order_id = format!("BK-{}", record.code);
    let charge = match midtrans
        .charge_qris(QrisChargeInput {
            order_id: &order_id,
            gross_amount: record.total_amount,
            expiry_minutes: settings.payment_expiry_minutes,
            customer_name: &input.customer_name,
            customer_email: &input.customer_email,
            customer_phone: &input.customer_phone,
        })
        .await
    {
        Ok(charge) => charge,
        Err(err) => {
            if let Err(cancel_err) =
                db::bookings::cancel_booking_by_system(pool, record.id, "payment provider error")
                    .await
            {
                tracing::error!(
                    code = %record.code,
                    error = ?cancel_err,
                    "Failed to cancel booking after payment provider error"
                );
            } else {
                tracing::warn!(
                    code = %record.code,
                    "Cancelled booking after payment provider error"
                );
            }
            return Err(err);
        }
    };

    let payment = match db::payments::insert_pending_payment(
        pool,
        NewPaymentParams {
            booking_id: record.id,
            midtrans_order_id: &charge.order_id,
            midtrans_transaction_id: &charge.transaction_id,
            gross_amount: record.total_amount,
            qr_string: charge.qr_string.as_deref(),
            qr_url: charge.qr_url.as_deref(),
            expires_at: record.expires_at,
        },
    )
    .await
    {
        Ok(payment) => payment,
        Err(err) => {
            if let Err(cancel_err) =
                db::bookings::cancel_booking_by_system(pool, record.id, "payment provider error")
                    .await
            {
                tracing::error!(
                    code = %record.code,
                    error = ?cancel_err,
                    "Failed to cancel booking after payment insert failure"
                );
            }
            return Err(err.into());
        }
    };

    tracing::info!(
        code = %record.code,
        start_at = %record.start_at,
        duration_hours = record.duration_hours,
        "Created pending_payment booking and QRIS payment"
    );

    Ok(PublicBookingResponse {
        booking: record.into(),
        payment: Some(payment.into()),
    })
}

/// Fetch public booking status and latest payment details (if any) by booking code.
pub async fn get_booking_by_code(
    pool: &PgPool,
    code: &str,
) -> Result<PublicBookingResponse, AppError> {
    let trimmed_code = code.trim();
    if trimmed_code.is_empty() {
        return Err(AppError::NotFound("Booking tidak ditemukan.".to_string()));
    }

    let record = db::bookings::find_public_by_code(pool, trimmed_code)
        .await?
        .ok_or_else(|| AppError::NotFound("Booking tidak ditemukan.".to_string()))?;

    let payment = db::payments::find_latest_by_booking_id(pool, record.id)
        .await?
        .map(PublicPaymentResponse::from);

    Ok(PublicBookingResponse {
        booking: record.into(),
        payment,
    })
}

/// Expire overdue `pending_payment` bookings (`expires_at < now()`) and their `pending` payments.
pub async fn expire_overdue_bookings(pool: &PgPool) -> Result<usize, AppError> {
    let mut tx = pool.begin().await?;
    let expired_ids = db::bookings::expire_overdue_bookings(&mut *tx).await?;
    let expired_count = expired_ids.len();

    if !expired_ids.is_empty() {
        db::payments::expire_for_bookings(&mut *tx, &expired_ids).await?;
    }

    tx.commit().await?;
    Ok(expired_count)
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn default_settings() -> StudioSettings {
        StudioSettings {
            name: "Studio Kami".to_string(),
            open_hour: 9,
            close_hour: 21,
            price_per_hour: 100_000,
            max_hours_per_booking: 4,
            max_days_ahead: 30,
            min_lead_minutes: 60,
            payment_expiry_minutes: 15,
        }
    }

    fn wib_dt(y: i32, m: u32, d: u32, h: u32, min: u32, sec: u32) -> DateTime<Utc> {
        let date = NaiveDate::from_ymd_opt(y, m, d).expect("valid date");
        let base = time::wib_date_hour_to_utc(date, h).expect("valid wib hour");
        base + Duration::minutes(i64::from(min)) + Duration::seconds(i64::from(sec))
    }

    fn sample_request() -> CreateBookingRequest {
        CreateBookingRequest {
            start_at: "2026-12-10T09:00:00+07:00".to_string(),
            duration_hours: 2,
            customer_name: "  Budi Santoso  ".to_string(),
            customer_phone: "0812-3456-7890".to_string(),
            customer_email: "  budi.santoso+studio@example.co.id  ".to_string(),
            notes: Some("  Bawa 3 orang  ".to_string()),
        }
    }

    #[test]
    fn validate_booking_input_normalizes_valid_payload() {
        let validated =
            validate_booking_input(&sample_request()).expect("valid request should succeed");

        assert_eq!(validated.start_at, wib_dt(2026, 12, 10, 9, 0, 0));
        assert_eq!(validated.duration_hours, 2);
        assert_eq!(validated.customer_name, "Budi Santoso");
        assert_eq!(validated.customer_phone, "6281234567890");
        assert_eq!(
            validated.customer_email,
            "budi.santoso+studio@example.co.id"
        );
        assert_eq!(validated.notes.as_deref(), Some("Bawa 3 orang"));
    }

    #[test]
    fn validate_booking_input_turns_blank_notes_to_none_and_collects_field_errors() {
        let mut req_blank_notes = sample_request();
        req_blank_notes.notes = Some("   ".to_string());
        let ok = validate_booking_input(&req_blank_notes).expect("blank notes should be allowed");
        assert_eq!(ok.notes, None);

        let invalid = CreateBookingRequest {
            start_at: "2026-12-10T09:30:00+07:00".to_string(),
            duration_hours: 0,
            customer_name: "A".to_string(),
            customer_phone: "0211234567".to_string(),
            customer_email: "budi@localhost".to_string(),
            notes: Some("x".repeat(501)),
        };

        let err = validate_booking_input(&invalid).expect_err("invalid fields must fail");
        match err {
            AppError::Validation {
                details: Some(details),
                ..
            } => {
                let fields = details["fields"].as_object().expect("fields object");
                assert!(fields.contains_key("start_at"));
                assert!(fields.contains_key("duration_hours"));
                assert!(fields.contains_key("customer_name"));
                assert!(fields.contains_key("customer_phone"));
                assert!(fields.contains_key("customer_email"));
                assert!(fields.contains_key("notes"));
            }
            other => panic!("expected AppError::Validation, got {other:?}"),
        }
    }

    #[test]
    fn validate_booking_input_enforces_name_and_email_boundaries() {
        let mut name_too_long = sample_request();
        name_too_long.customer_name = "B".repeat(101);
        assert!(matches!(
            validate_booking_input(&name_too_long),
            Err(AppError::Validation { .. })
        ));

        let mut name_min = sample_request();
        name_min.customer_name = "Bo".to_string();
        assert!(validate_booking_input(&name_min).is_ok());

        for bad_email in [
            "",
            "plain",
            "@example.com",
            "user@",
            "user@@example.com",
            ".user@example.com",
            "user.@example.com",
            "us..er@example.com",
            "user@-example.com",
            "user@example-.com",
            "user@example..com",
            "user@example.12",
            "user@example.c",
            "user name@example.com",
        ] {
            let mut req = sample_request();
            req.customer_email = bad_email.to_string();
            assert!(
                matches!(
                    validate_booking_input(&req),
                    Err(AppError::Validation { .. })
                ),
                "expected email '{bad_email}' to fail"
            );
        }
    }

    #[test]
    fn validate_booking_rules_calculates_end_at_and_total_and_enforces_limits() {
        let settings = default_settings();
        let input = validate_booking_input(&sample_request()).expect("valid input");
        let now_utc = wib_dt(2026, 12, 9, 12, 0, 0);

        let schedule = validate_booking_rules(&input, &settings, now_utc).expect("within rules");
        assert_eq!(schedule.start_at, wib_dt(2026, 12, 10, 9, 0, 0));
        assert_eq!(schedule.end_at, wib_dt(2026, 12, 10, 11, 0, 0));
        assert_eq!(schedule.total_amount, 200_000);

        // Duration > max_hours_per_booking (4) -> OutsideRules
        let mut too_long = input.clone();
        too_long.duration_hours = 5;
        assert!(matches!(
            validate_booking_rules(&too_long, &settings, now_utc),
            Err(AppError::OutsideRules { .. })
        ));

        // Operating hours boundary: 20:00 + 1h <= 21:00 OK, 20:00 + 2h > 21:00 OutsideRules
        let mut last_hour_ok = input.clone();
        last_hour_ok.start_at = wib_dt(2026, 12, 10, 20, 0, 0);
        last_hour_ok.duration_hours = 1;
        assert!(validate_booking_rules(&last_hour_ok, &settings, now_utc).is_ok());

        let mut past_close = last_hour_ok.clone();
        past_close.duration_hours = 2;
        assert!(matches!(
            validate_booking_rules(&past_close, &settings, now_utc),
            Err(AppError::OutsideRules { .. })
        ));

        // Before open_hour (08:00 < 09:00) -> OutsideRules
        let mut before_open = input.clone();
        before_open.start_at = wib_dt(2026, 12, 10, 8, 0, 0);
        assert!(matches!(
            validate_booking_rules(&before_open, &settings, now_utc),
            Err(AppError::OutsideRules { .. })
        ));

        // Lead time boundary: exactly 60m OK, 59m59s OutsideRules
        let exact_lead_now = wib_dt(2026, 12, 10, 8, 0, 0);
        assert!(validate_booking_rules(&input, &settings, exact_lead_now).is_ok());
        let too_soon_now = wib_dt(2026, 12, 10, 8, 0, 1);
        assert!(matches!(
            validate_booking_rules(&input, &settings, too_soon_now),
            Err(AppError::OutsideRules { .. })
        ));

        // max_days_ahead boundary: 30 days OK, 31 days OutsideRules
        let max_day_input = ValidatedBookingInput {
            start_at: wib_dt(2027, 1, 8, 9, 0, 0),
            ..input.clone()
        };
        assert!(validate_booking_rules(&max_day_input, &settings, now_utc).is_ok());
        let beyond_max_day = ValidatedBookingInput {
            start_at: wib_dt(2027, 1, 9, 9, 0, 0),
            ..input
        };
        assert!(matches!(
            validate_booking_rules(&beyond_max_day, &settings, now_utc),
            Err(AppError::OutsideRules { .. })
        ));
    }
}
