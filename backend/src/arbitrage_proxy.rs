//! Reverse proxy from the frontend server to the `EpochalQuant_Arbitrage`
//! container.
//!
//! The arbitrage service is a standalone Rust microservice (its own Dokploy
//! container) that exposes an Axum REST API on `:8090` and authenticates the
//! EpochalQuant Ed25519 session token (Bearer header or `access_token` cookie).
//! The Dioxus dashboard panel calls `/api/arbitrage/...` same-origin so the
//! browser's cookies flow automatically; this module forwards those calls to
//! the container, attaching the caller's access token as a Bearer header.
//!
//! Everything under `/api/arbitrage/{*rest}` is forwarded verbatim (method,
//! remaining path, query string, and JSON body) to `${ARBITRAGE_URL}/{rest}`.
//! The arbitrage routes themselves live under `/api/v1/...` and `/health`, so a
//! browser call to `/api/arbitrage/api/v1/profiles` reaches the container's
//! `/api/v1/profiles`.

use std::sync::OnceLock;

use axum::{
    body::{Body, Bytes},
    extract::{OriginalUri, RawQuery},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use reqwest::Client;

use crate::extract_auth_token;

/// Whether the arbitrage module is locked off for all clients.
///
/// For contractual reasons we cannot expose the arbitrage module to clients
/// yet, so this defaults to **locked**. Every `/api/arbitrage/*` call is
/// rejected with `403` before the container is ever dialed. To re-enable the
/// module (e.g. once the contract clears), set `ARBITRAGE_MODULE_LOCKED=false`
/// (or `0`) in the environment.
fn arbitrage_module_locked() -> bool {
    std::env::var("ARBITRAGE_MODULE_LOCKED")
        .map(|v| {
            let v = v.trim();
            // Anything explicitly falsy unlocks; otherwise stay locked (fail-safe).
            !(v == "0" || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("no"))
        })
        .unwrap_or(true)
}

/// Base URL of the arbitrage container. Defaults to the in-network service name
/// used by `docker-compose.dokploy.yml`.
fn arbitrage_base_url() -> String {
    std::env::var("EPOCHALQUANT_ARBITRAGE_URL")
        .ok()
        .map(|v| v.trim_end_matches('/').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "http://arbitrage:8090".to_string())
}

/// Shared reqwest client (connection pool) for the proxy.
fn http_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(Client::new)
}

/// Strip the `/api/arbitrage` mount prefix from the incoming path, yielding the
/// path to forward to the arbitrage container (always leading-slashed).
fn upstream_path(original: &str) -> String {
    let rest = original
        .strip_prefix("/api/arbitrage")
        .unwrap_or(original)
        .trim_start_matches('/');
    format!("/{rest}")
}

/// Catch-all proxy handler mounted at `/api/arbitrage/{*rest}` for every method.
pub async fn proxy(
    method: Method,
    OriginalUri(uri): OriginalUri,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Arbitrage is gated off for clients (contractual). When locked, reject
    // every call here — this is the single chokepoint all browser arbitrage
    // traffic flows through, so the container is never reachable from clients.
    if arbitrage_module_locked() {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({
                "error": "arbitrage_locked",
                "message": "The arbitrage module is not available."
            })),
        )
            .into_response();
    }

    // Every arbitrage endpoint requires the EpochalQuant session; surface a 401
    // before we ever dial the container.
    let token = match extract_auth_token(&headers) {
        Ok(token) => token,
        Err(status) => return status.into_response(),
    };

    let mut target = format!("{}{}", arbitrage_base_url(), upstream_path(uri.path()));
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        target.push('?');
        target.push_str(&q);
    }

    let reqwest_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(m) => m,
        Err(_) => return StatusCode::METHOD_NOT_ALLOWED.into_response(),
    };

    let mut request = http_client()
        .request(reqwest_method, &target)
        .bearer_auth(token);

    // Forward the content-type and a non-empty body as-is.
    if let Some(ct) = headers.get(axum::http::header::CONTENT_TYPE) {
        request = request.header(reqwest::header::CONTENT_TYPE, ct.as_bytes());
    }
    if !body.is_empty() {
        request = request.body(body.to_vec());
    }

    match request.send().await {
        Ok(upstream) => {
            let status = upstream.status();
            let content_type = upstream
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/json")
                .to_string();
            let bytes = upstream.bytes().await.unwrap_or_default();
            let mut response = Response::new(Body::from(bytes));
            *response.status_mut() =
                StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
            if let Ok(value) = content_type.parse() {
                response
                    .headers_mut()
                    .insert(axum::http::header::CONTENT_TYPE, value);
            }
            response
        }
        Err(error) => {
            tracing::error!(?error, target = %target, "arbitrage proxy upstream request failed");
            (
                StatusCode::BAD_GATEWAY,
                axum::Json(serde_json::json!({
                    "error": "arbitrage_unreachable",
                    "message": "The arbitrage service is unavailable. Please try again shortly."
                })),
            )
                .into_response()
        }
    }
}
