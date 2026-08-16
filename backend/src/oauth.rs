use std::env;
use std::sync::Arc;

use axum::{
    extract::{Extension, Query},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
};
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, AuthUrl, AuthorizationCode, ClientId,
    ClientSecret, CsrfToken, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse, TokenUrl,
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::{AuthError, AuthService};
use std::time::Duration;
use tokio::time::sleep;

struct OAuthIdentity {
    email: String,
    username: String,
}

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";

const X_AUTH_URL: &str = "https://twitter.com/i/oauth2/authorize";
const X_TOKEN_URL: &str = "https://api.twitter.com/2/oauth2/token";
const X_USERINFO_URL: &str = "https://api.twitter.com/2/users/me";

const DISCORD_AUTH_URL: &str = "https://discord.com/api/oauth2/authorize";
const DISCORD_TOKEN_URL: &str = "https://discord.com/api/oauth2/token";
const DISCORD_USERINFO_URL: &str = "https://discord.com/api/users/@me";

pub async fn google_auth_handler() -> Result<Response, (StatusCode, String)> {
    let client = google_client()?;
    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".to_string()))
        .add_scope(Scope::new("email".to_string()))
        .add_scope(Scope::new("profile".to_string()))
        .url();

    Ok(redirect_with_state(
        "google",
        auth_url.to_string(),
        csrf_state.secret(),
        None,
    ))
}

pub async fn x_auth_handler() -> Result<Response, (StatusCode, String)> {
    let client = x_client()?;
    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();
    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("users.read".to_string()))
        .add_scope(Scope::new("tweet.read".to_string()))
        .set_pkce_challenge(pkce_challenge)
        .url();

    Ok(redirect_with_state(
        "x",
        auth_url.to_string(),
        csrf_state.secret(),
        Some(pkce_verifier.secret()),
    ))
}

pub async fn discord_auth_handler() -> Result<Response, (StatusCode, String)> {
    let client = discord_client()?;
    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("identify".to_string()))
        .add_scope(Scope::new("email".to_string()))
        .url();

    Ok(redirect_with_state(
        "discord",
        auth_url.to_string(),
        csrf_state.secret(),
        None,
    ))
}

pub async fn google_callback_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, (StatusCode, String)> {
    let client = google_client()?;
    handle_oauth_callback(
        "google",
        client,
        headers,
        query,
        auth_service,
        GOOGLE_USERINFO_URL,
        None,
    )
    .await
}

pub async fn x_callback_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, (StatusCode, String)> {
    let client = x_client()?;
    let pkce_verifier = read_pkce_cookie(&headers, "x");
    handle_oauth_callback(
        "x",
        client,
        headers,
        query,
        auth_service,
        X_USERINFO_URL,
        pkce_verifier,
    )
    .await
}

pub async fn discord_callback_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, (StatusCode, String)> {
    let client = discord_client()?;
    handle_oauth_callback(
        "discord",
        client,
        headers,
        query,
        auth_service,
        DISCORD_USERINFO_URL,
        None,
    )
    .await
}

