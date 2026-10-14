//! Server-side Cloudflare Turnstile verification.
//!
//! The frontend renders a Turnstile widget and sends the resulting
//! `cf_turnstile_token` with registration, password-reset, login, and
//! business-lead requests. Without server-side verification that token is
//! decorative — a bot can omit it (or send garbage) and the backend would still
//! accept the request. This module calls Cloudflare's `siteverify` endpoint with
//! the secret key to confirm the token is genuine.
//!
//! ## Configuration
//! Set `AGON_TURNSTILE_SECRET_KEY` to the Turnstile **secret** key — NOT the public
//! `AGON_TURNSTILE_SITE_KEY` that is baked into the frontend HTML. The two are a
//! pair: enabling the secret here without the site key in the frontend build (or
//! vice-versa) will block legitimate users, so set both together.
//!
//! ## Fail policy
//! - Secret unset  → verification skipped (fail-open) so unprovisioned
//!   environments keep working.
//! - `success:false` from Cloudflare → rejected (fail-closed); this is a real
//!   verdict that a bot/replayed token would hit.
//! - Network/decode error talking to Cloudflare → allowed (fail-open) so a
//!   transient Cloudflare outage cannot lock everyone out of registration.

use std::time::Duration;

const SITEVERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const SITEVERIFY_TIMEOUT: Duration = Duration::from_secs(8);

/// The configured Turnstile secret key, or `None` when verification is disabled.
/// Read once and cached for the process lifetime.
fn secret_key() -> Option<&'static str> {
    use std::sync::OnceLock;
    static SECRET: OnceLock<Option<String>> = OnceLock::new();
    SECRET
        .get_or_init(|| {
            std::env::var("AGON_TURNSTILE_SECRET_KEY")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        })
        .as_deref()
}

/// Whether server-side captcha verification is active (i.e. a secret is set).
pub fn is_enabled() -> bool {
    secret_key().is_some()
}

/// Verify a Turnstile token.
///
/// Returns `Ok(())` when the captcha passes, when verification is disabled, or
/// when Cloudflare is unreachable. Returns `Err(public_message)` when a token is
/// required but missing, or when Cloudflare actively rejects it.
pub async fn verify(token: Option<&str>, remote_ip: Option<&str>) -> Result<(), String> {
    let Some(secret) = secret_key() else {
        return Ok(()); // verification disabled — fail-open
    };

    let token = token.map(str::trim).filter(|value| !value.is_empty());
    let Some(token) = token else {
        return Err("Captcha verification is required.".to_string());
    };

    let mut form: Vec<(&str, &str)> = vec![("secret", secret), ("response", token)];
    if let Some(ip) = remote_ip.map(str::trim).filter(|value| !value.is_empty()) {
        form.push(("remoteip", ip));
    }

    let request = reqwest::Client::new()
        .post(SITEVERIFY_URL)
        .timeout(SITEVERIFY_TIMEOUT)
        .form(&form)
        .send()
        .await;

    let response = match request {
        Ok(response) => response,
        Err(err) => {
            // Cloudflare unreachable: fail-open to preserve availability.
            eprintln!("[turnstile] siteverify request failed, allowing request: {err}");
            return Ok(());
        }
    };

    #[derive(serde::Deserialize)]
    struct SiteVerifyResponse {
        success: bool,
        #[serde(rename = "error-codes", default)]
        error_codes: Vec<String>,
    }

    match response.json::<SiteVerifyResponse>().await {
        Ok(outcome) if outcome.success => Ok(()),
        Ok(outcome) => {
            eprintln!(
                "[turnstile] verification rejected error_codes={:?}",
                outcome.error_codes
            );
            Err("Captcha verification failed. Please try again.".to_string())
        }
        Err(err) => {
            // Malformed response: fail-open rather than lock users out.
            eprintln!("[turnstile] siteverify decode failed, allowing request: {err}");
            Ok(())
        }
    }
}
