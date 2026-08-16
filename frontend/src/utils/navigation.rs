#[cfg(target_arch = "wasm32")]
const APPROVED_CHECKOUT_HOST_SUFFIXES: &[&str] = &["stripe.com", "paypal.com"];

#[cfg(target_arch = "wasm32")]
pub fn decoded_query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(name)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn decoded_query_param(_name: &str) -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn encode_query_value(value: &str) -> String {
    js_sys::encode_uri_component(value)
        .as_string()
        .unwrap_or_else(|| value.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn encode_query_value(value: &str) -> String {
    value.to_string()
}

#[cfg(target_arch = "wasm32")]
pub fn navigate_to_internal_path(path: &str) -> Result<(), String> {
    let url = validated_internal_path(path)?;
    let window = web_sys::window().ok_or("No window")?;
    window
        .location()
        .set_href(&url)
        .map_err(|_| "Failed to navigate".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn navigate_to_internal_path(_path: &str) -> Result<(), String> {
    Err("Navigation is only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
pub fn navigate_to_checkout_url(url: &str) -> Result<(), String> {
    let safe = validated_checkout_url(url)?;
    let window = web_sys::window().ok_or("No window")?;
    window
        .location()
        .set_href(&safe)
        .map_err(|_| "Failed to navigate".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn navigate_to_checkout_url(_url: &str) -> Result<(), String> {
    Err("Navigation is only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
pub fn validated_wallet_uri(uri: &str) -> Result<String, String> {
    let trimmed = uri.trim();
    if trimmed.is_empty() {
        return Err("Missing wallet link".to_string());
    }
    if trimmed.starts_with("ethereum:") || trimmed.starts_with("solana:") {
        return Ok(trimmed.to_string());
    }
    validated_checkout_url(trimmed)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn validated_wallet_uri(_uri: &str) -> Result<String, String> {
    Err("Wallet links are only supported in web builds.".into())
}

#[cfg(target_arch = "wasm32")]
fn validated_internal_path(path: &str) -> Result<String, String> {
    let trimmed = path.trim();
    if !trimmed.starts_with('/') || trimmed.starts_with("//") {
        return Err("Unsafe internal navigation target".to_string());
    }
    let parsed = parse_with_origin(trimmed)?;
    if !is_same_origin(&parsed)? {
        return Err("Cross-origin internal navigation rejected".to_string());
    }
    Ok(parsed.pathname())
}

#[cfg(target_arch = "wasm32")]
fn validated_checkout_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Missing checkout URL".to_string());
    }
    if trimmed.starts_with('/') {
        return validated_internal_path(trimmed);
    }

    let parsed = parse_with_origin(trimmed)?;
    let protocol = parsed.protocol();
    let hostname = parsed.hostname().to_ascii_lowercase();
    let same_origin = is_same_origin(&parsed)?;

    match protocol.as_str() {
        "https:" => {
            if same_origin || host_matches_allowlist(&hostname) {
                Ok(parsed.href())
            } else {
                Err("Unapproved checkout host".to_string())
            }
        }
        "http:" => {
            if same_origin && is_local_host(&hostname) {
                Ok(parsed.href())
            } else {
                Err("Insecure checkout URL rejected".to_string())
            }
        }
        _ => Err("Unsupported checkout URL scheme".to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_with_origin(raw: &str) -> Result<web_sys::Url, String> {
    let window = web_sys::window().ok_or("No window")?;
    let origin = window.location().origin().map_err(|_| "Missing origin")?;
    web_sys::Url::new_with_base(raw, &origin).map_err(|_| "Invalid URL".to_string())
}

#[cfg(target_arch = "wasm32")]
fn is_same_origin(url: &web_sys::Url) -> Result<bool, String> {
    let window = web_sys::window().ok_or("No window")?;
    let origin = window.location().origin().map_err(|_| "Missing origin")?;
    Ok(url.origin() == origin)
}

#[cfg(target_arch = "wasm32")]
fn host_matches_allowlist(hostname: &str) -> bool {
    APPROVED_CHECKOUT_HOST_SUFFIXES.iter().any(|suffix| {
        hostname == *suffix || hostname.ends_with(&format!(".{suffix}"))
    })
}

#[cfg(target_arch = "wasm32")]
fn is_local_host(hostname: &str) -> bool {
    hostname == "localhost" || hostname == "127.0.0.1" || hostname == "[::1]"
}
