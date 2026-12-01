use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::routing::get;
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;

pub mod availability;
pub mod health;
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
        .with_state(state)
        .layer(timeout)
        .layer(trace)
        .layer(cors))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use chrono::{Duration, NaiveDate, Utc};
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use sqlx::postgres::PgPoolOptions;
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::config::Config;
    use crate::util::time;

    fn test_config() -> Config {
        Config {
            app_env: "test".to_string(),
            backend_port: 0,
            frontend_origin: "http://localhost:5173".to_string(),
            public_base_url: "http://localhost:5173".to_string(),
            admin_token: "test-admin-token".to_string(),
            database_url: "postgres://studio:studio@localhost:5432/studio_booking".to_string(),
            midtrans_server_key: String::new(),
            midtrans_is_production: false,
            fonnte_token: String::new(),
            resend_api_key: String::new(),
            email_from: "Studio <no-reply@example.com>".to_string(),
        }
    }

    async fn spawn_test_server(pool: PgPool) -> (SocketAddr, JoinHandle<()>) {
        let state = AppState::new(pool, test_config()).expect("state should construct");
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
}
