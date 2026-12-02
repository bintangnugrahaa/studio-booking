use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::routing::{get, post};
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;

pub mod availability;
pub mod bookings;
pub mod health;
pub mod payments;
pub mod studio;

/// Build the HTTP router with CORS, request tracing, and timeout middleware.
pub fn router(state: AppState) -> anyhow::Result<Router> {
    let allowed_origin = HeaderValue::from_str(&state.config.frontend_origin)?;

    let cors = CorsLayer::new()
        .allow_origin(allowed_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT]);

    let timeout =
        TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30));
    let trace = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    Ok(Router::new()
        .route("/api/health", get(health::health))
        .route("/api/studio", get(studio::get_studio))
        .route("/api/availability", get(availability::get_availability))
        .route("/api/bookings", post(bookings::create_booking))
        .route("/api/bookings/{code}", get(bookings::get_booking))
        .route(
            "/api/payments/midtrans/notification",
            post(payments::midtrans_notification),
        )
        .with_state(state)
        .layer(timeout)
        .layer(trace)
        .layer(cors))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::extract::State as AxumState;
    use chrono::{Duration, NaiveDate, Utc};
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use sqlx::postgres::PgPoolOptions;
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::config::Config;
    use crate::integrations::midtrans::MidtransClient;
    use crate::util::time;

    fn test_config() -> Config {
        Config {
            app_env: "test".to_string(),
            backend_port: 0,
            frontend_origin: "http://localhost:5173".to_string(),
            public_base_url: "http://localhost:5173".to_string(),
            admin_token: "test-admin-token".to_string(),
            database_url: "postgres://studio:studio@localhost:5432/studio_booking".to_string(),
            midtrans_server_key: "SB-Mid-server-mock-key".to_string(),
            midtrans_signature_key: None,
            midtrans_is_production: false,
            fonnte_token: String::new(),
            resend_api_key: String::new(),
            email_from: "Studio <no-reply@example.com>".to_string(),
        }
    }

    async fn spawn_mock_midtrans_ok() -> (String, Arc<AtomicUsize>, JoinHandle<()>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_state = Arc::clone(&calls);

        let app = Router::new()
            .route(
                "/v2/charge",
                post(
                    |AxumState(counter): AxumState<Arc<AtomicUsize>>,
                     axum::Json(body): axum::Json<Value>| async move {
                        counter.fetch_add(1, Ordering::SeqCst);
                        let order_id = body["transaction_details"]["order_id"]
                            .as_str()
                            .unwrap_or("BK-UNKNOWN")
                            .to_string();
                        let tx_id = format!("mid-tx-{order_id}");
                        (
                            StatusCode::CREATED,
                            axum::Json(json!({
                                "status_code": "201",
                                "status_message": "QRIS transaction is created",
                                "transaction_id": tx_id,
                                "order_id": order_id,
                                "gross_amount": "200000.00",
                                "payment_type": "qris",
                                "transaction_status": "pending",
                                "qr_string": "000201010212...",
                                "actions": [
                                    {
                                        "name": "generate-qr-code",
                                        "method": "GET",
                                        "url": "https://api.sandbox.midtrans.com/v2/qris/test/qr-code"
                                    }
                                ],
                                "acquirer": "gopay"
                            })),
                        )
                    },
                ),
            )
            .with_state(calls_state);

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock midtrans");
        let addr = listener.local_addr().expect("mock midtrans addr");
        let handle = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("mock midtrans should run");
        });

        (format!("http://{addr}"), calls, handle)
    }

    async fn spawn_mock_midtrans_failure(
        status: StatusCode,
        body: Value,
    ) -> (String, JoinHandle<()>) {
        let app = Router::new().route(
            "/v2/charge",
            post(move || {
                let body = body.clone();
                async move { (status, axum::Json(body)) }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock midtrans failure");
        let addr = listener.local_addr().expect("mock addr");
        let handle = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("mock midtrans failure should run");
        });

        (format!("http://{addr}"), handle)
    }

    async fn spawn_test_server_with_config(
        pool: PgPool,
        config: Config,
    ) -> (SocketAddr, JoinHandle<()>) {
        let state = AppState::new(pool, config).expect("state should construct");
        let app = router(state).expect("router should build");

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        let addr = listener.local_addr().expect("local addr");

        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("test server should run");
        });

        (addr, server)
    }

    async fn spawn_test_server(pool: PgPool) -> (SocketAddr, JoinHandle<()>) {
        spawn_test_server_with_config(pool, test_config()).await
    }

    async fn spawn_test_server_with_midtrans(
        pool: PgPool,
        midtrans_base_url: &str,
    ) -> (SocketAddr, JoinHandle<()>) {
        let config = test_config();
        let state = AppState::new(pool, config.clone()).expect("state should construct");
        let midtrans = MidtransClient::with_base_url(
            state.http.clone(),
            midtrans_base_url,
            config.midtrans_server_key,
        );
        let app = router(state.with_midtrans(midtrans)).expect("router should build");

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        let addr = listener.local_addr().expect("local addr");

        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("test server should run");
        });

        (addr, server)
    }

    async fn insert_test_booking(
        pool: &PgPool,
        code: &str,
        date: NaiveDate,
        start_hour: u32,
        end_hour: u32,
        status: &str,
    ) {
        let start_at = time::wib_date_hour_to_utc(date, start_hour).expect("valid start");
        let end_at = time::wib_date_hour_to_utc(date, end_hour).expect("valid end");
        let duration_hours = i16::try_from(end_hour - start_hour).expect("valid duration");
        let total_amount = i32::from(duration_hours) * 100_000;
        let expires_at = Utc::now() + Duration::minutes(15);

        sqlx::query!(
            r#"
            INSERT INTO bookings (
                code,
                customer_name,
                customer_phone,
                customer_email,
                start_at,
                end_at,
                duration_hours,
                total_amount,
                status,
                expires_at
            )
            VALUES (
                $1,
                'Budi Santoso',
                '6281234567890',
                'budi@example.com',
                $2,
                $3,
                $4,
                $5,
                $6::text::booking_status,
                $7
            )
            "#,
            code,
            start_at,
            end_at,
            duration_hours,
            total_amount,
            status,
            expires_at,
        )
        .execute(pool)
        .await
        .expect("test booking should insert");
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok_and_cors_header() {
        let pool = PgPoolOptions::new()
            .connect_lazy(&test_config().database_url)
            .expect("lazy pool should construct");
        let (addr, server) = spawn_test_server(pool).await;

        let resp = reqwest::Client::new()
            .get(format!("http://{addr}/api/health"))
            .header("Origin", "http://localhost:5173")
            .send()
            .await
            .expect("request should succeed");

        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some("http://localhost:5173")
        );

        let body: Value = resp.json().await.expect("response should be valid json");
        assert_eq!(body, json!({ "status": "ok" }));

        server.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn studio_endpoint_returns_exact_api_contract(pool: PgPool) {
        let (addr, server) = spawn_test_server(pool).await;

        let resp = reqwest::Client::new()
            .get(format!("http://{addr}/api/studio"))
            .send()
            .await
            .expect("request should succeed");

        assert_eq!(resp.status(), StatusCode::OK);
        let body: Value = resp.json().await.expect("valid json");
        assert_eq!(
            body,
            json!({
                "name": "Studio Kami",
                "open_hour": 9,
                "close_hour": 21,
                "price_per_hour": 100000,
                "max_hours_per_booking": 4,
                "max_days_ahead": 30,
                "payment_expiry_minutes": 15,
                "timezone": "Asia/Jakarta"
            })
        );

        server.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn availability_endpoint_validates_query_and_date_rules_and_returns_slots(pool: PgPool) {
        let today = time::today_wib(Utc::now());
        let tomorrow = today + Duration::days(1);
        let yesterday = today - Duration::days(1);
        let too_far = today + Duration::days(31);

        insert_test_booking(&pool, "AVAILPEND1", tomorrow, 10, 12, "pending_payment").await;
        insert_test_booking(&pool, "AVAILCONF1", tomorrow, 14, 15, "confirmed").await;
        insert_test_booking(&pool, "AVAILEXPR1", tomorrow, 16, 17, "expired").await;
        insert_test_booking(&pool, "AVAILCANC1", tomorrow, 17, 18, "cancelled").await;

        let block_start = time::wib_date_hour_to_utc(tomorrow, 19).expect("valid start");
        let block_end = time::wib_date_hour_to_utc(tomorrow, 20).expect("valid end");
        sqlx::query!(
            r#"
            INSERT INTO blocked_slots (start_at, end_at, reason)
            VALUES ($1, $2, 'Maintenance')
            "#,
            block_start,
            block_end,
        )
        .execute(&pool)
        .await
        .expect("blocked slot should insert");

        let (addr, server) = spawn_test_server(pool).await;
        let client = reqwest::Client::new();

        // Missing date -> 400 VALIDATION_ERROR
        let missing = client
            .get(format!("http://{addr}/api/availability"))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
        let missing_body: Value = missing.json().await.expect("valid json");
        assert_eq!(missing_body["error"]["code"], "VALIDATION_ERROR");
        assert!(missing_body["error"]["details"]["fields"]["date"].is_string());

        // Malformed date -> 400 VALIDATION_ERROR
        let invalid = client
            .get(format!("http://{addr}/api/availability?date=2026-12-1"))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        let invalid_body: Value = invalid.json().await.expect("valid json");
        assert_eq!(invalid_body["error"]["code"], "VALIDATION_ERROR");
        assert!(invalid_body["error"]["details"]["fields"]["date"].is_string());

        // Past date -> 422 OUTSIDE_RULES
        let past = client
            .get(format!(
                "http://{addr}/api/availability?date={}",
                yesterday.format("%Y-%m-%d")
            ))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(past.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let past_body: Value = past.json().await.expect("valid json");
        assert_eq!(past_body["error"]["code"], "OUTSIDE_RULES");

        // Beyond max_days_ahead -> 422 OUTSIDE_RULES
        let beyond = client
            .get(format!(
                "http://{addr}/api/availability?date={}",
                too_far.format("%Y-%m-%d")
            ))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(beyond.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let beyond_body: Value = beyond.json().await.expect("valid json");
        assert_eq!(beyond_body["error"]["code"], "OUTSIDE_RULES");

        // Valid future date -> 200 OK with exact ISO 8601 +07:00 slots
        let tomorrow_str = tomorrow.format("%Y-%m-%d").to_string();
        let ok = client
            .get(format!(
                "http://{addr}/api/availability?date={tomorrow_str}"
            ))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(ok.status(), StatusCode::OK);
        let ok_body: Value = ok.json().await.expect("valid json");

        assert_eq!(ok_body["date"], tomorrow_str);
        let slots = ok_body["slots"].as_array().expect("slots should be array");
        assert_eq!(slots.len(), 12);
        assert_eq!(
            slots[0],
            json!({
                "start_at": format!("{tomorrow_str}T09:00:00+07:00"),
                "end_at": format!("{tomorrow_str}T10:00:00+07:00"),
                "available": true
            })
        );

        let flags: Vec<bool> = slots
            .iter()
            .map(|slot| slot["available"].as_bool().expect("bool"))
            .collect();
        assert_eq!(
            flags,
            vec![
                true,  // 09:00
                false, // 10:00 (pending_payment)
                false, // 11:00 (pending_payment)
                true,  // 12:00
                true,  // 13:00
                false, // 14:00 (confirmed)
                true,  // 15:00
                true,  // 16:00 (expired booking does not block)
                true,  // 17:00 (cancelled booking does not block)
                true,  // 18:00
                false, // 19:00 (blocked_slots)
                true,  // 20:00
            ]
        );

        server.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn create_and_get_booking_end_to_end_contract_and_privacy(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(2);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, midtrans_calls, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();

        let create_resp = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{date_str}T09:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Budi Santoso",
                "customer_phone": "0812-3456-7890",
                "customer_email": "budi@example.com",
                "notes": "Bawa 3 orang"
            }))
            .send()
            .await
            .expect("create booking request should succeed");

        assert_eq!(create_resp.status(), StatusCode::CREATED);
        assert_eq!(midtrans_calls.load(Ordering::SeqCst), 1);
        let create_body: Value = create_resp.json().await.expect("valid json");

        let code = create_body["booking"]["code"]
            .as_str()
            .expect("booking.code string")
            .to_string();
        assert_eq!(code.len(), 10);
        for forbidden in ['0', 'O', '1', 'I'] {
            assert!(!code.contains(forbidden));
        }

        assert_eq!(create_body["booking"]["status"], "pending_payment");
        assert_eq!(
            create_body["booking"]["start_at"],
            format!("{date_str}T09:00:00+07:00")
        );
        assert_eq!(
            create_body["booking"]["end_at"],
            format!("{date_str}T11:00:00+07:00")
        );
        assert_eq!(create_body["booking"]["duration_hours"], 2);
        assert_eq!(create_body["booking"]["total_amount"], 200_000);
        assert_eq!(create_body["booking"]["customer_name"], "Budi Santoso");
        assert!(create_body["booking"]["expires_at"].is_string());

        assert_eq!(create_body["payment"]["status"], "pending");
        assert_eq!(create_body["payment"]["gross_amount"], 200_000);
        assert_eq!(
            create_body["payment"]["qr_url"],
            "https://api.sandbox.midtrans.com/v2/qris/test/qr-code"
        );
        assert_eq!(create_body["payment"]["qr_string"], "000201010212...");
        assert_eq!(
            create_body["payment"]["expires_at"],
            create_body["booking"]["expires_at"]
        );
        assert!(create_body["payment"]["paid_at"].is_null());

        let booking_obj = create_body["booking"]
            .as_object()
            .expect("booking should be object");
        for hidden_key in ["id", "customer_phone", "customer_email", "notes"] {
            assert!(!booking_obj.contains_key(hidden_key));
        }

        // Verify normalized phone, notes, 15-minute expiry, and pending payment row in PostgreSQL.
        let stored = sqlx::query!(
            r#"
            SELECT id, customer_phone, customer_email, notes, created_at, expires_at
            FROM bookings
            WHERE code = $1
            "#,
            code,
        )
        .fetch_one(&pool)
        .await
        .expect("stored booking should exist");
        assert_eq!(stored.customer_phone, "6281234567890");
        assert_eq!(stored.customer_email, "budi@example.com");
        assert_eq!(stored.notes.as_deref(), Some("Bawa 3 orang"));
        assert_eq!(stored.expires_at - stored.created_at, Duration::minutes(15));

        let stored_payment = sqlx::query!(
            r#"
            SELECT
                midtrans_order_id,
                midtrans_transaction_id,
                gross_amount,
                status::text AS "status!",
                qr_string,
                qr_url,
                expires_at
            FROM payments
            WHERE booking_id = $1
            "#,
            stored.id,
        )
        .fetch_one(&pool)
        .await
        .expect("stored payment should exist");
        assert_eq!(stored_payment.midtrans_order_id, format!("BK-{code}"));
        assert_eq!(
            stored_payment.midtrans_transaction_id.as_deref(),
            Some(format!("mid-tx-BK-{code}").as_str())
        );
        assert_eq!(stored_payment.gross_amount, 200_000);
        assert_eq!(stored_payment.status, "pending");
        assert_eq!(stored_payment.qr_string.as_deref(), Some("000201010212..."));
        assert_eq!(
            stored_payment.qr_url.as_deref(),
            Some("https://api.sandbox.midtrans.com/v2/qris/test/qr-code")
        );
        assert_eq!(stored_payment.expires_at, stored.expires_at);

        // GET /api/bookings/{code} while payment is pending includes qr_url & qr_string.
        let pending_resp = client
            .get(format!("http://{addr}/api/bookings/{code}"))
            .send()
            .await
            .expect("get booking should succeed");
        assert_eq!(pending_resp.status(), StatusCode::OK);
        let pending_body: Value = pending_resp.json().await.expect("valid json");
        assert_eq!(pending_body, create_body);

        // Once settled, qr_url & qr_string become null and paid_at is populated in WIB.
        let paid_at = time::wib_date_hour_to_utc(target_date, 8).expect("valid utc");
        sqlx::query!(
            r#"
            UPDATE payments
            SET status = 'settlement', paid_at = $2, updated_at = now()
            WHERE booking_id = $1
            "#,
            stored.id,
            paid_at,
        )
        .execute(&pool)
        .await
        .expect("payment update");
        sqlx::query!(
            r#"
            UPDATE bookings
            SET status = 'confirmed', updated_at = now()
            WHERE id = $1
            "#,
            stored.id,
        )
        .execute(&pool)
        .await
        .expect("booking update");

        let settled_resp = client
            .get(format!("http://{addr}/api/bookings/{code}"))
            .send()
            .await
            .expect("get settled booking");
        assert_eq!(settled_resp.status(), StatusCode::OK);
        let settled_body: Value = settled_resp.json().await.expect("valid json");
        assert_eq!(settled_body["booking"]["status"], "confirmed");
        assert_eq!(settled_body["payment"]["status"], "settlement");
        assert!(settled_body["payment"]["qr_url"].is_null());
        assert!(settled_body["payment"]["qr_string"].is_null());
        assert_eq!(
            settled_body["payment"]["paid_at"],
            format!("{date_str}T08:00:00+07:00")
        );

        // Expired/cancelled/denied payment status also masks qr_url & qr_string to null.
        for non_pending in ["expire", "cancel", "deny"] {
            sqlx::query!(
                r#"
                UPDATE payments
                SET status = $2::text::payment_status, updated_at = now()
                WHERE booking_id = $1
                "#,
                stored.id,
                non_pending,
            )
            .execute(&pool)
            .await
            .expect("non-pending payment update");

            let resp = client
                .get(format!("http://{addr}/api/bookings/{code}"))
                .send()
                .await
                .expect("get non-pending booking");
            assert_eq!(resp.status(), StatusCode::OK);
            let body: Value = resp.json().await.expect("valid json");
            assert_eq!(body["payment"]["status"], non_pending);
            assert!(body["payment"]["qr_url"].is_null());
            assert!(body["payment"]["qr_string"].is_null());
        }

        // Unknown booking code -> 404 NOT_FOUND
        let missing = client
            .get(format!("http://{addr}/api/bookings/UNKNOWN999"))
            .send()
            .await
            .expect("missing booking request");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let missing_body: Value = missing.json().await.expect("valid json");
        assert_eq!(missing_body["error"]["code"], "NOT_FOUND");

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn create_booking_cancels_booking_and_frees_slot_when_midtrans_fails(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(2);
        let date_str = target_date.format("%Y-%m-%d").to_string();

        let (fail_url, fail_handle) = spawn_mock_midtrans_failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({
                "status_code": "500",
                "status_message": "Internal gateway timeout to 10.20.30.40"
            }),
        )
        .await;
        let (addr_fail, server_fail) =
            spawn_test_server_with_midtrans(pool.clone(), &fail_url).await;
        let client = reqwest::Client::new();

        let resp = client
            .post(format!("http://{addr_fail}/api/bookings"))
            .json(&json!({
                "start_at": format!("{date_str}T11:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Budi Santoso",
                "customer_phone": "081234567890",
                "customer_email": "budi@example.com"
            }))
            .send()
            .await
            .expect("booking request should complete");

        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
        let err_body: Value = resp.json().await.expect("valid json");
        assert_eq!(err_body["error"]["code"], "PAYMENT_PROVIDER_ERROR");
        let msg = err_body["error"]["message"].as_str().expect("message");
        assert!(!msg.contains("10.20.30.40"));
        assert!(!msg.contains("gateway timeout"));
        assert!(!msg.contains("500"));

        let cancelled_booking = sqlx::query!(
            r#"
            SELECT id, status::text AS "status!", cancelled_at, cancel_reason
            FROM bookings
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .fetch_one(&pool)
        .await
        .expect("cancelled booking row should exist");
        assert_eq!(cancelled_booking.status, "cancelled");
        assert!(cancelled_booking.cancelled_at.is_some());
        assert_eq!(
            cancelled_booking.cancel_reason.as_deref(),
            Some("payment provider error")
        );

        let payment_count = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) AS "count!"
            FROM payments
            WHERE booking_id = $1
            "#,
            cancelled_booking.id,
        )
        .fetch_one(&pool)
        .await
        .expect("payment count query");
        assert_eq!(payment_count, 0);

        server_fail.abort();
        fail_handle.abort();

        // Slot must be open again after the cancelled booking.
        let (ok_url, _, ok_handle) = spawn_mock_midtrans_ok().await;
        let (addr_ok, server_ok) = spawn_test_server_with_midtrans(pool.clone(), &ok_url).await;
        let retry_resp = client
            .post(format!("http://{addr_ok}/api/bookings"))
            .json(&json!({
                "start_at": format!("{date_str}T11:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Siti Aminah",
                "customer_phone": "081298765432",
                "customer_email": "siti@example.com"
            }))
            .send()
            .await
            .expect("retry booking should complete");
        assert_eq!(retry_resp.status(), StatusCode::CREATED);

        server_ok.abort();
        ok_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn create_booking_validates_inputs_rules_and_blocked_slots(pool: PgPool) {
        let tomorrow = time::today_wib(Utc::now()) + Duration::days(1);
        let tomorrow_str = tomorrow.format("%Y-%m-%d").to_string();

        let block_start = time::wib_date_hour_to_utc(tomorrow, 13).expect("valid start");
        let block_end = time::wib_date_hour_to_utc(tomorrow, 15).expect("valid end");
        sqlx::query!(
            r#"
            INSERT INTO blocked_slots (start_at, end_at, reason)
            VALUES ($1, $2, 'Maintenance')
            "#,
            block_start,
            block_end,
        )
        .execute(&pool)
        .await
        .expect("blocked slot should insert");

        let (midtrans_url, _, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool, &midtrans_url).await;
        let client = reqwest::Client::new();

        // Malformed JSON -> 400 VALIDATION_ERROR
        let malformed = client
            .post(format!("http://{addr}/api/bookings"))
            .header("Content-Type", "application/json")
            .body("{invalid-json")
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
        let malformed_body: Value = malformed.json().await.expect("valid json");
        assert_eq!(malformed_body["error"]["code"], "VALIDATION_ERROR");

        // Invalid fields -> 400 VALIDATION_ERROR with details.fields
        let bad_fields = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{tomorrow_str}T10:30:00+07:00"),
                "duration_hours": 0,
                "customer_name": "A",
                "customer_phone": "0211234567",
                "customer_email": "budi@invalid"
            }))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(bad_fields.status(), StatusCode::BAD_REQUEST);
        let bad_fields_body: Value = bad_fields.json().await.expect("valid json");
        assert_eq!(bad_fields_body["error"]["code"], "VALIDATION_ERROR");
        let fields = bad_fields_body["error"]["details"]["fields"]
            .as_object()
            .expect("fields object");
        assert!(fields.contains_key("start_at"));
        assert!(fields.contains_key("duration_hours"));
        assert!(fields.contains_key("customer_name"));
        assert!(fields.contains_key("customer_phone"));
        assert!(fields.contains_key("customer_email"));

        // Outside rules (exceeds max_hours_per_booking=4) -> 422 OUTSIDE_RULES
        let outside = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{tomorrow_str}T09:00:00+07:00"),
                "duration_hours": 5,
                "customer_name": "Budi Santoso",
                "customer_phone": "081234567890",
                "customer_email": "budi@example.com"
            }))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(outside.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let outside_body: Value = outside.json().await.expect("valid json");
        assert_eq!(outside_body["error"]["code"], "OUTSIDE_RULES");

        // Overlaps blocked_slots [13:00, 15:00) -> 409 SLOT_TAKEN
        let blocked = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{tomorrow_str}T12:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Budi Santoso",
                "customer_phone": "081234567890",
                "customer_email": "budi@example.com"
            }))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(blocked.status(), StatusCode::CONFLICT);
        let blocked_body: Value = blocked.json().await.expect("valid json");
        assert_eq!(blocked_body["error"]["code"], "SLOT_TAKEN");

        // Adjacent after block [15:00, 17:00) -> 201 Created
        let adjacent = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{tomorrow_str}T15:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Budi Santoso",
                "customer_phone": "+6281234567890",
                "customer_email": "budi@example.com"
            }))
            .send()
            .await
            .expect("request succeeds");
        assert_eq!(adjacent.status(), StatusCode::CREATED);

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn concurrent_booking_race_allows_exactly_one_201_and_one_409_slot_taken(pool: PgPool) {
        use std::sync::Arc;
        use tokio::sync::Barrier;

        let target_date = time::today_wib(Utc::now()) + Duration::days(3);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, midtrans_calls, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();

        // Scenario 1: Exact same slot fired simultaneously by two clients.
        let barrier = Arc::new(Barrier::new(2));
        let mut handles = Vec::with_capacity(2);
        for (idx, phone) in ["081234567890", "081299998888"].into_iter().enumerate() {
            let client = client.clone();
            let barrier = Arc::clone(&barrier);
            let date_str = date_str.clone();
            handles.push(tokio::spawn(async move {
                barrier.wait().await;
                let resp = client
                    .post(format!("http://{addr}/api/bookings"))
                    .json(&json!({
                        "start_at": format!("{date_str}T10:00:00+07:00"),
                        "duration_hours": 2,
                        "customer_name": format!("Pelanggan {}", idx + 1),
                        "customer_phone": phone,
                        "customer_email": format!("pelanggan{}@example.com", idx + 1)
                    }))
                    .send()
                    .await
                    .expect("concurrent request should complete");
                let status = resp.status();
                let body: Value = resp.json().await.expect("valid json");
                (status, body)
            }));
        }

        let mut results = Vec::with_capacity(2);
        for handle in handles {
            results.push(handle.await.expect("task should join"));
        }

        let created_count = results
            .iter()
            .filter(|(status, _)| *status == StatusCode::CREATED)
            .count();
        let conflict_count = results
            .iter()
            .filter(|(status, _)| *status == StatusCode::CONFLICT)
            .count();

        assert_eq!(created_count, 1, "expected exactly one 201: {results:?}");
        assert_eq!(conflict_count, 1, "expected exactly one 409: {results:?}");

        let (_, conflict_body) = results
            .iter()
            .find(|(status, _)| *status == StatusCode::CONFLICT)
            .expect("one conflict result");
        assert_eq!(conflict_body["error"]["code"], "SLOT_TAKEN");

        let start_10 = time::wib_date_hour_to_utc(target_date, 10).expect("valid start");
        let end_12 = time::wib_date_hour_to_utc(target_date, 12).expect("valid end");
        let stored_count = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) AS "count!"
            FROM bookings
            WHERE status IN ('pending_payment', 'confirmed')
              AND tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
            "#,
            start_10,
            end_12,
        )
        .fetch_one(&pool)
        .await
        .expect("count query should succeed");
        assert_eq!(stored_count, 1);

        // Scenario 2: Partial overlap (14:00-16:00 vs 15:00-17:00) fired simultaneously.
        let barrier_partial = Arc::new(Barrier::new(2));
        let mut partial_handles = Vec::with_capacity(2);
        for (hour, phone) in [(14, "081211112222"), (15, "081233334444")] {
            let client = client.clone();
            let barrier = Arc::clone(&barrier_partial);
            let date_str = date_str.clone();
            partial_handles.push(tokio::spawn(async move {
                barrier.wait().await;
                let resp = client
                    .post(format!("http://{addr}/api/bookings"))
                    .json(&json!({
                        "start_at": format!("{date_str}T{hour:02}:00:00+07:00"),
                        "duration_hours": 2,
                        "customer_name": "Pelanggan Overlap",
                        "customer_phone": phone,
                        "customer_email": "overlap@example.com"
                    }))
                    .send()
                    .await
                    .expect("concurrent partial overlap request should complete");
                let status = resp.status();
                let body: Value = resp.json().await.expect("valid json");
                (status, body)
            }));
        }

        let mut partial_results = Vec::with_capacity(2);
        for handle in partial_handles {
            partial_results.push(handle.await.expect("task should join"));
        }

        assert_eq!(
            partial_results
                .iter()
                .filter(|(s, _)| *s == StatusCode::CREATED)
                .count(),
            1
        );
        let partial_conflict = partial_results
            .iter()
            .find(|(s, _)| *s == StatusCode::CONFLICT)
            .expect("one partial overlap conflict");
        assert_eq!(partial_conflict.1["error"]["code"], "SLOT_TAKEN");

        let start_14 = time::wib_date_hour_to_utc(target_date, 14).expect("valid start");
        let end_17 = time::wib_date_hour_to_utc(target_date, 17).expect("valid end");
        let partial_stored = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) AS "count!"
            FROM bookings
            WHERE status IN ('pending_payment', 'confirmed')
              AND tstzrange(start_at, end_at, '[)') && tstzrange($1, $2, '[)')
            "#,
            start_14,
            end_17,
        )
        .fetch_one(&pool)
        .await
        .expect("count query should succeed");
        assert_eq!(partial_stored, 1);
        assert_eq!(midtrans_calls.load(Ordering::SeqCst), 2);

        server.abort();
        midtrans_handle.abort();
    }

    fn sign_midtrans_webhook(
        order_id: &str,
        status_code: &str,
        gross_amount: &str,
        server_key: &str,
    ) -> String {
        use sha2::{Digest, Sha512};

        hex::encode(Sha512::digest(
            format!("{order_id}{status_code}{gross_amount}{server_key}").as_bytes(),
        ))
    }

    async fn create_booking_via_api(
        client: &reqwest::Client,
        addr: SocketAddr,
        date_str: &str,
        hour: u32,
    ) -> String {
        let resp = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{date_str}T{hour:02}:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Budi Santoso",
                "customer_phone": "081234567890",
                "customer_email": "budi@example.com"
            }))
            .send()
            .await
            .expect("create booking request should complete");
        assert_eq!(resp.status(), StatusCode::CREATED);
        let body: Value = resp.json().await.expect("valid json");
        body["booking"]["code"]
            .as_str()
            .expect("booking code")
            .to_string()
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn midtrans_webhook_rejects_invalid_signature_and_handles_unknown_order(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(2);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, _, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();

        let code = create_booking_via_api(&client, addr, &date_str, 9).await;
        let order_id = format!("BK-{code}");

        // Invalid signature -> 401 UNAUTHORIZED, no DB mutation.
        let invalid_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_id,
                "status_code": "200",
                "gross_amount": "200000.00",
                "transaction_status": "settlement",
                "transaction_id": "mid-tx-bad-sig",
                "signature_key": "0000000000000000"
            }))
            .send()
            .await
            .expect("webhook request should complete");
        assert_eq!(invalid_resp.status(), StatusCode::UNAUTHORIZED);
        let err_body: Value = invalid_resp.json().await.expect("valid json");
        assert_eq!(err_body["error"]["code"], "UNAUTHORIZED");

        // Missing signature_key -> 401 UNAUTHORIZED.
        let missing_sig_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_id,
                "status_code": "200",
                "gross_amount": "200000.00",
                "transaction_status": "settlement"
            }))
            .send()
            .await
            .expect("webhook request should complete");
        assert_eq!(missing_sig_resp.status(), StatusCode::UNAUTHORIZED);

        let unchanged = sqlx::query!(
            r#"
            SELECT
                b.status::text AS "booking_status!",
                p.status::text AS "payment_status!",
                p.paid_at,
                p.raw_notification
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            code,
        )
        .fetch_one(&pool)
        .await
        .expect("booking and payment row should exist");
        assert_eq!(unchanged.booking_status, "pending_payment");
        assert_eq!(unchanged.payment_status, "pending");
        assert!(unchanged.paid_at.is_none());
        assert!(unchanged.raw_notification.is_none());

        // Unknown order_id with valid signature -> 200 { "status": "ok" }.
        let unknown_order_id = "BK-UNKNOWN999";
        let unknown_sig = sign_midtrans_webhook(
            unknown_order_id,
            "200",
            "200000.00",
            &test_config().midtrans_server_key,
        );
        let unknown_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": unknown_order_id,
                "status_code": "200",
                "gross_amount": "200000.00",
                "transaction_status": "settlement",
                "signature_key": unknown_sig
            }))
            .send()
            .await
            .expect("unknown order webhook should complete");
        assert_eq!(unknown_resp.status(), StatusCode::OK);
        let unknown_body: Value = unknown_resp.json().await.expect("valid json");
        assert_eq!(unknown_body, json!({ "status": "ok" }));

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn midtrans_webhook_settlement_and_duplicate_notifications_are_idempotent(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(2);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, _, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();
        let server_key = test_config().midtrans_server_key;

        let code = create_booking_via_api(&client, addr, &date_str, 11).await;
        let order_id = format!("BK-{code}");

        // 1. Intermediate "pending" webhook saves raw_notification without changing booking status.
        let pending_sig = sign_midtrans_webhook(&order_id, "201", "200000.00", &server_key);
        let pending_payload = json!({
            "order_id": order_id,
            "status_code": "201",
            "gross_amount": "200000.00",
            "transaction_status": "pending",
            "transaction_id": "mid-tx-notif-pending",
            "signature_key": pending_sig
        });
        let pending_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&pending_payload)
            .send()
            .await
            .expect("pending webhook should succeed");
        assert_eq!(pending_resp.status(), StatusCode::OK);

        let after_pending = sqlx::query!(
            r#"
            SELECT
                b.status::text AS "booking_status!",
                p.status::text AS "payment_status!",
                p.paid_at,
                p.raw_notification
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            code,
        )
        .fetch_one(&pool)
        .await
        .expect("booking row");
        assert_eq!(after_pending.booking_status, "pending_payment");
        assert_eq!(after_pending.payment_status, "pending");
        assert!(after_pending.paid_at.is_none());
        assert_eq!(after_pending.raw_notification, Some(pending_payload));

        // 2. First "settlement" webhook confirms booking, sets paid_at, stores raw_notification.
        let settle_sig = sign_midtrans_webhook(&order_id, "200", "200000.00", &server_key);
        let settle_payload = json!({
            "order_id": order_id,
            "status_code": "200",
            "gross_amount": "200000.00",
            "transaction_status": "settlement",
            "transaction_id": "mid-tx-settled-1",
            "payment_type": "qris",
            "signature_key": settle_sig
        });
        let settle_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&settle_payload)
            .send()
            .await
            .expect("settlement webhook should succeed");
        assert_eq!(settle_resp.status(), StatusCode::OK);
        assert_eq!(
            settle_resp.json::<Value>().await.expect("valid json"),
            json!({ "status": "ok" })
        );

        let after_settle = sqlx::query!(
            r#"
            SELECT
                b.status::text AS "booking_status!",
                p.status::text AS "payment_status!",
                p.midtrans_transaction_id,
                p.paid_at,
                p.raw_notification
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            code,
        )
        .fetch_one(&pool)
        .await
        .expect("settled row");
        assert_eq!(after_settle.booking_status, "confirmed");
        assert_eq!(after_settle.payment_status, "settlement");
        assert_eq!(
            after_settle.midtrans_transaction_id.as_deref(),
            Some("mid-tx-settled-1")
        );
        let first_paid_at = after_settle.paid_at.expect("paid_at should be set");
        assert_eq!(after_settle.raw_notification, Some(settle_payload.clone()));

        // GET /api/bookings/{code} reflects confirmed & hides QR data.
        let status_resp = client
            .get(format!("http://{addr}/api/bookings/{code}"))
            .send()
            .await
            .expect("get booking should succeed");
        assert_eq!(status_resp.status(), StatusCode::OK);
        let status_body: Value = status_resp.json().await.expect("valid json");
        assert_eq!(status_body["booking"]["status"], "confirmed");
        assert_eq!(status_body["payment"]["status"], "settlement");
        assert!(status_body["payment"]["qr_url"].is_null());
        assert!(status_body["payment"]["qr_string"].is_null());
        assert!(status_body["payment"]["paid_at"].is_string());

        // 3. Duplicate "settlement" and subsequent late "expire" webhook are idempotent no-ops.
        let dup_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&settle_payload)
            .send()
            .await
            .expect("duplicate webhook should succeed");
        assert_eq!(dup_resp.status(), StatusCode::OK);

        let late_expire_sig = sign_midtrans_webhook(&order_id, "202", "200000.00", &server_key);
        let late_expire_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_id,
                "status_code": "202",
                "gross_amount": "200000.00",
                "transaction_status": "expire",
                "signature_key": late_expire_sig
            }))
            .send()
            .await
            .expect("late expire webhook should succeed");
        assert_eq!(late_expire_resp.status(), StatusCode::OK);

        let after_dups = sqlx::query!(
            r#"
            SELECT
                b.status::text AS "booking_status!",
                p.status::text AS "payment_status!",
                p.paid_at
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            code,
        )
        .fetch_one(&pool)
        .await
        .expect("row after duplicates");
        assert_eq!(after_dups.booking_status, "confirmed");
        assert_eq!(after_dups.payment_status, "settlement");
        assert_eq!(after_dups.paid_at, Some(first_paid_at));

        // Settlement scheduled 6 notifications (confirmed, H-1, 2h across WA+email) and duplicates did not multiply them.
        let scheduled_notifications = sqlx::query!(
            r#"
            SELECT
                n.channel::text AS "channel!",
                n.type::text AS "notification_type!",
                n.status::text AS "status!",
                n.recipient
            FROM notifications n
            INNER JOIN bookings b ON b.id = n.booking_id
            WHERE b.code = $1
            ORDER BY n.type, n.channel
            "#,
            code,
        )
        .fetch_all(&pool)
        .await
        .expect("scheduled notifications");
        assert_eq!(scheduled_notifications.len(), 6);
        assert!(
            scheduled_notifications
                .iter()
                .all(|n| n.status == "pending")
        );
        assert!(
            scheduled_notifications
                .iter()
                .any(|n| n.channel == "whatsapp"
                    && n.notification_type == "booking_confirmed"
                    && n.recipient == "6281234567890")
        );
        assert!(scheduled_notifications.iter().any(|n| n.channel == "email"
            && n.notification_type == "reminder_h1"
            && n.recipient == "budi@example.com"));
        assert!(
            scheduled_notifications
                .iter()
                .any(|n| n.channel == "whatsapp" && n.notification_type == "reminder_2h")
        );

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn midtrans_webhook_expire_cancel_deny_map_statuses_and_free_slots(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(3);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, _, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();
        let server_key = test_config().midtrans_server_key;

        for (hour, midtrans_status, expected_payment_status, expected_booking_status) in [
            (9, "expire", "expire", "expired"),
            (12, "cancel", "cancel", "cancelled"),
            (15, "deny", "deny", "cancelled"),
        ] {
            let code = create_booking_via_api(&client, addr, &date_str, hour).await;
            let order_id = format!("BK-{code}");
            let status_code = if midtrans_status == "deny" {
                "202"
            } else {
                "200"
            };
            let sig = sign_midtrans_webhook(&order_id, status_code, "200000.00", &server_key);
            let payload = json!({
                "order_id": order_id,
                "status_code": status_code,
                "gross_amount": "200000.00",
                "transaction_status": midtrans_status,
                "transaction_id": format!("mid-tx-{midtrans_status}"),
                "signature_key": sig
            });

            let resp = client
                .post(format!("http://{addr}/api/payments/midtrans/notification"))
                .json(&payload)
                .send()
                .await
                .expect("webhook should complete");
            assert_eq!(resp.status(), StatusCode::OK);
            assert_eq!(
                resp.json::<Value>().await.expect("valid json"),
                json!({ "status": "ok" })
            );

            let row = sqlx::query!(
                r#"
                SELECT
                    b.status::text AS "booking_status!",
                    b.cancelled_at,
                    p.status::text AS "payment_status!",
                    p.paid_at,
                    p.raw_notification
                FROM bookings b
                INNER JOIN payments p ON p.booking_id = b.id
                WHERE b.code = $1
                "#,
                code,
            )
            .fetch_one(&pool)
            .await
            .expect("booking and payment row");

            assert_eq!(row.payment_status, expected_payment_status);
            assert_eq!(row.booking_status, expected_booking_status);
            assert!(row.paid_at.is_none());
            assert_eq!(row.raw_notification, Some(payload));
            if expected_booking_status == "cancelled" {
                assert!(row.cancelled_at.is_some());
            } else {
                assert!(row.cancelled_at.is_none());
            }

            // Late settlement for an already finalized expired/cancelled booking must stay ignored.
            let late_sig = sign_midtrans_webhook(&order_id, "200", "200000.00", &server_key);
            let late_resp = client
                .post(format!("http://{addr}/api/payments/midtrans/notification"))
                .json(&json!({
                    "order_id": order_id,
                    "status_code": "200",
                    "gross_amount": "200000.00",
                    "transaction_status": "settlement",
                    "signature_key": late_sig
                }))
                .send()
                .await
                .expect("late settlement webhook should complete");
            assert_eq!(late_resp.status(), StatusCode::OK);

            let unchanged = sqlx::query!(
                r#"
                SELECT b.status::text AS "booking_status!", p.status::text AS "payment_status!"
                FROM bookings b
                INNER JOIN payments p ON p.booking_id = b.id
                WHERE b.code = $1
                "#,
                code,
            )
            .fetch_one(&pool)
            .await
            .expect("row after late settlement");
            assert_eq!(unchanged.booking_status, expected_booking_status);
            assert_eq!(unchanged.payment_status, expected_payment_status);

            // Slot is now free for a new booking.
            let _rebooked = create_booking_via_api(&client, addr, &date_str, hour).await;
        }

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn expire_bookings_job_expires_overdue_payments_and_releases_slot(pool: PgPool) {
        let target_date = time::today_wib(Utc::now()) + Duration::days(4);
        let date_str = target_date.format("%Y-%m-%d").to_string();
        let (midtrans_url, _, midtrans_handle) = spawn_mock_midtrans_ok().await;
        let (addr, server) = spawn_test_server_with_midtrans(pool.clone(), &midtrans_url).await;
        let client = reqwest::Client::new();
        let server_key = test_config().midtrans_server_key;

        // 1. Create three bookings: overdue pending, active non-overdue pending, and confirmed.
        let overdue_code = create_booking_via_api(&client, addr, &date_str, 9).await;
        let fresh_code = create_booking_via_api(&client, addr, &date_str, 12).await;
        let confirmed_code = create_booking_via_api(&client, addr, &date_str, 15).await;

        // Confirm the third booking via webhook so it has a settled payment, and backdate its expires_at too.
        let confirmed_order_id = format!("BK-{confirmed_code}");
        let settle_sig =
            sign_midtrans_webhook(&confirmed_order_id, "200", "200000.00", &server_key);
        let settle_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": confirmed_order_id,
                "status_code": "200",
                "gross_amount": "200000.00",
                "transaction_status": "settlement",
                "signature_key": settle_sig
            }))
            .send()
            .await
            .expect("settlement webhook should succeed");
        assert_eq!(settle_resp.status(), StatusCode::OK);

        // Simulate 16 minutes passing for the overdue booking (and even confirmed booking).
        sqlx::query!(
            r#"
            UPDATE bookings
            SET expires_at = now() - interval '1 minute'
            WHERE code IN ($1, $2)
            "#,
            overdue_code,
            confirmed_code,
        )
        .execute(&pool)
        .await
        .expect("backdate expires_at");

        // While overdue booking is still pending_payment, the slot remains blocked.
        let conflict_before = client
            .post(format!("http://{addr}/api/bookings"))
            .json(&json!({
                "start_at": format!("{date_str}T09:00:00+07:00"),
                "duration_hours": 2,
                "customer_name": "Siti Aminah",
                "customer_phone": "081299998888",
                "customer_email": "siti@example.com"
            }))
            .send()
            .await
            .expect("conflict request should complete");
        assert_eq!(conflict_before.status(), StatusCode::CONFLICT);

        // Run expire job service.
        let expired_count = crate::services::booking::expire_overdue_bookings(&pool)
            .await
            .expect("expire job should succeed");
        assert_eq!(expired_count, 1);

        // Overdue booking -> expired and its payment -> expire.
        let overdue_row = sqlx::query!(
            r#"
            SELECT b.status::text AS "booking_status!", p.status::text AS "payment_status!"
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            overdue_code,
        )
        .fetch_one(&pool)
        .await
        .expect("overdue row");
        assert_eq!(overdue_row.booking_status, "expired");
        assert_eq!(overdue_row.payment_status, "expire");

        // Fresh pending booking and confirmed booking remain untouched.
        let fresh_row = sqlx::query!(
            r#"
            SELECT b.status::text AS "booking_status!", p.status::text AS "payment_status!"
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            fresh_code,
        )
        .fetch_one(&pool)
        .await
        .expect("fresh row");
        assert_eq!(fresh_row.booking_status, "pending_payment");
        assert_eq!(fresh_row.payment_status, "pending");

        let confirmed_row = sqlx::query!(
            r#"
            SELECT b.status::text AS "booking_status!", p.status::text AS "payment_status!"
            FROM bookings b
            INNER JOIN payments p ON p.booking_id = b.id
            WHERE b.code = $1
            "#,
            confirmed_code,
        )
        .fetch_one(&pool)
        .await
        .expect("confirmed row");
        assert_eq!(confirmed_row.booking_status, "confirmed");
        assert_eq!(confirmed_row.payment_status, "settlement");

        // Public status endpoint reflects expired & masks QR fields.
        let status_resp = client
            .get(format!("http://{addr}/api/bookings/{overdue_code}"))
            .send()
            .await
            .expect("get expired booking");
        assert_eq!(status_resp.status(), StatusCode::OK);
        let status_body: Value = status_resp.json().await.expect("valid json");
        assert_eq!(status_body["booking"]["status"], "expired");
        assert_eq!(status_body["payment"]["status"], "expire");
        assert!(status_body["payment"]["qr_url"].is_null());
        assert!(status_body["payment"]["qr_string"].is_null());

        // Slot 09:00-11:00 is now available and can be booked again.
        let _rebooked = create_booking_via_api(&client, addr, &date_str, 9).await;

        server.abort();
        midtrans_handle.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn midtrans_webhook_skips_h1_and_2h_reminders_when_booking_is_near(pool: PgPool) {
        let (addr, server) = spawn_test_server(pool.clone()).await;
        let client = reqwest::Client::new();
        let server_key = test_config().midtrans_server_key;

        // 1. Booking 10h ahead (< 24h, > 2h): schedules booking_confirmed + reminder_2h (4 rows), skips reminder_h1.
        let code_10h = "NEAR10H001";
        let start_10h = Utc::now() + Duration::hours(10);
        let end_10h = start_10h + Duration::hours(2);
        let booking_10h_id = sqlx::query_scalar!(
            r#"
            INSERT INTO bookings (
                code, customer_name, customer_phone, customer_email,
                start_at, end_at, duration_hours, total_amount, status, expires_at
            )
            VALUES (
                $1, 'Budi Santoso', '6281234567890', 'budi@example.com',
                $2, $3, 2, 200000, 'pending_payment', now() + interval '15 minutes'
            )
            RETURNING id
            "#,
            code_10h,
            start_10h,
            end_10h,
        )
        .fetch_one(&pool)
        .await
        .expect("insert 10h booking");

        let order_10h = format!("BK-{code_10h}");
        sqlx::query!(
            r#"
            INSERT INTO payments (booking_id, midtrans_order_id, gross_amount, expires_at)
            VALUES ($1, $2, 200000, now() + interval '15 minutes')
            "#,
            booking_10h_id,
            order_10h,
        )
        .execute(&pool)
        .await
        .expect("insert 10h payment");

        let sig_10h = sign_midtrans_webhook(&order_10h, "200", "200000.00", &server_key);
        let resp_10h = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_10h,
                "status_code": "200",
                "gross_amount": "200000.00",
                "transaction_status": "settlement",
                "signature_key": sig_10h
            }))
            .send()
            .await
            .expect("10h settlement webhook");
        assert_eq!(resp_10h.status(), StatusCode::OK);

        let types_10h = sqlx::query_scalar!(
            r#"SELECT DISTINCT type::text AS "t!" FROM notifications WHERE booking_id = $1 ORDER BY 1"#,
            booking_10h_id
        )
        .fetch_all(&pool)
        .await
        .expect("10h notification types");
        assert_eq!(types_10h, vec!["booking_confirmed", "reminder_2h"]);

        // 2. Booking 90m ahead (< 2h): schedules only booking_confirmed (2 rows), skips reminder_h1 & reminder_2h.
        let code_90m = "NEAR90M001";
        let start_90m = Utc::now() + Duration::minutes(90);
        let end_90m = start_90m + Duration::hours(1);
        let booking_90m_id = sqlx::query_scalar!(
            r#"
            INSERT INTO bookings (
                code, customer_name, customer_phone, customer_email,
                start_at, end_at, duration_hours, total_amount, status, expires_at
            )
            VALUES (
                $1, 'Siti Aminah', '6289876543210', 'siti@example.com',
                $2, $3, 1, 100000, 'pending_payment', now() + interval '15 minutes'
            )
            RETURNING id
            "#,
            code_90m,
            start_90m,
            end_90m,
        )
        .fetch_one(&pool)
        .await
        .expect("insert 90m booking");

        let order_90m = format!("BK-{code_90m}");
        sqlx::query!(
            r#"
            INSERT INTO payments (booking_id, midtrans_order_id, gross_amount, expires_at)
            VALUES ($1, $2, 100000, now() + interval '15 minutes')
            "#,
            booking_90m_id,
            order_90m,
        )
        .execute(&pool)
        .await
        .expect("insert 90m payment");

        let sig_90m = sign_midtrans_webhook(&order_90m, "200", "100000.00", &server_key);
        let resp_90m = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_90m,
                "status_code": "200",
                "gross_amount": "100000.00",
                "transaction_status": "settlement",
                "signature_key": sig_90m
            }))
            .send()
            .await
            .expect("90m settlement webhook");
        assert_eq!(resp_90m.status(), StatusCode::OK);

        let rows_90m = sqlx::query_scalar!(
            r#"SELECT type::text AS "t!" FROM notifications WHERE booking_id = $1 ORDER BY 1"#,
            booking_90m_id
        )
        .fetch_all(&pool)
        .await
        .expect("90m notification types");
        assert_eq!(rows_90m, vec!["booking_confirmed", "booking_confirmed"]);

        server.abort();
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn midtrans_webhook_uses_dedicated_signature_key_when_configured(pool: PgPool) {
        let mut config = test_config();
        config.midtrans_signature_key = Some("SB-Mid-signature-secret-only".to_string());
        let server_key = config.midtrans_server_key.clone();
        let signature_secret = config
            .midtrans_signature_key
            .clone()
            .expect("signature secret");

        let (addr, server) = spawn_test_server_with_config(pool.clone(), config).await;
        let client = reqwest::Client::new();

        let code = "SIGKEY0001";
        let start_at = Utc::now() + Duration::hours(48);
        let end_at = start_at + Duration::hours(1);
        let booking_id = sqlx::query_scalar!(
            r#"
            INSERT INTO bookings (
                code, customer_name, customer_phone, customer_email,
                start_at, end_at, duration_hours, total_amount, status, expires_at
            )
            VALUES (
                $1, 'Budi Santoso', '6281234567890', 'budi@example.com',
                $2, $3, 1, 100000, 'pending_payment', now() + interval '15 minutes'
            )
            RETURNING id
            "#,
            code,
            start_at,
            end_at,
        )
        .fetch_one(&pool)
        .await
        .expect("insert booking");

        let order_id = format!("BK-{code}");
        sqlx::query!(
            r#"
            INSERT INTO payments (booking_id, midtrans_order_id, gross_amount, expires_at)
            VALUES ($1, $2, 100000, now() + interval '15 minutes')
            "#,
            booking_id,
            order_id,
        )
        .execute(&pool)
        .await
        .expect("insert payment");

        // Signed with Server Key instead of dedicated Signature Secret Key -> 401.
        let wrong_sig = sign_midtrans_webhook(&order_id, "200", "100000.00", &server_key);
        let wrong_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_id,
                "status_code": "200",
                "gross_amount": "100000.00",
                "transaction_status": "settlement",
                "signature_key": wrong_sig
            }))
            .send()
            .await
            .expect("wrong sig webhook");
        assert_eq!(wrong_resp.status(), StatusCode::UNAUTHORIZED);

        // Signed with dedicated Signature Secret Key -> 200 and confirms booking.
        let valid_sig = sign_midtrans_webhook(&order_id, "200", "100000.00", &signature_secret);
        let valid_resp = client
            .post(format!("http://{addr}/api/payments/midtrans/notification"))
            .json(&json!({
                "order_id": order_id,
                "status_code": "200",
                "gross_amount": "100000.00",
                "transaction_status": "settlement",
                "signature_key": valid_sig
            }))
            .send()
            .await
            .expect("valid sig webhook");
        assert_eq!(valid_resp.status(), StatusCode::OK);

        let status = sqlx::query_scalar!(
            r#"SELECT status::text AS "status!" FROM bookings WHERE id = $1"#,
            booking_id
        )
        .fetch_one(&pool)
        .await
        .expect("booking status");
        assert_eq!(status, "confirmed");

        server.abort();
    }
}
