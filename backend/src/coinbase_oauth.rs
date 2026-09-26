//! Coinbase "Sign in with Coinbase" OAuth2 client — self-contained and portable.
//!
//! This is the Cryptohopper-style "connect your exchange in one click" flow for
//! Coinbase: the user is redirected to Coinbase's own domain, authenticates there
//! (Coinbase handles its own login + 2FA — we never see the password), approves a
//! scoped consent screen, and Coinbase redirects back with an authorization code we
//! exchange for an access/refresh token. No manual API-key copy-paste.
//!
//! # Portability
//!
//! This module has **no dependency on the rest of this crate** and no web-framework
//! coupling. The core (build URL → exchange code → refresh → fetch identity) is plain
//! async functions over a [`reqwest::Client`] you pass in. Drop the file into any
//! async Rust project with these dependencies:
//!
//! ```toml
//! reqwest    = { version = "0.12", features = ["json", "rustls-tls"], default-features = false }
//! serde      = { version = "1", features = ["derive"] }
//! serde_json = "1"
//! chrono     = { version = "0.4", features = ["serde"] }
//! thiserror  = "2"
//! rand       = "0.8"
//! sha2       = "0.10"
//! base64     = "0.22"
//! ```
//!
//! # Flow (two HTTP endpoints in your app)
//!
//! 1. **/connect** — call [`CoinbaseOAuth::begin`], stash `state` + `pkce_verifier`
//!    (HttpOnly cookie or server-side session keyed by the user), redirect the browser
//!    to `authorize_url`.
//! 2. **/callback** — Coinbase redirects back with `?code=...&state=...`. Verify the
//!    `state` matches what you stashed, then call [`CoinbaseOAuth::exchange_code`] with
//!    the stashed `pkce_verifier`. Persist the returned [`OAuthTokens`], optionally
//!    enrich the credential label with [`CoinbaseOAuth::fetch_identity`].
//!
//! A complete axum wiring example (including how to map the tokens into a credential
//! store) is at the bottom of this file under `mod _example`.
//!
//! # Prerequisites
//!
//! Register an OAuth2 app at <https://portal.cdp.coinbase.com/> (Coinbase App / Sign in
//! with Coinbase) to obtain a `client_id` / `client_secret`, and whitelist your exact
//! `redirect_uri`. Confirm the scope names you need against Coinbase's Scopes reference
//! — the trading scopes below are the well-known set but Coinbase occasionally revises
//! them, so they are configurable rather than hard-coded into the flow.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// Where the user is sent to authenticate and approve consent.
const AUTHORIZE_URL: &str = "https://login.coinbase.com/oauth2/auth";
/// Where authorization codes and refresh tokens are exchanged for access tokens.
const TOKEN_URL: &str = "https://login.coinbase.com/oauth2/token";
/// Base for authenticated REST calls (e.g. `/user`, `/accounts`).
const API_BASE: &str = "https://api.coinbase.com/v2";
/// Coinbase v2 REST requires a dated API version header.
const CB_VERSION: &str = "2024-01-01";

/// Static configuration for one registered Coinbase OAuth2 application.
#[derive(Clone, Debug)]
pub struct CoinbaseOAuth {
    pub client_id: String,
    pub client_secret: String,
    /// Must byte-for-byte match a redirect URI registered on the Coinbase app.
    pub redirect_uri: String,
    /// Scopes to request. See [`CoinbaseOAuth::scopes_read_only`] /
    /// [`CoinbaseOAuth::scopes_trading`] for sensible defaults.
    pub scopes: Vec<String>,
}

/// The values needed to start an authorization. The browser is redirected to
/// `authorize_url`; `state` and `pkce_verifier` must be stashed somewhere tied to this
/// browser/user (HttpOnly cookie or server session) and read back at the callback.
#[derive(Clone, Debug)]
pub struct AuthSession {
    pub authorize_url: String,
    pub state: String,
    pub pkce_verifier: String,
}

/// Tokens minted by Coinbase, ready to persist.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OAuthTokens {
    pub access_token: String,
    /// Present only when the `offline_access` scope was requested.
    pub refresh_token: Option<String>,
    /// Absolute expiry, computed from the response's `expires_in`.
    pub expires_at: DateTime<Utc>,
    pub scopes: Vec<String>,
}

impl OAuthTokens {
    /// True once the access token is at/after expiry (with a 60s safety margin).
    /// Refresh proactively when this returns true.
    pub fn is_expired(&self) -> bool {
        Utc::now() + Duration::seconds(60) >= self.expires_at
    }
}

/// Minimal identity from `GET /v2/user`, useful for auto-labelling the credential.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CoinbaseIdentity {
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CoinbaseOAuthError {
    #[error("the `state` returned by Coinbase did not match the stored value (possible CSRF)")]
    StateMismatch,
    #[error("Coinbase returned an OAuth error: {0}")]
    Provider(String),
    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("could not parse Coinbase response: {0}")]
    Decode(String),
}

type Result<T> = std::result::Result<T, CoinbaseOAuthError>;

