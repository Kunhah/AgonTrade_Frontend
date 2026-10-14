//! "Connect wallet" onboarding for Hyperliquid — the default way to go live.
//!
//! Replaces the paste-your-API-key step for Hyperliquid. The user connects a
//! browser wallet and signs ONE message approving a trading-only agent key:
//!   1. `evm_wallet::connect()`                       → wallet address + chain
//!   2. POST /api/brokers/hyperliquid/agent/prepare   → EIP-712 approval to sign
//!   3. `evm_wallet::sign_typed_data(...)`            → wallet signature
//!      (+ a second signature approving the platform fee, when one is set)
//!   4. POST /api/brokers/hyperliquid/agent/confirm   → credential stored
//!
//! The agent can place and cancel orders but Hyperliquid never lets it
//! withdraw — funds only leave through the user's own wallet.
//!
//! It also offers an in-app deposit: an ERC-20 USDC transfer on Arbitrum to
//! Hyperliquid's bridge contract, which credits the sender's Hyperliquid
//! account about a minute later.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const DEPOSIT_URL: &str = "https://app.hyperliquid.xyz/portfolio";
const ARBITRUM_CHAIN_ID: u64 = 42161;
/// Native USDC on Arbitrum One.
const ARBITRUM_USDC: &str = "0xaf88d065e77c8cC2239327C5EDb3A432268e5831";
/// Hyperliquid's deposit bridge on Arbitrum (verified on-chain: holds the
/// venue's USDC). A USDC transfer here credits the SENDER on Hyperliquid.
const HYPERLIQUID_BRIDGE: &str = "0x2Df1c51E09aECF9cacB7bc98cB1742757f163dF7";
/// The bridge does not credit transfers under 5 USDC — they are lost.
const MIN_DEPOSIT_USDC: u128 = 5;

