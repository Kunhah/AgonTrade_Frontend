#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use tiny_keccak::Hasher;

#[cfg(target_arch = "wasm32")]
use gloo_timers::future::TimeoutFuture;
#[cfg(target_arch = "wasm32")]
use js_sys::Array;
#[cfg(target_arch = "wasm32")]
use js_sys::JSON;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
use crate::i18n::{t, Language};

#[derive(Props, Clone, PartialEq)]
pub struct AllowanceApprovalCardProps {
    pub lang: Language,
    #[props(default)]
    pub referrer: Option<String>,
}

#[component]
pub fn AllowanceApprovalCard(props: AllowanceApprovalCardProps) -> Element {
    let language = props.lang;
    let referrer = props.referrer.clone();
    let loading = use_signal(|| false);
    let status_message = use_signal(|| Option::<String>::None);
    let mut error_message = use_signal(|| Option::<String>::None);

    let on_approve = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let referrer = referrer.clone();
            let mut loading = loading.clone();
            let mut status_message = status_message.clone();
            let mut error_message = error_message.clone();
            loading.set(true);
            status_message.set(None);
            error_message.set(None);
            spawn_local(async move {
                match approve_allowance_and_optional_referral(referrer, language).await {
                    Ok(_) => status_message.set(Some(t(language, "allowance.approve.success").to_string())),
                    Err(err) => error_message.set(Some(err)),
                }
                loading.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &referrer;
            error_message.set(Some(t(language, "errors.allowance.web_only").to_string()));
        }
    };

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            div { class: "card-header",
                h3 { class: "card-title", { t(language, "allowance.title") } }
            }
            p { style: "color: var(--text-muted); margin: 0 0 0.8rem;", { t(language, "allowance.description") } }
            p { style: "color: var(--text-muted); margin: 0 0 0.8rem; font-size: 0.9rem;", { t(language, "allowance.max") } }
            button {
                class: "btn btn-primary",
                disabled: *loading.read(),
                onclick: on_approve,
                { if *loading.read() { t(language, "allowance.approve.loading") } else { t(language, "allowance.approve.cta") } }
            }
            if let Some(msg) = status_message.read().clone() {
                div { class: "alert alert-success", style: "margin-top: 0.8rem;", "{msg}" }
            }
            if let Some(err) = error_message.read().clone() {
                div { class: "alert alert-danger", style: "margin-top: 0.8rem;", "{err}" }
            }
        }
    }
}

