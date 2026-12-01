use sqlx::PgPool;

use crate::db;
use crate::error::AppError;
use crate::models::StudioResponse;

/// Load studio settings and map them to the public API representation.
pub async fn get_studio(pool: &PgPool) -> Result<StudioResponse, AppError> {
    let settings = db::settings::get_studio_settings(pool).await?;
    Ok(StudioResponse::from(settings))
}
