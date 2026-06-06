//! EVM dashboard page.
//!
//! Sibling to `solana_dashboard.rs`. Surfaces the EVM side of
//! EpochalQuant in one screen:
//!   * Supported chains and their IDs.
//!   * User analytics (total swaps, volume, fees) when signed in.
//!   * Quote form: pick chain, paste token addresses, get a route +
//!     fee from the bot's `SwapAggregator`.
//!   * Recent swap history pulled from `api_product_usage`.
//!   * Action panel: connect an EIP-1193 wallet (MetaMask, Rabby,
//!     Coinbase Wallet, Brave), switch chain, and inspect the
//!     connected account.
//!
//! Important model difference vs. Solana: the EVM contract today is
//! a stateless batch-swap router with a flat protocol fee. There is
//! no vault, no HWM, no deposit/withdraw flow on this side — that's
//! intentional. The page shape mirrors `solana_dashboard.rs` so
//! users get a familiar layout, but the sections reflect what the
//! EVM backend actually exposes.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::evm_wallet;
#[cfg(target_arch = "wasm32")]
use crate::utils::evm_wallet::TxParams;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

use crate::app::Route;
use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::i18n::t;
use crate::seo::{apply_seo, dashboard_seo};

const PAGE_CSS: &str = r#"
    .evm-shell {
        max-width: 1280px;
        margin: 0 auto;
        padding: 1.5rem clamp(0.75rem, 2vw, 1.5rem) 4rem;
        color: #e8edf4;
    }
    .evm-h {
        font-size: clamp(1.5rem, 3vw, 2.2rem);
        font-weight: 700;
        margin: 0 0 0.25rem 0;
    }
    .evm-sub {
        color: #93a4b8;
        margin: 0 0 1.5rem 0;
        font-size: 0.95rem;
    }
    .evm-tabs {
        display: inline-flex;
        gap: 0.25rem;
        padding: 0.25rem;
        background: rgba(8,14,26,0.6);
        border: 1px solid rgba(255,255,255,0.06);
        border-radius: 12px;
        margin-bottom: 1.25rem;
    }
    .evm-tab {
        padding: 0.45rem 0.95rem;
        border-radius: 8px;
        font-size: 0.85rem;
        font-weight: 600;
        color: #93a4b8;
        text-decoration: none;
        transition: background 120ms ease, color 120ms ease;
    }
    .evm-tab:hover { color: #fff; }
    .evm-tab-active {
        background: linear-gradient(135deg, rgba(0,182,133,0.18), rgba(76,217,180,0.12));
        color: #fff;
    }
    .evm-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
        gap: 1rem;
        margin-bottom: 1.25rem;
    }
    .evm-card {
        background: linear-gradient(135deg, rgba(8,14,26,0.96), rgba(14,22,38,0.94));
        border: 1px solid rgba(255,255,255,0.06);
        border-radius: 14px;
        padding: 1.1rem 1.25rem;
        box-shadow: 0 6px 18px rgba(0,0,0,0.28);
    }
    .evm-card-h {
        font-size: 0.75rem;
        text-transform: uppercase;
        letter-spacing: 0.08em;
        color: #93a4b8;
        margin: 0 0 0.4rem 0;
    }
    .evm-card-v {
        font-size: 1.4rem;
        font-weight: 600;
        color: #fff;
        font-variant-numeric: tabular-nums;
    }
    .evm-card-foot { margin-top: 0.4rem; font-size: 0.78rem; color: #7c8ba2; }
    .evm-section {
        background: rgba(8,14,26,0.6);
        border: 1px solid rgba(255,255,255,0.05);
        border-radius: 16px;
        padding: 1.25rem 1.5rem;
        margin-bottom: 1.25rem;
    }
    .evm-section-h { font-size: 1.1rem; font-weight: 600; margin: 0 0 0.9rem 0; color: #fff; }
    .evm-section-sub { color: #93a4b8; font-size: 0.85rem; margin: -0.6rem 0 0.85rem 0; }
    .evm-row {
        display: flex; align-items: center; justify-content: space-between;
        padding: 0.5rem 0;
        border-bottom: 1px solid rgba(255,255,255,0.04);
        font-size: 0.9rem;
    }
    .evm-row:last-child { border-bottom: none; }
    .evm-row-k { color: #93a4b8; }
    .evm-row-v { color: #fff; font-variant-numeric: tabular-nums; word-break: break-all; }
    .evm-form {
        display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: end;
        margin-top: 0.75rem;
    }
    .evm-input, .evm-select {
        flex: 1; min-width: 180px;
        padding: 0.55rem 0.75rem;
        background: rgba(2,6,14,0.6);
        border: 1px solid rgba(255,255,255,0.08);
        border-radius: 8px;
        color: #fff;
        font-size: 0.9rem;
    }
    .evm-btn {
        padding: 0.55rem 1rem;
        background: linear-gradient(135deg, #00b685, #4cd9b4);
        border: none; border-radius: 8px;
        color: #062018; font-weight: 700; cursor: pointer;
        font-size: 0.9rem;
    }
    .evm-btn:disabled { opacity: 0.5; cursor: not-allowed; }
    .evm-btn-secondary {
        background: rgba(255,255,255,0.06);
        color: #e8edf4;
        border: 1px solid rgba(255,255,255,0.1);
    }
    .evm-pill {
        display: inline-block;
        padding: 0.18rem 0.55rem;
        border-radius: 999px;
        background: rgba(0,182,133,0.18);
        color: #4cd9b4;
        font-size: 0.72rem; font-weight: 600;
    }
    .evm-pill-warn { background: rgba(247,177,42,0.18); color: #f7b12a; }
    .evm-note { color: #93a4b8; font-size: 0.85rem; margin-top: 0.5rem; }
    .evm-error { color: #ff7676; font-size: 0.85rem; margin-top: 0.5rem; word-break: break-all; }
    .evm-success { color: #4cd9b4; font-size: 0.85rem; margin-top: 0.5rem; word-break: break-all; }
    .evm-table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
    .evm-table th, .evm-table td {
        text-align: left; padding: 0.45rem 0.5rem;
        border-bottom: 1px solid rgba(255,255,255,0.04);
    }
    .evm-table th { color: #93a4b8; font-weight: 500; font-size: 0.78rem; text-transform: uppercase; letter-spacing: 0.05em; }
    .evm-table td { color: #e8edf4; font-variant-numeric: tabular-nums; }
"#;

/* ---------------------------- API DTOs ----------------------------- */

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ChainsResponse {
    chains: Vec<ChainInfo>,
    user_performance_fee_bps: Option<u16>,
    #[serde(default)]
    user_performance_fee_percent: Option<f64>,
    #[serde(default)]
    fee_description: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ChainInfo {
    name: String,
    chain_id: u64,
    symbol: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct AnalyticsResponse {
    total_swaps: i64,
    #[serde(default)]
    total_product_credits_spent: i64,
    #[serde(default)]
    total_volume_usd: Option<String>,
    #[serde(default)]
    chains_used: Vec<String>,
    #[serde(default)]
    favorite_dex: Option<String>,
    #[serde(default)]
    total_fees_paid: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct HistoryRow {
    #[serde(default)]
    route: Option<String>,
    #[serde(default)]
    credits_spent: Option<i64>,
    #[serde(default)]
    timestamp: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct QuoteResponse {
    #[serde(default)]
    chain: Option<String>,
    chain_id: u64,
    from_token: String,
    to_token: String,
    amount_in: String,
    amount_out: String,
    #[serde(default)]
    price_impact: f64,
    #[serde(default)]
    route: Vec<RouteStep>,
    fee_bps: u16,
    fee_amount: String,
    #[serde(default)]
    gas_estimate: Option<String>,
    quote_id: String,
    expires_at: i64,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct RouteStep {
    dex: String,
    #[serde(default)]
    pool: Option<String>,
    token_in: String,
    token_out: String,
    percentage: u8,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct BuildTxResponse {
    to: String,
    data: String,
    value: String,
    gas_limit: String,
    chain_id: u64,
    #[serde(default)]
    fee_bps: u16,
    #[serde(default)]
    fee_amount: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct EvmSwapResult {
    tx_hash: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    chain_id: Option<u64>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct AllowanceResponse {
    allowance: String,
    #[serde(default)]
    chain: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ApproveUnsignedTx {
    to: String,
    data: String,
    value: String,
    gas_limit: String,
    chain_id: u64,
}

/// Decimal-string comparison for u128-sized amounts. Returns true when
/// `have` is at least `need`. Both inputs are base-unit decimal strings
/// (no decimals). For values larger than u128 we fall back to length-
/// then-lex compare which is exact for unprefixed decimal digits.
fn allowance_covers(have: &str, need: &str) -> bool {
    let h: Option<u128> = have.trim().parse().ok();
    let n: Option<u128> = need.trim().parse().ok();
    match (h, n) {
        (Some(h), Some(n)) => h >= n,
        // Either value didn't fit in u128 — compare by length then lex,
        // which is exact for arbitrary-precision decimals because the
        // inputs are unprefixed decimal digits with no leading zeros.
        _ => {
            let h = have.trim();
            let n = need.trim();
            if h.len() != n.len() { h.len() > n.len() } else { h >= n }
        }
    }
}

/// EpochalQuant frontend stores the latest quote + connected wallet in
/// page-local state that the QuotePanel and ActionPanel both read. We
/// expose a tiny shared struct rather than spreading state across many
/// `Signal<Option<_>>` fields so callers can match on "ready / missing".
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, PartialEq)]
struct ActiveQuote {
    quote_id: String,
    chain: String,
    chain_id: u64,
    amount_in: String,
    amount_out: String,
    fee_bps: u16,
}

fn block_explorer_for(chain_id: u64) -> Option<&'static str> {
    match chain_id {
        1 => Some("https://etherscan.io/tx/"),
        56 => Some("https://bscscan.com/tx/"),
        137 => Some("https://polygonscan.com/tx/"),
        42161 => Some("https://arbiscan.io/tx/"),
        10 => Some("https://optimistic.etherscan.io/tx/"),
        8453 => Some("https://basescan.org/tx/"),
        43114 => Some("https://snowtrace.io/tx/"),
        _ => None,
    }
}

/* ---------------------------- page --------------------------------- */

#[component]
pub fn EvmDashboardPage(lang: Language) -> Element {
    apply_seo(&dashboard_seo(lang));

    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "evm-shell",
            ChainSwitcher { lang, active: "evm" }
            div {
                h1 { class: "evm-h", "EVM Dashboard" }
                p { class: "evm-sub",
                    "Quote, route, and execute swaps across Ethereum, BSC, Polygon, Arbitrum, Optimism, Base, and Avalanche. Aggregator routes through Uniswap, Sushi, Curve, and Balancer."
                }
            }

            ChainsPanel {}
            AnalyticsPanel {}
            QuotePanel { lang }
            ActionPanel { lang }
            HistoryPanel {}
        }
    }
}

/// Embeddable EVM panels for use inside the main user dashboard.
///
/// Renders the same panels as [`EvmDashboardPage`] but drops the standalone
/// page chrome (chain switcher nav + SEO override) so the content sits
/// naturally inside a dashboard workspace tab.
#[component]
pub fn EvmDashboardEmbed(lang: Language) -> Element {
    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "evm-shell",
            div {
                h2 { class: "evm-h", "EVM" }
                p { class: "evm-sub",
                    "Quote, route, and execute swaps across Ethereum, BSC, Polygon, Arbitrum, Optimism, Base, and Avalanche. Aggregator routes through Uniswap, Sushi, Curve, and Balancer."
                }
            }

            ChainsPanel {}
            AnalyticsPanel {}
            QuotePanel { lang }
            ActionPanel { lang }
            HistoryPanel {}
        }
    }
}

/* ---------------------------- chain switcher ----------------------- */

#[component]
fn ChainSwitcher(lang: Language, active: &'static str) -> Element {
    let solana_class = if active == "solana" { "evm-tab evm-tab-active" } else { "evm-tab" };
    let evm_class = if active == "evm" { "evm-tab evm-tab-active" } else { "evm-tab" };
    rsx! {
        nav { class: "evm-tabs", "aria-label": "Chain dashboard",
            Link { class: "{solana_class}", to: Route::SolanaDashboardRoute { lang }, "Solana" }
            Link { class: "{evm_class}", to: Route::EvmDashboardRoute { lang }, "EVM" }
        }
    }
}

/* ---------------------------- chains panel ------------------------- */

#[component]
fn ChainsPanel() -> Element {
    #[cfg(target_arch = "wasm32")]
    let chains = use_resource(|| async move {
        rest_json::<ChainsResponse>("GET", "/api/evm/chains", None).await.ok()
    });

    rsx! {
        section { class: "evm-section",
            h2 { class: "evm-section-h", "Supported chains" }
            p { class: "evm-section-sub",
                "EVM networks the bot can quote and route on. Switching chains pops the wallet's switch dialog."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match chains.read().as_ref() {
                    Some(Some(c)) => {
                        let fee_line = match (c.user_performance_fee_bps, c.user_performance_fee_percent) {
                            (Some(bps), Some(pct)) => format!("Performance fee: {bps} bps ({pct:.2}% of profit)"),
                            (Some(bps), None) => format!("Performance fee: {bps} bps"),
                            _ => "Performance fee: see deployment".to_string(),
                        };
                        rsx! {
                            div { class: "evm-grid",
                                {c.chains.iter().map(|ch| {
                                    let name = ch.name.clone();
                                    let sym = ch.symbol.clone();
                                    let id = ch.chain_id;
                                    rsx! {
                                        div { key: "{id}", class: "evm-card",
                                            p { class: "evm-card-h", "{name}" }
                                            div { class: "evm-card-v", "{sym}" }
                                            p { class: "evm-card-foot", "Chain ID {id}" }
                                        }
                                    }
                                })}
                            }
                            p { class: "evm-note", "{fee_line}" }
                            {
                                if let Some(desc) = c.fee_description.as_ref() {
                                    rsx! { p { class: "evm-note", "{desc}" } }
                                } else { rsx! { div {} } }
                            }
                        }
                    }
                    Some(None) => rsx! { div { class: "evm-note", "Could not load /api/evm/chains." } },
                    None => rsx! { div { class: "evm-note", "Loading chains…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { div { class: "evm-note", "Chain list loads in the browser." } }
            }
        }
    }
}

/* ---------------------------- analytics panel ---------------------- */

#[component]
fn AnalyticsPanel() -> Element {
    #[cfg(target_arch = "wasm32")]
    let analytics = use_resource(|| async move {
        rest_json::<AnalyticsResponse>("GET", "/api/evm/analytics", None).await.ok()
    });

    rsx! {
        section { class: "evm-section",
            h2 { class: "evm-section-h", "Your swap activity" }
            p { class: "evm-section-sub",
                "Lifetime totals for EVM swaps you've routed through EpochalQuant. Sign in to see your numbers; counters are zero until your first swap."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match analytics.read().as_ref() {
                    Some(Some(a)) => {
                        let volume = a.total_volume_usd.clone().unwrap_or_else(|| "0.00".to_string());
                        let fees = a.total_fees_paid.clone().unwrap_or_else(|| "0.00".to_string());
                        let fav = a.favorite_dex.clone().unwrap_or_else(|| "—".to_string());
                        let chains_used = if a.chains_used.is_empty() {
                            "—".to_string()
                        } else {
                            a.chains_used.join(", ")
                        };
                        rsx! {
                            div { class: "evm-grid",
                                div { class: "evm-card",
                                    p { class: "evm-card-h", "Total swaps" }
                                    div { class: "evm-card-v", "{a.total_swaps}" }
                                    p { class: "evm-card-foot", "Across all EVM chains" }
                                }
                                div { class: "evm-card",
                                    p { class: "evm-card-h", "Total volume (USD)" }
                                    div { class: "evm-card-v", "${volume}" }
                                    p { class: "evm-card-foot", "Estimated at quote time" }
                                }
                                div { class: "evm-card",
                                    p { class: "evm-card-h", "Total fees paid" }
                                    div { class: "evm-card-v", "${fees}" }
                                    p { class: "evm-card-foot", "Performance fee on profit" }
                                }
                                div { class: "evm-card",
                                    p { class: "evm-card-h", "Favorite DEX" }
                                    div { class: "evm-card-v", "{fav}" }
                                    p { class: "evm-card-foot", "Chains used: {chains_used}" }
                                }
                            }
                        }
                    }
                    Some(None) => rsx! {
                        div { class: "evm-note",
                            "Analytics unavailable — make sure you're signed in. /api/evm/analytics requires auth."
                        }
                    },
                    None => rsx! { div { class: "evm-note", "Loading analytics…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { div { class: "evm-note", "Analytics loads in the browser." } }
            }
        }
    }
}

/* ---------------------------- quote panel -------------------------- */

#[component]
fn QuotePanel(lang: Language) -> Element {
    let language = lang;
    let _ = language;
    let mut chain = use_signal(|| "polygon".to_string());
    let mut from_token = use_signal(String::new);
    let mut to_token = use_signal(String::new);
    let mut amount = use_signal(|| "1".to_string());
    let mut wallet = use_signal(String::new);
    let mut last_quote_text = use_signal(|| Option::<String>::None);
    let mut last_error = use_signal(|| Option::<String>::None);
    let mut busy = use_signal(|| false);
    let mut explorer_url = use_signal(|| Option::<String>::None);

    // Track the most recent successful quote so the user can execute
    // it via their wallet. `None` until a quote returns; cleared when
    // the inputs change so a stale quote_id never gets reused.
    #[cfg(target_arch = "wasm32")]
    let mut active_quote = use_signal(|| Option::<ActiveQuote>::None);

    #[cfg(target_arch = "wasm32")]
    let trigger_quote = move |_| {
        let chain_v = chain.read().clone();
        let from_v = from_token.read().trim().to_string();
        let to_v = to_token.read().trim().to_string();
        let amount_v = amount.read().trim().to_string();
        let wallet_v = wallet.read().trim().to_string();
        let mut last_quote_text = last_quote_text;
        let mut last_error = last_error;
        let mut busy = busy;
        let mut active_quote = active_quote;
        let mut explorer_url = explorer_url;
        spawn_local(async move {
            busy.set(true);
            last_quote_text.set(None);
            last_error.set(None);
            active_quote.set(None);
            explorer_url.set(None);
            if from_v.is_empty() || to_v.is_empty() {
                last_error.set(Some(t(language, "errors.evm.set_both_tokens").to_string()));
                busy.set(false);
                return;
            }
            if amount_v.is_empty() {
                last_error.set(Some(t(language, "errors.evm.set_amount").to_string()));
                busy.set(false);
                return;
            }
            let body = serde_json::json!({
                "chain": chain_v,
                "from_token": from_v,
                "to_token": to_v,
                "amount": amount_v,
                "wallet_address": if wallet_v.is_empty() { "0x0000000000000000000000000000000000000000".to_string() } else { wallet_v.clone() },
            });
            match rest_json::<QuoteResponse>("POST", "/api/evm/quote", Some(body.to_string())).await {
                Ok(q) => {
                    let route_desc = if q.route.is_empty() {
                        "direct".to_string()
                    } else {
                        q.route.iter().map(|s| format!("{} ({}%)", s.dex, s.percentage)).collect::<Vec<_>>().join(" → ")
                    };
                    // Quote TTLs are 60 s on the backend; show how long is left
                    // relative to the browser clock without pulling in chrono.
                    let now_secs = (js_sys::Date::now() / 1000.0) as i64;
                    let ttl_remaining = (q.expires_at - now_secs).max(0);
                    let summary = format!(
                        "Quote {}: in {} → out {} | fee {} ({} bps) | route: {} | quote_id: {} (expires in {}s)",
                        q.chain.clone().unwrap_or_default(),
                        q.amount_in,
                        q.amount_out,
                        q.fee_amount,
                        q.fee_bps,
                        route_desc,
                        q.quote_id,
                        ttl_remaining,
                    );
                    active_quote.set(Some(ActiveQuote {
                        quote_id: q.quote_id.clone(),
                        chain: chain_v,
                        chain_id: q.chain_id,
                        amount_in: q.amount_in.clone(),
                        amount_out: q.amount_out.clone(),
                        fee_bps: q.fee_bps,
                    }));
                    last_quote_text.set(Some(summary));
                }
                Err(e) => last_error.set(Some(format!("{}: {}", t(language, "errors.evm.quote_failed"), e))),
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let trigger_quote = move |_| {};

    // Drive the full non-custodial swap pipeline:
    //   1. /api/evm/build-tx          → wallet-ready calldata
    //   2. wallet.signAndSend(...)    → user signs in MetaMask/Rabby/...
    //   3. /api/evm/swap              → record + poll for receipt (server tracks for billing)
    // Errors at any stage land in `last_error`; the explorer link
    // appears once we have a tx hash even before the swap endpoint
    // confirms, so the user can watch the tx mine.
    #[cfg(target_arch = "wasm32")]
    let trigger_execute = move |_| {
        let mut last_quote_text = last_quote_text;
        let mut last_error = last_error;
        let mut busy = busy;
        let mut active_quote = active_quote;
        let mut explorer_url = explorer_url;
        spawn_local(async move {
            let quote = match active_quote.read().clone() {
                Some(q) => q,
                None => {
                    last_error.set(Some(t(language, "errors.evm.get_quote_first").to_string()));
                    return;
                }
            };
            busy.set(true);
            last_error.set(None);
            explorer_url.set(None);

            // Make sure the wallet is connected; pulls the address
            // without re-prompting if the user already approved.
            last_quote_text.set(Some("Reading wallet address…".to_string()));
            let wallet_addr = match evm_wallet::connect().await {
                Ok(r) => r,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.wallet_not_connected"), e)));
                    busy.set(false);
                    return;
                }
            };

            // ERC-20 precheck: if the user hasn't approved the swap
            // contract for the input token, the swap will revert.
            // Surface that as a clear error before signing anything.
            let from_v_check = from_token.read().trim().to_string();
            if from_v_check.starts_with("0x") {
                let allowance_url = format!(
                    "/api/evm/allowance/{}/{}/{}",
                    quote.chain, from_v_check, wallet_addr.address
                );
                match rest_json::<AllowanceResponse>("GET", &allowance_url, None).await {
                    Ok(a) if !allowance_covers(&a.allowance, &quote.amount_in) => {
                        last_error.set(Some(format!(
                            "{} ({} < {}). {}",
                            t(language, "errors.evm.insufficient_allowance"),
                            a.allowance, quote.amount_in,
                            t(language, "errors.evm.click_approve_first")
                        )));
                        last_quote_text.set(None);
                        busy.set(false);
                        return;
                    }
                    Ok(_) => {}
                    Err(_e) => {
                        // Don't block on the allowance probe — if it
                        // fails (auth, RPC, etc.) the wallet still
                        // surfaces the revert reason when the swap tx
                        // is simulated.
                    }
                }
            }

            // Build calldata server-side. /api/evm/build-tx round-trips
            // the cached quote and returns wallet-ready tx params.
            last_quote_text.set(Some("Building calldata…".to_string()));
            let build_body = serde_json::json!({
                "quote_id": quote.quote_id,
                "chain": quote.chain,
                "wallet_address": wallet_addr.address,
                "amount_in": quote.amount_in,
            });
            let built = match rest_json::<BuildTxResponse>("POST", "/api/evm/build-tx", Some(build_body.to_string())).await {
                Ok(b) => b,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.build_failed"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            };

            // EIP-1193 wallets expect `value` and `gas` as 0x-hex.
            // /api/evm/build-tx returns decimal strings — convert.
            let value_hex = to_hex_wei(&built.value).unwrap_or_else(|| "0x0".to_string());
            let gas_hex = to_hex_wei(&built.gas_limit);
            let params = TxParams {
                to: built.to.clone(),
                data: built.data.clone(),
                value: Some(value_hex),
                gas: gas_hex,
                chain_id: Some(built.chain_id),
            };

            // Make sure the wallet is on the right chain. Switch if
            // not — this pops the wallet's switch dialog. If the user
            // declines, the tx will fail; surface the error.
            if wallet_addr.chain_id != built.chain_id {
                last_quote_text.set(Some(format!("Switching wallet to chain {}…", built.chain_id)));
                if let Err(e) = evm_wallet::switch_chain(built.chain_id).await {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.wallet_wrong_chain"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            }

            // User signs + wallet broadcasts. Returns the tx hash.
            last_quote_text.set(Some("Awaiting wallet signature…".to_string()));
            let signed = match evm_wallet::sign_and_send(&params).await {
                Ok(r) => r,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.sign_failed"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            };

            // Surface the explorer link immediately so the user can
            // watch the tx mine while we poll server-side.
            if let Some(prefix) = block_explorer_for(built.chain_id) {
                explorer_url.set(Some(format!("{prefix}{}", signed.tx_hash)));
            }

            // Tell the bot the user broadcast it — this records for
            // billing/history and polls until we have a receipt.
            last_quote_text.set(Some(format!("Broadcast: {} — recording…", signed.tx_hash)));
            let swap_body = serde_json::json!({
                "quote_id": quote.quote_id,
                "chain": quote.chain,
                "amount_in": quote.amount_in,
                "wallet_address": wallet_addr.address,
                "broadcast_tx_hash": signed.tx_hash,
            });
            match rest_json::<EvmSwapResult>("POST", "/api/evm/swap", Some(swap_body.to_string())).await {
                Ok(r) => {
                    let status = r.status.as_deref().unwrap_or("submitted");
                    last_quote_text.set(Some(format!("Status: {status} | tx: {}", r.tx_hash)));
                }
                Err(e) => {
                    // Don't fail loudly — the tx is on-chain regardless of
                    // whether the server recorded it.
                    last_quote_text.set(Some(format!(
                        "Broadcast {} (server tracking failed: {e})",
                        signed.tx_hash
                    )));
                }
            }
            // Quote IDs are single-use server-side; clear so the user
            // doesn't try to execute the same one twice.
            active_quote.set(None);

            // Background poll for final receipt status. /api/evm/status
            // is side-effect-free (no billing, no auth) so we can hit
            // it on a 3-second cadence. 20 attempts = ~60s, covering
            // typical Polygon / Arbitrum / Base block times comfortably.
            // Stops early on a terminal status.
            let chain_for_poll = quote.chain.clone();
            let tx_for_poll = signed.tx_hash.clone();
            for attempt in 0..20u32 {
                gloo_timers::future::TimeoutFuture::new(3_000).await;
                let url = format!("/api/evm/status/{}/{}", chain_for_poll, tx_for_poll);
                match rest_json::<serde_json::Value>("GET", &url, None).await {
                    Ok(v) => {
                        let status = v
                            .get("status")
                            .and_then(|s| s.as_str())
                            .unwrap_or("pending")
                            .to_string();
                        last_quote_text.set(Some(format!(
                            "Status: {status} (poll {}/20) | tx: {tx_for_poll}",
                            attempt + 1
                        )));
                        if status == "confirmed" || status == "failed" {
                            break;
                        }
                    }
                    Err(_) => {
                        // Transient RPC hiccup — keep polling.
                    }
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let trigger_execute = move |_| {};

    // Approve handler. Sibling to trigger_execute but only does the
    // ERC-20 approve step. Kept separate so users can approve once
    // for many future swaps without re-quoting.
    #[cfg(target_arch = "wasm32")]
    let trigger_approve = move |_| {
        let chain_v = chain.read().clone();
        let from_v = from_token.read().trim().to_string();
        let mut last_quote_text = last_quote_text;
        let mut last_error = last_error;
        let mut busy = busy;
        let mut explorer_url = explorer_url;
        spawn_local(async move {
            if !from_v.starts_with("0x") {
                last_error.set(Some(t(language, "errors.evm.set_input_token_approve").to_string()));
                return;
            }
            busy.set(true);
            last_error.set(None);
            explorer_url.set(None);

            last_quote_text.set(Some("Reading wallet address…".to_string()));
            let wallet_addr = match evm_wallet::connect().await {
                Ok(r) => r,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.wallet_not_connected"), e)));
                    busy.set(false);
                    return;
                }
            };

            last_quote_text.set(Some("Building approve calldata…".to_string()));
            let body = serde_json::json!({
                "chain": chain_v,
                "token": from_v,
                "amount": "max",
            });
            let built = match rest_json::<ApproveUnsignedTx>("POST", "/api/evm/build-approve-tx", Some(body.to_string())).await {
                Ok(b) => b,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.approve_build_failed"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            };

            if wallet_addr.chain_id != built.chain_id {
                last_quote_text.set(Some(format!("Switching wallet to chain {}…", built.chain_id)));
                if let Err(e) = evm_wallet::switch_chain(built.chain_id).await {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.wallet_wrong_chain"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            }

            let value_hex = to_hex_wei(&built.value).unwrap_or_else(|| "0x0".to_string());
            let gas_hex = to_hex_wei(&built.gas_limit);
            let params = TxParams {
                to: built.to.clone(),
                data: built.data.clone(),
                value: Some(value_hex),
                gas: gas_hex,
                chain_id: Some(built.chain_id),
            };

            last_quote_text.set(Some("Awaiting wallet signature (approve)…".to_string()));
            let signed = match evm_wallet::sign_and_send(&params).await {
                Ok(r) => r,
                Err(e) => {
                    last_error.set(Some(format!("{}: {}", t(language, "errors.evm.approve_sign_failed"), e)));
                    last_quote_text.set(None);
                    busy.set(false);
                    return;
                }
            };

            if let Some(prefix) = block_explorer_for(built.chain_id) {
                explorer_url.set(Some(format!("{prefix}{}", signed.tx_hash)));
            }
            last_quote_text.set(Some(format!(
                "Approve broadcast: {}. Wait ~15s for it to mine, then click Execute.",
                signed.tx_hash
            )));
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let trigger_approve = move |_| {};

    let exec_disabled: bool;
    #[cfg(target_arch = "wasm32")]
    {
        exec_disabled = busy() || active_quote.read().is_none();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        exec_disabled = true;
    }
    let approve_disabled = busy();

    rsx! {
        section { class: "evm-section",
            h2 { class: "evm-section-h", "Quote a swap" }
            p { class: "evm-section-sub",
                "Best-route quote across Uniswap v2/v3, Sushi, Curve, and Balancer for the selected chain. No tx is built or signed."
            }
            div { class: "evm-form",
                select {
                    class: "evm-select",
                    value: "{chain}",
                    onchange: move |e| chain.set(e.value()),
                    option { value: "ethereum", "Ethereum" }
                    option { value: "bsc", "BSC" }
                    option { value: "polygon", "Polygon" }
                    option { value: "arbitrum", "Arbitrum" }
                    option { value: "optimism", "Optimism" }
                    option { value: "base", "Base" }
                    option { value: "avalanche", "Avalanche" }
                }
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "From token (0x…)",
                    value: "{from_token}",
                    oninput: move |e| from_token.set(e.value()),
                }
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "To token (0x…)",
                    value: "{to_token}",
                    oninput: move |e| to_token.set(e.value()),
                }
            }
            div { class: "evm-form",
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "Amount (raw or decimal, e.g. 1.5)",
                    value: "{amount}",
                    oninput: move |e| amount.set(e.value()),
                }
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "Wallet address (optional)",
                    value: "{wallet}",
                    oninput: move |e| wallet.set(e.value()),
                }
                button { class: "evm-btn",
                    disabled: busy(),
                    onclick: trigger_quote,
                    "Get quote"
                }
            }
            div { class: "evm-form",
                button { class: "evm-btn evm-btn-secondary",
                    disabled: approve_disabled,
                    onclick: trigger_approve,
                    "Approve token (one-time)"
                }
                button { class: "evm-btn",
                    disabled: exec_disabled,
                    onclick: trigger_execute,
                    "Execute via wallet"
                }
            }
            div { class: "evm-note",
                "Approve grants EpochalQuant's swap contract permission to move your input token — required once per token, then any future swap of that token reuses it. Execute builds calldata server-side, signs in your wallet, broadcasts via the wallet's RPC. The bot only records the resulting tx hash."
            }
            {
                if let Some(err) = last_error.read().as_ref() {
                    rsx! { div { class: "evm-error", "{err}" } }
                } else if let Some(s) = last_quote_text.read().as_ref() {
                    rsx! {
                        div { class: "evm-success", "{s}" }
                        {
                            if let Some(url) = explorer_url.read().as_ref() {
                                rsx! {
                                    a {
                                        href: "{url}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        style: "display: inline-block; margin-top: 0.4rem; color: #4cd9b4; font-size: 0.85rem;",
                                        "View on explorer ↗"
                                    }
                                }
                            } else { rsx! { div {} } }
                        }
                    }
                } else {
                    rsx! { div { class: "evm-note", "Quotes are server-cached for 60s. Click Execute after quoting to sign + broadcast via your wallet." } }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn to_hex_wei(decimal: &str) -> Option<String> {
    let d = decimal.trim();
    if d.is_empty() { return None; }
    // The bot's build-tx endpoint emits the value/gas as plain decimal
    // strings (since EIP-1193 doesn't require any particular base for
    // them in the JSON we serialize). Wallets accept either 0x-hex or
    // plain decimals, but hex is more portable across providers, so
    // convert. Falls back to None on any parse failure so the caller
    // can decide whether to retry.
    let n: u128 = d.parse().ok()?;
    Some(format!("0x{:x}", n))
}

/* ---------------------------- action panel ------------------------- */

#[component]
fn ActionPanel(lang: Language) -> Element {
    let language = lang;
    let _ = language;
    let mut address = use_signal(String::new);
    let mut chain_id = use_signal(|| Option::<u64>::None);
    let mut status = use_signal(|| Option::<String>::None);
    let mut error = use_signal(|| Option::<String>::None);
    let mut busy = use_signal(|| false);
    let mut switch_target = use_signal(|| "137".to_string());

    #[cfg(target_arch = "wasm32")]
    let on_connect = move |_| {
        let mut address = address;
        let mut chain_id = chain_id;
        let mut status = status;
        let mut error = error;
        let mut busy = busy;
        spawn_local(async move {
            busy.set(true);
            error.set(None);
            status.set(Some("Connecting wallet…".to_string()));
            match evm_wallet::connect().await {
                Ok(r) => {
                    address.set(r.address.clone());
                    chain_id.set(Some(r.chain_id));
                    status.set(Some(format!("Connected: {} on chain {}", short_addr(&r.address), r.chain_id)));
                }
                Err(e) => {
                    error.set(Some(format!("{}: {}", t(language, "errors.evm.connect_failed"), e)));
                    status.set(None);
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let on_connect = move |_| {};

    #[cfg(target_arch = "wasm32")]
    let on_switch = move |_| {
        let target = switch_target.read().clone();
        let mut chain_id = chain_id;
        let mut status = status;
        let mut error = error;
        let mut busy = busy;
        spawn_local(async move {
            let target_dec: u64 = match target.trim().parse() {
                Ok(n) => n,
                Err(_) => {
                    error.set(Some(t(language, "errors.evm.chain_id_positive").to_string()));
                    return;
                }
            };
            busy.set(true);
            error.set(None);
            status.set(Some(format!("Asking wallet to switch to chain {target_dec}…")));
            match evm_wallet::switch_chain(target_dec).await {
                Ok(r) => {
                    chain_id.set(Some(r.chain_id));
                    status.set(Some(format!("Now on chain {}", r.chain_id)));
                }
                Err(e) => {
                    error.set(Some(format!("{}: {}", t(language, "errors.evm.switch_failed"), e)));
                    status.set(None);
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let on_switch = move |_| {};

    let connected = !address.read().is_empty();

    rsx! {
        section { class: "evm-section",
            h2 { class: "evm-section-h", "Wallet" }
            p { class: "evm-section-sub",
                "Connect any EIP-1193 wallet (MetaMask, Rabby, Coinbase Wallet, Brave, Frame). The bot never sees your key. Use the chain id input to ask the wallet to switch networks."
            }
            div { class: "evm-form",
                button { class: "evm-btn", disabled: busy(),
                    onclick: on_connect,
                    {
                        if connected { "Re-connect" } else { "Connect Wallet" }
                    }
                }
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "Address (auto-filled after Connect)",
                    value: "{address}",
                    oninput: move |e| address.set(e.value().trim().to_string()),
                }
            }
            div { class: "evm-form",
                input {
                    class: "evm-input",
                    r#type: "text",
                    placeholder: "Chain id (e.g. 137 = Polygon)",
                    value: "{switch_target}",
                    oninput: move |e| switch_target.set(e.value()),
                }
                button { class: "evm-btn evm-btn-secondary",
                    disabled: busy() || !connected,
                    onclick: on_switch,
                    "Switch chain"
                }
            }
            {
                let current = chain_id.read().clone();
                if let Some(cid) = current {
                    rsx! { div { class: "evm-row", span { class: "evm-row-k", "Active chain" }, span { class: "evm-row-v", "{cid}" } } }
                } else {
                    rsx! { div {} }
                }
            }
            {
                if let Some(e) = error.read().as_ref() {
                    rsx! { div { class: "evm-error", "{e}" } }
                } else if let Some(s) = status.read().as_ref() {
                    rsx! { div { class: "evm-success", "{s}" } }
                } else if !connected {
                    rsx! { div { class: "evm-note", "Connect your wallet to inspect / switch chains." } }
                } else {
                    rsx! { div {} }
                }
            }
            div { class: "evm-note",
                "Use the Quote panel above to swap end-to-end with this wallet — the bot builds calldata, your wallet signs and broadcasts. The first time you sell a given ERC-20, use the Approve button to grant the swap contract permission to move it."
            }
        }
    }
}

/* ---------------------------- history panel ------------------------ */

#[component]
fn HistoryPanel() -> Element {
    #[cfg(target_arch = "wasm32")]
    let history = use_resource(|| async move {
        rest_json::<Vec<HistoryRow>>("GET", "/api/evm/history", None).await.ok()
    });

    rsx! {
        section { class: "evm-section",
            h2 { class: "evm-section-h", "Recent EVM activity" }
            p { class: "evm-section-sub",
                "Last 200 EVM API calls billed to your account. /api/evm/history requires auth."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match history.read().as_ref() {
                    Some(Some(rows)) if !rows.is_empty() => rsx! {
                        table { class: "evm-table",
                            thead { tr {
                                th { "When" }
                                th { "Route" }
                                th { "Credits" }
                            } }
                            tbody {
                                {rows.iter().take(50).enumerate().map(|(i, r)| {
                                    let when = r.timestamp.clone().unwrap_or_default();
                                    let route = r.route.clone().unwrap_or_default();
                                    let credits = r.credits_spent.unwrap_or(0);
                                    rsx! {
                                        tr { key: "{i}",
                                            td { "{when}" }
                                            td { "{route}" }
                                            td { "{credits}" }
                                        }
                                    }
                                })}
                            }
                        }
                    },
                    Some(Some(_)) => rsx! { div { class: "evm-note", "No EVM activity yet." } },
                    Some(None) => rsx! { div { class: "evm-note", "History unavailable — sign in to view." } },
                    None => rsx! { div { class: "evm-note", "Loading history…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { div { class: "evm-note", "History loads in the browser." } }
            }
        }
    }
}

fn short_addr(s: &str) -> String {
    if s.len() <= 12 {
        return s.to_string();
    }
    let head: String = s.chars().take(6).collect();
    let tail: String = s.chars().rev().take(4).collect::<String>().chars().rev().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_addr_trims_eth() {
        assert_eq!(short_addr("0x1234567890abcdef1234567890abcdef12345678"), "0x1234…5678");
        assert_eq!(short_addr("0xabc"), "0xabc");
    }

    #[test]
    fn allowance_covers_basic_u128() {
        assert!(allowance_covers("1000", "500"));
        assert!(allowance_covers("500", "500"));
        assert!(!allowance_covers("499", "500"));
        assert!(allowance_covers("0", "0"));
    }

    #[test]
    fn allowance_covers_falls_back_to_length_compare_above_u128() {
        // 2^256 - 1 (max U256) is the canonical "approve max" amount and
        // exceeds u128 — this path must still recognize it as sufficient.
        let max_u256 = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        assert!(allowance_covers(max_u256, "1000000000000000000"));
        assert!(!allowance_covers("999", max_u256));
    }
}
