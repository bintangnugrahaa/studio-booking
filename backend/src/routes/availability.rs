use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::models::AvailabilityResponse;
use crate::services;
use crate::state::AppState;
use crate::util;

#[derive(Debug, Deserialize)]
pub struct AvailabilityQuery {
    pub date: Option<String>,
}

fn date_validation_error(field_message: &str) -> AppError {
    AppError::Validation {
        message: "Input tidak valid.".to_string(),
        details: Some(json!({
            "fields": {
                "date": field_message
            }
        })),
    }
}

/// Return hourly slot availability for a given WIB date (`GET /api/availability?date=YYYY-MM-DD`).
pub async fn get_availability(
    State(state): State<AppState>,
    query: Result<Query<AvailabilityQuery>, QueryRejection>,
) -> Result<Json<AvailabilityResponse>, AppError> {
    let Query(params) = query.map_err(|_| date_validation_error("Parameter date tidak valid."))?;

    let raw_date = params
        .date
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            date_validation_error("Parameter date wajib diisi dengan format YYYY-MM-DD.")
        })?;

    let date = util::time::parse_wib_date(raw_date).map_err(date_validation_error)?;
    let availability =
        services::availability::get_availability(&state.pool, date, Utc::now()).await?;

    Ok(Json(availability))
}
