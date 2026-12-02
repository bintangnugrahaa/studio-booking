use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};

use crate::config::Config;
use crate::error::AppError;

/// Midtrans Core API base URL for Sandbox.
pub const SANDBOX_BASE_URL: &str = "https://api.sandbox.midtrans.com";

/// Midtrans Core API base URL for Production.
pub const PRODUCTION_BASE_URL: &str = "https://api.midtrans.com";

const SAFE_PROVIDER_ERROR_MESSAGE: &str =
    "Layanan pembayaran sedang bermasalah. Silakan coba lagi sebentar lagi.";

/// HTTP client for Midtrans Core API QRIS charges.
#[derive(Clone)]
pub struct MidtransClient {
    http: reqwest::Client,
    base_url: String,
    server_key: String,
}

impl fmt::Debug for MidtransClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MidtransClient")
            .field("base_url", &self.base_url)
            .field("server_key", &"[REDACTED]")
            .finish()
    }
}

/// Parameters required to create a QRIS charge via Midtrans Core API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrisChargeInput<'a> {
    pub order_id: &'a str,
    pub gross_amount: i32,
    pub expiry_minutes: i16,
    pub customer_name: &'a str,
    pub customer_email: &'a str,
    pub customer_phone: &'a str,
}

/// Parsed fields returned by Midtrans Core API after creating a pending QRIS charge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrisChargeResult {
    pub transaction_id: String,
    pub order_id: String,
    pub qr_string: Option<String>,
    pub qr_url: Option<String>,
}

#[derive(Debug, Serialize)]
struct QrisChargeRequest<'a> {
    payment_type: &'static str,
    transaction_details: TransactionDetails<'a>,
    qris: QrisOptions,
    custom_expiry: CustomExpiry,
    customer_details: CustomerDetails<'a>,
}

#[derive(Debug, Serialize)]
struct TransactionDetails<'a> {
    order_id: &'a str,
    gross_amount: i32,
}

#[derive(Debug, Serialize)]
struct QrisOptions {
    acquirer: &'static str,
}

#[derive(Debug, Serialize)]
struct CustomExpiry {
    expiry_duration: i16,
    unit: &'static str,
}

#[derive(Debug, Serialize)]
struct CustomerDetails<'a> {
    first_name: &'a str,
    email: &'a str,
    phone: &'a str,
}

#[derive(Debug, Deserialize)]
struct MidtransChargeApiResponse {
    status_code: Option<String>,
    status_message: Option<String>,
    transaction_id: Option<String>,
    order_id: Option<String>,
    transaction_status: Option<String>,
    qr_string: Option<String>,
    actions: Option<Vec<MidtransAction>>,
    error_messages: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct MidtransAction {
    name: String,
    url: String,
}

/// Return the official Midtrans Core API base URL for the selected environment.
pub fn base_url_for(is_production: bool) -> &'static str {
    if is_production {
        PRODUCTION_BASE_URL
    } else {
        SANDBOX_BASE_URL
    }
}

/// Verify Midtrans HTTP notification `signature_key = SHA512(order_id + status_code + gross_amount + server_key)`.
pub fn verify_webhook_signature(
    order_id: &str,
    status_code: &str,
    gross_amount: &str,
    signature_key: &str,
    server_key: &str,
) -> bool {
    if server_key.trim().is_empty() || signature_key.trim().is_empty() {
        return false;
    }

    let Ok(provided_bytes) = hex::decode(signature_key.trim()) else {
        return false;
    };

    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(server_key.as_bytes());
    let expected_bytes = hasher.finalize();

    if provided_bytes.len() != expected_bytes.len() {
        return false;
    }

    let mut diff = 0u8;
    for (expected, provided) in expected_bytes.iter().zip(provided_bytes.iter()) {
        diff |= expected ^ provided;
    }
    diff == 0
}

impl MidtransClient {
    /// Construct a `MidtransClient` from application configuration.
    pub fn from_config(http: reqwest::Client, config: &Config) -> Self {
        Self::with_base_url(
            http,
            base_url_for(config.midtrans_is_production),
            config.midtrans_server_key.clone(),
        )
    }

    /// Construct a `MidtransClient` targeting an explicit base URL (used for tests).
    pub fn with_base_url(
        http: reqwest::Client,
        base_url: impl Into<String>,
        server_key: impl Into<String>,
    ) -> Self {
        let normalized_base = base_url.into().trim_end_matches('/').to_string();
        Self {
            http,
            base_url: normalized_base,
            server_key: server_key.into(),
        }
    }

