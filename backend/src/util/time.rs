use anyhow::Context;
use chrono::{
    DateTime, Datelike, FixedOffset, NaiveDate, SecondsFormat, TimeZone, Timelike, Utc, Weekday,
};
use chrono_tz::{Asia, Tz};

/// Canonical timezone name for studio scheduling and API responses.
pub const STUDIO_TIMEZONE: &str = "Asia/Jakarta";

/// Convert a UTC timestamp to the studio's local timezone (Asia/Jakarta, WIB).
pub fn to_wib(utc: DateTime<Utc>) -> DateTime<Tz> {
    utc.with_timezone(&Asia::Jakarta)
}

/// Convert a UTC timestamp to a fixed `+07:00` offset timestamp.
pub fn to_wib_fixed(utc: DateTime<Utc>) -> DateTime<FixedOffset> {
    to_wib(utc).fixed_offset()
}

/// Convert an Asia/Jakarta timestamp back to UTC.
pub fn wib_to_utc(wib: DateTime<Tz>) -> DateTime<Utc> {
    wib.with_timezone(&Utc)
}

/// Format a UTC timestamp as ISO 8601 in WIB (`YYYY-MM-DDTHH:MM:SS+07:00`).
pub fn format_wib_iso8601(utc: DateTime<Utc>) -> String {
    to_wib_fixed(utc).to_rfc3339_opts(SecondsFormat::Secs, false)
}

/// Serde serializer for formatting `DateTime<Utc>` fields in WIB ISO 8601 (`+07:00`).
pub mod wib_iso8601 {
    use chrono::{DateTime, Utc};
    use serde::Serializer;

    use super::format_wib_iso8601;

    /// Serialize a UTC timestamp as an ISO 8601 string with `+07:00` offset.
    pub fn serialize<S>(dt: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format_wib_iso8601(*dt))
    }
}

/// Serde serializer for formatting `Option<DateTime<Utc>>` fields in WIB ISO 8601 (`+07:00`) or `null`.
pub mod wib_iso8601_opt {
    use chrono::{DateTime, Utc};
    use serde::Serializer;

    use super::format_wib_iso8601;

    /// Serialize an optional UTC timestamp as an ISO 8601 WIB string or JSON `null`.
    pub fn serialize<S>(dt: &Option<DateTime<Utc>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match dt {
            Some(value) => serializer.serialize_str(&format_wib_iso8601(*value)),
            None => serializer.serialize_none(),
        }
    }
}

/// Parse an RFC 3339 / ISO 8601 timestamp and ensure it aligns to a whole hour in WIB.
pub fn parse_rfc3339_wib_round_hour(raw: &str) -> Result<DateTime<Utc>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Waktu mulai wajib diisi.");
    }

    let parsed = DateTime::parse_from_rfc3339(trimmed).map_err(
        |_| "Format waktu mulai harus ISO 8601 yang valid (contoh: 2026-12-10T09:00:00+07:00).",
    )?;
    let wib = to_wib(parsed.with_timezone(&Utc));

    if wib.minute() != 0 || wib.second() != 0 || wib.nanosecond() != 0 {
        return Err("Waktu mulai harus tepat di jam bulat (menit dan detik 00).");
    }

    Ok(wib_to_utc(wib))
}

/// Return the current calendar date in WIB for a given UTC instant.
pub fn today_wib(now_utc: DateTime<Utc>) -> NaiveDate {
    to_wib(now_utc).date_naive()
}

/// Parse a strict `YYYY-MM-DD` date string (WIB calendar date).
pub fn parse_wib_date(raw: &str) -> Result<NaiveDate, &'static str> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err("Format tanggal harus YYYY-MM-DD.");
    }

    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| "Tanggal tidak valid.")
}

