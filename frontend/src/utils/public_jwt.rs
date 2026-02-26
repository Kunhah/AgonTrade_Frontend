#[cfg(target_arch = "wasm32")]
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
pub fn decode_public_jwt_username(token: &str) -> Option<String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let header = decode_base64_url(parts[0])?;
    let header_value: Value = serde_json::from_slice(&header).ok()?;
    if header_value.get("alg")?.as_str()? != "EdDSA" {
        return None;
    }
    let payload = decode_base64_url(parts[1])?;
    let value: Value = serde_json::from_slice(&payload).ok()?;
    value.get("username").and_then(|v| v.as_str()).map(|s| s.to_string())
}

#[cfg(target_arch = "wasm32")]
fn decode_base64_url(value: &str) -> Option<Vec<u8>> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    URL_SAFE_NO_PAD.decode(value).ok()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn decode_public_jwt_username(_token: &str) -> Option<String> {
    None
}
