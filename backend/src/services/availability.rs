use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::json;
use sqlx::PgPool;

use crate::db;
use crate::error::AppError;
use crate::models::{AvailabilityResponse, AvailabilitySlot, StudioSettings, TimeRange};
use crate::util::time;

/// Load studio settings and active/blocked intervals, then compute slot availability for a WIB date.
pub async fn get_availability(
    pool: &PgPool,
    date: NaiveDate,
    now_utc: DateTime<Utc>,
) -> Result<AvailabilityResponse, AppError> {
    let settings = db::settings::get_studio_settings(pool).await?;
    validate_availability_date(date, now_utc, settings.max_days_ahead)?;

    let (day_start, day_end) = time::wib_day_bounds_utc(date)?;
    let (booked_ranges, blocked_ranges) = tokio::try_join!(
        db::bookings::list_active_ranges(pool, day_start, day_end),
        db::blocked_slots::list_ranges(pool, day_start, day_end),
    )?;

    calculate_availability(date, now_utc, &settings, &booked_ranges, &blocked_ranges)
}

/// Ensure a WIB calendar date is within `[today_wib, today_wib + max_days_ahead]`, tagging errors with `field`.
pub fn validate_booking_date_for_field(
    date: NaiveDate,
    now_utc: DateTime<Utc>,
    max_days_ahead: i16,
    field: &'static str,
) -> Result<(), AppError> {
    if max_days_ahead < 0 {
        return Err(AppError::Internal(anyhow::anyhow!(
            "Invalid negative max_days_ahead setting: {max_days_ahead}"
        )));
    }

    let today = time::today_wib(now_utc);
    if date < today {
        return Err(AppError::OutsideRules {
            message: "Tanggal sudah lewat dan tidak dapat dipilih.".to_string(),
            details: Some(json!({ "field": field })),
        });
    }

    let max_date = today + Duration::days(i64::from(max_days_ahead));
    if date > max_date {
        return Err(AppError::OutsideRules {
            message: format!(
                "Tanggal melebihi batas maksimal pemesanan {max_days_ahead} hari ke depan."
            ),
            details: Some(json!({ "field": field })),
        });
    }

    Ok(())
}

/// Ensure the requested WIB date is within `[today_wib, today_wib + max_days_ahead]`.
pub fn validate_availability_date(
    date: NaiveDate,
    now_utc: DateTime<Utc>,
    max_days_ahead: i16,
) -> Result<(), AppError> {
    validate_booking_date_for_field(date, now_utc, max_days_ahead, "date")
}

/// Pure slot availability calculation for a given WIB date without any database side effects.
pub fn calculate_availability(
    date: NaiveDate,
    now_utc: DateTime<Utc>,
    settings: &StudioSettings,
    booked_ranges: &[TimeRange],
    blocked_ranges: &[TimeRange],
) -> Result<AvailabilityResponse, AppError> {
    validate_availability_date(date, now_utc, settings.max_days_ahead)?;

    if settings.open_hour < 0
        || settings.close_hour > 24
        || settings.close_hour <= settings.open_hour
        || settings.min_lead_minutes < 0
    {
        return Err(AppError::Internal(anyhow::anyhow!(
            "Invalid studio schedule settings: open={}, close={}, min_lead={}",
            settings.open_hour,
            settings.close_hour,
            settings.min_lead_minutes
        )));
    }

    let min_start_utc = now_utc + Duration::minutes(i64::from(settings.min_lead_minutes));
    let slot_count = usize::try_from(settings.close_hour - settings.open_hour)
        .map_err(|err| AppError::Internal(err.into()))?;
    let mut slots = Vec::with_capacity(slot_count);

    for hour in settings.open_hour..settings.close_hour {
        let hour_u32 = u32::try_from(hour).map_err(|err| AppError::Internal(err.into()))?;
        let start_at = time::wib_date_hour_to_utc(date, hour_u32)?;
        let end_at = time::wib_date_hour_to_utc(date, hour_u32 + 1)?;

        let is_past_or_too_soon = start_at < now_utc || start_at < min_start_utc;
        let is_occupied = overlaps_any(start_at, end_at, booked_ranges)
            || overlaps_any(start_at, end_at, blocked_ranges);

        slots.push(AvailabilitySlot {
            start_at,
            end_at,
            available: !is_past_or_too_soon && !is_occupied,
        });
    }

    Ok(AvailabilityResponse {
        date: date.format("%Y-%m-%d").to_string(),
        slots,
    })
}

