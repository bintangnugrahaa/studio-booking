use std::env;
use std::fmt;

use anyhow::{Context, bail};
use axum::http::HeaderValue;

/// Application configuration loaded from environment variables at startup.
#[derive(Clone)]
#[allow(dead_code)] // Fields are consumed across payment, notification, and admin tasks.
pub struct Config {
    pub app_env: String,
    pub backend_port: u16,
    pub frontend_origin: String,
    pub public_base_url: String,
    pub admin_token: String,
    pub database_url: String,
    pub midtrans_server_key: String,
    pub midtrans_signature_key: Option<String>,
    pub midtrans_is_production: bool,
    pub fonnte_token: String,
    pub resend_api_key: String,
    pub email_from: String,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("app_env", &self.app_env)
            .field("backend_port", &self.backend_port)
            .field("frontend_origin", &self.frontend_origin)
            .field("public_base_url", &self.public_base_url)
            .field("admin_token", &"[REDACTED]")
            .field("database_url", &"[REDACTED]")
            .field("midtrans_server_key", &"[REDACTED]")
            .field("midtrans_signature_key", &"[REDACTED]")
            .field("midtrans_is_production", &self.midtrans_is_production)
            .field("fonnte_token", &"[REDACTED]")
            .field("resend_api_key", &"[REDACTED]")
            .field("email_from", &self.email_from)
            .finish()
    }
}

impl Config {
    /// Load and validate application configuration from process environment variables.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    #[allow(dead_code)] // Used by runtime environment checks in upcoming tasks.
    pub fn is_production(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("production")
    }

    /// Return the secret used to verify Midtrans webhook `signature_key`.
    ///
    /// Uses `MIDTRANS_SIGNATURE_KEY` when configured (for dashboards with a dedicated
    /// Signature Secret Key), falling back to `MIDTRANS_SERVER_KEY`.
    pub fn midtrans_webhook_secret(&self) -> &str {
        self.midtrans_signature_key
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.midtrans_server_key)
    }

    fn from_lookup<F>(lookup: F) -> anyhow::Result<Self>
    where
        F: Fn(&str) -> Option<String>,
    {
        let app_env =
            optional_non_empty(&lookup, "APP_ENV").unwrap_or_else(|| "development".to_string());
        let is_production = app_env.eq_ignore_ascii_case("production");

        let backend_port = match optional_non_empty(&lookup, "BACKEND_PORT") {
            Some(raw) => {
                let port: u16 = raw.parse().with_context(|| {
                    format!("Invalid BACKEND_PORT '{raw}': expected a port number (1-65535)")
                })?;
                if port == 0 {
                    bail!("Invalid BACKEND_PORT '0': expected a port number (1-65535)");
                }
                port
            }
            None => 8080,
        };

        let frontend_origin = required_non_empty(&lookup, "FRONTEND_ORIGIN")?;
        HeaderValue::from_str(&frontend_origin).with_context(|| {
            format!(
                "Invalid FRONTEND_ORIGIN '{frontend_origin}': must be a valid HTTP header value"
            )
        })?;

        let public_base_url = required_non_empty(&lookup, "PUBLIC_BASE_URL")?;
        let admin_token = required_non_empty(&lookup, "ADMIN_TOKEN")?;
        let database_url = required_non_empty(&lookup, "DATABASE_URL")?;
        let email_from = required_non_empty(&lookup, "EMAIL_FROM")?;

        let midtrans_is_production = match optional_non_empty(&lookup, "MIDTRANS_IS_PRODUCTION") {
            Some(raw) => parse_bool(&raw, "MIDTRANS_IS_PRODUCTION")?,
            None => false,
        };

        let midtrans_server_key =
            integration_secret(&lookup, "MIDTRANS_SERVER_KEY", is_production)?;
        let midtrans_signature_key = optional_non_empty(&lookup, "MIDTRANS_SIGNATURE_KEY");
        let fonnte_token = integration_secret(&lookup, "FONNTE_TOKEN", is_production)?;
        let resend_api_key = integration_secret(&lookup, "RESEND_API_KEY", is_production)?;

        Ok(Self {
            app_env,
            backend_port,
            frontend_origin,
            public_base_url,
            admin_token,
            database_url,
            midtrans_server_key,
            midtrans_signature_key,
            midtrans_is_production,
            fonnte_token,
            resend_api_key,
            email_from,
        })
    }
}

fn required_non_empty<F>(lookup: &F, key: &str) -> anyhow::Result<String>
where
    F: Fn(&str) -> Option<String>,
{
    match lookup(key).map(|v| v.trim().to_string()) {
        Some(val) if !val.is_empty() => Ok(val),
        _ => bail!("Missing or empty required environment variable: {key}"),
    }
}

