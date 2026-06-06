//! Solana dashboard page.
//!
//! Surfaces the on-chain side of EpochalQuant in one screen:
//!   * Public treasury counters (settlement-asset volume, fees, profit).
//!   * Deployment metadata (settlement asset symbol/mint, fee receiver,
//!     Pyth feed status).
//!   * Per-user vault state (HWM, lifetime volume + fees) when the user
//!     pastes their Solana wallet pubkey.
//!   * Per-user risk config (max position, daily loss, allowlist).
//!   * Action panel: "Initialize vault", "Deposit", "Withdraw",
//!     "Update risk" — each builds an unsigned transaction the user
//!     signs with their Solana wallet (Phantom/Backpack/Solflare).
//!
//! The page is intentionally read-mostly with action buttons that
//! delegate signing to the user's browser wallet. The bot never sees
//! the user's key.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::solana_wallet;

use crate::app::Route;
use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::i18n::t;
use crate::seo::{apply_seo, dashboard_seo};

const PAGE_CSS: &str = r#"
    .sol-shell {
        max-width: 1280px;
        margin: 0 auto;
        padding: 1.5rem clamp(0.75rem, 2vw, 1.5rem) 4rem;
        color: #e8edf4;
    }
    .sol-h {
        font-size: clamp(1.5rem, 3vw, 2.2rem);
        font-weight: 700;
        margin: 0 0 0.25rem 0;
    }
    .sol-sub {
        color: #93a4b8;
        margin: 0 0 1.5rem 0;
        font-size: 0.95rem;
    }
    .sol-tabs {
        display: inline-flex;
        gap: 0.25rem;
        padding: 0.25rem;
        background: rgba(8,14,26,0.6);
        border: 1px solid rgba(255,255,255,0.06);
        border-radius: 12px;
        margin-bottom: 1.25rem;
    }
    .sol-tab {
        padding: 0.45rem 0.95rem;
        border-radius: 8px;
        font-size: 0.85rem;
        font-weight: 600;
        color: #93a4b8;
        text-decoration: none;
        transition: background 120ms ease, color 120ms ease;
    }
    .sol-tab:hover { color: #fff; }
    .sol-tab-active {
        background: linear-gradient(135deg, rgba(0,182,133,0.18), rgba(76,217,180,0.12));
        color: #fff;
    }
    .sol-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
        gap: 1rem;
        margin-bottom: 1.25rem;
    }
    .sol-card {
        background: linear-gradient(135deg, rgba(8,14,26,0.96), rgba(14,22,38,0.94));
        border: 1px solid rgba(255,255,255,0.06);
        border-radius: 14px;
        padding: 1.1rem 1.25rem;
        box-shadow: 0 6px 18px rgba(0,0,0,0.28);
    }
    .sol-card-h {
        font-size: 0.75rem;
        text-transform: uppercase;
        letter-spacing: 0.08em;
        color: #93a4b8;
        margin: 0 0 0.4rem 0;
    }
    .sol-card-v {
        font-size: 1.4rem;
        font-weight: 600;
        color: #fff;
        font-variant-numeric: tabular-nums;
    }
    .sol-card-foot {
        margin-top: 0.4rem;
        font-size: 0.78rem;
        color: #7c8ba2;
    }
    .sol-section {
        background: rgba(8,14,26,0.6);
        border: 1px solid rgba(255,255,255,0.05);
        border-radius: 16px;
        padding: 1.25rem 1.5rem;
        margin-bottom: 1.25rem;
    }
    .sol-section-h {
        font-size: 1.1rem;
        font-weight: 600;
        margin: 0 0 0.9rem 0;
        color: #fff;
    }
    .sol-section-sub {
        color: #93a4b8;
        font-size: 0.85rem;
        margin: -0.6rem 0 0.85rem 0;
    }
    .sol-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 0.5rem 0;
        border-bottom: 1px solid rgba(255,255,255,0.04);
        font-size: 0.9rem;
    }
    .sol-row:last-child { border-bottom: none; }
    .sol-row-k { color: #93a4b8; }
    .sol-row-v { color: #fff; font-variant-numeric: tabular-nums; word-break: break-all; }
    .sol-form {
        display: flex;
        flex-wrap: wrap;
        gap: 0.5rem;
        align-items: end;
        margin-top: 0.75rem;
    }
    .sol-input {
        flex: 1;
        min-width: 220px;
        padding: 0.55rem 0.75rem;
        background: rgba(0,0,0,0.35);
        border: 1px solid rgba(255,255,255,0.1);
        color: #fff;
        border-radius: 8px;
        font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
        font-size: 0.85rem;
    }
    .sol-btn {
        padding: 0.55rem 1rem;
        background: linear-gradient(135deg, #00c896, #00a37a);
        color: #001a14;
        border: none;
        border-radius: 8px;
        cursor: pointer;
        font-weight: 600;
        font-size: 0.85rem;
        white-space: nowrap;
    }
    .sol-btn:disabled { opacity: 0.5; cursor: not-allowed; }
    .sol-btn-secondary {
        background: rgba(255,255,255,0.07);
        color: #d6e0ee;
        border: 1px solid rgba(255,255,255,0.1);
    }
    .sol-pill {
        display: inline-block;
        padding: 0.2rem 0.55rem;
        background: rgba(0,200,150,0.15);
        color: #4cd9b4;
        border-radius: 999px;
        font-size: 0.7rem;
        text-transform: uppercase;
        letter-spacing: 0.05em;
        font-weight: 600;
    }
    .sol-pill-warn { background: rgba(255,160,0,0.15); color: #ffc56b; }
    .sol-error {
        color: #ff7676;
        font-size: 0.85rem;
        margin-top: 0.5rem;
        padding: 0.5rem 0.75rem;
        background: rgba(255,80,80,0.08);
        border-left: 3px solid #ff5b5b;
        border-radius: 4px;
    }
    .sol-success {
        color: #5be29c;
        font-size: 0.85rem;
        margin-top: 0.5rem;
        padding: 0.5rem 0.75rem;
        background: rgba(0,200,150,0.08);
        border-left: 3px solid #00c896;
        border-radius: 4px;
        word-break: break-all;
    }
    .sol-note {
        font-size: 0.78rem;
        color: #7c8ba2;
        margin-top: 0.4rem;
    }
"#;

/* ---------------------------- view models -------------------------- */

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct TreasuryResponse {
    settlement_symbol: String,
    settlement_decimals: u8,
    swaps_executed: u64,
    settles_executed: u64,
    total_settlement_volume: String,
    total_settlement_fees: String,
    total_settlement_profit: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ProtocolConfigInner {
    authority: String,
    fee_receiver: String,
    jupiter_program: String,
    settlement_mint: String,
    settlement_decimals: u8,
    settlement_pyth_feed_id_hex: String,
    settlement_pyth_max_staleness_secs: u32,
    oracle_disabled: bool,
    #[serde(default)]
    bump: u8,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ConfigDisplay {
    settlement_symbol: String,
    issuer: Option<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct ConfigResponse {
    program_id: String,
    protocol_config_pda: String,
    config: ProtocolConfigInner,
    display: ConfigDisplay,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct UserVaultInner {
    high_water_mark: u64,
    lifetime_settlement_volume: u64,
    lifetime_settlement_fees: u64,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct VaultResponse {
    vault_pda: String,
    state: UserVaultInner,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct RiskConfigInner {
    max_position_per_settle: u64,
    max_daily_loss: u64,
    daily_loss_consumed: u64,
    daily_window_start: i64,
    allowed_mints: Vec<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Deserialize)]
struct RiskConfigResponse {
    risk_config_pda: String,
    state: RiskConfigInner,
}

/* ---------------------------- helpers ------------------------------ */

fn format_with_decimals(raw: u64, decimals: u8) -> String {
    if decimals == 0 {
        return raw.to_string();
    }
    let divisor = 10u64.pow(decimals as u32);
    let whole = raw / divisor;
    let frac = raw % divisor;
    format!("{whole}.{frac:0width$}", width = decimals as usize)
}

fn short_addr(addr: &str) -> String {
    if addr.len() <= 12 {
        addr.to_string()
    } else {
        format!("{}…{}", &addr[..6], &addr[addr.len() - 6..])
    }
}

/* ---------------------------- page --------------------------------- */

#[component]
pub fn SolanaDashboardPage(lang: Language) -> Element {
    // The Solana dashboard reuses the dashboard SEO descriptor since both
    // are private user surfaces; the page itself customises its title in
    // its top heading rather than re-templating SEO copy.
    apply_seo(&dashboard_seo(lang));

    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "sol-shell",
            nav { class: "sol-tabs", "aria-label": "Chain dashboard",
                Link { class: "sol-tab sol-tab-active", to: Route::SolanaDashboardRoute { lang }, "Solana" }
                Link { class: "sol-tab", to: Route::EvmDashboardRoute { lang }, "EVM" }
            }
            div {
                h1 { class: "sol-h", "Solana Dashboard" }
                p { class: "sol-sub",
                    "AUDD-settled trading vault, fees, risk policy, and public treasury — all on Solana mainnet."
                }
            }

            ConfigPanel {}
            TreasuryPanel {}
            VaultPanel {}
            ActionPanel { lang }
        }
    }
}

/// Embeddable Solana panels for use inside the main user dashboard.
///
/// Renders the same panels as [`SolanaDashboardPage`] but drops the
/// standalone page chrome (cross-chain nav + SEO override) so the content
/// sits naturally inside a dashboard workspace tab.
#[component]
pub fn SolanaDashboardEmbed(lang: Language) -> Element {
    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "sol-shell",
            div {
                h2 { class: "sol-h", "Solana" }
                p { class: "sol-sub",
                    "AUDD-settled trading vault, fees, risk policy, and public treasury — all on Solana mainnet."
                }
            }

            ConfigPanel {}
            TreasuryPanel {}
            VaultPanel {}
            ActionPanel { lang }
        }
    }
}

/* ---------------------------- config panel ------------------------- */

#[component]
fn ConfigPanel() -> Element {
    #[cfg(target_arch = "wasm32")]
    let cfg = use_resource(|| async move {
        rest_json::<ConfigResponse>("GET", "/api/solana/config", None)
            .await
            .ok()
    });

    rsx! {
        section { class: "sol-section",
            h2 { class: "sol-section-h", "Deployment" }
            p { class: "sol-section-sub",
                "What the program is configured to settle into. AUDD by default; any SPL stablecoin can be wired."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match cfg.read().as_ref() {
                    Some(Some(c)) => {
                        let issuer = c.display.issuer.clone().unwrap_or_else(|| "—".to_string());
                        let oracle = if c.config.oracle_disabled {
                            rsx! { span { class: "sol-pill sol-pill-warn", "Oracle disabled" } }
                        } else {
                            rsx! { span { class: "sol-pill", "Pyth FX.AUD/USD" } }
                        };
                        rsx! {
                            div {
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Settlement asset" }
                                    span { class: "sol-row-v",
                                        "{c.display.settlement_symbol} ({c.config.settlement_decimals} decimals)"
                                    }
                                }
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Issuer" }
                                    span { class: "sol-row-v", "{issuer}" }
                                }
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Settlement mint" }
                                    span { class: "sol-row-v", "{c.config.settlement_mint}" }
                                }
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Fee receiver" }
                                    span { class: "sol-row-v", "{c.config.fee_receiver}" }
                                }
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Program id" }
                                    span { class: "sol-row-v", "{c.program_id}" }
                                }
                                div { class: "sol-row",
                                    span { class: "sol-row-k", "Oracle" }
                                    span { class: "sol-row-v", {oracle} }
                                }
                            }
                        }
                    }
                    Some(None) => rsx! {
                        div { class: "sol-note",
                            "Could not load /api/solana/config — the program may not be initialized yet."
                        }
                    },
                    None => rsx! { div { class: "sol-note", "Loading deployment config…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { div { class: "sol-note", "Deployment metadata loads in the browser." } }
            }
        }
    }
}

/* ---------------------------- treasury ----------------------------- */

#[component]
fn TreasuryPanel() -> Element {
    #[cfg(target_arch = "wasm32")]
    let treasury = use_resource(|| async move {
        rest_json::<TreasuryResponse>("GET", "/api/v1/solana/treasury", None)
            .await
            .ok()
    });

    rsx! {
        section { class: "sol-section",
            h2 { class: "sol-section-h", "Public Treasury" }
            p { class: "sol-section-sub",
                "Cumulative on-chain activity since the indexer started. Denominated in the deployment's settlement asset."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match treasury.read().as_ref() {
                    Some(Some(t)) => rsx! {
                        div { class: "sol-grid",
                            div { class: "sol-card",
                                p { class: "sol-card-h", "Total settled volume" }
                                div { class: "sol-card-v", "{t.total_settlement_volume} {t.settlement_symbol}" }
                                p { class: "sol-card-foot", "Across {t.settles_executed} settle(s)" }
                            }
                            div { class: "sol-card",
                                p { class: "sol-card-h", "Protocol fees collected" }
                                div { class: "sol-card-v", "{t.total_settlement_fees} {t.settlement_symbol}" }
                                p { class: "sol-card-foot", "Profit-only, never on gross" }
                            }
                            div { class: "sol-card",
                                p { class: "sol-card-h", "Realised user profit" }
                                div { class: "sol-card-v", "{t.total_settlement_profit} {t.settlement_symbol}" }
                                p { class: "sol-card-foot", "Above prior HWM, post-fee" }
                            }
                            div { class: "sol-card",
                                p { class: "sol-card-h", "Total swaps routed" }
                                div { class: "sol-card-v", "{t.swaps_executed}" }
                                p { class: "sol-card-foot", "Includes non-settlement swaps (no fee)" }
                            }
                        }
                    },
                    Some(None) => rsx! { div { class: "sol-note", "Treasury endpoint unreachable." } },
                    None => rsx! { div { class: "sol-note", "Loading treasury counters…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { div { class: "sol-note", "Treasury loads in the browser." } }
            }
        }
    }
}

/* ---------------------------- vault inspector ---------------------- */

#[component]
fn VaultPanel() -> Element {
    let mut wallet = use_signal(String::new);
    let mut active_owner = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    let vault = {
        let owner = active_owner.read().clone();
        use_resource(move || {
            let owner = owner.clone();
            async move {
                match owner {
                    Some(o) => rest_json::<VaultResponse>(
                        "GET",
                        &format!("/api/solana/vault/{o}"),
                        None,
                    )
                    .await
                    .ok(),
                    None => None,
                }
            }
        })
    };
    #[cfg(target_arch = "wasm32")]
    let risk = {
        let owner = active_owner.read().clone();
        use_resource(move || {
            let owner = owner.clone();
            async move {
                match owner {
                    Some(o) => rest_json::<RiskConfigResponse>(
                        "GET",
                        &format!("/api/solana/risk_config/{o}"),
                        None,
                    )
                    .await
                    .ok(),
                    None => None,
                }
            }
        })
    };

    rsx! {
        section { class: "sol-section",
            h2 { class: "sol-section-h", "Your Vault" }
            p { class: "sol-section-sub",
                "Paste any Solana wallet pubkey to inspect its on-chain vault state and risk policy. The wallet doesn't have to be connected — this is a read-only lookup of public on-chain data."
            }
            div { class: "sol-form",
                input {
                    class: "sol-input",
                    r#type: "text",
                    placeholder: "Solana wallet pubkey (base58, 32–44 chars)",
                    value: "{wallet}",
                    oninput: move |e| wallet.set(e.value().trim().to_string()),
                }
                button {
                    class: "sol-btn",
                    onclick: move |_| {
                        let w = wallet.read().clone();
                        if !w.is_empty() {
                            active_owner.set(Some(w));
                        }
                    },
                    "Inspect"
                }
            }

            {
                let owner_opt = active_owner.read().clone();
                if owner_opt.is_none() {
                    rsx! { div { class: "sol-note", "Enter a wallet pubkey above to see its vault." } }
                } else {
                    #[cfg(target_arch = "wasm32")]
                    {
                        let v = vault.read().clone();
                        let r = risk.read().clone();
                        match (v.as_ref(), r.as_ref()) {
                            (Some(Some(v)), _r) => {
                                let decimals = 6u8; // matches AUDD/USDC; the config panel shows the real value
                                rsx! {
                                    div { style: "margin-top: 1rem;",
                                        div { class: "sol-row",
                                            span { class: "sol-row-k", "Vault PDA" }
                                            span { class: "sol-row-v", "{v.vault_pda}" }
                                        }
                                        div { class: "sol-row",
                                            span { class: "sol-row-k", "High-water mark" }
                                            span { class: "sol-row-v",
                                                "{format_with_decimals(v.state.high_water_mark, decimals)}"
                                            }
                                        }
                                        div { class: "sol-row",
                                            span { class: "sol-row-k", "Lifetime settled volume" }
                                            span { class: "sol-row-v",
                                                "{format_with_decimals(v.state.lifetime_settlement_volume, decimals)}"
                                            }
                                        }
                                        div { class: "sol-row",
                                            span { class: "sol-row-k", "Lifetime fees paid" }
                                            span { class: "sol-row-v",
                                                "{format_with_decimals(v.state.lifetime_settlement_fees, decimals)}"
                                            }
                                        }
                                    }
                                    {
                                        match r.as_ref() {
                                            Some(Some(rc)) => rsx! {
                                                div { style: "margin-top: 1rem;",
                                                    h3 { style: "font-size: 0.95rem; color:#cfd9ea; margin: 0 0 0.5rem 0;",
                                                        "Risk policy"
                                                    }
                                                    div { class: "sol-row",
                                                        span { class: "sol-row-k", "Max position per settle" }
                                                        span { class: "sol-row-v",
                                                            { if rc.state.max_position_per_settle == 0 {
                                                                "disabled".to_string()
                                                              } else {
                                                                format_with_decimals(rc.state.max_position_per_settle, decimals)
                                                              } }
                                                        }
                                                    }
                                                    div { class: "sol-row",
                                                        span { class: "sol-row-k", "Max daily loss" }
                                                        span { class: "sol-row-v",
                                                            { if rc.state.max_daily_loss == 0 {
                                                                "disabled".to_string()
                                                              } else {
                                                                format_with_decimals(rc.state.max_daily_loss, decimals)
                                                              } }
                                                        }
                                                    }
                                                    div { class: "sol-row",
                                                        span { class: "sol-row-k", "Daily loss consumed" }
                                                        span { class: "sol-row-v",
                                                            "{format_with_decimals(rc.state.daily_loss_consumed, decimals)}"
                                                        }
                                                    }
                                                    div { class: "sol-row",
                                                        span { class: "sol-row-k", "Allowlist size" }
                                                        span { class: "sol-row-v",
                                                            {
                                                                if rc.state.allowed_mints.is_empty() {
                                                                    "open (any mint allowed)".to_string()
                                                                } else {
                                                                    format!("{} mint(s)", rc.state.allowed_mints.len())
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            },
                                            _ => rsx! { div { class: "sol-note", "Risk config not initialized for this vault." } },
                                        }
                                    }
                                }
                            }
                            (Some(None), _) => rsx! {
                                div { class: "sol-note",
                                    "No vault found for this owner. Use the action panel below to initialize one."
                                }
                            },
                            (None, _) => rsx! { div { class: "sol-note", "Loading vault state…" } },
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    rsx! { div { class: "sol-note", "Vault inspector runs in the browser." } }
                }
            }
        }
    }
}

/* ---------------------------- action panel ------------------------- */

#[component]
fn ActionPanel(lang: Language) -> Element {
    // `language` is consumed inside the wasm-only action/connect closures;
    // keep a binding the non-wasm build won't warn on.
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
    let language = lang;
    let mut owner = use_signal(String::new);
    let mut mint = use_signal(|| "AUDDttiEpCydTm7joUMbYddm72jAWXZnCpPZtDoxqBSw".to_string());
    let mut amount = use_signal(|| "0".to_string());
    let mut status = use_signal(|| Option::<String>::None);
    let mut error = use_signal(|| Option::<String>::None);
    let mut explorer = use_signal(|| Option::<String>::None);
    let mut wallet_connected = use_signal(|| false);
    let mut busy = use_signal(|| false);

    // Quick-swap (no-fee relay) state — independent input/output mints.
    let mut quick_mint_in = use_signal(String::new);
    let mut quick_mint_out =
        use_signal(|| "AUDDttiEpCydTm7joUMbYddm72jAWXZnCpPZtDoxqBSw".to_string());
    let mut quick_amount = use_signal(|| "0".to_string());

    // "Connect Wallet" handler — pops the Phantom/Backpack/Solflare
    // connect UI via the JS bridge, then pre-fills the owner field
    // with the wallet's pubkey.
    #[cfg(target_arch = "wasm32")]
    let on_connect = move |_| {
        let mut owner = owner;
        let mut status = status;
        let mut error = error;
        let mut wallet_connected = wallet_connected;
        let mut busy = busy;
        let language = language;
        spawn_local(async move {
            busy.set(true);
            status.set(Some("Connecting wallet…".to_string()));
            error.set(None);
            match solana_wallet::connect().await {
                Ok(r) => {
                    owner.set(r.pubkey.clone());
                    wallet_connected.set(true);
                    status.set(Some(format!("Wallet connected: {}", short_addr(&r.pubkey))));
                }
                Err(e) => {
                    error.set(Some(format!(
                        "{}: {e}",
                        t(language, "errors.solana.connect_failed")
                    )));
                    status.set(None);
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let on_connect = move |_| {};

    // Action handler: build the unsigned tx via the bot, then hand it
    // to the wallet for sign-and-broadcast. Wallet returns the
    // signature; we surface a Solscan link.
    #[cfg(target_arch = "wasm32")]
    let trigger_action = move |kind: &'static str| {
        let owner_v = owner.read().clone();
        let mint_v = mint.read().clone();
        let amount_v = amount.read().clone();
        let mut status = status;
        let mut error = error;
        let mut explorer = explorer;
        let mut busy = busy;
        let language = language;
        spawn_local(async move {
            busy.set(true);
            error.set(None);
            explorer.set(None);
            status.set(Some(format!("Building {kind} transaction…")));

            let endpoint = match kind {
                "init_vault" => "/api/solana/build/init_vault",
                "deposit" => "/api/solana/build/deposit",
                "withdraw" => "/api/solana/build/withdraw",
                _ => {
                    error.set(Some(format!(
                        "{}: {kind}",
                        t(language, "errors.solana.unknown_action")
                    )));
                    status.set(None);
                    busy.set(false);
                    return;
                }
            };

            // For non-init actions, parse the human amount into raw
            // mint base units (6 decimals — every supported settlement
            // asset uses 6 decimals).
            let body = if kind == "init_vault" {
                serde_json::json!({ "owner": owner_v })
            } else {
                let amount_raw: u64 = match parse_human_amount(&amount_v, 6) {
                    Some(v) => v,
                    None => {
                        error.set(Some(
                            t(language, "errors.solana.invalid_amount").to_string(),
                        ));
                        status.set(None);
                        busy.set(false);
                        return;
                    }
                };
                serde_json::json!({
                    "owner": owner_v,
                    "mint": mint_v,
                    "amount": amount_raw,
                })
            };

            let resp = match rest_json::<serde_json::Value>("POST", endpoint, Some(body.to_string())).await {
                Ok(v) => v,
                Err(e) => {
                    error.set(Some(format!(
                        "{}: {e}",
                        t(language, "errors.solana.build_failed")
                    )));
                    status.set(None);
                    busy.set(false);
                    return;
                }
            };
            let unsigned = match resp.get("unsigned_tx_base64").and_then(|s| s.as_str()) {
                Some(s) => s.to_string(),
                None => {
                    error.set(Some(format!(
                        "{}: {resp}",
                        t(language, "errors.solana.missing_unsigned_tx")
                    )));
                    status.set(None);
                    busy.set(false);
                    return;
                }
            };

            status.set(Some("Awaiting wallet signature…".to_string()));
            match solana_wallet::sign_and_send(&unsigned).await {
                Ok(r) => {
                    explorer.set(Some(format!("https://solscan.io/tx/{}", r.signature)));
                    status.set(Some(format!("Submitted! Signature: {}", r.signature)));
                }
                Err(e) => {
                    error.set(Some(format!(
                        "{}: {e}",
                        t(language, "errors.solana.sign_send_failed")
                    )));
                    status.set(None);
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let trigger_action = move |_kind: &'static str| {};

    // Quick-swap relay handler. Different shape from trigger_action
    // because it has its own (mint_in, mint_out, amount) inputs and
    // doesn't reuse the vault-side mint/amount fields.
    #[cfg(target_arch = "wasm32")]
    let trigger_quick_swap = move |_| {
        let user_v = owner.read().clone();
        let mint_in_v = quick_mint_in.read().clone();
        let mint_out_v = quick_mint_out.read().clone();
        let amount_v = quick_amount.read().clone();
        let mut status = status;
        let mut error = error;
        let mut explorer = explorer;
        let mut busy = busy;
        let language = language;
        spawn_local(async move {
            busy.set(true);
            error.set(None);
            explorer.set(None);

            if user_v.is_empty() {
                error.set(Some(
                    t(language, "errors.solana.connect_wallet_first").to_string(),
                ));
                busy.set(false);
                return;
            }
            if mint_in_v.is_empty() || mint_out_v.is_empty() {
                error.set(Some(
                    t(language, "errors.solana.set_both_mints").to_string(),
                ));
                busy.set(false);
                return;
            }
            let amount_raw: u64 = match parse_human_amount(&amount_v, 6) {
                Some(v) if v > 0 => v,
                _ => {
                    error.set(Some(
                        t(language, "errors.solana.set_nonzero_amount").to_string(),
                    ));
                    busy.set(false);
                    return;
                }
            };

            status.set(Some("Building relay swap (Jupiter route)…".to_string()));
            let body = serde_json::json!({
                "user": user_v,
                "mint_in": mint_in_v,
                "mint_out": mint_out_v,
                "amount_in": amount_raw,
                "slippage_bps": 50,
            });
            let resp = match rest_json::<serde_json::Value>(
                "POST",
                "/api/solana/build/relay_swap",
                Some(body.to_string()),
            )
            .await
            {
                Ok(v) => v,
                Err(e) => {
                    error.set(Some(format!(
                        "{}: {e}",
                        t(language, "errors.solana.build_failed")
                    )));
                    status.set(None);
                    busy.set(false);
                    return;
                }
            };
            let unsigned = match resp.get("unsigned_tx_base64").and_then(|s| s.as_str()) {
                Some(s) => s.to_string(),
                None => {
                    error.set(Some(format!(
                        "{}: {resp}",
                        t(language, "errors.solana.missing_unsigned_tx")
                    )));
                    status.set(None);
                    busy.set(false);
                    return;
                }
            };
            let expected = resp
                .get("expected_amount_out")
                .and_then(|s| s.as_str())
                .unwrap_or("unknown");
            status.set(Some(format!(
                "Route built (≈{expected} raw out). Awaiting wallet signature…"
            )));
            match solana_wallet::sign_and_send(&unsigned).await {
                Ok(r) => {
                    explorer.set(Some(format!("https://solscan.io/tx/{}", r.signature)));
                    status.set(Some(format!("Submitted! Signature: {}", r.signature)));
                }
                Err(e) => {
                    error.set(Some(format!(
                        "{}: {e}",
                        t(language, "errors.solana.sign_send_failed")
                    )));
                    status.set(None);
                }
            }
            busy.set(false);
        });
    };
    #[cfg(not(target_arch = "wasm32"))]
    let trigger_quick_swap = move |_| {};

    let owner_set = !owner.read().is_empty();
    let action_disabled = busy() || !owner_set;

    rsx! {
        section { class: "sol-section",
            h2 { class: "sol-section-h", "Actions" }
            p { class: "sol-section-sub",
                "Connect your Solana wallet (Phantom, Backpack, or Solflare), then deposit/withdraw or initialise a vault. The bot builds the on-chain instruction, your wallet signs and broadcasts. Your private key never leaves the browser."
            }

            // Connect bar
            div { class: "sol-form",
                button { class: "sol-btn", disabled: busy(),
                    onclick: on_connect,
                    {
                        if *wallet_connected.read() { "Re-connect wallet" } else { "Connect Wallet" }
                    }
                }
                input {
                    class: "sol-input",
                    r#type: "text",
                    placeholder: "Solana wallet pubkey (auto-filled after Connect)",
                    value: "{owner}",
                    oninput: move |e| owner.set(e.value().trim().to_string()),
                }
            }

            div { class: "sol-form",
                input {
                    class: "sol-input",
                    r#type: "text",
                    placeholder: "Mint (defaults to AUDD)",
                    value: "{mint}",
                    oninput: move |e| mint.set(e.value().trim().to_string()),
                }
                input {
                    class: "sol-input",
                    r#type: "text",
                    placeholder: "Amount (human, e.g. 12.5)",
                    value: "{amount}",
                    oninput: move |e| amount.set(e.value().trim().to_string()),
                }
            }
            div { class: "sol-form",
                button { class: "sol-btn sol-btn-secondary",
                    disabled: action_disabled,
                    onclick: move |_| trigger_action("init_vault"),
                    "Initialize vault"
                }
                button { class: "sol-btn",
                    disabled: action_disabled,
                    onclick: move |_| trigger_action("deposit"),
                    "Deposit"
                }
                button { class: "sol-btn sol-btn-secondary",
                    disabled: action_disabled,
                    onclick: move |_| trigger_action("withdraw"),
                    "Withdraw"
                }
            }
            {
                if let Some(e) = error.read().as_ref() {
                    rsx! { div { class: "sol-error", "{e}" } }
                } else if let Some(s) = status.read().as_ref() {
                    rsx! {
                        div { class: "sol-success", "{s}" }
                        {
                            if let Some(url) = explorer.read().as_ref() {
                                rsx! {
                                    a {
                                        href: "{url}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        style: "display: inline-block; margin-top: 0.4rem; color: #4cd9b4; font-size: 0.85rem;",
                                        "View on Solscan ↗"
                                    }
                                }
                            } else { rsx! { div {} } }
                        }
                    }
                } else if !owner_set {
                    rsx! { div { class: "sol-note", "Connect your wallet to enable actions." } }
                } else {
                    rsx! { div {} }
                }
            }
            div { class: "sol-note",
                "Settlement runs automatically when the bot routes a trade back to the settlement asset. You only need to use this panel for vault setup (init / deposit / withdraw)."
            }

            // --- Quick swap (no-fee relay) ----------------------------------
            div {
                style: "margin-top: 1.5rem; padding-top: 1.25rem; border-top: 1px solid rgba(255,255,255,0.06);",
                h3 { style: "font-size: 1rem; color: #fff; margin: 0 0 0.4rem 0;",
                    "Quick swap (no fee)"
                }
                p { class: "sol-section-sub",
                    "One-off Jupiter swap straight from your wallet, no vault, no performance fee. Parallel to the EVM no-fee path. Your wallet signs the transaction directly."
                }
                div { class: "sol-form",
                    input {
                        class: "sol-input",
                        r#type: "text",
                        placeholder: "Input mint (e.g. So11111111111111111111111111111111111111112 for SOL)",
                        value: "{quick_mint_in}",
                        oninput: move |e| quick_mint_in.set(e.value().trim().to_string()),
                    }
                }
                div { class: "sol-form",
                    input {
                        class: "sol-input",
                        r#type: "text",
                        placeholder: "Output mint (defaults to AUDD)",
                        value: "{quick_mint_out}",
                        oninput: move |e| quick_mint_out.set(e.value().trim().to_string()),
                    }
                    input {
                        class: "sol-input",
                        r#type: "text",
                        placeholder: "Amount in (human, e.g. 0.5)",
                        value: "{quick_amount}",
                        oninput: move |e| quick_amount.set(e.value().trim().to_string()),
                    }
                }
                div { class: "sol-form",
                    button { class: "sol-btn",
                        disabled: action_disabled,
                        onclick: trigger_quick_swap,
                        "Quick swap"
                    }
                }
                div { class: "sol-note",
                    "Jupiter quotes the best route across all Solana DEXs and the program emits a RelaySwapExecuted event so this trade still shows up in the public treasury indexer."
                }
            }
        }
    }
}

fn parse_human_amount(s: &str, decimals: u8) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (whole_part, frac_part) = match s.split_once('.') {
        Some((a, b)) => (a, b),
        None => (s, ""),
    };
    let whole: u128 = whole_part.parse().ok()?;
    let mut frac: u128 = 0;
    let want = decimals as usize;
    if !frac_part.is_empty() {
        if frac_part.len() > want {
            // truncate (don't round) — explicit
            let truncated = &frac_part[..want];
            frac = truncated.parse().ok()?;
        } else {
            let padded = format!("{frac_part:0<width$}", width = want);
            frac = padded.parse().ok()?;
        }
    }
    let scale: u128 = 10u128.pow(decimals as u32);
    let total = whole.checked_mul(scale)?.checked_add(frac)?;
    u64::try_from(total).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_human_amount_handles_common_cases() {
        assert_eq!(parse_human_amount("1", 6), Some(1_000_000));
        assert_eq!(parse_human_amount("0.5", 6), Some(500_000));
        assert_eq!(parse_human_amount("12.345", 6), Some(12_345_000));
        assert_eq!(parse_human_amount("12.3456789", 6), Some(12_345_678)); // truncates
        assert_eq!(parse_human_amount("", 6), None);
        assert_eq!(parse_human_amount("abc", 6), None);
    }

    #[test]
    fn format_with_decimals_basic() {
        assert_eq!(format_with_decimals(1_234_567, 6), "1.234567");
        assert_eq!(format_with_decimals(0, 6), "0.000000");
    }

    #[test]
    fn short_addr_trims_long_addresses() {
        let a = "AUDDttiEpCydTm7joUMbYddm72jAWXZnCpPZtDoxqBSw";
        assert_eq!(short_addr(a), "AUDDtt…oxqBSw");
        assert_eq!(short_addr("abc"), "abc");
    }
}
