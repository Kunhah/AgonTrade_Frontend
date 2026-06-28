//! Non-custodial on-chain connect-and-approve panel.
//!
//! The user picks a **chain** and the **pairs** to arbitrage — nothing else. For
//! each chain the app already knows the deployed `ArbitrageExecutor` and the
//! tradeable token addresses (the [`ONCHAIN_NETWORKS`] registry), so there are no
//! addresses to paste. On connect the wallet is prompted to add/switch to the
//! chain and then, *from the user's own wallet*, to `approve(executor, max)`
//! **each cryptocurrency the chosen pairs trade** (one prompt per token) followed
//! by a single `setAuthorization(true, 0)` on the executor. Custody never leaves
//! the wallet — the operator can only run the authorized, profitable-or-revert
//! arbitrage. The opt-in is mirrored to the backend (one row per token;
//! bookkeeping — the chain is canonical).
//!
//! A chain whose executor or token registry isn't set yet renders as "coming
//! soon" with connect disabled — fill its `executor` / `tokens` in the registry
//! below once the contract is live to switch it on.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use crate::components::allowance_approval::{
    await_tx_success, encode_erc20_approve_max, ethereum_request, normalized_address,
    request_wallet_account,
};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
use crate::i18n::Language;

/// A supported on-chain network and the contracts the app uses on it. The
/// `executor` / `quote_token` are the per-chain "the backend already knows the
/// contract" values: when both are set the connect flow is live; when empty the
/// chain shows as pending deployment.
#[derive(Clone, Copy, PartialEq)]
pub struct OnChainNetwork {
    /// EIP-3085 chain id, hex (e.g. `0x13882` for Polygon Amoy / 80002).
    pub chain_id_hex: &'static str,
    /// Short label persisted to the backend `chain` column.
    pub chain_label: &'static str,
    /// Human-readable name shown in the picker.
    pub display: &'static str,
    /// `chainName` for `wallet_addEthereumChain`.
    pub chain_name: &'static str,
    pub native_symbol: &'static str,
    pub rpc_url: &'static str,
    pub explorer_url: &'static str,
    /// Deployed `ArbitrageExecutor` address. Empty ⇒ chain not live yet.
    pub executor: &'static str,
    /// The ERC20s tradeable on this chain, as `(symbol, address)`. Every token a
    /// configured pair touches is approved for the executor on connect — one
    /// wallet prompt per cryptocurrency. Empty ⇒ chain not live yet.
    pub tokens: &'static [(&'static str, &'static str)],
}

impl OnChainNetwork {
    /// A chain is connectable once its executor + token registry are configured.
    pub fn is_live(&self) -> bool {
        !self.executor.is_empty() && !self.tokens.is_empty()
    }

    /// Look up a token's contract address by symbol (case-insensitive).
    fn token_address(&self, symbol: &str) -> Option<&'static str> {
        self.tokens
            .iter()
            .find(|(s, _)| s.eq_ignore_ascii_case(symbol))
            .map(|(_, addr)| *addr)
    }
}

/// The on-chain networks the dashboard offers. Add a row (with the deployed
/// `executor` + `quote_token`) to light up a new chain — the UI needs no other
/// change. Polygon Amoy is the launch target (Mumbai is decommissioned).
pub const ONCHAIN_NETWORKS: &[OnChainNetwork] = &[OnChainNetwork {
    chain_id_hex: "0x13882", // 80002
    chain_label: "amoy",
    display: "Polygon Amoy (testnet)",
    chain_name: "Polygon Amoy",
    native_symbol: "POL",
    rpc_url: "https://rpc-amoy.polygon.technology",
    explorer_url: "https://amoy.polygonscan.com",
    // ArbitrageExecutor deployed on Amoy 2026-06-25 (tx
    // 0x08b48a4137f77a3ed88dd5c5acc3bc3ef664ef95d35b15ab3d87f0c3ecf05c99).
    // Add the tradeable ERC20s as (symbol, address) to light the chain up
    // (is_live() also needs this); until then the chain renders "coming soon".
    // Each token a configured pair touches gets its own approval prompt.
    // e.g. tokens: &[("WETH", "0x…"), ("USDC", "0x…")],
    executor: "0x186E9ca5Aedd72af3e64aCCe57482fF3F623a755",
    tokens: &[],
}];

