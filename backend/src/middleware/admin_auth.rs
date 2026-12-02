use axum::extract::{Request, State};
use axum::http::{HeaderMap, header};
use axum::middleware::Next;
use axum::response::Response;
use sha2::{Digest, Sha256};

use crate::error::AppError;
use crate::state::AppState;

/// Extract the raw token from an `Authorization: Bearer <token>` header.
fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty())
}

/// Compare two secret tokens in constant time without early exit on content or expected length.
pub fn constant_time_eq(expected: &str, provided: &str) -> bool {
    if expected.is_empty() || provided.is_empty() {
        return false;
    }

    let expected_hash = Sha256::digest(expected.as_bytes());
    let provided_hash = Sha256::digest(provided.as_bytes());

    let mut diff = u8::from(expected.len() != provided.len());
    for (a, b) in expected_hash.iter().zip(provided_hash.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Axum middleware enforcing `Authorization: Bearer <ADMIN_TOKEN>` on admin routes.
pub async fn require_admin_auth(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let provided = extract_bearer_token(request.headers())
        .ok_or_else(|| AppError::Unauthorized("Token admin tidak ditemukan.".to_string()))?;

    if !constant_time_eq(&state.config.admin_token, provided) {
        tracing::warn!(
            path = %request.uri().path(),
            "Rejected admin request with invalid bearer token"
        );
        return Err(AppError::Unauthorized(
            "Token admin tidak valid.".to_string(),
        ));
    }

    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn constant_time_eq_matches_exact_token_and_rejects_mismatches() {
        assert!(constant_time_eq("super-secret-token", "super-secret-token"));
        assert!(!constant_time_eq(
            "super-secret-token",
            "super-secret-tokeN"
        ));
        assert!(!constant_time_eq("super-secret-token", "super-secret"));
        assert!(!constant_time_eq(
            "super-secret-token",
            "super-secret-token-extra"
        ));
        assert!(!constant_time_eq("", "super-secret-token"));
        assert!(!constant_time_eq("super-secret-token", ""));
        assert!(!constant_time_eq("", ""));
    }

    #[test]
    fn extract_bearer_token_requires_exact_bearer_scheme_and_non_empty_token() {
        let mut headers = HeaderMap::new();
        assert_eq!(extract_bearer_token(&headers), None);

        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer my-token-123"),
        );
        assert_eq!(extract_bearer_token(&headers), Some("my-token-123"));

        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("bearer my-token-123"),
        );
        assert_eq!(extract_bearer_token(&headers), None);

        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Basic my-token-123"),
        );
        assert_eq!(extract_bearer_token(&headers), None);

        headers.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer "));
        assert_eq!(extract_bearer_token(&headers), None);

        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearermy-token-123"),
        );
        assert_eq!(extract_bearer_token(&headers), None);
    }
}
