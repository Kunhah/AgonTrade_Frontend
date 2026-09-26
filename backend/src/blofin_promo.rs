//! BloFin sponsorship promo — verify a user's BloFin API key, grant a month of Pro.
//!
//! This module owns the BloFin I/O and the HTTP surface; [`crate::auth`] owns
//! the entitlement arithmetic (`redeem_blofin_promo`, `apply_pending_blofin_credits`).
//!
//! **The submitted key is verified and discarded — never stored.** The promo
//! only needs to prove the account exists and belongs to the redeemer; keeping a
//! trading secret we were handed for a coupon would be an unforced liability.
//! Users who want to *trade* on BloFin add the key through the credential vault,
//! which is a separate, deliberate action.
//!
//! Two BloFin calls back this:
//! - `GET /api/v1/user/query-apikey` — proves the key is real and yields `uid`,
//!   the BloFin account id. That uid (not our user id) is the anti-abuse key:
//!   one free month per BloFin account, so one key can't mint a month from
//!   every throwaway signup.
//! - `GET /api/v1/affiliate/invitees?uid=…` — signed with OUR affiliate key,
//!   confirms the account actually registered under our referral link. This is
//!   what the sponsor pays for. If the affiliate credentials aren't configured
//!   the check is SKIPPED and logged loudly (fail-open), so the promo can ship
//!   before the affiliate key exists.
//!
//! Note the affiliate endpoints answer `code: 200`, while trading/user endpoints
//! answer `code: "0"`. Different envelopes on the same host.

use std::sync::Arc;

use axum::{
    http::{HeaderMap, StatusCode},
    response::Json,
    Extension,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::auth::{AuthService, BlofinPromoOutcome, BlofinPromoStatus};
use crate::contexts::identity::domain::map_auth_error_public;
use crate::extract_auth_token;

const BLOFIN_REST: &str = "https://openapi.blofin.com";
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, Deserialize)]
pub struct BlofinRedeemRequest {
    pub api_key: String,
    pub secret_key: String,
    pub passphrase: String,
}

#[derive(Debug, Serialize)]
pub struct BlofinRedeemResponse {
    pub success: bool,
    pub message: String,
    #[serde(flatten)]
    pub outcome: BlofinPromoOutcome,
}