async fn handle_oauth_callback(
    provider: &str,
    client: BasicClient,
    headers: HeaderMap,
    query: OAuthCallbackQuery,
    auth_service: Arc<AuthService>,
    userinfo_url: &str,
    pkce_verifier: Option<String>,
) -> Result<Response, (StatusCode, String)> {
    if let Some(err) = query.error.clone() {
        let detail = query.error_description.clone().unwrap_or(err.clone());
        println!("[auth][oauth] provider={} error={}", provider, detail);
        oauth_failure_delay().await;
        return Ok(redirect_with_error("Authentication failed."));
    }

    let code = match query.code {
        Some(code) => code,
        None => {
            println!("[auth][oauth] provider={} missing OAuth code", provider);
            oauth_failure_delay().await;
            return Ok(redirect_with_error("Authentication failed."));
        }
    };

    let state = query.state.unwrap_or_default();
    if !state_matches_cookie(provider, &headers, &state) {
        println!("[auth][oauth] provider={} invalid state", provider);
        oauth_failure_delay().await;
        return Ok(redirect_with_error("Authentication failed."));
    }

    let mut exchange = client.exchange_code(AuthorizationCode::new(code));
    if let Some(verifier) = pkce_verifier {
        exchange = exchange.set_pkce_verifier(PkceCodeVerifier::new(verifier));
    }
    let token_response = exchange
        .request_async(async_http_client)
        .await
        .map_err(|e| {
            println!("[auth][oauth] provider={} token error={}", provider, e);
            (StatusCode::BAD_GATEWAY, "Authentication failed".into())
        })?;
    let access_token = token_response.access_token().secret();

    let userinfo = fetch_userinfo(userinfo_url, access_token)
        .await
        .map_err(|err| {
            println!(
                "[auth][oauth] provider={} userinfo error={:?}",
                provider, err
            );
            (StatusCode::BAD_GATEWAY, "Authentication failed".into())
        })?;
    let identity = resolve_identity(provider, &userinfo).map_err(|err| {
        println!(
            "[auth][oauth] provider={} identity error={:?}",
            provider, err
        );
        (StatusCode::BAD_REQUEST, "Authentication failed".into())
    })?;

    let login = match auth_service
        .authenticate_oauth(identity.email, identity.username)
        .await
    {
        Ok(login) => login,
        Err(AuthError::AdminOauthBlocked) => {
            println!("[auth][oauth] provider={} admin oauth blocked", provider);
            oauth_failure_delay().await;
            return Ok(redirect_with_error(
                "Admin accounts must sign in with email and password.",
            ));
        }
        Err(err) => return Err(map_auth_error(err)),
    };

    Ok(redirect_with_token(
        login.access_token,
        login.refresh_token,
        login.username,
        login.expires_in,
    ))
}

fn google_client() -> Result<BasicClient, (StatusCode, String)> {
    let client_id = env::var("GOOGLE_CLIENT_ID").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing GOOGLE_CLIENT_ID".into(),
        )
    })?;
    let client_secret = env::var("GOOGLE_CLIENT_SECRET").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing GOOGLE_CLIENT_SECRET".into(),
        )
    })?;
    let backend_base =
        env::var("OAUTH_BACKEND_BASE").unwrap_or_else(|_| "http://localhost:5000".to_string());
    let redirect = format!(
        "{}/api/auth/google/callback",
        backend_base.trim_end_matches('/')
    );

    Ok(BasicClient::new(
        ClientId::new(client_id),
        Some(ClientSecret::new(client_secret)),
        AuthUrl::new(GOOGLE_AUTH_URL.to_string())
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        Some(
            TokenUrl::new(GOOGLE_TOKEN_URL.to_string())
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        ),
    )
    .set_redirect_uri(
        RedirectUrl::new(redirect)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
    ))
}

fn x_client() -> Result<BasicClient, (StatusCode, String)> {
    let client_id = env::var("X_CLIENT_ID").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing X_CLIENT_ID".into(),
        )
    })?;
    let client_secret = env::var("X_CLIENT_SECRET").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing X_CLIENT_SECRET".into(),
        )
    })?;
    let backend_base =
        env::var("OAUTH_BACKEND_BASE").unwrap_or_else(|_| "http://localhost:5000".to_string());
    let redirect = format!("{}/api/auth/x/callback", backend_base.trim_end_matches('/'));

    Ok(BasicClient::new(
        ClientId::new(client_id),
        Some(ClientSecret::new(client_secret)),
        AuthUrl::new(X_AUTH_URL.to_string())
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        Some(
            TokenUrl::new(X_TOKEN_URL.to_string())
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        ),
    )
    .set_redirect_uri(
        RedirectUrl::new(redirect)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
    ))
}

