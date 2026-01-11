use std::env;
use std::sync::Arc;

use axum::{
    extract::{Extension, Query},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
};
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, AuthUrl, AuthorizationCode, ClientId,
    ClientSecret, CsrfToken, RedirectUrl, Scope, TokenResponse, TokenUrl,
};
use serde::Deserialize;
use serde_json::Value;

use crate::auth::{AuthError, AuthService};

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

pub async fn google_auth_handler() -> Result<Response, (StatusCode, String)> {
    let client = google_client()?;
    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("openid".to_string()))
        .add_scope(Scope::new("email".to_string()))
        .add_scope(Scope::new("profile".to_string()))
        .url();

    Ok(redirect_with_state("google", auth_url.to_string(), csrf_state.secret()))
}

pub async fn x_auth_handler() -> Result<Response, (StatusCode, String)> {
    let client = x_client()?;
    let (auth_url, csrf_state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new("users.read".to_string()))
        .url();

    Ok(redirect_with_state("x", auth_url.to_string(), csrf_state.secret()))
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
    )
    .await
}

pub async fn x_callback_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, (StatusCode, String)> {
    let client = x_client()?;
    handle_oauth_callback("x", client, headers, query, auth_service, X_USERINFO_URL).await
}

async fn handle_oauth_callback(
    provider: &str,
    client: BasicClient,
    headers: HeaderMap,
    query: OAuthCallbackQuery,
    auth_service: Arc<AuthService>,
    userinfo_url: &str,
) -> Result<Response, (StatusCode, String)> {
    if let Some(err) = query.error.clone() {
        let detail = query
            .error_description
            .clone()
            .unwrap_or(err.clone());
        return Ok(redirect_with_error(&detail));
    }

    let code = match query.code {
        Some(code) => code,
        None => return Ok(redirect_with_error("Missing OAuth code.")),
    };

    let state = query.state.unwrap_or_default();
    if !state_matches_cookie(provider, &headers, &state) {
        return Ok(redirect_with_error("Invalid OAuth state. Please retry."));
    }

    let token_response = client
        .exchange_code(AuthorizationCode::new(code))
        .request_async(async_http_client)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("OAuth token error: {e}")))?;
    let access_token = token_response.access_token().secret();

    let userinfo = fetch_userinfo(userinfo_url, access_token).await?;
    let (email, username) = resolve_identity(provider, &userinfo)?;

    let login = auth_service
        .authenticate_oauth(email, username)
        .await
        .map_err(map_auth_error)?;

    Ok(redirect_with_token(login.access_token, login.username))
}

fn google_client() -> Result<BasicClient, (StatusCode, String)> {
    let client_id = env::var("GOOGLE_CLIENT_ID")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Missing GOOGLE_CLIENT_ID".into()))?;
    let client_secret = env::var("GOOGLE_CLIENT_SECRET")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Missing GOOGLE_CLIENT_SECRET".into()))?;
    let backend_base = env::var("OAUTH_BACKEND_BASE")
        .unwrap_or_else(|_| "http://localhost:5000".to_string());
    let redirect = format!("{}/api/auth/google/callback", backend_base.trim_end_matches('/'));

    Ok(BasicClient::new(
        ClientId::new(client_id),
        Some(ClientSecret::new(client_secret)),
        AuthUrl::new(GOOGLE_AUTH_URL.to_string()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        Some(TokenUrl::new(GOOGLE_TOKEN_URL.to_string()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?),
    )
    .set_redirect_uri(
        RedirectUrl::new(redirect).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
    ))
}

fn x_client() -> Result<BasicClient, (StatusCode, String)> {
    let client_id = env::var("X_CLIENT_ID")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Missing X_CLIENT_ID".into()))?;
    let client_secret = env::var("X_CLIENT_SECRET")
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Missing X_CLIENT_SECRET".into()))?;
    let backend_base = env::var("OAUTH_BACKEND_BASE")
        .unwrap_or_else(|_| "http://localhost:5000".to_string());
    let redirect = format!("{}/api/auth/x/callback", backend_base.trim_end_matches('/'));

    Ok(BasicClient::new(
        ClientId::new(client_id),
        Some(ClientSecret::new(client_secret)),
        AuthUrl::new(X_AUTH_URL.to_string()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        Some(TokenUrl::new(X_TOKEN_URL.to_string()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?),
    )
    .set_redirect_uri(
        RedirectUrl::new(redirect).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
    ))
}

async fn fetch_userinfo(url: &str, access_token: &str) -> Result<Value, (StatusCode, String)> {
    let client = reqwest::Client::new();
    let response = client
        .get(url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("OAuth userinfo error: {e}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("OAuth userinfo error: {e}")))?;

    if !status.is_success() {
        return Err((StatusCode::BAD_GATEWAY, format!("OAuth userinfo error: {body}")));
    }

    serde_json::from_str(&body)
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("OAuth userinfo error: {e}")))
}

fn resolve_identity(provider: &str, value: &Value) -> Result<(String, String), (StatusCode, String)> {
    match provider {
        "google" => {
            let email = value
                .get("email")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let username = value
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| value.get("given_name").and_then(|v| v.as_str()).unwrap_or(""))
                .to_string();
            if email.trim().is_empty() {
                return Err((StatusCode::BAD_REQUEST, "Google account missing email.".into()));
            }
            let username = if username.trim().is_empty() {
                email.split('@').next().unwrap_or("google_user").to_string()
            } else {
                username
            };
            Ok((email, username))
        }
        "x" => {
            let data = value.get("data").cloned().unwrap_or_default();
            let username = data
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("x_user")
                .to_string();
            let domain = env::var("X_EMAIL_DOMAIN").unwrap_or_else(|_| "x.oauth".to_string());
            let email = format!("{}@{}", username, domain);
            Ok((email, username))
        }
        _ => Err((StatusCode::BAD_REQUEST, "Unknown OAuth provider.".into())),
    }
}

fn redirect_with_state(provider: &str, url: String, state: &str) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::SET_COOKIE,
        oauth_state_cookie(provider, state),
    );
    (headers, Redirect::temporary(&url)).into_response()
}

fn redirect_with_error(error: &str) -> Response {
    let base = oauth_redirect_base();
    let url = format!(
        "{}/login?error={}",
        base,
        urlencoding::encode(error)
    );
    Redirect::temporary(&url).into_response()
}

fn redirect_with_token(token: String, username: String) -> Response {
    let base = oauth_redirect_base();
    let url = format!(
        "{}/login?token={}&username={}",
        base,
        urlencoding::encode(&token),
        urlencoding::encode(&username)
    );
    Redirect::temporary(&url).into_response()
}

fn oauth_redirect_base() -> String {
    env::var("OAUTH_REDIRECT_BASE").unwrap_or_else(|_| "http://localhost:8080".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn oauth_state_cookie(provider: &str, state: &str) -> HeaderValue {
    let cookie = format!(
        "oauth_state_{provider}={state}; HttpOnly; SameSite=Lax; Path=/; Max-Age=600"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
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
        AuthError::InvalidCredentials => (StatusCode::UNAUTHORIZED, "Invalid credentials".into()),
        AuthError::Unconfirmed => (StatusCode::FORBIDDEN, "Please confirm your email before logging in.".into()),
        AuthError::AlreadyExists(msg) => (StatusCode::CONFLICT, msg),
        AuthError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
        AuthError::Email(msg) => (StatusCode::INTERNAL_SERVER_ERROR, format!("Email error: {msg}")),
        AuthError::Configuration(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
        AuthError::NotFound => (StatusCode::NOT_FOUND, "Not found".into()),
        AuthError::Database(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
    }
}
