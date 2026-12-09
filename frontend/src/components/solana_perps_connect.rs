//! "Connect wallet" onboarding for Solana Perps (Pacifica's perpetual markets).
//!
//! Replaces the paste-your-API-key step. The user connects a Solana wallet
//! and signs ONE message binding a trading key to their account:
//!   1. `solana_wallet::connect()`                  → wallet address
//!   2. POST /api/brokers/pacifica/agent/prepare    → the message to sign
//!   3. `solana_wallet::sign_message(...)`          → wallet signature
//!   4. POST /api/brokers/pacifica/agent/confirm    → credential stored
//!
//! Signing a message sends nothing on-chain and costs no fee. The trading key
//! places and cancels orders; the wallet's own key stays in the wallet.
//!
//! Funding is done on the venue's own site: an account exists there only
//! after the first deposit, so the panel links to it as step 1.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const DEPOSIT_URL: &str = "https://app.pacifica.fi";
/// The venue's test network: test funds on Solana devnet, nothing of value.
const TESTNET_DEPOSIT_URL: &str = "https://test-app.pacifica.fi";

#[derive(Clone, Debug, PartialEq)]
enum ConnectState {
    Idle,
    Working(&'static str),
    Done,
    Failed(String),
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
pub fn SolanaPerpsConnect(
    language: Language,
    /// Called with the new credential id once the trading key is bound and stored.
    on_connected: EventHandler<String>,
    #[props(default)] org_id: Option<String>,
) -> Element {
    let mut state = use_signal(|| ConnectState::Idle);
    let busy = matches!(*state.read(), ConnectState::Working(_));
    // Off = main network (real funds). On = the venue's test network.
    let mut testnet = use_signal(|| false);
    let is_testnet = *testnet.read();
    let deposit_url = if is_testnet { TESTNET_DEPOSIT_URL } else { DEPOSIT_URL };

    let start = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            use crate::utils::grpc_proxy::grpc_json;
            use crate::utils::solana_wallet;
            let org_id = org_id.clone();
            wasm_bindgen_futures::spawn_local(async move {
                state.set(ConnectState::Working("solana_perps.connect.step.wallet"));
                if !solana_wallet::is_available().await.unwrap_or(false) {
                    state.set(ConnectState::Failed(t(language, "solana_perps.connect.no_wallet").to_string()));
                    return;
                }
                let wallet = match solana_wallet::connect().await {
                    Ok(w) => w,
                    Err(e) => return state.set(ConnectState::Failed(e)),
                };

                let prepare_body = serde_json::json!({
                    "wallet_address": wallet.pubkey,
                    "org_id": org_id,
                    "is_testnet": *testnet.peek(),
                });
                let prepared: serde_json::Value = match grpc_json(
                    "POST",
                    "/api/brokers/pacifica/agent/prepare",
                    Some(prepare_body.to_string()),
                )
                .await
                {
                    Ok(v) => v,
                    Err(e) => return state.set(ConnectState::Failed(backend_message(&e))),
                };
                let Some(message) = prepared["message"].as_str() else {
                    return state.set(ConnectState::Failed("no message to sign was returned".into()));
                };

                state.set(ConnectState::Working("solana_perps.connect.step.sign"));
                let signature = match solana_wallet::sign_message(message).await {
                    Ok(s) => s.signature_hex,
                    Err(e) => return state.set(ConnectState::Failed(e)),
                };

                state.set(ConnectState::Working("solana_perps.connect.step.saving"));
                let confirm_body = serde_json::json!({ "sealed": prepared["sealed"], "signature": signature });
                match grpc_json::<serde_json::Value>(
                    "POST",
                    "/api/brokers/pacifica/agent/confirm",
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

    let status = state.read().clone();
    let locked = busy || matches!(status, ConnectState::Done);
    rsx! {
        style { {CONNECT_CSS} }
        div { class: "sp-connect",
            div { class: "sp-connect__title", {t(language, "solana_perps.connect.title")} }
            p { class: "sp-connect__body", {t(language, "solana_perps.connect.body")} }
            p { class: "sp-connect__hint", {t(language, "solana_perps.connect.source")} }

            label { class: "sp-connect__check",
                input {
                    r#type: "checkbox",
                    checked: is_testnet,
                    disabled: locked,
                    onchange: move |e| testnet.set(e.checked()),
                }
                span { {t(language, "solana_perps.connect.testnet")} }
            }

            ol { class: "sp-connect__steps",
                // Step 1: fund the account on the venue's site.
                li {
                    p { {t(language, "solana_perps.connect.deposit_hint")} }
                    a { href: deposit_url, target: "_blank", rel: "noopener noreferrer",
                        {t(language, "solana_perps.connect.deposit_link")}
                        i { class: "fas fa-external-link-alt", style: "margin-left:.4rem; font-size:.7rem;", "aria-hidden": "true" }
                    }
                }
                // Step 2: bind the trading key.
                li {
                    p { {t(language, "solana_perps.connect.approve_hint")} }
                    match status.clone() {
                        ConnectState::Done => rsx! {
                            p { class: "sp-connect__ok", role: "status",
                                i { class: "fas fa-check-circle", style: "margin-right:.4rem;", "aria-hidden": "true" }
                                {t(language, "solana_perps.connect.done")}
                            }
                        },
                        _ => rsx! {
                            button {
                                r#type: "button",
                                class: "btn btn-primary",
                                disabled: busy,
                                onclick: start,
                                i { class: "fas fa-wallet", style: "margin-right:.45rem;", "aria-hidden": "true" }
                                {t(language, "solana_perps.connect.button")}
                            }
                        },
                    }
                    if let ConnectState::Working(key) = status.clone() {
                        p { class: "sp-connect__status", role: "status", {t(language, key)} }
                    }
                    if let ConnectState::Failed(msg) = status {
                        p { class: "sp-connect__error", role: "alert", "{msg}" }
                    }
                }
            }
            p { class: "sp-connect__hint", {t(language, "solana_perps.connect.twofa")} }
        }
    }
}

/// The panel carries its own styles: it is mounted in the bot form and in the
/// dashboard's Connections tab, which share no stylesheet.
const CONNECT_CSS: &str = r#"
.sp-connect { border: 1px solid rgba(148,163,184,.18); border-radius: 12px; padding: 1.05rem 1.15rem; background: rgba(2,6,23,.35); max-width: 46rem; }
.sp-connect__title { color: var(--text-light, #f8fafc); font-weight: 700; font-size: 1rem; }
.sp-connect__body { color: rgba(203,213,225,.9); font-size: .88rem; line-height: 1.5; margin: .35rem 0 .3rem; }
.sp-connect__hint { color: rgba(148,163,184,.75); font-size: .78rem; line-height: 1.5; margin: .3rem 0 0; }
.sp-connect__check { display: flex; gap: .5rem; align-items: flex-start; margin: .8rem 0 0; color: rgba(203,213,225,.9); font-size: .84rem; cursor: pointer; }
.sp-connect__check input { margin-top: .2rem; }
.sp-connect__steps { margin: .9rem 0 .6rem; padding-left: 1.3rem; display: grid; gap: .9rem; color: rgba(203,213,225,.9); font-size: .86rem; }
.sp-connect__steps p { margin: 0 0 .45rem; line-height: 1.5; }
.sp-connect__ok { color: var(--gain-light, #3fcf9b); font-weight: 650; }
.sp-connect__status { color: rgba(148,163,184,.9); font-size: .82rem; margin-top: .5rem !important; }
.sp-connect__error { color: #ffb3ba; font-size: .84rem; margin-top: .5rem !important; }
"#;