pub fn looks_like_allowance_error(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    lower.contains("allowance")
        || lower.contains("insufficient allowance")
        || lower.contains("approve")
        || lower.contains("erc20: insufficient")
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
struct ReferralConfig {
    selected_chain: String,
    allowance_spender_address: Option<String>,
    allowance_tokens: Vec<String>,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_referral_config(chain: &str) -> Result<ReferralConfig, String> {
    let value: Value = grpc_json(
        "GET",
        &format!("/api/config/referral?chain={chain}"),
        None,
    )
    .await?;
    let allowance_tokens = value
        .get("allowance_tokens")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(ReferralConfig {
        selected_chain: value
            .get("selected_chain")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        allowance_spender_address: value
            .get("allowance_spender_address")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        allowance_tokens,
    })
}

#[cfg(target_arch = "wasm32")]
async fn approve_allowance_and_optional_referral(
    referrer: Option<String>,
    language: Language,
) -> Result<(), String> {
    let wallet_chain = request_wallet_chain(language).await?;
    let cfg = fetch_referral_config(&wallet_chain.selected_chain).await?;
    if !cfg.selected_chain.eq_ignore_ascii_case(&wallet_chain.selected_chain) {
        return Err(format!(
            "{}: {} / {}",
            t(language, "errors.allowance.chain_mismatch"),
            wallet_chain.selected_chain,
            cfg.selected_chain
        ));
    }
    let allowance_spender = cfg
        .allowance_spender_address
        .as_deref()
        .and_then(normalized_address)
        .ok_or_else(|| t(language, "errors.allowance.spender_missing").to_string())?;
    ensure_contract_code(&allowance_spender, "spender", language).await?;

    let allowance_tokens: Vec<String> = cfg
        .allowance_tokens
        .iter()
        .filter_map(|t| normalized_address(t))
        .collect();
    if allowance_tokens.is_empty() {
        return Err(format!(
            "{}: {}",
            t(language, "errors.allowance.no_tokens_configured"),
            wallet_chain.selected_chain
        ));
    }

    // Capture the connected wallet once and use the same account for all txs in this flow.
    let wallet = request_wallet_account(language).await?;

    // Persist the wallet -> user link first so the bot can find this wallet even if the
    // user closes the page mid-approval.
    link_wallet_on_backend(&wallet, &wallet_chain.selected_chain).await?;

    for token in &allowance_tokens {
        ensure_contract_code(token, "token", language).await?;
        let approve_tx_hash =
            approve_token_max_allowance(&wallet, token, &allowance_spender, language).await?;
        await_tx_success(&approve_tx_hash, 45, language).await?;
    }

    let _ = referrer;
    register_referral_on_backend(&wallet, Some(wallet_chain.selected_chain), language).await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn link_wallet_on_backend(wallet_address: &str, chain: &str) -> Result<(), String> {
    let payload = serde_json::json!({
        "wallet_address": wallet_address,
        "chain": chain,
    });
    let _: Value =
        grpc_json("POST", "/api/wallet/link", Some(payload.to_string())).await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn approve_token_max_allowance(
    from_account: &str,
    token_address: &str,
    spender: &str,
    language: Language,
) -> Result<String, String> {
    let data = encode_erc20_approve_max(spender, language)?;
    let payload = serde_json::json!({
        "method": "eth_sendTransaction",
        "params": [{
            "from": from_account,
            "to": token_address,
            "data": data,
        }]
    });
    let tx = ethereum_request(payload, language).await?;
    let tx_hash = tx
        .as_string()
        .ok_or_else(|| t(language, "errors.allowance.approve_no_hash").to_string())?;
    Ok(tx_hash)
}

#[cfg(target_arch = "wasm32")]
async fn register_referral_on_backend(
    wallet_address: &str,
    chain: Option<String>,
    language: Language,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "wallet_address": wallet_address,
        "chain": chain,
    });
    let response: Value =
        grpc_json("POST", "/api/affiliate/register-onchain", Some(payload.to_string())).await?;
    let submitted = response
        .get("submitted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if submitted {
        return Ok(());
    }
    let skipped_reason = response
        .get("skipped_reason")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if skipped_reason.is_empty() || skipped_reason == "no_registered_affiliate" {
        Ok(())
    } else {
        Err(format!(
            "{}: {}",
            t(language, "errors.allowance.referral_skipped"),
            skipped_reason
        ))
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn request_wallet_account(language: Language) -> Result<String, String> {
    let accounts_value =
        ethereum_request(serde_json::json!({ "method": "eth_requestAccounts" }), language).await?;
    if let Some(array) = accounts_value.dyn_ref::<Array>() {
        return array
            .get(0)
            .as_string()
            .ok_or_else(|| t(language, "errors.allowance.no_wallet_connected").to_string());
    }
    accounts_value
        .as_string()
        .ok_or_else(|| t(language, "errors.allowance.no_wallet_connected").to_string())
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
struct WalletChain {
    selected_chain: String,
}

#[cfg(target_arch = "wasm32")]
async fn request_wallet_chain(language: Language) -> Result<WalletChain, String> {
    let chain_id =
        ethereum_request(serde_json::json!({ "method": "eth_chainId" }), language).await?;
    let chain_id = chain_id
        .as_string()
        .ok_or_else(|| t(language, "errors.allowance.no_chain_id").to_string())?;
    let selected_chain = chain_name_from_chain_id(&chain_id).ok_or_else(|| {
        format!(
            "{}: {}",
            t(language, "errors.allowance.unsupported_chain"),
            chain_id
        )
    })?;
    Ok(WalletChain { selected_chain })
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn await_tx_success(tx_hash: &str, max_attempts: u32, language: Language) -> Result<(), String> {
    for _ in 0..max_attempts {
        let receipt_value = ethereum_request(
            serde_json::json!({
                "method": "eth_getTransactionReceipt",
                "params": [tx_hash],
            }),
            language,
        )
        .await?;

        if receipt_value.is_null() || receipt_value.is_undefined() {
            TimeoutFuture::new(2000).await;
            continue;
        }

        let receipt: Value = receipt_value
            .into_serde()
            .map_err(|_| t(language, "errors.allowance.receipt_parse").to_string())?;
        let status = receipt.get("status").and_then(|v| v.as_str()).unwrap_or_default();
        if status.eq_ignore_ascii_case("0x1") || status == "1" {
            return Ok(());
        }
        if status.eq_ignore_ascii_case("0x0") || status == "0" {
            return Err(format!(
                "{}: {}",
                t(language, "errors.allowance.tx_failed"),
                tx_hash
            ));
        }

        TimeoutFuture::new(2000).await;
    }
    Err(format!(
        "{}: {}",
        t(language, "errors.allowance.tx_timeout"),
        tx_hash
    ))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn normalized_address(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("0x0000000000000000000000000000000000000000") {
        return None;
    }
    let clean = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X"))?;
    if clean.len() != 40 || !clean.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("0x{}", clean.to_ascii_lowercase()))
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn ethereum_request(payload: serde_json::Value, language: Language) -> Result<JsValue, String> {
    let window =
        web_sys::window().ok_or_else(|| t(language, "errors.allowance.no_window").to_string())?;
    let ethereum = js_sys::Reflect::get(&window, &JsValue::from_str("ethereum"))
        .map_err(|_| t(language, "errors.allowance.no_provider").to_string())?;
    let request_fn = js_sys::Reflect::get(&ethereum, &JsValue::from_str("request"))
        .map_err(|_| t(language, "errors.allowance.missing_request").to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| t(language, "errors.allowance.request_not_fn").to_string())?;
    let arg = JsValue::from_serde(&payload).map_err(|e| format!("{e:?}"))?;
    let promise = request_fn.call1(&ethereum, &arg).map_err(|e| format!("{e:?}"))?;
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(promise))
        .await
        .map_err(|e| {
            if let Some(message) = JSON::stringify(&e).ok().and_then(|value| value.as_string()) {
                return message;
            }
            format!("{e:?}")
        })
}

pub(crate) fn encode_erc20_approve_max(spender: &str, language: Language) -> Result<String, String> {
    let clean = spender.trim_start_matches("0x");
    let decoded = hex::decode(clean)
        .map_err(|_| t(language, "errors.allowance.invalid_spender_hex").to_string())?;
    if decoded.len() != 20 {
        return Err(t(language, "errors.allowance.spender_not_20_bytes").to_string());
    }

    let mut hash = [0u8; 32];
    let mut keccak = tiny_keccak::Keccak::v256();
    keccak.update(b"approve(address,uint256)");
    keccak.finalize(&mut hash);
    let selector = &hash[..4];

    let mut data = Vec::with_capacity(4 + 32 + 32);
    data.extend_from_slice(selector);

    let mut spender_padded = [0u8; 32];
    spender_padded[12..].copy_from_slice(&decoded);
    data.extend_from_slice(&spender_padded);

    // Max allowance = 2^256 - 1.
    data.extend_from_slice(&[0xff; 32]);
    Ok(format!("0x{}", hex::encode(data)))
}

#[cfg(target_arch = "wasm32")]
async fn ensure_contract_code(address: &str, label: &str, language: Language) -> Result<(), String> {
    let value = ethereum_request(
        serde_json::json!({
            "method": "eth_getCode",
            "params": [address, "latest"],
        }),
        language,
    )
    .await?;
    let code = value
        .as_string()
        .ok_or_else(|| format!("{} ({})", t(language, "errors.allowance.code_verify_failed"), label))?;
    if code == "0x" || code == "0x0" {
        return Err(format!(
            "{} ({})",
            t(language, "errors.allowance.not_deployed_contract"),
            label
        ));
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn chain_name_from_chain_id(chain_id: &str) -> Option<String> {
    let normalized = chain_id.trim().to_ascii_lowercase();
    let chain = match normalized.as_str() {
        "0x1" => "ethereum",
        "0x89" => "polygon",
        "0xa" => "optimism",
        "0xa4b1" => "arbitrum",
        "0x2105" => "base",
        "0x38" => "bsc",
        "0xa86a" => "avalanche",
        _ => return None,
    };
    Some(chain.to_string())
}
