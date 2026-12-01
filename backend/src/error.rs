use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::Value;

/// Application error type mapped directly to the API.md error envelope.
#[derive(Debug, thiserror::Error)]
#[allow(dead_code)]
pub enum AppError {
    #[error("Validation error: {message}")]
    Validation {
        message: String,
        details: Option<Value>,
    },

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Slot taken: {message}")]
    SlotTaken {
        message: String,
        details: Option<Value>,
    },

    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("Outside rules: {message}")]
    OutsideRules {
        message: String,
        details: Option<Value>,
    },

    #[error("Payment provider error: {0}")]
    PaymentProvider(String),

    #[error("Internal error")]
    Internal(#[from] anyhow::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        Self::Internal(err.into())
    }
}

#[derive(Serialize)]
#[allow(dead_code)] // Consumed via IntoResponse once routes return AppError.
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
#[allow(dead_code)] // Consumed via IntoResponse once routes return AppError.
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Value>,
}

impl AppError {
    #[allow(dead_code)] // Consumed via IntoResponse once routes return AppError.
    fn status_and_body(&self) -> (StatusCode, &'static str, String, Option<Value>) {
        match self {
            Self::Validation { message, details } => (
                StatusCode::BAD_REQUEST,
                "VALIDATION_ERROR",
                message.clone(),
                details.clone(),
            ),
            Self::Unauthorized(message) => (
                StatusCode::UNAUTHORIZED,
                "UNAUTHORIZED",
                message.clone(),
                None,
            ),
            Self::NotFound(message) => (StatusCode::NOT_FOUND, "NOT_FOUND", message.clone(), None),
            Self::SlotTaken { message, details } => (
                StatusCode::CONFLICT,
                "SLOT_TAKEN",
                message.clone(),
                details.clone(),
            ),
            Self::InvalidState(message) => {
                (StatusCode::CONFLICT, "INVALID_STATE", message.clone(), None)
            }
            Self::OutsideRules { message, details } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "OUTSIDE_RULES",
                message.clone(),
                details.clone(),
            ),
            Self::PaymentProvider(message) => (
                StatusCode::BAD_GATEWAY,
                "PAYMENT_PROVIDER_ERROR",
                message.clone(),
                None,
            ),
            Self::Internal(err) => {
                tracing::error!(error = ?err, "Unhandled internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "Terjadi kesalahan pada server.".to_string(),
                    None,
                )
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, details) = self.status_and_body();
        let body = ErrorEnvelope {
            error: ErrorBody {
                code,
                message,
                details,
            },
        };
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use serde_json::json;

    use super::*;

    async fn response_json(err: AppError) -> (StatusCode, Value) {
        let response = err.into_response();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body should read");
        let parsed: Value = serde_json::from_slice(&bytes).expect("valid json");
        (status, parsed)
    }

    #[tokio::test]
    async fn maps_slot_taken_with_optional_details() {
        let err = AppError::SlotTaken {
            message: "Slot yang dipilih sudah tidak tersedia.".to_string(),
            details: Some(json!({ "field": "start_at" })),
        };
        let (status, body) = response_json(err).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(
            body,
            json!({
                "error": {
                    "code": "SLOT_TAKEN",
                    "message": "Slot yang dipilih sudah tidak tersedia.",
                    "details": { "field": "start_at" }
                }
            })
        );
    }

    #[tokio::test]
    async fn internal_error_hides_sensitive_details() {
        let err = AppError::Internal(anyhow::anyhow!("postgres password leaked"));
        let (status, body) = response_json(err).await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["error"]["code"], "INTERNAL_ERROR");
        assert!(body["error"].get("details").is_none());
        assert!(!body.to_string().contains("password"));
    }
}