/// Convert a WIB calendar date and hour (`0..=24`, where `24` is midnight next day) to UTC.
pub fn wib_date_hour_to_utc(date: NaiveDate, hour: u32) -> anyhow::Result<DateTime<Utc>> {
    let (target_date, target_hour) = if hour == 24 {
        let next_date = date
            .succ_opt()
            .context("Date overflow while resolving hour 24 in WIB")?;
        (next_date, 0)
    } else if hour < 24 {
        (date, hour)
    } else {
        anyhow::bail!("Invalid WIB hour {hour}: expected 0..=24");
    };

    let naive_dt = target_date
        .and_hms_opt(target_hour, 0, 0)
        .with_context(|| format!("Invalid time {target_date} {target_hour:02}:00:00"))?;

    let local_dt = Asia::Jakarta
        .from_local_datetime(&naive_dt)
        .single()
        .with_context(|| format!("Unable to resolve Asia/Jakarta time {naive_dt}"))?;

    Ok(wib_to_utc(local_dt))
}

/// Return the half-open UTC bounds `[start_utc, end_utc)` covering a full WIB calendar day.
pub fn wib_day_bounds_utc(date: NaiveDate) -> anyhow::Result<(DateTime<Utc>, DateTime<Utc>)> {
    let start = wib_date_hour_to_utc(date, 0)?;
    let end = wib_date_hour_to_utc(date, 24)?;
    Ok((start, end))
}

/// Format a UTC timestamp as a human-readable Indonesian WIB date (e.g. `Kamis, 10 Desember 2026`).
#[allow(dead_code)] // Consumed by notification templates and delivery tasks (T4-05, T4-04).
pub fn format_wib_date_id(utc: DateTime<Utc>) -> String {
    let wib = to_wib(utc);
    let weekday = match wib.weekday() {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    };
    let month = match wib.month() {
        1 => "Januari",
        2 => "Februari",
        3 => "Maret",
        4 => "April",
        5 => "Mei",
        6 => "Juni",
        7 => "Juli",
        8 => "Agustus",
        9 => "September",
        10 => "Oktober",
        11 => "November",
        12 => "Desember",
        _ => "",
    };

    format!("{weekday}, {} {month} {}", wib.day(), wib.year())
}

/// Format a `[start_utc, end_utc)` interval in WIB (e.g. `09:00–11:00 WIB`).
#[allow(dead_code)] // Consumed by notification templates and delivery tasks (T4-05, T4-04).
pub fn format_wib_time_range(start_utc: DateTime<Utc>, end_utc: DateTime<Utc>) -> String {
    let start_wib = to_wib(start_utc);
    let end_wib = to_wib(end_utc);
    let start_str = format!("{:02}:{:02}", start_wib.hour(), start_wib.minute());

    let end_is_next_day_midnight = end_wib.date_naive() > start_wib.date_naive()
        && end_wib.hour() == 0
        && end_wib.minute() == 0;
    let end_str = if end_is_next_day_midnight {
        "24:00".to_string()
    } else {
        format!("{:02}:{:02}", end_wib.hour(), end_wib.minute())
    };

    format!("{start_str}\u{2013}{end_str} WIB")
}

#[cfg(test)]
mod tests {
    use chrono::Timelike;

    use super::*;

    #[test]
    fn converts_between_utc_and_wib_and_formats_iso8601() {
        let utc = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid utc");

        let wib = to_wib(utc);
        assert_eq!(wib.hour(), 9);
        assert_eq!(wib_to_utc(wib), utc);
        assert_eq!(format_wib_iso8601(utc), "2026-12-10T09:00:00+07:00");

        let utc_with_nanos = utc.with_nanosecond(456_789_000).expect("valid nanos");
        assert_eq!(
            format_wib_iso8601(utc_with_nanos),
            "2026-12-10T09:00:00+07:00"
        );
    }