    /// Create a QRIS charge (`payment_type = "qris"`, `acquirer = "gopay"`) in Midtrans Core API.
    pub async fn charge_qris(
        &self,
        input: QrisChargeInput<'_>,
    ) -> Result<QrisChargeResult, AppError> {
        if self.server_key.trim().is_empty() {
            tracing::warn!(
                order_id = %input.order_id,
                "Midtrans server key is empty; cannot create QRIS charge"
            );
            return Err(AppError::PaymentProvider(
                SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
            ));
        }

        if input.gross_amount <= 0 {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Invalid Midtrans gross_amount {} for order {}",
                input.gross_amount,
                input.order_id
            )));
        }

        if input.expiry_minutes <= 0 {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Invalid Midtrans expiry_minutes {} for order {}",
                input.expiry_minutes,
                input.order_id
            )));
        }

        let payload = QrisChargeRequest {
            payment_type: "qris",
            transaction_details: TransactionDetails {
                order_id: input.order_id,
                gross_amount: input.gross_amount,
            },
            qris: QrisOptions { acquirer: "gopay" },
            custom_expiry: CustomExpiry {
                expiry_duration: input.expiry_minutes,
                unit: "minute",
            },
            customer_details: CustomerDetails {
                first_name: input.customer_name,
                email: input.customer_email,
                phone: input.customer_phone,
            },
        };

        let url = format!("{}/v2/charge", self.base_url);
        let response = self
            .http
            .post(&url)
            .basic_auth(&self.server_key, Some(""))
            .header(reqwest::header::ACCEPT, "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|err| {
                tracing::error!(
                    order_id = %input.order_id,
                    error = %err,
                    "Midtrans QRIS charge HTTP request failed"
                );
                AppError::PaymentProvider(SAFE_PROVIDER_ERROR_MESSAGE.to_string())
            })?;

        let http_status = response.status();
        let raw_body = response.text().await.map_err(|err| {
            tracing::error!(
                order_id = %input.order_id,
                http_status = http_status.as_u16(),
                error = %err,
                "Failed reading Midtrans QRIS charge response body"
            );
            AppError::PaymentProvider(SAFE_PROVIDER_ERROR_MESSAGE.to_string())
        })?;

        parse_charge_response(http_status, &raw_body, input.order_id)
    }
}

fn non_empty_trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn extract_qr_url(actions: Option<&[MidtransAction]>) -> Option<String> {
    let actions = actions?;

    actions
        .iter()
        .find(|action| action.name == "generate-qr-code" && !action.url.trim().is_empty())
        .or_else(|| {
            actions.iter().find(|action| {
                action.name == "generate-qr-code-v2" && !action.url.trim().is_empty()
            })
        })
        .map(|action| action.url.trim().to_string())
}

