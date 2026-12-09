//! Rust bindings for the `window.epochalSolana` JS bridge.
//!
//! The bridge lives in `static/solana_wallet_bridge.js` and is loaded
//! at boot from `index.html`. It wraps Phantom / Backpack / Solflare
//! plus a lazy-loaded `@solana/web3.js` so we can deserialise an
//! unsigned transaction and hand it to the wallet for signing.
//!
//! This module is the wasm-side facade. Three async functions:
//!
//! * `is_available()` — quick boolean: does the user have a Solana
//!   wallet installed?
//! * `connect()` — pops the wallet's connect UI; resolves with the
//!   user's base58 pubkey.
//! * `sign_and_send(unsigned_tx_b64)` — pops the wallet's tx-confirm
//!   UI, signs, broadcasts via the wallet's RPC; resolves with the
//!   base58 transaction signature.
//!
//! All return `Result<_, String>` rather than `Result<_, JsValue>`
//! because callers display the error inline in the dashboard.

#![cfg(target_arch = "wasm32")]

use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectResult {
    pub pubkey: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignAndSendResult {
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignMessageResult {
    /// The wallet's 64-byte signature, hex-encoded.
    pub signature_hex: String,
}

/// Fetch the `window.epochalSolana` object. Errors if the bridge
/// script didn't load (script tag missing, network issue, CSP block).
fn bridge() -> Result<js_sys::Object, String> {
    let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
    let val = js_sys::Reflect::get(&window, &JsValue::from_str("epochalSolana"))
        .map_err(|_| "window.epochalSolana lookup failed".to_string())?;
    if val.is_undefined() || val.is_null() {
        return Err(
            "wallet bridge not loaded — solana_wallet_bridge.js is missing from index.html"
                .to_string(),
        );
    }
    val.dyn_into::<js_sys::Object>()
        .map_err(|_| "window.epochalSolana is not an object".to_string())
}

fn call_no_args(method: &str) -> Result<JsValue, String> {
    let b = bridge()?;
    let fn_val = js_sys::Reflect::get(&b, &JsValue::from_str(method))
        .map_err(|_| format!("epochalSolana.{method} missing"))?;
    let func: js_sys::Function = fn_val
        .dyn_into()
        .map_err(|_| format!("epochalSolana.{method} is not a function"))?;
    func.call0(&b).map_err(|e| stringify_js_error(&e, method))
}

fn call_one_arg(method: &str, arg: &str) -> Result<JsValue, String> {
    let b = bridge()?;
    let fn_val = js_sys::Reflect::get(&b, &JsValue::from_str(method))
        .map_err(|_| format!("epochalSolana.{method} missing"))?;
    let func: js_sys::Function = fn_val
        .dyn_into()
        .map_err(|_| format!("epochalSolana.{method} is not a function"))?;
    func.call1(&b, &JsValue::from_str(arg))
        .map_err(|e| stringify_js_error(&e, method))
}

fn stringify_js_error(e: &JsValue, context: &str) -> String {
    if let Some(s) = e.as_string() {
        return s;
    }
    // Try `error.message` for plain Error objects.
    if let Ok(msg_v) = js_sys::Reflect::get(e, &JsValue::from_str("message")) {
        if let Some(s) = msg_v.as_string() {
            return s;
        }
    }
    format!("{context} failed (no error message)")
}

/// True when a Solana wallet provider is detected on `window`.
/// Resolves false if no wallet is installed; resolves with an error
/// only when the bridge itself is missing.
pub async fn is_available() -> Result<bool, String> {
    super::script_loader::ensure_script("epochalSolana", "/static/solana_wallet_bridge.js?v=2026-12-08b").await?;
    let promise_val = call_no_args("isAvailable")?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "isAvailable did not return a Promise".to_string())?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, "isAvailable"))?;
    Ok(result.is_truthy())
}

/// Open the wallet's connect dialog. Resolves with the connected
/// user's base58 pubkey.
pub async fn connect() -> Result<ConnectResult, String> {
    super::script_loader::ensure_script("epochalSolana", "/static/solana_wallet_bridge.js?v=2026-12-08b").await?;
    let promise_val = call_no_args("connect")?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "connect did not return a Promise".to_string())?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, "connect"))?;
    serde_wasm_bindgen::from_value::<ConnectResult>(result)
        .map_err(|e| format!("connect result parse: {e}"))
}

/// Hand `unsigned_tx_base64` to the wallet, which decodes it via
/// `@solana/web3.js`, signs, and broadcasts. Resolves with the
/// base58 transaction signature; the dashboard turns that into a
/// Solscan link.
pub async fn sign_and_send(unsigned_tx_base64: &str) -> Result<SignAndSendResult, String> {
    super::script_loader::ensure_script("epochalSolana", "/static/solana_wallet_bridge.js?v=2026-12-08b").await?;
    let promise_val = call_one_arg("signAndSend", unsigned_tx_base64)?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "signAndSend did not return a Promise".to_string())?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, "signAndSend"))?;
    serde_wasm_bindgen::from_value::<SignAndSendResult>(result)
        .map_err(|e| format!("signAndSend result parse: {e}"))
}

/// Ask the wallet to sign `text` (its UTF-8 bytes). Nothing is sent
/// on-chain; the wallet shows the text and returns a signature.
pub async fn sign_message(text: &str) -> Result<SignMessageResult, String> {
    super::script_loader::ensure_script("epochalSolana", "/static/solana_wallet_bridge.js?v=2026-12-08b").await?;
    let promise_val = call_one_arg("signMessage", text)?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "signMessage did not return a Promise".to_string())?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, "signMessage"))?;
    serde_wasm_bindgen::from_value::<SignMessageResult>(result)
        .map_err(|e| format!("signMessage result parse: {e}"))
}
