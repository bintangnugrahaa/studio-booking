use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::Config;

/// Official Resend API base URL.
pub const RESEND_BASE_URL: &str = "https://api.resend.com";

const RESEND_USER_AGENT: &str = "studio-booking/0.1";

/// HTTP client for sending transactional emails via Resend (`POST /emails`).
#[derive(Clone)]
pub struct ResendClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
    default_from: String,
}

impl fmt::Debug for ResendClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResendClient")
            .field("base_url", &self.base_url)
            .field("api_key", &"[REDACTED]")
            .field("default_from", &self.default_from)
            .finish()
    }
}

/// Email fields sent to Resend `POST /emails`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Constructed by notification delivery job (T4-04) and tests.
pub struct ResendEmailInput<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: Option<&'a str>,
}

/// Result returned by Resend when an email is accepted (`200 OK`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Consumed by notification delivery logs and tests (T4-04).
pub struct ResendSendResult {
    pub id: String,
}

/// Errors produced when calling the Resend API.
#[derive(Debug, thiserror::Error)]
#[allow(dead_code)] // Matched by notification delivery workers (T4-04) and tests.
pub enum ResendError {
    #[error("RESEND_API_KEY is not configured")]
    MissingApiKey,

    #[error("Invalid Resend request input: {0}")]
    InvalidInput(String),

    #[error("Resend HTTP request failed: {0}")]
    RequestFailed(String),

    #[error(
        "Resend HTTP error {status} ({}): {}",
        name.as_deref().unwrap_or("unknown_error"),
        message.as_deref().unwrap_or("no error message")
    )]
    HttpStatus {
        status: u16,
        name: Option<String>,
        message: Option<String>,
    },

    #[error("Invalid Resend response: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Serialize)]
struct ResendSendEmailRequest<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    html: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
}

#[derive(Debug, Deserialize)]
struct ResendSuccessResponse {
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ResendErrorResponse {
    name: Option<String>,
    message: Option<String>,
}

impl ResendClient {
    /// Construct a `ResendClient` from application configuration.
    pub fn from_config(http: reqwest::Client, config: &Config) -> Self {
        Self::with_base_url(
            http,
            RESEND_BASE_URL,
            config.resend_api_key.clone(),
            config.email_from.clone(),
        )
    }

    /// Construct a `ResendClient` targeting an explicit base URL (used for tests).
    pub fn with_base_url(
        http: reqwest::Client,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        default_from: impl Into<String>,
    ) -> Self {
        let normalized_base = base_url.into().trim_end_matches('/').to_string();
        Self {
            http,
            base_url: normalized_base,
            api_key: api_key.into(),
            default_from: default_from.into(),
        }
    }

    /// Send an email via Resend `POST /emails`.
    #[allow(dead_code)] // Consumed by notification delivery job (T4-04) and manual tests.
    pub async fn send_email(
        &self,
        input: ResendEmailInput<'_>,
    ) -> Result<ResendSendResult, ResendError> {
        let api_key = self.api_key.trim();
        if api_key.is_empty() {
            return Err(ResendError::MissingApiKey);
        }

        let from = self.default_from.trim();
        if from.is_empty() {
            return Err(ResendError::InvalidInput(
                "EMAIL_FROM cannot be empty".to_string(),
            ));
        }

        let to = input.to.trim();
        if to.is_empty() {
            return Err(ResendError::InvalidInput(
                "recipient email cannot be empty".to_string(),
            ));
        }

        let subject = input.subject.trim();
        if subject.is_empty() {
            return Err(ResendError::InvalidInput(
                "email subject cannot be empty".to_string(),
            ));
        }

        if input.html.trim().is_empty() {
            return Err(ResendError::InvalidInput(
                "email html body cannot be empty".to_string(),
            ));
        }

        let text = input.text.map(str::trim).filter(|value| !value.is_empty());

        let payload = ResendSendEmailRequest {
            from,
            to: [to],
            subject,
            html: input.html,
            text,
        };

        let url = format!("{}/emails", self.base_url);
        let response = self
            .http
            .post(&url)
            .bearer_auth(api_key)
            .header(reqwest::header::ACCEPT, "application/json")
            // Resend rejects raw HTTP API calls without a User-Agent header (HTTP 403 / 1010).
            .header(reqwest::header::USER_AGENT, RESEND_USER_AGENT)
            .json(&payload)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(error = %err, "Resend HTTP send request failed");
                ResendError::RequestFailed(err.to_string())
            })?;