/// Whether the promo is switched on at all, so the UI can hide itself once the
/// sponsorship ends without needing a deploy.
pub fn promo_enabled() -> bool {
    std::env::var("BLOFIN_PROMO_ENABLED")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

fn affiliate_credentials() -> Option<(String, String, String)> {
    let key = std::env::var("BLOFIN_AFFILIATE_API_KEY").ok()?;
    let secret = std::env::var("BLOFIN_AFFILIATE_SECRET_KEY").ok()?;
    let passphrase = std::env::var("BLOFIN_AFFILIATE_PASSPHRASE").ok()?;
    let creds = (key, secret, passphrase);
    (!creds.0.trim().is_empty() && !creds.1.trim().is_empty()).then_some(creds)
}

/// `ACCESS-SIGN` = base64(ASCII-hex(HMAC-SHA256(path+method+timestamp+nonce+body))).
///
/// BloFin base64-encodes the *hex string* of the digest, not the raw digest, and
/// the prehash leads with the path. Base64-ing the raw digest (the OKX/Bitget
/// convention) produces a well-formed signature that is always rejected.
fn sign(
    secret_key: &str,
    path: &str,
    method: &str,
    timestamp: &str,
    nonce: &str,
    body: &str,
) -> String {
    use base64::{engine::general_purpose, Engine as _};
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let prehash = format!("{path}{method}{timestamp}{nonce}{body}");
    let mut mac =
        HmacSha256::new_from_slice(secret_key.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(prehash.as_bytes());
    let hex_digest = hex::encode(mac.finalize().into_bytes());
    general_purpose::STANDARD.encode(hex_digest.as_bytes())
}

async fn signed_get(
    api_key: &str,
    secret_key: &str,
    passphrase: &str,
    path: &str,
) -> Result<Value, String> {
    let timestamp = chrono::Utc::now().timestamp_millis().to_string();
    let nonce = uuid::Uuid::new_v4().to_string();
    let signature = sign(secret_key, path, "GET", &timestamp, &nonce, "");

    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;

    let response = client
        .get(format!("{BLOFIN_REST}{path}"))
        .header("ACCESS-KEY", api_key)
        .header("ACCESS-SIGN", signature)
        .header("ACCESS-TIMESTAMP", timestamp)
        .header("ACCESS-NONCE", nonce)
        .header("ACCESS-PASSPHRASE", passphrase)
        .send()
        .await
        .map_err(|e| format!("BloFin request failed: {e}"))?;

    response
        .json::<Value>()
        .await
        .map_err(|e| format!("BloFin returned a non-JSON response: {e}"))
}

/// BloFin signals success as `code: "0"` on user/trading endpoints and
/// `code: 200` (a NUMBER) on affiliate endpoints. Accept both shapes.
fn envelope_ok(response: &Value) -> Result<(), String> {
    let code = response.get("code");
    let ok = match code {
        Some(Value::String(s)) => s == "0" || s == "200",
        Some(Value::Number(n)) => n.as_i64() == Some(0) || n.as_i64() == Some(200),
        _ => return Err("BloFin response missing code".to_string()),
    };
    if ok {
        return Ok(());
    }
    let msg = response
        .get("msg")
        .and_then(Value::as_str)
        .unwrap_or("unknown error");
    Err(msg.to_string())
}

/// Prove the key is real and resolve the BloFin account id.
async fn resolve_uid(api_key: &str, secret_key: &str, passphrase: &str) -> Result<String, String> {
    let response = signed_get(api_key, secret_key, passphrase, "/api/v1/user/query-apikey").await?;
    envelope_ok(&response)?;
    response
        .get("data")
        .and_then(|d| d.get("uid"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|uid| !uid.trim().is_empty())
        .ok_or_else(|| "BloFin did not return an account id for this key".to_string())
}

/// Whether `uid` registered under our referral link.
///
/// `Ok(None)` means "not configured, check skipped" — deliberately distinct from
/// `Ok(Some(false))` ("checked, and they are not our invitee"). A transport
/// failure is an Err so a BloFin outage doesn't silently hand out free months to
/// unreferred accounts... except we treat that as skip-with-warning at the call
/// site, because failing a user's redemption for our vendor's downtime is worse.
async fn referral_verified(uid: &str) -> Result<Option<bool>, String> {
    let Some((api_key, secret_key, passphrase)) = affiliate_credentials() else {
        return Ok(None);
    };
    let path = format!("/api/v1/affiliate/invitees?uid={uid}");
    let response = signed_get(&api_key, &secret_key, &passphrase, &path).await?;
    envelope_ok(&response)?;
    // Scoped by uid, so a non-empty data array means "this account is one of
    // our direct invitees".
    let is_invitee = response
        .get("data")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .any(|row| row.get("uid").and_then(Value::as_str) == Some(uid))
        })
        .unwrap_or(false);
    Ok(Some(is_invitee))
}

/// `POST /api/promos/blofin/redeem`
pub async fn redeem_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<BlofinRedeemRequest>,
) -> Result<Json<BlofinRedeemResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;

    if !promo_enabled() {
        return Err((
            StatusCode::NOT_FOUND,
            "The BloFin promotion is not running.".to_string(),
        ));
    }

    let api_key = payload.api_key.trim();
    let secret_key = payload.secret_key.trim();
    let passphrase = payload.passphrase.trim();
    if api_key.is_empty() || secret_key.is_empty() || passphrase.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "API key, secret, and passphrase are all required.".to_string(),
        ));
    }

    let uid = resolve_uid(api_key, secret_key, passphrase)
        .await
        .map_err(|err| {
            tracing::info!("blofin promo: key verification failed: {err}");
            (
                StatusCode::BAD_REQUEST,
                "We couldn't verify that BloFin API key. Check the key, secret, and passphrase, \
                 and that any IP allowlist on the key permits our servers."
                    .to_string(),
            )
        })?;

    // Referral check. Unconfigured → skip (fail open, per the launch decision).
    // Transport failure → also skip, but shout about it: refusing a legitimate
    // redemption because BloFin's affiliate API is down is the worse outcome.
    let verified = match referral_verified(&uid).await {
        Ok(Some(true)) => true,
        Ok(Some(false)) => {
            return Err((
                StatusCode::FORBIDDEN,
                "That BloFin account wasn't created through our referral link, so it isn't \
                 eligible. Create a BloFin account from the link on this page and try again."
                    .to_string(),
            ));
        }
        Ok(None) => {
            tracing::warn!(
                "blofin promo: BLOFIN_AFFILIATE_* not configured — granting WITHOUT verifying \
                 the referral. Unreferred accounts are receiving free months."
            );
            false
        }
        Err(err) => {
            tracing::error!(
                "blofin promo: referral check failed ({err}); granting without verification"
            );
            false
        }
    };

    match auth_service
        .redeem_blofin_promo(&token, &uid, verified)
        .await
    {
        Ok(outcome) => {
            let message = if outcome.granted {
                "Your free month of Pro is active.".to_string()
            } else {
                // Not a failure — see BlofinPromoOutcome.
                "Your free month of Pro is saved. It starts automatically when your current \
                 plan ends, so you don't lose any time you've already paid for."
                    .to_string()
            };
            Ok(Json(BlofinRedeemResponse {
                success: true,
                message,
                outcome,
            }))
        }
        Err(err) => Err(map_auth_error_public(err)),
    }
}

