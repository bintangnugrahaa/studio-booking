use axum::Json;
use axum::extract::State;

use crate::error::AppError;
use crate::models::StudioResponse;
use crate::services;
use crate::state::AppState;

/// Return public studio metadata and booking rules (`GET /api/studio`).
pub async fn get_studio(State(state): State<AppState>) -> Result<Json<StudioResponse>, AppError> {
    let studio = services::studio::get_studio(&state.pool).await?;
    Ok(Json(studio))
}
