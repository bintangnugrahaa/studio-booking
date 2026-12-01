use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::routing::get;
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;

pub mod health;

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
        .with_state(state)
        .layer(timeout)
        .layer(trace)
        .layer(cors))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use sqlx::postgres::PgPoolOptions;
    use tokio::net::TcpListener;

    use super::*;
    use crate::config::Config;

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

    #[tokio::test]
    async fn health_endpoint_returns_ok_and_cors_header() {
        let pool = PgPoolOptions::new()
            .connect_lazy(&test_config().database_url)
            .expect("lazy pool should construct");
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
}