        let http_status = response.status();
        let raw_body = response.text().await.map_err(|err| {
            tracing::error!(
                http_status = http_status.as_u16(),
                error = %err,
                "Failed reading Resend response body"
            );
            ResendError::RequestFailed(err.to_string())
        })?;

        parse_send_response(http_status, &raw_body)
    }
}

fn non_empty_trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_send_response(
    http_status: reqwest::StatusCode,
    raw_body: &str,
) -> Result<ResendSendResult, ResendError> {
    if !http_status.is_success() {
        let parsed: Option<ResendErrorResponse> = serde_json::from_str(raw_body).ok();
        let (name, message) = match parsed {
            Some(err_body) => (
                non_empty_trimmed(err_body.name),
                non_empty_trimmed(err_body.message),
            ),
            None => (None, None),
        };

        tracing::error!(
            http_status = http_status.as_u16(),
            error_name = ?name,
            error_message = ?message,
            "Resend returned non-success HTTP status"
        );

        return Err(ResendError::HttpStatus {
            status: http_status.as_u16(),
            name,
            message,
        });
    }

    let body: ResendSuccessResponse = serde_json::from_str(raw_body).map_err(|err| {
        tracing::error!(
            http_status = http_status.as_u16(),
            error = %err,
            "Failed parsing Resend JSON response"
        );
        ResendError::InvalidResponse("response body is not valid JSON".to_string())
    })?;

    let Some(id) = non_empty_trimmed(body.id) else {
        tracing::error!("Resend success response missing 'id' field");
        return Err(ResendError::InvalidResponse(
            "missing non-empty 'id' field".to_string(),
        ));
    };

    Ok(ResendSendResult { id })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Json;
    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Clone)]
    struct CapturedRequest {
        auth: Option<String>,
        user_agent: Option<String>,
        content_type: Option<String>,
        body: Value,
    }

    #[derive(Clone)]
    struct MockServerState {
        status: StatusCode,
        response_body: String,
        captured: Arc<Mutex<Option<CapturedRequest>>>,
    }

    async fn mock_resend_handler(
        State(state): State<MockServerState>,
        headers: HeaderMap,
        Json(body): Json<Value>,
    ) -> (StatusCode, String) {
        let auth = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let user_agent = headers
            .get(axum::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let content_type = headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        *state.captured.lock().expect("lock captured") = Some(CapturedRequest {
            auth,
            user_agent,
            content_type,
            body,
        });

        (state.status, state.response_body.clone())
    }

    async fn spawn_mock_resend(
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
            .route("/emails", post(mock_resend_handler))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock resend");
        let addr = listener.local_addr().expect("mock addr");
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (format!("http://{addr}"), captured, handle)
    }

    #[tokio::test]
    async fn send_email_sends_bearer_user_agent_and_json_payload() {
        let (base_url, captured, handle) = spawn_mock_resend(
            StatusCode::OK,
            r#"{"id": "43f68331-0622-4e15-8202-246a0388854b"}"#,
        )
        .await;

        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            base_url,
            "re_test_key",
            "Studio Kami <no-reply@example.com>",
        );

        let result = client
            .send_email(ResendEmailInput {
                to: "budi@example.com",
                subject: "Booking Terkonfirmasi",
                html: "<p>Halo Budi</p>",
                text: Some("Halo Budi"),
            })
            .await
            .expect("Resend send should succeed");

        assert_eq!(result.id, "43f68331-0622-4e15-8202-246a0388854b");

        let req = captured
            .lock()
            .expect("lock captured")
            .clone()
            .expect("request captured");
        assert_eq!(req.auth.as_deref(), Some("Bearer re_test_key"));
        assert_eq!(req.user_agent.as_deref(), Some(RESEND_USER_AGENT));
        assert_eq!(req.content_type.as_deref(), Some("application/json"));
        assert_eq!(
            req.body,
            json!({
                "from": "Studio Kami <no-reply@example.com>",
                "to": ["budi@example.com"],
                "subject": "Booking Terkonfirmasi",
                "html": "<p>Halo Budi</p>",
                "text": "Halo Budi"
            })
        );

        handle.abort();
    }

    #[tokio::test]
    async fn send_email_omits_text_field_when_none() {
        let (base_url, captured, handle) =
            spawn_mock_resend(StatusCode::OK, r#"{"id": "email-123"}"#).await;

        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            base_url,
            "re_test_key",
            "Studio Kami <no-reply@example.com>",
        );

        client
            .send_email(ResendEmailInput {
                to: "budi@example.com",
                subject: "Subjek",
                html: "<p>Konten</p>",
                text: None,
            })
            .await
            .expect("Resend send without text should succeed");

        let req = captured
            .lock()
            .expect("lock captured")
            .clone()
            .expect("request captured");
        assert!(req.body.get("text").is_none());

        handle.abort();
    }

    #[tokio::test]
    async fn send_email_returns_error_on_http_failure_and_invalid_body() {
        let (base_url, _captured, handle) = spawn_mock_resend(
            StatusCode::FORBIDDEN,
            r#"{
                "statusCode": 403,
                "name": "validation_error",
                "message": "The domain is not verified."
            }"#,
        )
        .await;

        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            base_url,
            "re_test_key",
            "Studio <no-reply@unverified.example>",
        );

        let err = client
            .send_email(ResendEmailInput {
                to: "budi@example.com",
                subject: "Subjek",
                html: "<p>Konten</p>",
                text: None,
            })
            .await
            .expect_err("403 should fail");

        assert!(matches!(
            err,
            ResendError::HttpStatus {
                status: 403,
                name: Some(ref n),
                message: Some(ref m),
            } if n == "validation_error" && m == "The domain is not verified."
        ));
        handle.abort();

        let (base_url, _captured, handle) = spawn_mock_resend(StatusCode::OK, "{}").await;
        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            base_url,
            "re_test_key",
            "Studio <no-reply@example.com>",
        );
        let err = client
            .send_email(ResendEmailInput {
                to: "budi@example.com",
                subject: "Subjek",
                html: "<p>Konten</p>",
                text: None,
            })
            .await
            .expect_err("missing id must fail");
        assert!(matches!(err, ResendError::InvalidResponse(_)));
        handle.abort();
    }

    #[tokio::test]
    async fn send_email_validates_api_key_and_inputs_before_http_call() {
        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            "http://127.0.0.1:1",
            "",
            "Studio <no-reply@example.com>",
        );
        assert!(matches!(
            client
                .send_email(ResendEmailInput {
                    to: "budi@example.com",
                    subject: "Subjek",
                    html: "<p>Konten</p>",
                    text: None,
                })
                .await,
            Err(ResendError::MissingApiKey)
        ));

        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            "http://127.0.0.1:1",
            "re_test_key",
            "Studio <no-reply@example.com>",
        );
        assert!(matches!(
            client
                .send_email(ResendEmailInput {
                    to: " ",
                    subject: "Subjek",
                    html: "<p>Konten</p>",
                    text: None,
                })
                .await,
            Err(ResendError::InvalidInput(_))
        ));
        assert!(matches!(
            client
                .send_email(ResendEmailInput {
                    to: "budi@example.com",
                    subject: " ",
                    html: "<p>Konten</p>",
                    text: None,
                })
                .await,
            Err(ResendError::InvalidInput(_))
        ));
        assert!(matches!(
            client
                .send_email(ResendEmailInput {
                    to: "budi@example.com",
                    subject: "Subjek",
                    html: " ",
                    text: None,
                })
                .await,
            Err(ResendError::InvalidInput(_))
        ));
    }

    #[test]
    fn debug_output_redacts_resend_api_key() {
        let client = ResendClient::with_base_url(
            reqwest::Client::new(),
            RESEND_BASE_URL,
            "re_super_secret_key",
            "Studio <no-reply@example.com>",
        );
        let dbg = format!("{client:?}");
        assert!(!dbg.contains("re_super_secret_key"));
        assert!(dbg.contains("[REDACTED]"));
    }
}