fn overlaps_any(start_at: DateTime<Utc>, end_at: DateTime<Utc>, ranges: &[TimeRange]) -> bool {
    ranges.iter().any(|range| {
        range.start_at < range.end_at && range.start_at < end_at && range.end_at > start_at
    })
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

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

    #[test]
    fn generates_operating_hours_slots_and_serializes_iso8601_wib() {
        let settings = default_settings();
        let target_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let now_utc = wib_dt(2026, 12, 9, 12, 0, 0);

        let res = calculate_availability(target_date, now_utc, &settings, &[], &[])
            .expect("availability should compute");

        assert_eq!(res.date, "2026-12-10");
        assert_eq!(res.slots.len(), 12);
        assert!(res.slots.iter().all(|slot| slot.available));

        let json_val = serde_json::to_value(&res).expect("serializes to json");
        assert_eq!(
            json_val["slots"][0]["start_at"],
            "2026-12-10T09:00:00+07:00"
        );
        assert_eq!(json_val["slots"][0]["end_at"], "2026-12-10T10:00:00+07:00");
        assert_eq!(
            json_val["slots"][11]["start_at"],
            "2026-12-10T20:00:00+07:00"
        );
        assert_eq!(json_val["slots"][11]["end_at"], "2026-12-10T21:00:00+07:00");
    }

    #[test]
    fn supports_operating_hours_until_24() {
        let mut settings = default_settings();
        settings.open_hour = 22;
        settings.close_hour = 24;

        let target_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let now_utc = wib_dt(2026, 12, 9, 12, 0, 0);

        let res = calculate_availability(target_date, now_utc, &settings, &[], &[])
            .expect("availability until 24 should succeed");

        assert_eq!(res.slots.len(), 2);
        let json_val = serde_json::to_value(&res).expect("serializes to json");
        assert_eq!(
            json_val["slots"][1]["start_at"],
            "2026-12-10T23:00:00+07:00"
        );
        assert_eq!(json_val["slots"][1]["end_at"], "2026-12-11T00:00:00+07:00");
    }

    #[test]
    fn marks_past_and_within_lead_time_slots_unavailable() {
        let settings = default_settings(); // min_lead_minutes = 60
        let target_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");

        // At 10:00:00 WIB -> 09:00 (past) and 10:00 (current, <60m lead) are unavailable;
        // 11:00 is exactly 60 minutes ahead -> available.
        let now_exact = wib_dt(2026, 12, 10, 10, 0, 0);
        let res_exact = calculate_availability(target_date, now_exact, &settings, &[], &[])
            .expect("availability should compute");

        assert!(!res_exact.slots[0].available); // 09:00
        assert!(!res_exact.slots[1].available); // 10:00
        assert!(res_exact.slots[2].available); // 11:00 (exact 60m lead)

        // At 10:00:01 WIB -> 11:00 is 59m59s ahead -> unavailable; 12:00 -> available.
        let now_after = wib_dt(2026, 12, 10, 10, 0, 1);
        let res_after = calculate_availability(target_date, now_after, &settings, &[], &[])
            .expect("availability should compute");

        assert!(!res_after.slots[2].available); // 11:00
        assert!(res_after.slots[3].available); // 12:00

        // Even with 0 lead minutes, past slots stay unavailable.
        let mut zero_lead = default_settings();
        zero_lead.min_lead_minutes = 0;
        let now_mid_slot = wib_dt(2026, 12, 10, 10, 15, 0);
        let res_zero_lead = calculate_availability(target_date, now_mid_slot, &zero_lead, &[], &[])
            .expect("availability should compute");
        assert!(!res_zero_lead.slots[0].available); // 09:00
        assert!(!res_zero_lead.slots[1].available); // 10:00 (< now_mid_slot)
        assert!(res_zero_lead.slots[2].available); // 11:00
    }

    #[test]
    fn marks_booked_and_blocked_slots_unavailable_while_leaving_adjacent_open() {
        let settings = default_settings();
        let target_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let now_utc = wib_dt(2026, 12, 9, 12, 0, 0);

        let booked_ranges = vec![TimeRange {
            start_at: wib_dt(2026, 12, 10, 10, 0, 0),
            end_at: wib_dt(2026, 12, 10, 12, 0, 0),
        }];
        let blocked_ranges = vec![TimeRange {
            start_at: wib_dt(2026, 12, 10, 15, 0, 0),
            end_at: wib_dt(2026, 12, 10, 17, 0, 0),
        }];

        let res = calculate_availability(
            target_date,
            now_utc,
            &settings,
            &booked_ranges,
            &blocked_ranges,
        )
        .expect("availability should compute");

        let available_hours: Vec<bool> = res.slots.iter().map(|s| s.available).collect();
        assert_eq!(
            available_hours,
            vec![
                true,  // 09:00 (adjacent before booking)
                false, // 10:00 (booked)
                false, // 11:00 (booked)
                true,  // 12:00 (adjacent after booking)
                true,  // 13:00
                true,  // 14:00 (adjacent before block)
                false, // 15:00 (blocked)
                false, // 16:00 (blocked)
                true,  // 17:00 (adjacent after block)
                true,  // 18:00
                true,  // 19:00
                true,  // 20:00
            ]
        );
    }

    #[test]
    fn handles_cross_day_blocked_ranges() {
        let settings = default_settings();
        let target_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let now_utc = wib_dt(2026, 12, 9, 12, 0, 0);

        let blocked_ranges = vec![TimeRange {
            start_at: wib_dt(2026, 12, 9, 20, 0, 0),
            end_at: wib_dt(2026, 12, 10, 11, 0, 0),
        }];

        let res = calculate_availability(target_date, now_utc, &settings, &[], &blocked_ranges)
            .expect("availability should compute");

        assert!(!res.slots[0].available); // 09:00
        assert!(!res.slots[1].available); // 10:00
        assert!(res.slots[2].available); // 11:00
    }

    #[test]
    fn enforces_past_date_and_max_days_ahead_bounds_in_wib() {
        let settings = default_settings(); // max_days_ahead = 30
        // 2026-12-09 17:30 UTC == 2026-12-10 00:30 WIB (so today_wib is 2026-12-10)
        let now_utc = Utc
            .with_ymd_and_hms(2026, 12, 9, 17, 30, 0)
            .single()
            .expect("valid utc");

        let yesterday_wib = NaiveDate::from_ymd_opt(2026, 12, 9).expect("valid date");
        let today_wib_date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let max_allowed = today_wib_date + Duration::days(30);
        let too_far = today_wib_date + Duration::days(31);

        let past_err = calculate_availability(yesterday_wib, now_utc, &settings, &[], &[])
            .expect_err("past WIB date must fail");
        assert!(matches!(past_err, AppError::OutsideRules { .. }));

        assert!(calculate_availability(today_wib_date, now_utc, &settings, &[], &[]).is_ok());
        assert!(calculate_availability(max_allowed, now_utc, &settings, &[], &[]).is_ok());

        let too_far_err = calculate_availability(too_far, now_utc, &settings, &[], &[])
            .expect_err("date beyond max_days_ahead must fail");
        assert!(matches!(too_far_err, AppError::OutsideRules { .. }));
    }
}