fn discord_client() -> Result<BasicClient, (StatusCode, String)> {
    let client_id = env::var("DISCORD_CLIENT_ID").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing DISCORD_CLIENT_ID".into(),
        )
    })?;
    let client_secret = env::var("DISCORD_CLIENT_SECRET").map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Missing DISCORD_CLIENT_SECRET".into(),
        )
    })?;
    let backend_base =
        env::var("OAUTH_BACKEND_BASE").unwrap_or_else(|_| "http://localhost:5000".to_string());
    let redirect = format!(
        "{}/api/auth/discord/callback",
        backend_base.trim_end_matches('/')
    );

    Ok(BasicClient::new(
        ClientId::new(client_id),
        Some(ClientSecret::new(client_secret)),
        AuthUrl::new(DISCORD_AUTH_URL.to_string())
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        Some(
            TokenUrl::new(DISCORD_TOKEN_URL.to_string())
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        ),
    )
    .set_redirect_uri(
        RedirectUrl::new(redirect)
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
    ))
}

async fn fetch_userinfo(url: &str, access_token: &str) -> Result<Value, (StatusCode, String)> {
    let client = reqwest::Client::new();
    let response = client
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                format!("OAuth userinfo error: {e}"),
            )
        })?;

    let status = response.status();
    let body = response.text().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            format!("OAuth userinfo error: {e}"),
        )
    })?;

    if !status.is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            format!("OAuth userinfo error: {body}"),
        ));
    }

    serde_json::from_str(&body).map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            format!("OAuth userinfo error: {e}"),
        )
    })
}

fn resolve_identity(provider: &str, value: &Value) -> Result<OAuthIdentity, (StatusCode, String)> {
    match provider {
        "google" => {
            let email = value
                .get("email")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let email_verified = value
                .get("email_verified")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let username = value
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| {
                    value
                        .get("given_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                })
                .to_string();
            if email.trim().is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "Google account missing email.".into(),
                ));
            }
            if !email_verified {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "Google account email is not verified.".into(),
                ));
            }
            let username = if username.trim().is_empty() {
                email.split('@').next().unwrap_or("google_user").to_string()
            } else {
                username
            };
            Ok(OAuthIdentity { email, username })
        }
        "x" => {
            let data = value.get("data").unwrap_or(value);
            let id = data
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                return Err((StatusCode::BAD_REQUEST, "X account missing id.".into()));
            }
            let handle = data
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let display = data
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let domain = env::var("X_EMAIL_DOMAIN")
                .unwrap_or_else(|_| "x.oauth".to_string())
                .trim()
                .trim_start_matches('@')
                .to_lowercase();
            let email = format!("{}@{}", id, domain);
            let username = if !handle.is_empty() {
                handle
            } else if !display.is_empty() {
                display
            } else {
                format!("x_{}", id)
            };
            Ok(OAuthIdentity { email, username })
        }
        "discord" => {
            let id = value
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "Discord account missing id.".into(),
                ));
            }
            let verified = value
                .get("verified")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let raw_email = value
                .get("email")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();
            // Prefer the real verified email; otherwise fall back to a
            // stable synthetic address keyed on the Discord user id so the
            // account still resolves uniquely (same approach as X).
            let email = if verified && !raw_email.is_empty() {
                raw_email
            } else {
                let domain = env::var("DISCORD_EMAIL_DOMAIN")
                    .unwrap_or_else(|_| "discord.oauth".to_string())
                    .trim()
                    .trim_start_matches('@')
                    .to_lowercase();
                format!("{}@{}", id, domain)
            };
            // `global_name` is the display name; `username` is the unique
            // handle. Prefer the display name, fall back to the handle.
            let display = value
                .get("global_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let handle = value
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let username = if !display.is_empty() {
                display
            } else if !handle.is_empty() {
                handle
            } else {
                format!("discord_{}", id)
            };
            Ok(OAuthIdentity { email, username })
        }
        _ => Err((StatusCode::BAD_REQUEST, "Unknown OAuth provider.".into())),
    }
}

fn redirect_with_state(
    provider: &str,
    url: String,
    state: &str,
    pkce_verifier: Option<&str>,
) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::SET_COOKIE,
        oauth_state_cookie(provider, state),
    );
    if let Some(verifier) = pkce_verifier {
        headers.append(
            axum::http::header::SET_COOKIE,
            oauth_pkce_cookie(provider, verifier),
        );
    }
    (headers, Redirect::temporary(&url)).into_response()
}

