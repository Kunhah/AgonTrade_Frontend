use serde::de::DeserializeOwned;

#[cfg(target_arch = "wasm32")]
use crate::grpc::proxy_request;
#[cfg(target_arch = "wasm32")]
use web_sys::console;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::get_cookie;

#[cfg(target_arch = "wasm32")]
fn build_headers(has_body: bool) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    if has_body {
        headers.push(("content-type".to_string(), "application/json".to_string()));
    }
    if let Some(token) = get_cookie("csrf_token") {
        headers.push(("x-csrf-token".to_string(), token));
    }
    headers
}

#[cfg(target_arch = "wasm32")]
fn debug_transport(message: &str) {
    console::log_1(&format!("[transport] {}", message).into());
}

#[cfg(target_arch = "wasm32")]
fn synthetic_500_comm_failure(method: &str, path: &str, reason: &str) -> String {
    format!(
        "HTTP 500: backend communication failure ({method} {path}) | reason={reason}"
    )
}

#[cfg(target_arch = "wasm32")]
pub async fn grpc_json<T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<String>,
) -> Result<T, String> {
    debug_transport(&format!(
        "json request method={} path={} body_present={}",
        method,
        path,
        body.as_ref().map(|v| !v.is_empty()).unwrap_or(false)
    ));
    let has_body = body.is_some();
    let body_bytes = body.map(|value| value.into_bytes());
    let response = proxy_with_refresh(method, path, body_bytes, has_body).await?;
    debug_transport(&format!("json response path={} status={}", path, response.status));
    if response.status >= 400 {
        let detail = String::from_utf8(response.body).unwrap_or_default();
        debug_transport(&format!(
            "json error path={} status={} detail={}",
            path, response.status, detail
        ));
        if detail.is_empty() {
            return Err(format!("HTTP {}", response.status));
        }
        return Err(crate::utils::http::friendly_error_message(&detail));
    }
    let parsed = serde_json::from_slice(&response.body).map_err(|e| {
        // A `status < 400` response whose body is not JSON is almost always the
        // static/edge host serving the SPA `index.html` because the request never
        // reached a real backend route (endpoint not deployed, or a proxy/routing
        // gap). Surface that plainly instead of a cryptic serde error like
        // "expected value at line 1 column 1".
        let looks_like_html = response.content_type.to_ascii_lowercase().contains("html")
            || response
                .body
                .iter()
                .find(|b| !b.is_ascii_whitespace())
                .map(|b| *b == b'<')
                .unwrap_or(false);
        if looks_like_html {
            format!(
                "backend returned HTML instead of JSON (HTTP {}) for {path} — the API endpoint is not reachable (endpoint not deployed or a routing/proxy issue)",
                response.status
            )
        } else {
            format!("invalid JSON from backend (HTTP {}) for {path}: {e}", response.status)
        }
    })?;
    Ok(parsed)
}

#[cfg(target_arch = "wasm32")]
pub async fn grpc_text(
    method: &str,
    path: &str,
    body: Option<String>,
) -> Result<String, String> {
    debug_transport(&format!(
        "text request method={} path={} body_present={}",
        method,
        path,
        body.as_ref().map(|v| !v.is_empty()).unwrap_or(false)
    ));
    let has_body = body.is_some();
    let body_bytes = body.map(|value| value.into_bytes());
    let response = proxy_with_refresh(method, path, body_bytes, has_body).await?;
    let text = String::from_utf8(response.body).map_err(|e| format!("{e}"))?;
    debug_transport(&format!(
        "text response path={} status={} body={}",
        path, response.status, text
    ));
    if response.status >= 400 {
        if text.is_empty() {
            return Err(format!("HTTP {}", response.status));
        }
        return Err(crate::utils::http::friendly_error_message(&text));
    }
    Ok(text)
}

#[cfg(target_arch = "wasm32")]
pub async fn grpc_bytes(method: &str, path: &str) -> Result<Vec<u8>, String> {
    let response = proxy_with_refresh(method, path, None, false).await?;
    if response.status >= 400 {
        let detail = String::from_utf8(response.body).unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("HTTP {}", response.status));
        }
        return Err(crate::utils::http::friendly_error_message(&detail));
    }
    Ok(response.body)
}

#[cfg(target_arch = "wasm32")]
async fn proxy_with_refresh(
    method: &str,
    path: &str,
    body: Option<Vec<u8>>,
    has_body: bool,
) -> Result<crate::grpc::epochalquant_frontend::ProxyResponse, String> {
    let response = match proxy_request(method, path, body.clone(), build_headers(has_body)).await {
        Ok(response) => response,
        Err(err) => {
            let wrapped = synthetic_500_comm_failure(method, path, &err);
            debug_transport(&format!("transport failure: {wrapped}"));
            return Err(wrapped);
        }
    };
    // Self-heal two recoverable auth failures with a single refresh + retry:
    //   * 401 — the access token expired; refresh_session() renews it.
    //   * empty-body 403 — the backend CSRF gate rejected us because the
    //     browser holds a session cookie but no readable `csrf_token` cookie
    //     (a session minted before the CSRF cookie existed, or by a flow that
    //     didn't set it). refresh_session() re-mints `csrf_token`. We only
    //     treat the EMPTY-body 403 this way so genuine authorization 403s
    //     (which carry a JSON error body) are surfaced, not silently retried.
    // Headers are rebuilt AFTER the refresh so the retry carries the freshly
    // minted csrf token — the first attempt's header vec reflects the stale
    // cookie state and would just reproduce the failure.
    let needs_csrf_heal = response.status == 403 && response.body.is_empty();
    if response.status == 401 || needs_csrf_heal {
        debug_transport(&format!(
            "received {} path={}, refreshing session and retrying",
            response.status, path
        ));
        let _ = crate::utils::auth_refresh::refresh_session().await;
        return match proxy_request(method, path, body, build_headers(has_body)).await {
            Ok(response) => Ok(response),
            Err(err) => {
                let wrapped = synthetic_500_comm_failure(method, path, &err);
                debug_transport(&format!("transport failure after refresh retry: {wrapped}"));
                Err(wrapped)
            }
        };
    }
    Ok(response)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn grpc_json<T: DeserializeOwned>(
    _method: &str,
    _path: &str,
    _body: Option<String>,
) -> Result<T, String> {
    Err("gRPC only supported in web build.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn grpc_text(
    _method: &str,
    _path: &str,
    _body: Option<String>,
) -> Result<String, String> {
    Err("gRPC only supported in web build.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn grpc_bytes(_method: &str, _path: &str) -> Result<Vec<u8>, String> {
    Err("gRPC only supported in web build.".into())
}
