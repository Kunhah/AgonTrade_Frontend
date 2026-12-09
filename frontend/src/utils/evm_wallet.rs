//! Rust bindings for the `window.epochalEvm` JS bridge.
//!
//! The bridge lives in `static/evm_wallet_bridge.js` and is loaded at
//! boot from `index.html`. It wraps any EIP-1193 wallet
//! (MetaMask / Rabby / Coinbase Wallet / Brave / Frame) so the wasm
//! frontend can connect, switch chains, and submit transactions
//! without seeing the user's key.
//!
//! This module is the wasm-side facade — identical structure to
//! `solana_wallet.rs`, just talking to a different bridge.

#![cfg(target_arch = "wasm32")]

use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectResult {
    pub address: String,
    pub chain_id_hex: String,
    pub chain_id: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChainIdResult {
    pub chain_id_hex: String,
    pub chain_id: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TxResult {
    pub tx_hash: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignatureResult {
    pub signature: String,
}

/// Plain-object shape that gets serialised straight to the JS bridge as
/// the `eth_sendTransaction` parameter object. All values are wallet-ready
/// strings: `to` and `data` are 0x-hex; `value` and `gas` are hex-prefixed
/// wei/gas (or `None` to let the wallet estimate).
#[derive(Debug, Clone, Serialize)]
pub struct TxParams {
    pub to: String,
    pub data: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas: Option<String>,
    /// Chain ID. Either a "0x"-prefixed hex string or a decimal number;
    /// the bridge accepts both. Pass-through to the wallet so it can
    /// reject if the user has switched chains since we built the tx.
    #[serde(skip_serializing_if = "Option::is_none", rename = "chainId")]
    pub chain_id: Option<u64>,
}

fn bridge() -> Result<js_sys::Object, String> {
    let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
    let val = js_sys::Reflect::get(&window, &JsValue::from_str("epochalEvm"))
        .map_err(|_| "window.epochalEvm lookup failed".to_string())?;
    if val.is_undefined() || val.is_null() {
        return Err(
            "wallet bridge not loaded — evm_wallet_bridge.js is missing from index.html"
                .to_string(),
        );
    }
    val.dyn_into::<js_sys::Object>()
        .map_err(|_| "window.epochalEvm is not an object".to_string())
}

fn stringify_js_error(e: &JsValue, context: &str) -> String {
    if let Some(s) = e.as_string() {
        return s;
    }
    if let Ok(msg_v) = js_sys::Reflect::get(e, &JsValue::from_str("message")) {
        if let Some(s) = msg_v.as_string() {
            return s;
        }
    }
    format!("{context} failed (no error message)")
}

fn call_no_args(method: &str) -> Result<JsValue, String> {
    let b = bridge()?;
    let fn_val = js_sys::Reflect::get(&b, &JsValue::from_str(method))
        .map_err(|_| format!("epochalEvm.{method} missing"))?;
    let func: js_sys::Function = fn_val
        .dyn_into()
        .map_err(|_| format!("epochalEvm.{method} is not a function"))?;
    func.call0(&b).map_err(|e| stringify_js_error(&e, method))
}

fn call_with_value(method: &str, arg: &JsValue) -> Result<JsValue, String> {
    let b = bridge()?;
    let fn_val = js_sys::Reflect::get(&b, &JsValue::from_str(method))
        .map_err(|_| format!("epochalEvm.{method} missing"))?;
    let func: js_sys::Function = fn_val
        .dyn_into()
        .map_err(|_| format!("epochalEvm.{method} is not a function"))?;
    func.call1(&b, arg).map_err(|e| stringify_js_error(&e, method))
}

async fn await_promise<T>(promise_val: JsValue, ctx: &str) -> Result<T, String>
where
    T: for<'de> serde::Deserialize<'de>,
{
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| format!("{ctx} did not return a Promise"))?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, ctx))?;
    serde_wasm_bindgen::from_value::<T>(result).map_err(|e| format!("{ctx} result parse: {e}"))
}

/// True when an EIP-1193 provider is detected on `window.ethereum`.
pub async fn is_available() -> Result<bool, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_no_args("isAvailable")?;
    let promise: js_sys::Promise = promise_val
        .dyn_into()
        .map_err(|_| "isAvailable did not return a Promise".to_string())?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|e| stringify_js_error(&e, "isAvailable"))?;
    Ok(result.is_truthy())
}

/// Pop the wallet's connect dialog. Resolves with the user's address
/// (checksummed 0x-hex) and the currently-active chain id.
pub async fn connect() -> Result<ConnectResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_no_args("connect")?;
    await_promise(promise_val, "connect").await
}

/// Read the wallet's current chain id without prompting.
pub async fn get_chain_id() -> Result<ChainIdResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_no_args("getChainId")?;
    await_promise(promise_val, "getChainId").await
}

/// Ask the wallet to switch the active chain. Returns the new chain id
/// on success; on failure the user either declined or the chain isn't
/// known to the wallet (error code 4902 — caller can prompt the user
/// to add the chain manually).
pub async fn switch_chain(chain_id_dec: u64) -> Result<ChainIdResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_with_value("switchChain", &JsValue::from_f64(chain_id_dec as f64))?;
    await_promise(promise_val, "switchChain").await
}

/// Hand `params` to the wallet for signing + broadcast. The wallet
/// fills in `from` from the connected account and pops its tx-confirm
/// UI. Resolves with the broadcast tx hash; the dashboard turns that
/// into a per-chain explorer link.
pub async fn sign_and_send(params: &TxParams) -> Result<TxResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let js = serde_wasm_bindgen::to_value(params)
        .map_err(|e| format!("serialise txParams: {e}"))?;
    let promise_val = call_with_value("signAndSend", &js)?;
    await_promise(promise_val, "signAndSend").await
}

/// Sign an arbitrary UTF-8 message via `personal_sign`. Returned
/// signature is 0x-hex with the recovery byte appended (65 bytes total).
pub async fn personal_sign(message: &str) -> Result<SignatureResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_with_value("personalSign", &JsValue::from_str(message))?;
    await_promise(promise_val, "personalSign").await
}

/// Sign EIP-712 typed data (`eth_signTypedData_v4`) with the connected
/// account. `typed_data_json` is the full `{types, domain, primaryType,
/// message}` object as a JSON string. Returns the 65-byte 0x-hex signature.
pub async fn sign_typed_data(typed_data_json: &str) -> Result<SignatureResult, String> {
    super::script_loader::ensure_script("epochalEvm", "/static/evm_wallet_bridge.js?v=2026-05-21").await?;
    let promise_val = call_with_value("signTypedData", &JsValue::from_str(typed_data_json))?;
    await_promise(promise_val, "signTypedData").await
}