fn optional_non_empty<F>(lookup: &F, key: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    lookup(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn integration_secret<F>(lookup: &F, key: &str, required: bool) -> anyhow::Result<String>
where
    F: Fn(&str) -> Option<String>,
{
    if required {
        required_non_empty(lookup, key)
    } else {
        Ok(optional_non_empty(lookup, key).unwrap_or_default())
    }
}

fn parse_bool(raw: &str, key: &str) -> anyhow::Result<bool> {
    match raw.to_ascii_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => bail!("Invalid {key} '{raw}': expected 'true' or 'false'"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn base_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            ("APP_ENV", "development"),
            ("BACKEND_PORT", "8080"),
            ("FRONTEND_ORIGIN", "http://localhost:5173"),
            ("PUBLIC_BASE_URL", "http://localhost:5173"),
            ("ADMIN_TOKEN", "secret-admin-token"),
            (
                "DATABASE_URL",
                "postgres://studio:studio@localhost:5432/studio_booking",
            ),
            ("MIDTRANS_IS_PRODUCTION", "false"),
            ("EMAIL_FROM", "Studio <no-reply@example.com>"),
        ])
    }

    fn lookup_map<'a>(
        map: &'a HashMap<&'static str, &'static str>,
    ) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| map.get(key).map(|v| (*v).to_string())
    }

    #[test]
    fn loads_valid_development_config_with_empty_provider_keys() {
        let env = base_env();
        let cfg = Config::from_lookup(lookup_map(&env)).expect("valid dev config should load");

        assert_eq!(cfg.backend_port, 8080);
        assert!(!cfg.is_production());
        assert!(!cfg.midtrans_is_production);
        assert!(cfg.midtrans_server_key.is_empty());
    }

    #[test]
    fn fails_when_required_variable_is_missing() {
        for required in [
            "DATABASE_URL",
            "ADMIN_TOKEN",
            "FRONTEND_ORIGIN",
            "PUBLIC_BASE_URL",
            "EMAIL_FROM",
        ] {
            let mut env = base_env();
            env.remove(required);

            let err = Config::from_lookup(lookup_map(&env)).unwrap_err();
            assert!(
                err.to_string().contains(required),
                "expected error to mention {required}, got: {err}"
            );
        }
    }

    #[test]
    fn fails_on_invalid_port_or_bool() {
        let mut env = base_env();
        env.insert("BACKEND_PORT", "not-a-port");
        let err = Config::from_lookup(lookup_map(&env)).unwrap_err();
        assert!(err.to_string().contains("BACKEND_PORT"));

        let mut env = base_env();
        env.insert("MIDTRANS_IS_PRODUCTION", "yes");
        let err = Config::from_lookup(lookup_map(&env)).unwrap_err();
        assert!(err.to_string().contains("MIDTRANS_IS_PRODUCTION"));
    }

    #[test]
    fn requires_provider_keys_in_production() {
        let mut env = base_env();
        env.insert("APP_ENV", "production");
        let err = Config::from_lookup(lookup_map(&env)).unwrap_err();
        assert!(err.to_string().contains("MIDTRANS_SERVER_KEY"));

        env.insert("MIDTRANS_SERVER_KEY", "mid-key");
        env.insert("FONNTE_TOKEN", "fonnte-key");
        env.insert("RESEND_API_KEY", "resend-key");
        let cfg = Config::from_lookup(lookup_map(&env)).expect("valid prod config should load");
        assert!(cfg.is_production());
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let mut env = base_env();
        env.insert("MIDTRANS_SERVER_KEY", "super-secret-midtrans");
        env.insert("MIDTRANS_SIGNATURE_KEY", "super-secret-signature");
        let cfg = Config::from_lookup(lookup_map(&env)).expect("config should load");
        let dbg = format!("{cfg:?}");

        assert!(!dbg.contains("secret-admin-token"));
        assert!(!dbg.contains("super-secret-midtrans"));
        assert!(!dbg.contains("super-secret-signature"));
        assert!(!dbg.contains("postgres://"));
    }

    #[test]
    fn midtrans_webhook_secret_prefers_signature_key_and_falls_back_to_server_key() {
        let mut env = base_env();
        env.insert("MIDTRANS_SERVER_KEY", "server-key-only");
        let cfg_without_sig = Config::from_lookup(lookup_map(&env)).expect("config without sig");
        assert_eq!(cfg_without_sig.midtrans_signature_key, None);
        assert_eq!(cfg_without_sig.midtrans_webhook_secret(), "server-key-only");

        env.insert("MIDTRANS_SIGNATURE_KEY", "dedicated-signature-key");
        let cfg_with_sig = Config::from_lookup(lookup_map(&env)).expect("config with sig");
        assert_eq!(
            cfg_with_sig.midtrans_signature_key.as_deref(),
            Some("dedicated-signature-key")
        );
        assert_eq!(
            cfg_with_sig.midtrans_webhook_secret(),
            "dedicated-signature-key"
        );
    }
}
