#[cfg(target_arch = "wasm32")]
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
pub fn decode_public_jwt_username(token: &str) -> Option<String> {
    let secret = option_env!("JWT_PUBLIC_SECRET")?.as_bytes();
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    if !verify_hs256(signing_input.as_bytes(), parts[2], secret) {
        return None;
    }
    let payload = decode_base64_url(parts[1])?;
    let value: Value = serde_json::from_slice(&payload).ok()?;
    value.get("username").and_then(|v| v.as_str()).map(|s| s.to_string())
}

#[cfg(target_arch = "wasm32")]
fn verify_hs256(data: &[u8], signature_b64: &str, secret: &[u8]) -> bool {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use base64::Engine;

    type HmacSha256 = Hmac<Sha256>;
    let mut mac = match HmacSha256::new_from_slice(secret) {
        Ok(mac) => mac,
        Err(_) => return false,
    };
    mac.update(data);
    let expected = mac.finalize().into_bytes();
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(expected);
    encoded == signature_b64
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
