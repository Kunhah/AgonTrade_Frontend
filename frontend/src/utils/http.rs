#[cfg(target_arch = "wasm32")]
use js_sys::Uint8Array;
#[cfg(target_arch = "wasm32")]
use serde::de::DeserializeOwned;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;
#[cfg(target_arch = "wasm32")]
use web_sys::{Headers, HtmlDocument, Request, RequestCredentials, RequestInit, Response};

#[cfg(target_arch = "wasm32")]
pub fn set_credentials(opts: &mut RequestInit) {
    opts.set_credentials(RequestCredentials::Include);
}

#[cfg(target_arch = "wasm32")]
pub fn set_csrf_header(headers: &web_sys::Headers) {
    if let Some(token) = get_cookie("csrf_token") {
        let _ = headers.set("X-CSRF-Token", &token);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn get_cookie(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let document: HtmlDocument = window.document()?.dyn_into().ok()?;
    let cookies = document.cookie().ok()?;
    for part in cookies.split(';') {
        let trimmed = part.trim();
        if let Some(value) = trimmed.strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub async fn rest_request_bytes(
    method: &str,
    url: &str,
    body: Option<String>,
) -> Result<Vec<u8>, String> {
    let mut opts = RequestInit::new();
    opts.set_method(method);
    set_credentials(&mut opts);
    if let Some(ref payload) = body {
        opts.set_body(&wasm_bindgen::JsValue::from_str(payload));
    }
    let headers = Headers::new().map_err(|_| "Failed to build headers")?;
    if body.is_some() {
        headers
            .set("Content-Type", "application/json")
            .map_err(|_| "Failed to set content-type header")?;
    }
    set_csrf_header(&headers);
    opts.set_headers(&headers);
    let request =
        Request::new_with_str_and_init(url, &opts).map_err(|_| "Failed to build request")?;
    let window = web_sys::window().ok_or("No window")?;
    let response_value = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Request failed")?;
    let response: Response = response_value
        .dyn_into()
        .map_err(|_| "Failed to read response")?;
    let status = response.status();
    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|_| "Failed to read response body")?,
    )
    .await
    .map_err(|_| "Failed to read response body")?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    if status >= 400 {
        let detail = String::from_utf8(bytes).unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("HTTP {}", status));
        }
        return Err(friendly_error_message(&detail));
    }
    Ok(bytes)
}

/// When the backend returns a JSON body like `{"success": false, "error": "..."}`
/// (or the legacy `message` field), surface only the readable message instead of
/// the escaped JSON. Falls back to the raw text if the body is not JSON or has
/// no recognized error field.
#[cfg(target_arch = "wasm32")]
pub fn friendly_error_message(raw: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
        // When a body carries BOTH fields, `message` is the human sentence
        // and `error` is a machine code (e.g. the lifecycle endpoints send
        // {"error":"lifecycle_violation","message":"A strategy cannot…"}) —
        // show the sentence. Bodies with only `error` still use it verbatim.
        if let Some(msg) = value
            .get("message")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("error").and_then(|v| v.as_str()))
        {
            return msg.to_string();
        }
    }
    raw.to_string()
}

#[cfg(target_arch = "wasm32")]
pub async fn rest_text(method: &str, url: &str, body: Option<String>) -> Result<String, String> {
    let bytes = rest_request_bytes(method, url, body).await?;
    String::from_utf8(bytes).map_err(|e| format!("{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn rest_json<T: DeserializeOwned>(
    method: &str,
    url: &str,
    body: Option<String>,
) -> Result<T, String> {
    let bytes = rest_request_bytes(method, url, body).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{e}"))
}

/// Raw CSV upload for research datasets (`POST /api/datasets`): text/csv body,
/// metadata via `x-dataset-*` headers. Separate from `rest_request_bytes`
/// because that helper hardcodes a JSON content type.
#[cfg(target_arch = "wasm32")]
pub async fn rest_upload_csv(
    url: &str,
    csv: String,
    name: &str,
    mapping_json: Option<String>,
) -> Result<Vec<u8>, String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    set_credentials(&mut opts);
    opts.set_body(&wasm_bindgen::JsValue::from_str(&csv));
    let headers = Headers::new().map_err(|_| "Failed to build headers")?;
    headers
        .set("Content-Type", "text/csv")
        .map_err(|_| "Failed to set content-type header")?;
    headers
        .set("x-dataset-name", name)
        .map_err(|_| "Failed to set dataset name header")?;
    if let Some(mapping) = mapping_json {
        headers
            .set("x-dataset-mapping", &mapping)
            .map_err(|_| "Failed to set mapping header")?;
    }
    set_csrf_header(&headers);
    opts.set_headers(&headers);
    let request =
        Request::new_with_str_and_init(url, &opts).map_err(|_| "Failed to build request")?;
    let window = web_sys::window().ok_or("No window")?;
    let response_value = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Request failed")?;
    let response: Response = response_value
        .dyn_into()
        .map_err(|_| "Failed to read response")?;
    let status = response.status();
    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|_| "Failed to read response body")?,
    )
    .await
    .map_err(|_| "Failed to read response body")?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    if status >= 400 {
        let detail = String::from_utf8(bytes).unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("HTTP {}", status));
        }
        return Err(detail);
    }
    Ok(bytes)
}

/// Raw binary upload with an explicit content type.
///
/// The chart reader takes raw image bytes with `Content-Type: image/jpeg` and
/// its hints in the query string — deliberately not multipart, so no filename
/// or form metadata reaches the server to be careful about. `rest_request_bytes`
/// hardcodes a JSON content type and takes a `String`, neither of which works
/// for an image, hence a separate helper rather than a parameterised one.
#[cfg(target_arch = "wasm32")]
pub async fn rest_upload_binary(
    url: &str,
    bytes: Vec<u8>,
    content_type: &str,
) -> Result<Vec<u8>, String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    set_credentials(&mut opts);
    let payload = Uint8Array::from(bytes.as_slice());
    opts.set_body(&payload);
    let headers = Headers::new().map_err(|_| "Failed to build headers")?;
    headers
        .set("Content-Type", content_type)
        .map_err(|_| "Failed to set content-type header")?;
    set_csrf_header(&headers);
    opts.set_headers(&headers);
    let request =
        Request::new_with_str_and_init(url, &opts).map_err(|_| "Failed to build request")?;
    let window = web_sys::window().ok_or("No window")?;
    let response_value = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Request failed")?;
    let response: Response = response_value
        .dyn_into()
        .map_err(|_| "Failed to read response")?;
    let status = response.status();
    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|_| "Failed to read response body")?,
    )
    .await
    .map_err(|_| "Failed to read response body")?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    if status >= 400 {
        let detail = String::from_utf8(bytes).unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("HTTP {status}"));
        }
        return Err(detail);
    }
    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rest_upload_binary(
    _url: &str,
    _bytes: Vec<u8>,
    _content_type: &str,
) -> Result<Vec<u8>, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rest_upload_csv(
    _url: &str,
    _csv: String,
    _name: &str,
    _mapping_json: Option<String>,
) -> Result<Vec<u8>, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_credentials<T>(_opts: &mut T) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_csrf_header<T>(_headers: &T) {}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rest_request_bytes(
    _method: &str,
    _url: &str,
    _body: Option<String>,
) -> Result<Vec<u8>, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rest_text(_method: &str, _url: &str, _body: Option<String>) -> Result<String, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn rest_json<T>(
    _method: &str,
    _url: &str,
    _body: Option<String>,
) -> Result<T, String> {
    Err("REST requests are only supported in web builds.".into())
}