/// `GET /api/promos/blofin/status`
pub async fn status_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<BlofinPromoStatus>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    if !promo_enabled() {
        return Ok(Json(BlofinPromoStatus {
            redeemed: false,
            banked: false,
            expires_at: None,
        }));
    }
    auth_service
        .blofin_promo_status(&token)
        .await
        .map(Json)
        .map_err(map_auth_error_public)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signature_base64_encodes_the_hex_digest_not_the_raw_digest() {
        // Pinned to BloFin's documented algorithm. The raw-digest form (OKX
        // style) decodes to 32 bytes; the hex form decodes to a 64-char string.
        let signature = sign(
            "secret",
            "/api/v1/user/query-apikey",
            "GET",
            "1597026383085",
            "nonce",
            "",
        );

        use base64::{engine::general_purpose, Engine as _};
        let decoded = general_purpose::STANDARD.decode(&signature).unwrap();
        assert_eq!(decoded.len(), 64, "must decode to a 64-char hex STRING");
        let hex_text = String::from_utf8(decoded).unwrap();
        assert!(hex_text
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

        use hmac::{Hmac, Mac};
        use sha2::Sha256;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
        mac.update(b"/api/v1/user/query-apikeyGET1597026383085nonce");
        assert_eq!(hex_text, hex::encode(mac.finalize().into_bytes()));
    }

    #[test]
    fn envelope_accepts_both_success_shapes() {
        // User/trading endpoints answer code "0"; affiliate endpoints answer 200
        // as a JSON number. Both are success on the same host.
        assert!(envelope_ok(&json!({"code": "0", "msg": "success"})).is_ok());
        assert!(envelope_ok(&json!({"code": 200, "msg": "success"})).is_ok());
        assert!(envelope_ok(&json!({"code": "200"})).is_ok());
    }

    #[test]
    fn envelope_surfaces_error_message() {
        let err = envelope_ok(&json!({"code": "152408", "msg": "Invalid signature"})).unwrap_err();
        assert_eq!(err, "Invalid signature");
        assert!(envelope_ok(&json!({"msg": "no code"})).is_err());
    }

    #[test]
    fn promo_is_off_unless_explicitly_enabled() {
        // Safety default: a sponsorship that ended must not keep paying out just
        // because someone forgot to unset a var.
        unsafe { std::env::remove_var("BLOFIN_PROMO_ENABLED") };
        assert!(!promo_enabled());
        unsafe { std::env::set_var("BLOFIN_PROMO_ENABLED", "false") };
        assert!(!promo_enabled());
        unsafe { std::env::set_var("BLOFIN_PROMO_ENABLED", "true") };
        assert!(promo_enabled());
        unsafe { std::env::remove_var("BLOFIN_PROMO_ENABLED") };
    }
}