#[derive(Clone, Debug, PartialEq)]
enum ConnectState {
    Idle,
    Working(String),
    Done,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
enum DepositState {
    Idle,
    Working(&'static str),
    Sent(String),
    Failed(String),
}

/// "12.5" → 12_500_000 (USDC has 6 decimals). None for anything malformed or
/// with more than 6 decimals — never rounds user money silently.
fn usdc_units(amount: &str) -> Option<u128> {
    let amount = amount.trim();
    let (whole, frac) = amount.split_once('.').unwrap_or((amount, ""));
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) || frac.len() > 6 {
        return None;
    }
    let whole: u128 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let frac: u128 = format!("{frac:0<6}").parse().ok()?;
    whole.checked_mul(1_000_000)?.checked_add(frac)
}

/// ABI-encoded `transfer(address to, uint256 amount)`.
fn erc20_transfer_calldata(to: &str, units: u128) -> String {
    format!(
        "0xa9059cbb{:0>64}{:064x}",
        to.trim_start_matches("0x").to_ascii_lowercase(),
        units
    )
}

/// Pull the human `message` out of a backend error string, which arrives as
/// "HTTP 400: {json}" or the bare JSON body.
#[cfg(target_arch = "wasm32")]
fn backend_message(raw: &str) -> String {
    let body = raw.find('{').map(|i| &raw[i..]).unwrap_or(raw);
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_else(|| raw.to_string())
}

#[component]
pub fn HyperliquidConnect(
    language: Language,
    /// Called with the new credential id once the agent is approved and stored.
    on_connected: EventHandler<String>,
    #[props(default)] org_id: Option<String>,
) -> Element {
    let mut state = use_signal(|| ConnectState::Idle);
    let mut deposit = use_signal(|| DepositState::Idle);
    let mut amount = use_signal(String::new);
    let busy = matches!(*state.read(), ConnectState::Working(_));
    let depositing = matches!(*deposit.read(), DepositState::Working(_));

    let start = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            use crate::utils::evm_wallet;
            use crate::utils::grpc_proxy::grpc_json;
            let org_id = org_id.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let working = |key: &'static str| ConnectState::Working(t(language, key).to_string());
                state.set(working("hyperliquid.connect.step.wallet"));
                if !evm_wallet::is_available().await.unwrap_or(false) {
                    state.set(ConnectState::Failed(t(language, "hyperliquid.connect.no_wallet").to_string()));
                    return;
                }
                let wallet = match evm_wallet::connect().await {
                    Ok(w) => w,
                    Err(e) => return state.set(ConnectState::Failed(e)),
                };

                let prepare_body = serde_json::json!({
                    "wallet_address": wallet.address,
                    "chain_id": wallet.chain_id,
                    // Shown in the user's Hyperliquid "API" page next to the key.
                    "agent_name": "EpochalQuant",
                    "org_id": org_id,
                });
                let prepared: serde_json::Value = match grpc_json(
                    "POST",
                    "/api/brokers/hyperliquid/agent/prepare",
                    Some(prepare_body.to_string()),
                )
                .await
                {
                    Ok(v) => v,
                    Err(e) => return state.set(ConnectState::Failed(backend_message(&e))),
                };

                state.set(working("hyperliquid.connect.step.sign"));
                let signature = match evm_wallet::sign_typed_data(&prepared["typed_data"].to_string()).await {
                    Ok(s) => s.signature,
                    Err(e) => return state.set(ConnectState::Failed(e)),
                };

                // Platform fee approval, only when the platform charges one.
                // Declining it still connects — orders just carry no fee.
                let mut builder_signature = None;
                if prepared["builder_typed_data"].is_object() {
                    let fee = prepared["builder_fee"].as_str().unwrap_or("").to_string();
                    state.set(ConnectState::Working(format!(
                        "{} {fee} {}",
                        t(language, "hyperliquid.connect.step.sign_fee"),
                        t(language, "hyperliquid.connect.fee_suffix"),
                    )));
                    if let Ok(s) = evm_wallet::sign_typed_data(&prepared["builder_typed_data"].to_string()).await {
                        builder_signature = Some(s.signature);
                    }
                }

                state.set(working("hyperliquid.connect.step.saving"));
                let confirm_body = serde_json::json!({
                    "sealed": prepared["sealed"],
                    "signature": signature,
                    "builder_signature": builder_signature,
                });
                match grpc_json::<serde_json::Value>(
                    "POST",
                    "/api/brokers/hyperliquid/agent/confirm",
                    Some(confirm_body.to_string()),
                )
                .await
                {
                    Ok(v) => match v["credential_id"].as_str() {
                        Some(id) => {
                            state.set(ConnectState::Done);
                            on_connected.call(id.to_string());
                        }
                        None => state.set(ConnectState::Failed("no credential id returned".into())),
                    },
                    Err(e) => state.set(ConnectState::Failed(backend_message(&e))),
                }
            });
        }
    };

    let start_deposit = move |_| {
        let Some(units) = usdc_units(&amount.read()).filter(|u| *u >= MIN_DEPOSIT_USDC * 1_000_000) else {
            deposit.set(DepositState::Failed(t(language, "hyperliquid.deposit.invalid").to_string()));
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        let _ = units;
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            use crate::utils::evm_wallet::{self, TxParams};
            deposit.set(DepositState::Working("hyperliquid.connect.step.wallet"));
            if !evm_wallet::is_available().await.unwrap_or(false) {
                deposit.set(DepositState::Failed(t(language, "hyperliquid.connect.no_wallet").to_string()));
                return;
            }
            let wallet = match evm_wallet::connect().await {
                Ok(w) => w,
                Err(e) => return deposit.set(DepositState::Failed(e)),
            };
            if wallet.chain_id != ARBITRUM_CHAIN_ID {
                deposit.set(DepositState::Working("hyperliquid.deposit.step.switch"));
                if let Err(e) = evm_wallet::switch_chain(ARBITRUM_CHAIN_ID).await {
                    return deposit.set(DepositState::Failed(e));
                }
            }
            deposit.set(DepositState::Working("hyperliquid.deposit.step.confirm"));
            let tx = TxParams {
                to: ARBITRUM_USDC.to_string(),
                data: erc20_transfer_calldata(HYPERLIQUID_BRIDGE, units),
                value: None,
                gas: None,
                chain_id: Some(ARBITRUM_CHAIN_ID),
            };
            match evm_wallet::sign_and_send(&tx).await {
                Ok(r) => deposit.set(DepositState::Sent(r.tx_hash)),
                Err(e) => deposit.set(DepositState::Failed(e)),
            }
        });
    };

    let status = state.read().clone();
    let deposit_status = deposit.read().clone();
    rsx! {
        div { class: "hl-connect",
            div { class: "hl-connect__title", {t(language, "hyperliquid.connect.title")} }
            p { class: "hl-connect__body", {t(language, "hyperliquid.connect.body")} }

            // ── Step 1: fund the Hyperliquid account ──
            div { class: "hl-connect__deposit",
                div { class: "hl-connect__subtitle", {t(language, "hyperliquid.deposit.title")} }
                p { class: "hl-connect__hint", {t(language, "hyperliquid.deposit.body")} }
                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; align-items: center;",
                    input {
                        class: "bot-form-field",
                        style: "max-width: 10rem;",
                        r#type: "text",
                        inputmode: "decimal",
                        placeholder: "{t(language, \"hyperliquid.deposit.amount\")}",
                        value: "{amount}",
                        oninput: move |evt| amount.set(evt.value()),
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-register-btn",
                        disabled: depositing,
                        onclick: start_deposit,
                        {t(language, "hyperliquid.deposit.button")}
                    }
                }
                p { class: "hl-connect__hint", {t(language, "hyperliquid.deposit.min")} }
                match deposit_status {
                    DepositState::Working(key) => rsx! { p { class: "hl-connect__status", {t(language, key)} } },
                    DepositState::Sent(hash) => rsx! {
                        p { class: "hl-connect__ok",
                            {t(language, "hyperliquid.deposit.sent")}
                            " "
                            a {
                                href: "https://arbiscan.io/tx/{hash}",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                {t(language, "hyperliquid.deposit.view_tx")}
                            }
                        }
                    },
                    DepositState::Failed(msg) => rsx! { p { class: "hl-connect__error", "{msg}" } },
                    DepositState::Idle => rsx! {},
                }
                p { class: "hl-connect__hint",
                    a { href: DEPOSIT_URL, target: "_blank", rel: "noopener noreferrer",
                        {t(language, "hyperliquid.connect.deposit_link")}
                    }
                }
            }

            // ── Step 2: approve the trading-only key ──
            p { class: "hl-connect__hint", {t(language, "hyperliquid.connect.deposit_hint")} }
            match status.clone() {
                ConnectState::Done => rsx! {
                    p { class: "hl-connect__ok", {t(language, "hyperliquid.connect.done")} }
                },
                _ => rsx! {
                    button {
                        r#type: "button",
                        class: "bot-form-register-btn bot-form-register-btn--accent",
                        disabled: busy,
                        onclick: start,
                        {t(language, "hyperliquid.connect.button")}
                    }
                },
            }
            if let ConnectState::Working(msg) = status.clone() {
                p { class: "hl-connect__status", "{msg}" }
            }
            if let ConnectState::Failed(msg) = status {
                p { class: "hl-connect__error", "{msg}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usdc_amounts_exactly() {
        assert_eq!(usdc_units("5"), Some(5_000_000));
        assert_eq!(usdc_units("12.5"), Some(12_500_000));
        assert_eq!(usdc_units("0.000001"), Some(1));
        assert_eq!(usdc_units(".5"), Some(500_000));
        assert_eq!(usdc_units("1.0000001"), None); // >6 decimals: refuse, don't round
        assert_eq!(usdc_units("1,5"), None);
        assert_eq!(usdc_units("-5"), None);
        assert_eq!(usdc_units(""), None);
        assert_eq!(usdc_units("."), None);
    }

    #[test]
    fn encodes_erc20_transfer() {
        let data = erc20_transfer_calldata(HYPERLIQUID_BRIDGE, 5_000_000);
        assert_eq!(
            data,
            "0xa9059cbb\
             0000000000000000000000002df1c51e09aecf9cacb7bc98cb1742757f163df7\
             00000000000000000000000000000000000000000000000000000000004c4b40"
        );
    }
}