impl CoinbaseOAuth {
    pub fn new(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
        redirect_uri: impl Into<String>,
        scopes: Vec<String>,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri: redirect_uri.into(),
            scopes,
        }
    }

    /// Read-only scopes: identity + account balances. Enough to verify the connection
    /// works without granting trade authority. `offline_access` yields a refresh token.
    pub fn scopes_read_only() -> Vec<String> {
        vec![
            "wallet:user:read".into(),
            "wallet:accounts:read".into(),
            "offline_access".into(),
        ]
    }

    /// Trading scopes for a bot that places orders. Confirm exact names against the
    /// current Coinbase Scopes reference before going live.
    pub fn scopes_trading() -> Vec<String> {
        vec![
            "wallet:user:read".into(),
            "wallet:accounts:read".into(),
            "wallet:buys:create".into(),
            "wallet:sells:create".into(),
            "wallet:trades:create".into(),
            "offline_access".into(),
        ]
    }

    /// Step 1: build the authorize URL and the PKCE/state secrets to stash.
    pub fn begin(&self) -> AuthSession {
        let state = random_token();
        let pkce_verifier = random_token();
        let pkce_challenge = pkce_s256_challenge(&pkce_verifier);

        let scope = self.scopes.join(" ");
        let query = [
            ("response_type", "code"),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", self.redirect_uri.as_str()),
            ("state", state.as_str()),
            ("scope", scope.as_str()),
            ("code_challenge", pkce_challenge.as_str()),
            ("code_challenge_method", "S256"),
        ];
        let authorize_url = format!("{AUTHORIZE_URL}?{}", encode_query(&query));

        AuthSession {
            authorize_url,
            state,
            pkce_verifier,
        }
    }

    /// Step 2: at the callback, verify state then exchange the code for tokens.
    ///
    /// `expected_state` / `pkce_verifier` are the values you stashed in [`begin`].
    /// `returned_state` / `code` come from the callback query string.
    pub async fn exchange_code(
        &self,
        http: &reqwest::Client,
        code: &str,
        returned_state: &str,
        expected_state: &str,
        pkce_verifier: &str,
    ) -> Result<OAuthTokens> {
        // Constant-time-ish equality is overkill here; states are single-use randoms.
        if returned_state != expected_state {
            return Err(CoinbaseOAuthError::StateMismatch);
        }

        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("redirect_uri", self.redirect_uri.as_str()),
            ("code_verifier", pkce_verifier),
        ];
        self.post_token(http, &form).await
    }

    /// Exchange a refresh token for a fresh access token. Coinbase rotates the refresh
    /// token, so persist the new `refresh_token` from the result.
    pub async fn refresh(
        &self,
        http: &reqwest::Client,
        refresh_token: &str,
    ) -> Result<OAuthTokens> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
        ];
        self.post_token(http, &form).await
    }

    /// `GET /v2/user` — used to label the stored credential (e.g. the user's email).
    pub async fn fetch_identity(
        &self,
        http: &reqwest::Client,
        access_token: &str,
    ) -> Result<CoinbaseIdentity> {
        #[derive(Deserialize)]
        struct Envelope {
            data: CoinbaseIdentity,
        }

        let resp = http
            .get(format!("{API_BASE}/user"))
            .bearer_auth(access_token)
            .header("CB-VERSION", CB_VERSION)
            .send()
            .await?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(CoinbaseOAuthError::Provider(body));
        }

        let envelope: Envelope = resp
            .json()
            .await
            .map_err(|e| CoinbaseOAuthError::Decode(e.to_string()))?;
        Ok(envelope.data)
    }

    async fn post_token(
        &self,
        http: &reqwest::Client,
        form: &[(&str, &str)],
    ) -> Result<OAuthTokens> {
        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            #[serde(default)]
            refresh_token: Option<String>,
            expires_in: i64,
            #[serde(default)]
            scope: String,
        }
        #[derive(Deserialize)]
        struct ErrorResponse {
            error: String,
            #[serde(default)]
            error_description: Option<String>,
        }

        let resp = http.post(TOKEN_URL).form(form).send().await?;
        let status = resp.status();
        let body = resp.text().await?;

        if !status.is_success() {
            // Surface Coinbase's structured error when present, else the raw body.
            let msg = serde_json::from_str::<ErrorResponse>(&body)
                .map(|e| match e.error_description {
                    Some(d) => format!("{}: {d}", e.error),
                    None => e.error,
                })
                .unwrap_or(body);
            return Err(CoinbaseOAuthError::Provider(msg));
        }

        let token: TokenResponse =
            serde_json::from_str(&body).map_err(|e| CoinbaseOAuthError::Decode(e.to_string()))?;

        let scopes = if token.scope.is_empty() {
            self.scopes.clone()
        } else {
            token.scope.split(' ').map(str::to_string).collect()
        };

        Ok(OAuthTokens {
            access_token: token.access_token,
            refresh_token: token.refresh_token,
            expires_at: Utc::now() + Duration::seconds(token.expires_in),
            scopes,
        })
    }
}

// --- PKCE / state helpers (RFC 7636) ------------------------------------------------

use base64::Engine as _;

