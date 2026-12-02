use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::Config;

/// Official Fonnte API base URL.
pub const FONNTE_BASE_URL: &str = "https://api.fonnte.com";

/// HTTP client for sending WhatsApp messages via Fonnte (`POST /send`).
#[derive(Clone)]
pub struct FonnteClient {
    http: reqwest::Client,
    base_url: String,
    token: String,
}

impl fmt::Debug for FonnteClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FonnteClient")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

/// Metadata returned by Fonnte when a WhatsApp send request is accepted (`status: true`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Fields are inspected by notification delivery logs and tests (T4-04).
pub struct FonnteSendResult {
    pub message_ids: Vec<String>,
    pub detail: Option<String>,
    pub process: Option<String>,
    pub request_id: Option<String>,
}

/// Errors produced when calling the Fonnte API.
#[derive(Debug, thiserror::Error)]
#[allow(dead_code)] // Variants are matched by notification delivery workers (T4-04) and tests.
pub enum FonnteError {
    #[error("FONNTE_TOKEN is not configured")]
    MissingToken,

    #[error("Invalid Fonnte request input: {0}")]
    InvalidInput(String),

    #[error("Fonnte HTTP request failed: {0}")]
    RequestFailed(String),

    #[error("Fonnte HTTP error {status}: {}", reason.as_deref().unwrap_or("no reason provided"))]
    HttpStatus { status: u16, reason: Option<String> },

    #[error("Invalid Fonnte response: {0}")]
    InvalidResponse(String),

    #[error("Fonnte rejected message: {reason}")]
    ProviderRejected { reason: String },
}

#[derive(Debug, Serialize)]
struct FonnteSendForm<'a> {
    target: &'a str,
    message: &'a str,
}

#[derive(Debug, Deserialize)]
struct FonnteApiResponse {
    status: Option<bool>,
    reason: Option<String>,
    detail: Option<String>,
    process: Option<String>,
    id: Option<Vec<serde_json::Value>>,
    requestid: Option<serde_json::Value>,
}

impl FonnteClient {
    /// Construct a `FonnteClient` from application configuration.
    pub fn from_config(http: reqwest::Client, config: &Config) -> Self {
        Self::with_base_url(http, FONNTE_BASE_URL, config.fonnte_token.clone())
    }

    /// Construct a `FonnteClient` targeting an explicit base URL (used for tests).
    pub fn with_base_url(
        http: reqwest::Client,
        base_url: impl Into<String>,
        token: impl Into<String>,
    ) -> Self {
        let normalized_base = base_url.into().trim_end_matches('/').to_string();
        Self {
            http,
            base_url: normalized_base,
            token: token.into(),
        }
    }

    /// Send a WhatsApp text message via Fonnte `POST /send`.
    #[allow(dead_code)] // Consumed by notification delivery job (T4-04) and manual tests.
    pub async fn send_message(
        &self,
        target: &str,
        message: &str,
    ) -> Result<FonnteSendResult, FonnteError> {
        let token = self.token.trim();
        if token.is_empty() {
            return Err(FonnteError::MissingToken);
        }

        let target = target.trim();
        if target.is_empty() {
            return Err(FonnteError::InvalidInput(
                "target phone number cannot be empty".to_string(),
            ));
        }

        if message.trim().is_empty() {
            return Err(FonnteError::InvalidInput(
                "message cannot be empty".to_string(),
            ));
        }

        let url = format!("{}/send", self.base_url);
        let form = FonnteSendForm { target, message };

        let response = self
            .http
            .post(&url)
            .header(reqwest::header::AUTHORIZATION, token)
            .header(reqwest::header::ACCEPT, "application/json")
            .form(&form)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(error = %err, "Fonnte HTTP send request failed");
                FonnteError::RequestFailed(err.to_string())
            })?;

        let http_status = response.status();
        let raw_body = response.text().await.map_err(|err| {
            tracing::error!(
                http_status = http_status.as_u16(),
                error = %err,
                "Failed reading Fonnte response body"
            );
            FonnteError::RequestFailed(err.to_string())
        })?;

        parse_send_response(http_status, &raw_body)
    }
}