/// Collect the unique token symbols across a list of `BASE/QUOTE` pairs.
fn unique_tokens(pairs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for pair in pairs {
        for sym in pair.split('/') {
            let s = sym.trim().to_uppercase();
            if !s.is_empty() && !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

fn network_by_id(chain_id_hex: &str) -> Option<&'static OnChainNetwork> {
    ONCHAIN_NETWORKS
        .iter()
        .find(|n| n.chain_id_hex.eq_ignore_ascii_case(chain_id_hex))
}

#[derive(Props, Clone, PartialEq)]
pub struct OnChainConnectCardProps {
    pub lang: Language,
    /// Called with the connected wallet address once the approve +
    /// setAuthorization succeed, so the parent can refresh.
    #[props(default)]
    pub on_authorized: Option<EventHandler<String>>,
}

#[component]
pub fn OnChainConnectCard(props: OnChainConnectCardProps) -> Element {
    let language = props.lang;
    let on_authorized = props.on_authorized;

    let mut chain_id = use_signal(|| ONCHAIN_NETWORKS[0].chain_id_hex.to_string());
    let mut pairs = use_signal(String::new);
    let loading = use_signal(|| false);
    let status_message = use_signal(|| Option::<String>::None);
    let mut error_message = use_signal(|| Option::<String>::None);

    let selected_id = chain_id();
    let network = network_by_id(&selected_id).copied().unwrap_or(ONCHAIN_NETWORKS[0]);
    let is_live = network.is_live();

    let on_connect = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let pairs_raw = pairs.read().clone();
            let net = network;
            let mut loading = loading.clone();
            let mut status_message = status_message.clone();
            let mut error_message = error_message.clone();
            let on_authorized = on_authorized.clone();
            let parsed = parse_pairs(&pairs_raw);
            if parsed.is_empty() {
                error_message.set(Some("Enter at least one pair, e.g. WETH/USDC.".to_string()));
                return;
            }
            loading.set(true);
            status_message.set(None);
            error_message.set(None);
            spawn_local(async move {
                match connect_and_authorize(language, &net, &parsed, status_message).await {
                    Ok(wallet) => {
                        status_message.set(Some(format!(
                            "Approved {} token(s) across {} pair(s) on {} from {wallet}.",
                            unique_tokens(&parsed).len(),
                            parsed.len(),
                            net.display
                        )));
                        if let Some(handler) = on_authorized {
                            handler.call(wallet);
                        }
                    }
                    Err(err) => error_message.set(Some(err)),
                }
                loading.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&pairs, &network, &on_authorized);
            error_message.set(Some("Wallet connection is only available in the browser.".to_string()));
        }
    };

    rsx! {
        div { style: "margin-top: 0.5rem;",
            p { class: "arb-sub", style: "margin: 0 0 0.9rem;",
                "Pick a chain and the pairs to arbitrage. The app already knows the on-chain executor for each chain, so there's nothing to paste — your wallet is prompted to add the chain and approve the executor. Funds stay in your wallet; the bot can only run the authorized, profitable-or-revert arbitrage."
            }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { "Chain" }
                    select {
                        value: "{selected_id}",
                        onchange: move |e| {
                            chain_id.set(e.value());
                            error_message.set(None);
                        },
                        for n in ONCHAIN_NETWORKS.iter() {
                            option { value: "{n.chain_id_hex}", "{n.display}" }
                        }
                    }
                }
                div { class: "arb-field",
                    label { "Pairs" }
                    input {
                        r#type: "text",
                        placeholder: "WETH/USDC, WBTC/USDC",
                        value: "{pairs}",
                        oninput: move |e| pairs.set(e.value()),
                    }
                    span { class: "hint", "Comma-separated, e.g. WETH/USDC, WBTC/USDC. Your wallet will prompt one approval per cryptocurrency these pairs trade." }
                }
            }

            if is_live {
                div { class: "arb-form-actions",
                    button {
                        class: "arb-btn",
                        disabled: *loading.read(),
                        onclick: on_connect,
                        { if *loading.read() { "Connecting…" } else { "Add chain & approve" } }
                    }
                    if let Some(msg) = status_message.read().clone() {
                        span { class: "arb-form-msg ok", "{msg}" }
                    }
                    if let Some(err) = error_message.read().clone() {
                        span { class: "arb-form-msg err", "{err}" }
                    }
                }
            } else {
                div { class: "arb-note",
                    { format!("{} isn't live yet — the ArbitrageExecutor for this chain hasn't been deployed. Once it's deployed, connecting takes just the chain + pairs.", network.display) }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

/// Split a `"WETH/USDC, WBTC/USDC"` string into normalized, de-duplicated pairs.
fn parse_pairs(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([',', '\n']) {
        let p = part.trim().to_uppercase();
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Full connect-and-approve flow against a registry chain: connect → switch to
/// the chain → approve EACH cryptocurrency the pairs trade for the executor (one
/// wallet prompt per token) → setAuthorization → mirror the opt-in (one row per
/// token, carrying the chosen pairs) to the backend. Returns the connected
/// wallet address; `status` is updated with per-step progress.
#[cfg(target_arch = "wasm32")]
async fn connect_and_authorize(
    language: Language,
    net: &OnChainNetwork,
    pairs: &[String],
    mut status: Signal<Option<String>>,
) -> Result<String, String> {
    let executor = normalized_address(net.executor)
        .ok_or_else(|| "This chain's executor address is not configured.".to_string())?;

    // Resolve every cryptocurrency the pairs trade to its on-chain address.
    let symbols = unique_tokens(pairs);
    if symbols.is_empty() {
        return Err("Enter at least one pair, e.g. WETH/USDC.".to_string());
    }
    let mut tokens: Vec<(String, String)> = Vec::new();
    for sym in &symbols {
        let raw = net.token_address(sym).ok_or_else(|| {
            format!(
                "{sym} isn't configured for {} yet — add its token address to the chain registry.",
                net.display
            )
        })?;
        let addr = normalized_address(raw)
            .ok_or_else(|| format!("The configured address for {sym} is invalid."))?;
        tokens.push((sym.clone(), addr));
    }

    let wallet = request_wallet_account(language).await?;
    switch_to_chain(net, language).await?;

    // Approve each traded cryptocurrency for the executor — one wallet prompt per
    // token, so the user sees exactly which coin they're authorizing.
    let total = tokens.len();
    for (i, (sym, addr)) in tokens.iter().enumerate() {
        status.set(Some(format!("Approve {sym} ({}/{total})…", i + 1)));
        let approve_data = encode_erc20_approve_max(&executor, language)?;
        let approve_tx = send_tx(&wallet, addr, &approve_data, language).await?;
        await_tx_success(&approve_tx, 60, language).await?;
    }

    // One standing opt-in on the executor (no per-trade cap).
    status.set(Some("Authorizing the executor…".to_string()));
    let max_word = decimal_to_u256_be("0")?;
    let auth_data = encode_set_authorization(true, &max_word);
    let auth_tx = send_tx(&wallet, &executor, &auth_data, language).await?;
    await_tx_success(&auth_tx, 60, language).await?;

    // Mirror the opt-in to the backend, one row per approved token (the authorize
    // table keys on token_address), each carrying the chosen pairs.
    for (_, addr) in &tokens {
        mirror_authorization(net, &executor, addr, &wallet, pairs, &auth_tx).await?;
    }
    Ok(wallet)
}

/// Switch the wallet to `net`, adding the chain first if unknown (4902).
#[cfg(target_arch = "wasm32")]
async fn switch_to_chain(net: &OnChainNetwork, language: Language) -> Result<(), String> {
    let switch = ethereum_request(
        serde_json::json!({
            "method": "wallet_switchEthereumChain",
            "params": [{ "chainId": net.chain_id_hex }],
        }),
        language,
    )
    .await;
    if switch.is_ok() {
        return Ok(());
    }
    // Unknown chain → add it, then switch again.
    ethereum_request(
        serde_json::json!({
            "method": "wallet_addEthereumChain",
            "params": [{
                "chainId": net.chain_id_hex,
                "chainName": net.chain_name,
                "nativeCurrency": { "name": net.native_symbol, "symbol": net.native_symbol, "decimals": 18 },
                "rpcUrls": [net.rpc_url],
                "blockExplorerUrls": [net.explorer_url],
            }],
        }),
        language,
    )
    .await?;
    ethereum_request(
        serde_json::json!({
            "method": "wallet_switchEthereumChain",
            "params": [{ "chainId": net.chain_id_hex }],
        }),
        language,
    )
    .await
    .map(|_| ())
}

#[cfg(target_arch = "wasm32")]
async fn send_tx(from: &str, to: &str, data: &str, language: Language) -> Result<String, String> {
    let value = ethereum_request(
        serde_json::json!({
            "method": "eth_sendTransaction",
            "params": [{ "from": from, "to": to, "data": data }],
        }),
        language,
    )
    .await?;
    value
        .as_string()
        .ok_or_else(|| "Transaction did not return a hash.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn mirror_authorization(
    net: &OnChainNetwork,
    executor: &str,
    token: &str,
    wallet: &str,
    pairs: &[String],
    tx_hash: &str,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "chain": net.chain_label,
        "executor_address": executor,
        "token_address": token,
        "wallet_address": wallet,
        "max_amount_per_trade": "0",
        "enabled": true,
        "tx_hash": tx_hash,
        // Extra context for the backend; ignored by older handlers.
        "pairs": pairs,
    });
    let _: serde_json::Value =
        grpc_json("POST", "/api/wallet/authorize", Some(payload.to_string())).await?;
    Ok(())
}

/// ABI-encode `setAuthorization(bool enabled, uint256 maxAmountPerTrade)`.
fn encode_set_authorization(enabled: bool, max_word: &[u8; 32]) -> String {
    let mut hash = [0u8; 32];
    let mut keccak = tiny_keccak::Keccak::v256();
    use tiny_keccak::Hasher;
    keccak.update(b"setAuthorization(bool,uint256)");
    keccak.finalize(&mut hash);

    let mut data = Vec::with_capacity(4 + 64);
    data.extend_from_slice(&hash[..4]);
    let mut enabled_word = [0u8; 32];
    enabled_word[31] = u8::from(enabled);
    data.extend_from_slice(&enabled_word);
    data.extend_from_slice(max_word);
    format!("0x{}", hex::encode(data))
}

/// Convert a base-10 integer string into a 32-byte big-endian uint256. Errors on
/// non-digits or overflow past 2^256-1.
fn decimal_to_u256_be(decimal: &str) -> Result<[u8; 32], String> {
    let digits = decimal.trim();
    if digits.is_empty() {
        return Ok([0u8; 32]);
    }
    let mut word = [0u8; 32];
    for ch in digits.chars() {
        let digit = ch
            .to_digit(10)
            .ok_or_else(|| format!("max per trade must be a whole number, got '{decimal}'"))?
            as u16;
        let mut carry = digit;
        for byte in word.iter_mut().rev() {
            let value = (*byte as u16) * 10 + carry;
            *byte = (value & 0xff) as u8;
            carry = value >> 8;
        }
        if carry != 0 {
            return Err("max per trade exceeds uint256.".to_string());
        }
    }
    Ok(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_to_u256_handles_zero_small_and_large() {
        assert_eq!(decimal_to_u256_be("0"), Ok([0u8; 32]));
        assert_eq!(decimal_to_u256_be(""), Ok([0u8; 32]));
        let mut one = [0u8; 32];
        one[31] = 1;
        assert_eq!(decimal_to_u256_be("1"), Ok(one));
        let w = decimal_to_u256_be("256").unwrap();
        assert_eq!(w[30], 1);
        assert_eq!(w[31], 0);
        let big = decimal_to_u256_be("1000000000000000000000000").unwrap();
        assert_ne!(big, [0u8; 32]);
        assert!(decimal_to_u256_be("12x").is_err());
    }

    #[test]
    fn set_authorization_selector_and_layout() {
        let max = decimal_to_u256_be("500").unwrap();
        let data = encode_set_authorization(true, &max);
        assert_eq!(data.len(), 2 + 8 + 128);
        assert_eq!(&data[10 + 62..10 + 64], "01");
        assert!(data.ends_with("01f4"), "got tail {}", &data[data.len() - 8..]);
    }

    #[test]
    fn parse_pairs_normalizes_and_dedups() {
        assert_eq!(parse_pairs("weth/usdc, WBTC/USDC"), vec!["WETH/USDC", "WBTC/USDC"]);
        assert_eq!(parse_pairs("a/b, a/b"), vec!["A/B"]);
        assert!(parse_pairs("  ").is_empty());
    }

    #[test]
    fn registry_amoy_present() {
        assert!(network_by_id("0x13882").is_some());
        assert_eq!(ONCHAIN_NETWORKS[0].chain_label, "amoy");
    }
}