fn redirect_with_error(error: &str) -> Response {
    let base = oauth_redirect_base();
    let url = format!("{}/login?error={}", base, urlencoding::encode(error));
    Redirect::temporary(&url).into_response()
}

fn redirect_with_token(
    token: String,
    refresh_token: String,
    username: String,
    access_expires_in: i64,
) -> Response {
    let base = oauth_redirect_base();
    let url = format!("{}/login?username={}", base, urlencoding::encode(&username));
    let mut headers = HeaderMap::new();
    let csrf_token = Uuid::new_v4().to_string();
    headers.insert(
        axum::http::header::SET_COOKIE,
        auth_cookie("access_token", &token, access_expires_in),
    );
    headers.append(
        axum::http::header::SET_COOKIE,
        auth_cookie("refresh_token", &refresh_token, 60 * 60 * 24 * 30),
    );
    headers.append(
        axum::http::header::SET_COOKIE,
        csrf_cookie(&csrf_token, access_expires_in),
    );
    (headers, Redirect::temporary(&url)).into_response()
}

fn oauth_redirect_base() -> String {
    env::var("OAUTH_REDIRECT_BASE")
        .unwrap_or_else(|_| "http://localhost:8080".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn oauth_state_cookie(provider: &str, state: &str) -> HeaderValue {
    let cookie =
        format!("oauth_state_{provider}={state}; HttpOnly; SameSite=Lax; Path=/; Max-Age=600");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn oauth_pkce_cookie(provider: &str, verifier: &str) -> HeaderValue {
    let cookie = format!(
        "oauth_pkce_{provider}={verifier}; HttpOnly; SameSite=Lax; Path=/; Max-Age=600"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn read_pkce_cookie(headers: &HeaderMap, provider: &str) -> Option<String> {
    let cookie_header = headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let target = format!("oauth_pkce_{}=", provider);
    cookie_header
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&target))
        .map(|value| value.to_string())
}

fn auth_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let base = oauth_redirect_base();
    let secure = if cookie_secure(&base) { "; Secure" } else { "" };
    let cookie = format!(
        "{name}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn csrf_cookie(value: &str, max_age_seconds: i64) -> HeaderValue {
    let base = oauth_redirect_base();
    let secure = if cookie_secure(&base) { "; Secure" } else { "" };
    let cookie =
        format!("csrf_token={value}; SameSite=Lax; Path=/; Max-Age={max_age_seconds}{secure}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn cookie_secure(base: &str) -> bool {
    if let Ok(value) = env::var("COOKIE_SECURE") {
        return matches!(value.to_lowercase().as_str(), "1" | "true" | "yes");
    }
    if is_production_environment() {
        return true;
    }

    if base.starts_with("https://") {
        return true;
    }

    env::var("APP_BASE_URL")
        .map(|value| value.starts_with("https://"))
        .unwrap_or(false)
}

fn is_production_environment() -> bool {
    let value = env::var("APP_ENV")
        .or_else(|_| env::var("RUST_ENV"))
        .unwrap_or_default();
    matches!(value.trim().to_lowercase().as_str(), "prod" | "production")
}

fn state_matches_cookie(provider: &str, headers: &HeaderMap, state: &str) -> bool {
    if state.trim().is_empty() {
        return false;
    }
    let cookie_header = headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let target = format!("oauth_state_{}=", provider);
    cookie_header
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&target))
        .map(|value| value == state)
        .unwrap_or(false)
}

fn map_auth_error(err: AuthError) -> (StatusCode, String) {
    match err {
        AuthError::Validation(_) => (StatusCode::BAD_REQUEST, "Authentication failed".into()),
        AuthError::Email(_) | AuthError::Configuration(_) | AuthError::Database(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Authentication failed".into(),
        ),
        _ => (StatusCode::UNAUTHORIZED, "Authentication failed".into()),
    }
}

async fn oauth_failure_delay() {
    sleep(Duration::from_millis(350)).await;
}