fn parse_charge_response(
    http_status: reqwest::StatusCode,
    raw_body: &str,
    expected_order_id: &str,
) -> Result<QrisChargeResult, AppError> {
    let parsed: Result<MidtransChargeApiResponse, _> = serde_json::from_str(raw_body);

    if !http_status.is_success() {
        match parsed {
            Ok(body) => {
                tracing::error!(
                    order_id = %expected_order_id,
                    http_status = http_status.as_u16(),
                    midtrans_status_code = ?body.status_code,
                    midtrans_status_message = ?body.status_message,
                    midtrans_errors = ?body.error_messages,
                    "Midtrans QRIS charge returned non-success HTTP status"
                );
            }
            Err(_) => {
                tracing::error!(
                    order_id = %expected_order_id,
                    http_status = http_status.as_u16(),
                    "Midtrans QRIS charge returned non-success HTTP status with non-JSON body"
                );
            }
        }
        return Err(AppError::PaymentProvider(
            SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
        ));
    }

    let body = parsed.map_err(|err| {
        tracing::error!(
            order_id = %expected_order_id,
            http_status = http_status.as_u16(),
            error = %err,
            "Failed parsing Midtrans QRIS charge JSON response"
        );
        AppError::PaymentProvider(SAFE_PROVIDER_ERROR_MESSAGE.to_string())
    })?;

    let status_code = body.status_code.as_deref().unwrap_or_default();
    let has_errors = body
        .error_messages
        .as_ref()
        .is_some_and(|msgs| !msgs.is_empty());

    // Midtrans Core API may return HTTP 200 with a 4xx/5xx `status_code` inside the JSON payload.
    if !matches!(status_code, "200" | "201") || has_errors {
        tracing::error!(
            order_id = %expected_order_id,
            http_status = http_status.as_u16(),
            midtrans_status_code = %status_code,
            midtrans_status_message = ?body.status_message,
            midtrans_errors = ?body.error_messages,
            "Midtrans QRIS charge returned error status in payload"
        );
        return Err(AppError::PaymentProvider(
            SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
        ));
    }

    if let Some(tx_status) = body.transaction_status.as_deref()
        && tx_status != "pending"
    {
        tracing::error!(
            order_id = %expected_order_id,
            transaction_status = %tx_status,
            "Midtrans QRIS charge returned unexpected transaction_status"
        );
        return Err(AppError::PaymentProvider(
            SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
        ));
    }

    let Some(transaction_id) = non_empty_trimmed(body.transaction_id) else {
        tracing::error!(
            order_id = %expected_order_id,
            "Midtrans QRIS charge response missing transaction_id"
        );
        return Err(AppError::PaymentProvider(
            SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
        ));
    };

    let order_id = match non_empty_trimmed(body.order_id) {
        Some(returned) if returned != expected_order_id => {
            tracing::error!(
                expected_order_id = %expected_order_id,
                returned_order_id = %returned,
                "Midtrans QRIS charge response returned mismatched order_id"
            );
            return Err(AppError::PaymentProvider(
                SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
            ));
        }
        Some(returned) => returned,
        None => expected_order_id.to_string(),
    };

    let qr_string = non_empty_trimmed(body.qr_string);
    let qr_url = extract_qr_url(body.actions.as_deref());

    if qr_url.is_none() && qr_string.is_none() {
        tracing::error!(
            order_id = %expected_order_id,
            transaction_id = %transaction_id,
            "Midtrans QRIS charge response missing both qr_url and qr_string"
        );
        return Err(AppError::PaymentProvider(
            SAFE_PROVIDER_ERROR_MESSAGE.to_string(),
        ));
    }

    Ok(QrisChargeResult {
        transaction_id,
        order_id,
        qr_string,
        qr_url,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Clone)]
    struct CapturedRequest {
        accept: String,
        auth: Option<String>,
        body: Value,
    }

    #[derive(Clone)]
    struct MockServerState {
        status: StatusCode,
        response_body: String,
        captured: Arc<Mutex<Option<CapturedRequest>>>,
    }

    async fn mock_charge_handler(
        State(state): State<MockServerState>,
        headers: HeaderMap,
        Json(body): Json<Value>,
    ) -> (StatusCode, String) {
        let auth = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let accept = headers
            .get(axum::http::header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();

        *state.captured.lock().expect("lock captured") =
            Some(CapturedRequest { accept, auth, body });
        (state.status, state.response_body.clone())
    }

    async fn spawn_mock_midtrans(
        status: StatusCode,
        response_body: String,
    ) -> (
        String,
        Arc<Mutex<Option<CapturedRequest>>>,
        tokio::task::JoinHandle<()>,
    ) {
        let captured = Arc::new(Mutex::new(None));
        let state = MockServerState {
            status,
            response_body,
            captured: Arc::clone(&captured),
        };
        let app = Router::new()
            .route("/v2/charge", post(mock_charge_handler))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock midtrans");
        let addr = listener.local_addr().expect("mock addr");
        let handle = tokio::spawn(async move {
            axum::serve(listener, app).await.expect("mock serves");
        });

        (format!("http://{addr}"), captured, handle)
    }

    fn sample_input() -> QrisChargeInput<'static> {
        QrisChargeInput {
            order_id: "BK-K7M2QX9HTA",
            gross_amount: 200_000,
            expiry_minutes: 15,
            customer_name: "Budi Santoso",
            customer_email: "budi@example.com",
            customer_phone: "6281234567890",
        }
    }

    #[test]
    fn base_url_matches_environment_and_debug_redacts_server_key() {
        assert_eq!(base_url_for(false), "https://api.sandbox.midtrans.com");
        assert_eq!(base_url_for(true), "https://api.midtrans.com");

        let client = MidtransClient::with_base_url(
            reqwest::Client::new(),
            "https://api.sandbox.midtrans.com/",
            "SB-Mid-server-secret-key",
        );
        let dbg = format!("{client:?}");
        assert!(!dbg.contains("SB-Mid-server-secret-key"));
        assert!(dbg.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn charge_qris_sends_exact_basic_auth_and_payload_and_parses_success() {
        let mock_response = json!({
            "status_code": "201",
            "status_message": "QRIS transaction is created",
            "transaction_id": "e89d5f3d-821b-4137-9204-1b2c451688ab",
            "order_id": "BK-K7M2QX9HTA",
            "gross_amount": "200000.00",
            "currency": "IDR",
            "payment_type": "qris",
            "transaction_time": "2026-12-02 10:30:00",
            "transaction_status": "pending",
            "qr_string": "00020101021226620014COM.GO-JEK.WWW...",
            "actions": [
                {
                    "name": "generate-qr-code",
                    "method": "GET",
                    "url": "https://api.sandbox.midtrans.com/v2/qris/e89d5f3d/qr-code"
                },
                {
                    "name": "generate-qr-code-v2",
                    "method": "GET",
                    "url": "https://api.sandbox.midtrans.com/v2/qris/e89d5f3d/qr-code-v2"
                }
            ],
            "acquirer": "gopay"
        })
        .to_string();

        let (base_url, captured, handle) =
            spawn_mock_midtrans(StatusCode::CREATED, mock_response).await;

        let client = MidtransClient::with_base_url(
            reqwest::Client::new(),
            base_url,
            "SB-Mid-server-test123",
        );
        let result = client
            .charge_qris(sample_input())
            .await
            .expect("mock charge should succeed");

        assert_eq!(
            result,
            QrisChargeResult {
                transaction_id: "e89d5f3d-821b-4137-9204-1b2c451688ab".to_string(),
                order_id: "BK-K7M2QX9HTA".to_string(),
                qr_string: Some("00020101021226620014COM.GO-JEK.WWW...".to_string()),
                qr_url: Some(
                    "https://api.sandbox.midtrans.com/v2/qris/e89d5f3d/qr-code".to_string()
                ),
            }
        );

        let captured_req = captured
            .lock()
            .expect("lock captured")
            .clone()
            .expect("request should have been sent");
        assert_eq!(captured_req.accept, "application/json");
        // base64("SB-Mid-server-test123:") == "U0ItTWlkLXNlcnZlci10ZXN0MTIzOg=="
        assert_eq!(
            captured_req.auth.as_deref(),
            Some("Basic U0ItTWlkLXNlcnZlci10ZXN0MTIzOg==")
        );
        assert_eq!(
            captured_req.body,
            json!({
                "payment_type": "qris",
                "transaction_details": {
                    "order_id": "BK-K7M2QX9HTA",
                    "gross_amount": 200000
                },
                "qris": {
                    "acquirer": "gopay"
                },
                "custom_expiry": {
                    "expiry_duration": 15,
                    "unit": "minute"
                },
                "customer_details": {
                    "first_name": "Budi Santoso",
                    "email": "budi@example.com",
                    "phone": "6281234567890"
                }
            })
        );

        handle.abort();
    }

    #[tokio::test]
    async fn charge_qris_maps_http_and_midtrans_payload_errors_without_leaking_details() {
        // 1. Empty server key fails immediately without making a network call.
        let unconfigured =
            MidtransClient::with_base_url(reqwest::Client::new(), "http://127.0.0.1:1", "");
        let err = unconfigured
            .charge_qris(sample_input())
            .await
            .expect_err("empty server key must fail");
        assert!(matches!(err, AppError::PaymentProvider(_)));

        // 2. HTTP 401 Unauthorized from Midtrans
        let unauthorized_body = json!({
            "status_code": "401",
            "status_message": "Access denied due to unauthorized transaction, please check client or server key"
        })
        .to_string();
        let (base_401, _, handle_401) =
            spawn_mock_midtrans(StatusCode::UNAUTHORIZED, unauthorized_body).await;
        let client_401 = MidtransClient::with_base_url(reqwest::Client::new(), base_401, "bad-key");
        let err_401 = client_401
            .charge_qris(sample_input())
            .await
            .expect_err("401 must map to PaymentProvider");
        match err_401 {
            AppError::PaymentProvider(msg) => {
                assert_eq!(msg, SAFE_PROVIDER_ERROR_MESSAGE);
                assert!(!msg.contains("server key"));
                assert!(!msg.contains("401"));
            }
            other => panic!("expected AppError::PaymentProvider, got {other:?}"),
        }
        handle_401.abort();

        // 3. HTTP 200 OK carrying a Midtrans 406 duplicate order_id status_code in JSON body
        let body_406 = json!({
            "status_code": "406",
            "status_message": "Duplicate order ID. Order ID BK-K7M2QX9HTA has already been utilized"
        })
        .to_string();
        let (base_406, _, handle_406) = spawn_mock_midtrans(StatusCode::OK, body_406).await;
        let client_406 = MidtransClient::with_base_url(reqwest::Client::new(), base_406, "key");
        let err_406 = client_406
            .charge_qris(sample_input())
            .await
            .expect_err("body status_code 406 must map to PaymentProvider");
        match err_406 {
            AppError::PaymentProvider(msg) => {
                assert_eq!(msg, SAFE_PROVIDER_ERROR_MESSAGE);
                assert!(!msg.contains("Duplicate"));
            }
            other => panic!("expected AppError::PaymentProvider, got {other:?}"),
        }
        handle_406.abort();
    }

    #[test]
    fn parse_charge_response_handles_v2_fallback_and_malformed_payloads() {
        let with_v2_only = json!({
            "status_code": "201",
            "transaction_id": "tx-123",
            "order_id": "BK-ABC1234567",
            "transaction_status": "pending",
            "actions": [
                {
                    "name": "generate-qr-code-v2",
                    "method": "GET",
                    "url": "https://api.sandbox.midtrans.com/v2/qris/tx-123/qr-code-v2"
                }
            ]
        })
        .to_string();
        let parsed = parse_charge_response(reqwest::StatusCode::OK, &with_v2_only, "BK-ABC1234567")
            .expect("v2 action fallback should succeed");
        assert_eq!(
            parsed.qr_url.as_deref(),
            Some("https://api.sandbox.midtrans.com/v2/qris/tx-123/qr-code-v2")
        );
        assert_eq!(parsed.qr_string, None);

        // Missing both qr_url and qr_string
        let missing_qr = json!({
            "status_code": "201",
            "transaction_id": "tx-123",
            "order_id": "BK-ABC1234567",
            "transaction_status": "pending",
            "actions": []
        })
        .to_string();
        assert!(matches!(
            parse_charge_response(reqwest::StatusCode::CREATED, &missing_qr, "BK-ABC1234567"),
            Err(AppError::PaymentProvider(_))
        ));

        // Unexpected transaction_status
        let denied = json!({
            "status_code": "201",
            "transaction_id": "tx-123",
            "order_id": "BK-ABC1234567",
            "transaction_status": "deny",
            "qr_string": "000201..."
        })
        .to_string();
        assert!(matches!(
            parse_charge_response(reqwest::StatusCode::OK, &denied, "BK-ABC1234567"),
            Err(AppError::PaymentProvider(_))
        ));

        // Non-JSON response
        assert!(matches!(
            parse_charge_response(reqwest::StatusCode::OK, "<html>502</html>", "BK-ABC1234567"),
            Err(AppError::PaymentProvider(_))
        ));
    }

    #[test]
    fn verify_webhook_signature_validates_sha512_constant_time() {
        let order_id = "BK-K7M2QX9HTA";
        let status_code = "200";
        let gross_amount = "200000.00";
        let server_key = "SB-Mid-server-mock-key";

        let valid_sig = hex::encode(Sha512::digest(
            format!("{order_id}{status_code}{gross_amount}{server_key}").as_bytes(),
        ));

        assert!(verify_webhook_signature(
            order_id,
            status_code,
            gross_amount,
            &valid_sig,
            server_key
        ));
        assert!(verify_webhook_signature(
            order_id,
            status_code,
            gross_amount,
            &valid_sig.to_ascii_uppercase(),
            server_key
        ));

        assert!(!verify_webhook_signature(
            order_id,
            status_code,
            "100000.00",
            &valid_sig,
            server_key
        ));
        assert!(!verify_webhook_signature(
            order_id,
            status_code,
            gross_amount,
            "deadbeef",
            server_key
        ));
        assert!(!verify_webhook_signature(
            order_id,
            status_code,
            gross_amount,
            "not-valid-hex",
            server_key
        ));
        assert!(!verify_webhook_signature(
            order_id,
            status_code,
            gross_amount,
            &valid_sig,
            ""
        ));
    }
}