    #[test]
    fn today_wib_handles_utc_midnight_boundary() {
        let before_wib_midnight = Utc
            .with_ymd_and_hms(2026, 12, 9, 16, 59, 59)
            .single()
            .expect("valid utc");
        let at_wib_midnight = Utc
            .with_ymd_and_hms(2026, 12, 9, 17, 0, 0)
            .single()
            .expect("valid utc");

        assert_eq!(
            today_wib(before_wib_midnight),
            NaiveDate::from_ymd_opt(2026, 12, 9).expect("valid date")
        );
        assert_eq!(
            today_wib(at_wib_midnight),
            NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date")
        );
    }

    #[test]
    fn wib_date_hour_to_utc_supports_hour_24_and_rejects_25() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date");
        let open_utc = wib_date_hour_to_utc(date, 9).expect("hour 9 valid");
        let close_24_utc = wib_date_hour_to_utc(date, 24).expect("hour 24 valid");

        assert_eq!(format_wib_iso8601(open_utc), "2026-12-10T09:00:00+07:00");
        assert_eq!(
            format_wib_iso8601(close_24_utc),
            "2026-12-11T00:00:00+07:00"
        );
        assert!(wib_date_hour_to_utc(date, 25).is_err());

        let (day_start, day_end) = wib_day_bounds_utc(date).expect("day bounds valid");
        assert_eq!(format_wib_iso8601(day_start), "2026-12-10T00:00:00+07:00");
        assert_eq!(format_wib_iso8601(day_end), "2026-12-11T00:00:00+07:00");
    }

    #[test]
    fn parse_wib_date_enforces_strict_yyyy_mm_dd() {
        assert_eq!(
            parse_wib_date("2026-12-10"),
            Ok(NaiveDate::from_ymd_opt(2026, 12, 10).expect("valid date"))
        );
        for invalid in [
            "",
            "2026-12-1",
            "2026-2-10",
            "2026/12/10",
            "2026-02-30",
            "2026-13-01",
            " 2026-12-10",
            "not-a-date",
        ] {
            assert!(
                parse_wib_date(invalid).is_err(),
                "expected err for {invalid}"
            );
        }
    }

    #[test]
    fn parse_rfc3339_wib_round_hour_accepts_whole_hours_and_rejects_minutes() {
        let parsed_wib = parse_rfc3339_wib_round_hour("2026-12-10T09:00:00+07:00")
            .expect("valid WIB round hour");
        let parsed_utc =
            parse_rfc3339_wib_round_hour("2026-12-10T02:00:00Z").expect("valid UTC equivalent");
        assert_eq!(parsed_wib, parsed_utc);
        assert_eq!(format_wib_iso8601(parsed_wib), "2026-12-10T09:00:00+07:00");

        for invalid in [
            "",
            "2026-12-10 09:00:00",
            "2026-12-10T09:30:00+07:00",
            "2026-12-10T09:00:01+07:00",
            "2026-12-10T09:00:00.100+07:00",
            "not-a-timestamp",
        ] {
            assert!(
                parse_rfc3339_wib_round_hour(invalid).is_err(),
                "expected err for {invalid}"
            );
        }
    }

    #[test]
    fn formats_indonesian_wib_date_and_time_range() {
        let start = Utc
            .with_ymd_and_hms(2026, 12, 10, 2, 0, 0)
            .single()
            .expect("valid start");
        let end = Utc
            .with_ymd_and_hms(2026, 12, 10, 4, 0, 0)
            .single()
            .expect("valid end");

        assert_eq!(format_wib_date_id(start), "Kamis, 10 Desember 2026");
        assert_eq!(format_wib_time_range(start, end), "09:00–11:00 WIB");

        let late_start = Utc
            .with_ymd_and_hms(2026, 12, 10, 15, 0, 0)
            .single()
            .expect("valid late start");
        let late_end = Utc
            .with_ymd_and_hms(2026, 12, 10, 17, 0, 0)
            .single()
            .expect("valid late end");

        assert_eq!(format_wib_date_id(late_start), "Kamis, 10 Desember 2026");
        assert_eq!(
            format_wib_time_range(late_start, late_end),
            "22:00–24:00 WIB"
        );
    }
}
