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
    let response = proxy_with_refresh(method, path, body_bytes, build_headers(has_body)).await?;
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
    let parsed = serde_json::from_slice(&response.body).map_err(|e| format!("{e}"))?;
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
    let response = proxy_with_refresh(method, path, body_bytes, build_headers(has_body)).await?;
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
    let response = proxy_with_refresh(method, path, None, build_headers(false)).await?;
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
    headers: Vec<(String, String)>,
) -> Result<crate::grpc::epochalquant_frontend::ProxyResponse, String> {
    let response = match proxy_request(method, path, body.clone(), headers.clone()).await {
        Ok(response) => response,
        Err(err) => {
            let wrapped = synthetic_500_comm_failure(method, path, &err);
            debug_transport(&format!("transport failure: {wrapped}"));
            return Err(wrapped);
        }
    };
    if response.status == 401 {
        debug_transport(&format!(
            "received 401 path={}, attempting refresh and retry",
            path
        ));
        let _ = crate::utils::auth_refresh::refresh_session().await;
        return match proxy_request(method, path, body, headers).await {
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