/// 32 random bytes, base64url (no padding) → 43 chars. Used for both the PKCE
/// verifier and the CSRF `state` (both must be unguessable single-use values).
fn random_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// PKCE S256 challenge: base64url(SHA-256(verifier)).
fn pkce_s256_challenge(verifier: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

/// Minimal application/x-www-form-urlencoded encoder for the authorize query string.
fn encode_query(params: &[(&str, &str)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Percent-encode everything outside the RFC 3986 unreserved set.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636_example() {
        // The canonical example from RFC 7636 Appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = pkce_s256_challenge(verifier);
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn tokens_are_unique_and_url_safe() {
        let a = random_token();
        let b = random_token();
        assert_ne!(a, b);
        assert!(a
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'));
    }

    #[test]
    fn authorize_url_carries_pkce_and_state() {
        let cfg = CoinbaseOAuth::new(
            "client-123",
            "secret-xyz",
            "https://app.example.com/api/exchanges/coinbase/callback",
            CoinbaseOAuth::scopes_read_only(),
        );
        let session = cfg.begin();
        assert!(session.authorize_url.starts_with(AUTHORIZE_URL));
        assert!(session.authorize_url.contains("code_challenge_method=S256"));
        assert!(session
            .authorize_url
            .contains(&format!("state={}", session.state)));
        // redirect_uri must be percent-encoded in the query.
        assert!(session
            .authorize_url
            .contains("redirect_uri=https%3A%2F%2F"));
    }

    #[test]
    fn expiry_margin_flags_soon_to_expire_tokens() {
        let almost = OAuthTokens {
            access_token: "x".into(),
            refresh_token: None,
            expires_at: Utc::now() + Duration::seconds(30),
            scopes: vec![],
        };
        assert!(
            almost.is_expired(),
            "30s-from-now should be within the 60s margin"
        );
    }
}

// --- Example: wiring into axum + a credential store --------------------------------
//
// Not compiled (doc-only) so the portable core stays framework-free. Adapt the route
// paths, session storage, and `store_credential` call to your project. In EpochalQuant
// the persistence target is the `credential_vault` (see VaultService::store_credentials);
// see the note below about how OAuth tokens map onto its api_key/secret/passphrase fields.
//
// ```ignore
// use axum::{extract::{Query, State}, response::Redirect, routing::get, Router};
// use axum_extra::extract::cookie::{Cookie, CookieJar};
//
// fn routes(oauth: CoinbaseOAuth) -> Router {
//     Router::new()
//         .route("/api/exchanges/coinbase/connect", get(connect))
//         .route("/api/exchanges/coinbase/callback", get(callback))
//         .with_state(oauth)
// }
//
// async fn connect(State(oauth): State<CoinbaseOAuth>, jar: CookieJar) -> (CookieJar, Redirect) {
//     let s = oauth.begin();
//     // HttpOnly, Secure, SameSite=Lax, short Max-Age — exactly like the Google flow
//     // in oauth.rs. Tie these to the logged-in user if you store them server-side.
//     let jar = jar
//         .add(Cookie::build(("cb_oauth_state", s.state)).http_only(true).path("/").into())
//         .add(Cookie::build(("cb_oauth_pkce", s.pkce_verifier)).http_only(true).path("/").into());
//     (jar, Redirect::to(&s.authorize_url))
// }
//
// #[derive(serde::Deserialize)]
// struct CallbackQuery { code: Option<String>, state: Option<String>, error: Option<String> }
//
// async fn callback(
//     State(oauth): State<CoinbaseOAuth>,
//     jar: CookieJar,
//     Query(q): Query<CallbackQuery>,
// ) -> Result<Redirect, String> {
//     if let Some(e) = q.error { return Err(format!("user denied or Coinbase error: {e}")); }
//     let code = q.code.ok_or("missing code")?;
//     let returned_state = q.state.ok_or("missing state")?;
//     let expected_state = jar.get("cb_oauth_state").ok_or("missing state cookie")?.value().to_string();
//     let pkce = jar.get("cb_oauth_pkce").ok_or("missing pkce cookie")?.value().to_string();
//
//     let http = reqwest::Client::new();
//     let tokens = oauth.exchange_code(&http, &code, &returned_state, &expected_state, &pkce)
//         .await.map_err(|e| e.to_string())?;
//     let who = oauth.fetch_identity(&http, &tokens.access_token).await.map_err(|e| e.to_string())?;
//
//     // Persist into your store. For EpochalQuant's credential_vault, the cleanest mapping
//     // (no schema change) is:
//     //   broker     = "Coinbase"
//     //   label      = format!("Coinbase OAuth — {}", who.email.unwrap_or(who.id))
//     //   api_key    = tokens.access_token
//     //   secret_key = tokens.refresh_token.unwrap_or_default()
//     //   passphrase = Some("oauth")  // marker so the broker uses Bearer auth, not HMAC signing
//     // Have a background job refresh tokens via OAuthTokens::is_expired()/oauth.refresh().
//     // store_credential("Coinbase", &label, &tokens).await?;
//
//     Ok(Redirect::to("/dashboard?connected=coinbase"))
// }
// ```
