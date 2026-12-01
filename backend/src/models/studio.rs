use serde::Serialize;

use crate::util::time::STUDIO_TIMEZONE;

/// Row from the single-row `studio_settings` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioSettings {
    pub name: String,
    pub open_hour: i16,
    pub close_hour: i16,
    pub price_per_hour: i32,
    pub max_hours_per_booking: i16,
    pub max_days_ahead: i16,
    pub min_lead_minutes: i16,
    pub payment_expiry_minutes: i16,
}

/// Public response payload for `GET /api/studio`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StudioResponse {
    pub name: String,
    pub open_hour: i16,
    pub close_hour: i16,
    pub price_per_hour: i32,
    pub max_hours_per_booking: i16,
    pub max_days_ahead: i16,
    pub payment_expiry_minutes: i16,
    pub timezone: &'static str,
}

impl From<StudioSettings> for StudioResponse {
    fn from(settings: StudioSettings) -> Self {
        Self {
            name: settings.name,
            open_hour: settings.open_hour,
            close_hour: settings.close_hour,
            price_per_hour: settings.price_per_hour,
            max_hours_per_booking: settings.max_hours_per_booking,
            max_days_ahead: settings.max_days_ahead,
            payment_expiry_minutes: settings.payment_expiry_minutes,
            timezone: STUDIO_TIMEZONE,
        }
    }
}