fn non_empty_trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn value_to_id_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        }
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn parse_send_response(
    http_status: reqwest::StatusCode,
    raw_body: &str,
) -> Result<FonnteSendResult, FonnteError> {
    let parsed: Result<FonnteApiResponse, _> = serde_json::from_str(raw_body);

    if !http_status.is_success() {
        let reason = parsed.ok().and_then(|body| {
            non_empty_trimmed(body.reason).or_else(|| non_empty_trimmed(body.detail))
        });

        tracing::error!(
            http_status = http_status.as_u16(),
            reason = ?reason,
            "Fonnte returned non-success HTTP status"
        );

        return Err(FonnteError::HttpStatus {
            status: http_status.as_u16(),
            reason,
        });
    }

    let body = parsed.map_err(|err| {
        tracing::error!(
            http_status = http_status.as_u16(),
            error = %err,
            "Failed parsing Fonnte JSON response"
        );
        FonnteError::InvalidResponse("response body is not valid JSON".to_string())
    })?;

    // Fonnte commonly returns HTTP 200 with `"status": false` and `"reason": "..."` on failure.
    match body.status {
        Some(true) => {
            let message_ids = body
                .id
                .unwrap_or_default()
                .iter()
                .filter_map(value_to_id_string)
                .collect();
            let detail = non_empty_trimmed(body.detail);
            let process = non_empty_trimmed(body.process);
            let request_id = body.requestid.as_ref().and_then(value_to_id_string);

            Ok(FonnteSendResult {
                message_ids,
                detail,
                process,
                request_id,
            })
        }
        Some(false) => {
            let reason = non_empty_trimmed(body.reason)
                .or_else(|| non_empty_trimmed(body.detail))
                .unwrap_or_else(|| "Fonnte returned status=false without reason".to_string());

            tracing::warn!(reason = %reason, "Fonnte rejected WhatsApp message");
            Err(FonnteError::ProviderRejected { reason })
        }
        None => {
            tracing::error!("Fonnte response missing boolean 'status' field");
            Err(FonnteError::InvalidResponse(
                "missing boolean 'status' field".to_string(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Clone)]
    struct CapturedRequest {
        auth: Option<String>,
        content_type: Option<String>,
        body: String,
    }

    #[derive(Clone)]
    struct MockServerState {
        status: StatusCode,
        response_body: String,
        captured: Arc<Mutex<Option<CapturedRequest>>>,
    }

    async fn mock_fonnte_handler(
        State(state): State<MockServerState>,
        headers: HeaderMap,
        body: String,
    ) -> (StatusCode, String) {
        let auth = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let content_type = headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        *state.captured.lock().expect("lock captured") = Some(CapturedRequest {
            auth,
            content_type,
            body,
        });

        (state.status, state.response_body.clone())
    }

    async fn spawn_mock_fonnte(
        status: StatusCode,
        response_body: &str,
    ) -> (
        String,
        Arc<Mutex<Option<CapturedRequest>>>,
        tokio::task::JoinHandle<()>,
    ) {
        let captured = Arc::new(Mutex::new(None));
        let state = MockServerState {
            status,
            response_body: response_body.to_string(),
            captured: captured.clone(),
        };

        let app = Router::new()
            .route("/send", post(mock_fonnte_handler))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock fonnte");
        let addr = listener.local_addr().expect("mock addr");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{addr}"), captured, handle)
    }

    #[tokio::test]
    async fn send_message_sends_expected_headers_and_form_and_parses_string_id() {
        let (base_url, captured, handle) = spawn_mock_fonnte(
            StatusCode::OK,
            r#"{
                "detail": "success! message in queue",
                "id": ["80367170"],
                "process": "pending",
                "requestid": 2937124,
                "status": true,
                "target": ["6281234567890"]
            }"#,
        )
        .await;

        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "fonnte-secret");
        let result = client
            .send_message("6281234567890", "Halo Studio Kami!")
            .await
            .expect("Fonnte send should succeed");

        assert_eq!(result.message_ids, vec!["80367170"]);
        assert_eq!(result.detail.as_deref(), Some("success! message in queue"));
        assert_eq!(result.process.as_deref(), Some("pending"));
        assert_eq!(result.request_id.as_deref(), Some("2937124"));

        let req = captured
            .lock()
            .expect("lock captured")
            .clone()
            .expect("request captured");
        assert_eq!(req.auth.as_deref(), Some("fonnte-secret"));
        assert_eq!(
            req.content_type.as_deref(),
            Some("application/x-www-form-urlencoded")
        );
        assert_eq!(req.body, "target=6281234567890&message=Halo+Studio+Kami%21");

        handle.abort();
    }

    #[tokio::test]
    async fn send_message_parses_numeric_ids_in_success_response() {
        let (base_url, _captured, handle) = spawn_mock_fonnte(
            StatusCode::OK,
            r#"{
                "status": true,
                "process": "processing",
                "id": [2937125],
                "target": ["6281234567890"]
            }"#,
        )
        .await;

        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "fonnte-secret");
        let result = client
            .send_message("6281234567890", "Halo")
            .await
            .expect("numeric message IDs should parse cleanly");

        assert_eq!(result.message_ids, vec!["2937125"]);
        assert_eq!(result.process.as_deref(), Some("processing"));

        handle.abort();
    }

    #[tokio::test]
    async fn send_message_treats_http_200_status_false_as_error() {
        let (base_url, _captured, handle) = spawn_mock_fonnte(
            StatusCode::OK,
            r#"{
                "status": false,
                "reason": "device disconnected",
                "requestid": 2937124
            }"#,
        )
        .await;

        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "fonnte-secret");
        let err = client
            .send_message("6281234567890", "Halo")
            .await
            .expect_err("status=false with HTTP 200 must return Err");

        assert!(matches!(
            err,
            FonnteError::ProviderRejected { ref reason } if reason == "device disconnected"
        ));

        handle.abort();
    }

    #[tokio::test]
    async fn send_message_rejects_non_2xx_and_malformed_200_responses() {
        let (base_url, _captured, handle) = spawn_mock_fonnte(
            StatusCode::UNAUTHORIZED,
            r#"{"status": false, "reason": "token invalid"}"#,
        )
        .await;

        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "bad-token");
        let err = client
            .send_message("6281234567890", "Halo")
            .await
            .expect_err("non-2xx should fail");
        assert!(matches!(
            err,
            FonnteError::HttpStatus {
                status: 401,
                reason: Some(ref r)
            } if r == "token invalid"
        ));
        handle.abort();

        let (base_url, _captured, handle) =
            spawn_mock_fonnte(StatusCode::OK, r#"{"detail":"missing status field"}"#).await;
        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "token");
        let err = client
            .send_message("6281234567890", "Halo")
            .await
            .expect_err("missing status field must fail");
        assert!(matches!(err, FonnteError::InvalidResponse(_)));
        handle.abort();

        let (base_url, _captured, handle) = spawn_mock_fonnte(StatusCode::OK, "not-json").await;
        let client = FonnteClient::with_base_url(reqwest::Client::new(), base_url, "token");
        let err = client
            .send_message("6281234567890", "Halo")
            .await
            .expect_err("non-JSON 200 body must fail");
        assert!(matches!(err, FonnteError::InvalidResponse(_)));
        handle.abort();
    }

    #[tokio::test]
    async fn send_message_validates_token_and_inputs_before_http_call() {
        let client = FonnteClient::with_base_url(reqwest::Client::new(), "http://127.0.0.1:1", "");
        let err = client
            .send_message("6281234567890", "Halo")
            .await
            .expect_err("empty token should fail");
        assert!(matches!(err, FonnteError::MissingToken));

        let client =
            FonnteClient::with_base_url(reqwest::Client::new(), "http://127.0.0.1:1", "tok");
        assert!(matches!(
            client.send_message("   ", "Halo").await,
            Err(FonnteError::InvalidInput(_))
        ));
        assert!(matches!(
            client.send_message("6281234567890", "   ").await,
            Err(FonnteError::InvalidInput(_))
        ));
    }

    #[test]
    fn debug_output_redacts_fonnte_token() {
        let client = FonnteClient::with_base_url(
            reqwest::Client::new(),
            FONNTE_BASE_URL,
            "super-secret-fonnte-token",
        );
        let dbg = format!("{client:?}");
        assert!(!dbg.contains("super-secret-fonnte-token"));
        assert!(dbg.contains("[REDACTED]"));
    }
}
