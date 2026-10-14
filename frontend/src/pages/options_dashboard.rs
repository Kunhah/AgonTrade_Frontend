//! Options trading dashboard.
//!
//! Surfaces the crypto-options pipeline in one screen and lets the user trade:
//!   * Live VRP signal (IV, RV, spread, z-score) from `GET /api/options/vrp`.
//!   * Live option chain near the target expiry from `GET /api/options/chain`.
//!   * The strategy's current trade intent from `GET /api/options/intent`.
//!   * An order ticket that routes to `POST /api/options/order` (live Deribit
//!     when the bot has credentials, otherwise a paper fill at the live mark).

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
use crate::seo::{apply_seo, dashboard_seo};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

/* ----------------------------- wire types ----------------------------- */

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct VenueInfo {
    slug: String,
    label: String,
    testnet: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    label: String,
    #[serde(default)]
    is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct VrpData {
    underlying: String,
    iv: f64,
    rv: f64,
    spread: f64,
    zscore: Option<f64>,
    samples: usize,
    verdict: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct ChainLegData {
    instrument_name: String,
    kind: String,
    strike: f64,
    expiration_ms: i64,
    bid: Option<f64>,
    ask: Option<f64>,
    mark: Option<f64>,
    mark_iv: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct ChainData {
    underlying: String,
    spot: f64,
    expiration_ms: i64,
    atm_strike: f64,
    legs: Vec<ChainLegData>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct IntentLegData {
    instrument_name: String,
    action: String,
    quantity: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct IntentData {
    underlying: String,
    has_signal: bool,
    direction: Option<String>,
    legs: Vec<IntentLegData>,
    reason: Option<String>,
    iv: f64,
    rv: f64,
    spread: f64,
    zscore: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct OrderResult {
    success: bool,
    paper: bool,
    order_id: String,
    instrument_name: String,
    side: String,
    filled_amount: f64,
    average_price: f64,
    order_state: String,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct MultiLegLeg {
    instrument_name: String,
    side: String,
    filled_amount: f64,
    average_price: f64,
    order_state: String,
    order_id: String,
    status: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct MultiLegResult {
    success: bool,
    paper: bool,
    #[serde(default)]
    strategy: Option<String>,
    legs: Vec<MultiLegLeg>,
    message: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct PositionView {
    instrument_name: String,
    underlying: String,
    net_quantity: f64,
    avg_entry_price: f64,
    mark_price: Option<f64>,
    realized_pnl: f64,
    unrealized_pnl: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct PositionsData {
    positions: Vec<PositionView>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct HedgeSuggestionView {
    side: String,
    coin: f64,
    usd_notional: f64,
    usd_rounded: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct PositionRiskView {
    instrument_name: String,
    net_quantity: f64,
    delta: f64,
    gamma: f64,
    vega: f64,
    theta: f64,
    days_to_expiry: f64,
    exit_action: String,
    exit_reason: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct RiskData {
    underlying: String,
    spot: f64,
    zscore: Option<f64>,
    net_delta: f64,
    net_gamma: f64,
    net_vega: f64,
    net_theta: f64,
    suggested_hedge: Option<HedgeSuggestionView>,
    positions: Vec<PositionRiskView>,
}

/// Minimal shape for hedge/close action responses — only the message is shown.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct ActionResult {
    message: String,
}

/// Unified, UI-facing outcome for both single-leg and multi-leg submits.
#[derive(Debug, Clone, PartialEq)]
struct DisplayResult {
    ok: bool,
    paper: bool,
    message: String,
    lines: Vec<String>,
}

/// Deribit option names end in `-C`/`-P`; the straddle sibling swaps that.
fn straddle_sibling(instrument: &str) -> Option<String> {
    if let Some(stem) = instrument.strip_suffix("-C") {
        Some(format!("{stem}-P"))
    } else if let Some(stem) = instrument.strip_suffix("-P") {
        Some(format!("{stem}-C"))
    } else {
        None
    }
}

/* ------------------------------ fetchers ------------------------------ */

#[cfg(target_arch = "wasm32")]
async fn fetch_vrp(underlying: &str, venue: &str) -> Result<VrpData, String> {
    grpc_json("GET", &format!("/api/options/vrp?underlying={underlying}&venue={venue}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_chain(underlying: &str, venue: &str) -> Result<ChainData, String> {
    grpc_json("GET", &format!("/api/options/chain?underlying={underlying}&venue={venue}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_intent(underlying: &str, venue: &str) -> Result<IntentData, String> {
    grpc_json("GET", &format!("/api/options/intent?underlying={underlying}&venue={venue}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_positions(venue: &str) -> Result<PositionsData, String> {
    grpc_json("GET", &format!("/api/options/positions?venue={venue}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk(underlying: &str, venue: &str) -> Result<RiskData, String> {
    grpc_json("GET", &format!("/api/options/risk?underlying={underlying}&venue={venue}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_venues() -> Result<Vec<VenueInfo>, String> {
    grpc_json("GET", "/api/options/venues", None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_option_credentials() -> Result<Vec<CredentialRow>, String> {
    let all: Vec<CredentialRow> = grpc_json("GET", "/api/credentials", None).await?;
    Ok(all
        .into_iter()
        .filter(|c| c.is_active && c.broker.starts_with("deribit"))
        .collect())
}

#[cfg(target_arch = "wasm32")]
async fn create_option_credential(body: String) -> Result<(), String> {
    crate::utils::grpc_proxy::grpc_text("POST", "/api/credentials", Some(body)).await?;
    Ok(())
}

/* -------------------------- helpers / format -------------------------- */

fn fmt_expiry(ms: i64) -> String {
    // Lightweight UTC date (YYYY-MM-DD) without pulling chrono into wasm here.
    let days = ms / 86_400_000;
    // Days since epoch -> civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn opt_num(v: Option<f64>, prec: usize) -> String {
    match v {
        Some(x) => format!("{x:.*}", prec),
        None => "—".to_string(),
    }
}

const PAGE_CSS: &str = r#"
    .opt-shell {
        max-width: 1280px;
        margin: 0 auto;
        padding: 1.5rem clamp(0.75rem, 2vw, 1.5rem) 4rem;
        color: #e8edf4;
    }
    .opt-h { font-size: clamp(1.5rem, 3vw, 2.2rem); font-weight: 700; margin: 0 0 0.25rem 0; }
    .opt-sub { color: #93a4b8; margin: 0 0 1.25rem 0; font-size: 0.95rem; }
    .opt-toolbar { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 1.25rem; }
    .opt-toggle {
        background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.1);
        color: #d6e0ee; border-radius: 8px; padding: 0.4rem 0.9rem; cursor: pointer;
        font-weight: 600; font-size: 0.85rem;
    }
    .opt-toggle.active { background: rgba(51, 191, 255,0.18); border-color: rgba(51, 191, 255,0.5); color: #33bfff; }
    .opt-grid {
        display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
        gap: 1rem; margin-bottom: 1.25rem;
    }
    .opt-card {
        background: linear-gradient(135deg, rgba(8,14,26,0.96), rgba(14,22,38,0.94));
        border: 1px solid rgba(255,255,255,0.06); border-radius: 14px; padding: 1.1rem 1.25rem;
        box-shadow: 0 6px 18px rgba(0,0,0,0.28);
    }
    .opt-card-h { font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.08em; color: #93a4b8; margin: 0 0 0.4rem 0; }
    .opt-card-v { font-size: 1.6rem; font-weight: 600; color: #fff; font-variant-numeric: tabular-nums; }
    .opt-card-foot { margin-top: 0.4rem; font-size: 0.78rem; color: #7c8ba2; }
    .opt-section {
        background: rgba(8,14,26,0.6); border: 1px solid rgba(255,255,255,0.05);
        border-radius: 16px; padding: 1.25rem 1.5rem; margin-bottom: 1.25rem;
    }
    .opt-section-h { font-size: 1.1rem; font-weight: 600; margin: 0 0 0.4rem 0; color: #fff; }
    .opt-section-sub { color: #93a4b8; font-size: 0.85rem; margin: 0 0 1rem 0; }
    .opt-pill { display: inline-block; padding: 0.2rem 0.55rem; border-radius: 999px; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.05em; font-weight: 600; }
    .opt-pill-rich { background: rgba(0, 178, 252, 0.105); color: #33bfff; }
    .opt-pill-cheap { background: rgba(255,120,80,0.15); color: #ff9a7a; }
    .opt-pill-neutral { background: rgba(255,255,255,0.08); color: #d6e0ee; }
    .opt-legs-table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
    .opt-legs-table th, .opt-legs-table td { text-align: left; padding: 0.5rem 0.5rem; border-bottom: 1px solid rgba(255,255,255,0.05); }
    .opt-legs-table th { color: #93a4b8; font-weight: 500; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; }
    .opt-legs-table td { color: #fff; font-variant-numeric: tabular-nums; }
    .opt-legs-table tr.atm td { background: rgba(51, 191, 255,0.06); }
    .opt-action-sell { color: #ff9a7a; font-weight: 600; }
    .opt-action-buy { color: #33bfff; font-weight: 600; }
    .opt-mini-btn { background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.12); color: #d6e0ee; border-radius: 6px; padding: 0.2rem 0.5rem; cursor: pointer; font-size: 0.72rem; margin-right: 0.3rem; }
    .opt-mini-btn:hover { background: rgba(255,255,255,0.12); }
    .opt-reason { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.8rem; color: #b6c4d8; background: rgba(0,0,0,0.25); padding: 0.6rem 0.8rem; border-radius: 8px; margin-top: 0.75rem; word-break: break-word; }
    .opt-note { font-size: 0.78rem; color: #7c8ba2; margin-top: 0.5rem; }
    .opt-err { font-size: 0.82rem; color: #ff9a7a; }
    .opt-ticket-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.85rem; }
    .opt-field { display: flex; flex-direction: column; gap: 0.3rem; }
    .opt-field label { font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: #93a4b8; }
    .opt-field input, .opt-field select {
        background: rgba(0,0,0,0.3); border: 1px solid rgba(255,255,255,0.12); color: #fff;
        border-radius: 8px; padding: 0.5rem 0.6rem; font-size: 0.9rem;
    }
    .opt-submit {
        margin-top: 1rem; background: linear-gradient(135deg, #2bd4a4, #18a47e); color: #04130d;
        border: none; border-radius: 10px; padding: 0.7rem 1.4rem; font-weight: 700; font-size: 0.95rem; cursor: pointer;
    }
    .opt-submit:disabled { opacity: 0.5; cursor: not-allowed; }
    .opt-status { margin-top: 0.85rem; font-size: 0.88rem; }
    .opt-status.ok { color: #33bfff; }
    .opt-status.paper { color: #ffc56b; }
    .opt-status.err { color: #ff9a7a; }
    .opt-mode {
        display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap;
        border-radius: 10px; padding: 0.7rem 1rem; margin-bottom: 1.25rem;
        font-size: 0.88rem; border: 1px solid;
    }
    .opt-mode-tag {
        font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em;
        padding: 0.15rem 0.55rem; border-radius: 6px; font-size: 0.74rem;
    }
    .opt-mode.paper { background: rgba(255,160,0,0.08); border-color: rgba(255,160,0,0.3); color: #ffc56b; }
    .opt-mode.paper .opt-mode-tag { background: rgba(255,160,0,0.2); color: #ffd98a; }
    .opt-mode.testnet { background: rgba(0,160,255,0.08); border-color: rgba(0,160,255,0.35); color: #7cc6ff; }
    .opt-mode.testnet .opt-mode-tag { background: rgba(0,160,255,0.22); color: #cfe9ff; }
    .opt-mode.prod { background: rgba(255,60,60,0.1); border-color: rgba(255,60,60,0.45); color: #ff9a9a; }
    .opt-mode.prod .opt-mode-tag { background: rgba(255,60,60,0.28); color: #ffd0d0; }
    .opt-mode-host { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; opacity: 0.8; }
"#;

#[component]
pub fn OptionsDashboardPage(lang: Language) -> Element {
    apply_seo(&dashboard_seo(lang));

    let underlying = use_signal(|| "BTC".to_string());

    // Selected options venue + which stored credential to route with.
    // venue defaults to Deribit production; no credential = paper fills.
    let venue = use_signal(|| "deribit".to_string());
    let credential = use_signal(|| Option::<String>::None);
    let creds_refresh = use_signal(|| 0u32);

    // Order-ticket state (shared across panels via callbacks).
    let ticket_instrument = use_signal(String::new);
    let ticket_side = use_signal(|| "buy".to_string());
    let ticket_qty = use_signal(|| "1".to_string());
    let ticket_type = use_signal(|| "market".to_string());
    let ticket_price = use_signal(String::new);
    let ticket_straddle = use_signal(|| false);
    let order_status = use_signal(|| Option::<Result<DisplayResult, String>>::None);
    let submitting = use_signal(|| false);
    // Bumped after a successful order so the positions panel refetches; also
    // bumped on a 12s timer so live marks / Greeks / PnL auto-refresh. The timer
    // lives in a use_resource so it is cancelled when this page unmounts — this
    // page is embedded as a dashboard tab, so it can mount/unmount repeatedly.
    let positions_refresh = use_signal(|| 0u32);

    #[cfg(target_arch = "wasm32")]
    let _live_timer = use_resource(move || {
        let mut tick = positions_refresh;
        async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(12_000).await;
                tick.set(tick() + 1);
            }
        }
    });

    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "opt-shell",
            h1 { class: "opt-h", { t(lang, "options.page_title") } }
            p { class: "opt-sub",
                { t(lang, "options.page_sub") }
            }

            VenuePanel { lang, venue, credential, creds_refresh }
            UnderlyingToggle { lang, underlying }
            VrpSignalPanel { lang, underlying, venue }
            IntentPanel {
                lang,
                underlying,
                venue,
                credential,
                ticket_instrument,
                ticket_side,
                ticket_straddle,
                order_status,
                submitting,
                positions_refresh,
            }
            OrderTicketPanel {
                lang,
                underlying,
                venue,
                credential,
                ticket_instrument,
                ticket_side,
                ticket_qty,
                ticket_type,
                ticket_price,
                ticket_straddle,
                order_status,
                submitting,
                positions_refresh,
            }
            PositionsPanel { lang, venue, positions_refresh }
            RiskPanel { lang, underlying, venue, credential, positions_refresh }
            ChainPanel {
                lang,
                underlying,
                venue,
                ticket_instrument,
                ticket_side,
                positions_refresh,
            }
        }
    }
}

#[component]
fn VenuePanel(
    lang: Language,
    venue: Signal<String>,
    credential: Signal<Option<String>>,
    creds_refresh: Signal<u32>,
) -> Element {
    let show_connect = use_signal(|| false);
    let mut form_venue = use_signal(|| "deribit_testnet".to_string());
    let mut form_label = use_signal(String::new);
    let mut form_key = use_signal(String::new);
    let mut form_secret = use_signal(String::new);
    let connect_status = use_signal(|| Option::<Result<String, String>>::None);
    let connecting = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    let venues = use_resource(|| async move { fetch_venues().await.unwrap_or_default() });
    #[cfg(target_arch = "wasm32")]
    let creds = use_resource(move || {
        let _ = creds_refresh();
        async move { fetch_option_credentials().await.unwrap_or_default() }
    });

    // Banner derived from the current selection.
    let (cls, tag, blurb) = if credential().is_none() {
        (
            "opt-mode paper",
            t(lang, "options.mode_paper_tag"),
            t(lang, "options.mode_paper_blurb"),
        )
    } else if venue() == "deribit_testnet" {
        (
            "opt-mode testnet",
            t(lang, "options.mode_testnet_tag"),
            t(lang, "options.mode_testnet_blurb"),
        )
    } else {
        (
            "opt-mode prod",
            t(lang, "options.mode_prod_tag"),
            t(lang, "options.mode_prod_blurb"),
        )
    };

    let toggle_connect = move |_: Event<MouseData>| {
        let cur = show_connect();
        let mut show_connect = show_connect;
        show_connect.set(!cur);
    };

    let submit_keys = move |_: Event<MouseData>| {
        #[cfg(target_arch = "wasm32")]
        {
            let mut connect_status = connect_status;
            let mut connecting = connecting;
            let mut creds_refresh = creds_refresh;
            let mut form_key = form_key;
            let mut form_secret = form_secret;
            if form_key().trim().is_empty() || form_secret().trim().is_empty() {
                connect_status.set(Some(Err(t(lang, "errors.options.credentials_required").to_string())));
                return;
            }
            let label = if form_label().trim().is_empty() {
                format!("{} key", form_venue())
            } else {
                form_label()
            };
            let body = serde_json::json!({
                "broker": form_venue(),
                "label": label,
                "api_key": form_key().trim(),
                "secret_key": form_secret().trim(),
                "passphrase": serde_json::Value::Null,
            })
            .to_string();
            connecting.set(true);
            connect_status.set(None);
            spawn(async move {
                match create_option_credential(body).await {
                    Ok(()) => {
                        connect_status.set(Some(Ok(t(lang, "options.keys_connected").to_string())));
                        form_key.set(String::new());
                        form_secret.set(String::new());
                        creds_refresh.set(creds_refresh() + 1);
                    }
                    Err(e) => connect_status.set(Some(Err(e))),
                }
                connecting.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (lang, &connect_status, &connecting, &creds_refresh, &form_key, &form_secret, &form_label, &form_venue);
        }
    };

    let is_connecting = connecting();
    let show = show_connect();

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.venue_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.venue_sub") }
            }

            div { class: "opt-field", style: "max-width: 480px;",
                label { { t(lang, "options.account_venue") } }
                {
                    #[cfg(target_arch = "wasm32")]
                    {
                        let cred_list = creds.read().as_ref().cloned().unwrap_or_default();
                        let venue_list = venues.read().as_ref().cloned().unwrap_or_default();
                        let current = credential().unwrap_or_else(|| "paper".to_string());
                        let label_for = move |slug: &str| -> String {
                            venue_list.iter().find(|v| v.slug == slug).map(|v| v.label.clone()).unwrap_or_else(|| slug.to_string())
                        };
                        let cred_list_for_change = cred_list.clone();
                        rsx! {
                            select {
                                value: "{current}",
                                onchange: move |e| {
                                    let v = e.value();
                                    if v == "paper" {
                                        credential.set(None);
                                        venue.set("deribit".to_string());
                                    } else {
                                        let broker = cred_list_for_change.iter()
                                            .find(|c| c.credential_id == v)
                                            .map(|c| c.broker.clone())
                                            .unwrap_or_else(|| "deribit".to_string());
                                        credential.set(Some(v.clone()));
                                        venue.set(broker);
                                    }
                                },
                                option { value: "paper", { t(lang, "options.opt_paper") } }
                                for c in cred_list.iter() {
                                    option { value: "{c.credential_id}",
                                        "{c.label} — {label_for(&c.broker)}"
                                    }
                                }
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    rsx! { select { option { { t(lang, "options.opt_paper_short") } } } }
                }
            }

            div { class: "{cls}", style: "margin-top: 1rem;",
                span { class: "opt-mode-tag", "{tag}" }
                span { "{blurb}" }
            }

            button { class: "opt-mini-btn", style: "margin-top: 0.5rem;", onclick: toggle_connect,
                if show { { t(lang, "options.hide_connect") } } else { { t(lang, "options.show_connect") } }
            }

            if show {
                div { style: "margin-top: 0.85rem;",
                    div { class: "opt-ticket-grid",
                        div { class: "opt-field",
                            label { { t(lang, "options.venue_label") } }
                            select {
                                value: "{form_venue}",
                                onchange: move |e| form_venue.set(e.value()),
                                {
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let venue_list = venues.read().as_ref().cloned().unwrap_or_default();
                                        rsx! {
                                            for v in venue_list.iter() {
                                                option { value: "{v.slug}", "{v.label}" }
                                            }
                                        }
                                    }
                                    #[cfg(not(target_arch = "wasm32"))]
                                    rsx! {
                                        option { value: "deribit_testnet", "Deribit Testnet" }
                                        option { value: "deribit", "Deribit" }
                                    }
                                }
                            }
                        }
                        div { class: "opt-field",
                            label { { t(lang, "options.label_label") } }
                            input {
                                value: "{form_label}",
                                placeholder: t(lang, "options.label_placeholder"),
                                oninput: move |e| form_label.set(e.value()),
                            }
                        }
                        div { class: "opt-field",
                            label { { t(lang, "options.client_id_label") } }
                            input {
                                r#type: "password",
                                value: "{form_key}",
                                oninput: move |e| form_key.set(e.value()),
                            }
                        }
                        div { class: "opt-field",
                            label { { t(lang, "options.client_secret_label") } }
                            input {
                                r#type: "password",
                                value: "{form_secret}",
                                oninput: move |e| form_secret.set(e.value()),
                            }
                        }
                    }
                    button { class: "opt-submit", disabled: is_connecting, onclick: submit_keys,
                        if is_connecting { { t(lang, "options.connecting") } } else { { t(lang, "options.connect_keys") } }
                    }
                    p { class: "opt-note", { t(lang, "options.connect_note") } }
                    {
                        match connect_status.read().as_ref() {
                            Some(Ok(m)) => rsx! { div { class: "opt-status ok", "{m}" } },
                            Some(Err(e)) => rsx! { div { class: "opt-status err", "{e}" } },
                            None => rsx! { div {} },
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn UnderlyingToggle(lang: Language, underlying: Signal<String>) -> Element {
    let current = underlying();
    rsx! {
        div { class: "opt-toolbar",
            span { class: "opt-card-h", style: "margin:0;", { t(lang, "options.underlying") } }
            for sym in ["BTC", "ETH"] {
                button {
                    class: if current == sym { "opt-toggle active" } else { "opt-toggle" },
                    onclick: move |_| underlying.set(sym.to_string()),
                    "{sym}"
                }
            }
        }
    }
}

/* ------------------------- VRP signal panel ------------------------- */

#[component]
fn VrpSignalPanel(lang: Language, underlying: Signal<String>, venue: Signal<String>) -> Element {
    #[cfg(target_arch = "wasm32")]
    let vrp = use_resource(move || {
        let u = underlying();
        let v = venue();
        async move { fetch_vrp(&u, &v).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.vrp_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.vrp_sub") }
            }
            {
                #[cfg(target_arch = "wasm32")]
                match vrp.read().as_ref() {
                    Some(Ok(v)) => {
                        let iv_pct = v.iv * 100.0;
                        let rv_pct = v.rv * 100.0;
                        let spread_pct = v.spread * 100.0;
                        let z = v.zscore;
                        let (verdict_label, verdict_class) = match v.verdict.as_str() {
                            "rich" => (t(lang, "options.verdict_rich"), "opt-pill opt-pill-rich"),
                            "cheap" => (t(lang, "options.verdict_cheap"), "opt-pill opt-pill-cheap"),
                            _ => (t(lang, "options.verdict_neutral"), "opt-pill opt-pill-neutral"),
                        };
                        let z_str = match z { Some(z) => format!("{z:+.2}σ"), None => t(lang, "options.warming_up").to_string() };
                        rsx! {
                            div { class: "opt-grid",
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.card_iv") } }
                                    p { class: "opt-card-v", "{iv_pct:.1}%" }
                                    p { class: "opt-card-foot", { t(lang, "options.card_iv_foot") } }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.card_rv") } }
                                    p { class: "opt-card-v", "{rv_pct:.1}%" }
                                    p { class: "opt-card-foot", { t(lang, "options.card_rv_foot") } }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.card_spread") } }
                                    p { class: "opt-card-v", "{spread_pct:+.1} {t(lang, \"options.vol_pts\")}" }
                                    p { class: "opt-card-foot", { t(lang, "options.card_spread_foot") } }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.card_zscore") } }
                                    p { class: "opt-card-v", "{z_str}" }
                                    p { class: "opt-card-foot",
                                        span { class: "{verdict_class}", "{verdict_label}" }
                                    }
                                }
                            }
                            p { class: "opt-note", { format!("{} {} {}", t(lang, "options.built_from"), v.samples, t(lang, "options.daily_samples")) } }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", {t(lang, "errors.options.load_vrp")} " {e}" } },
                    None => rsx! { p { class: "opt-note", { t(lang, "options.loading_signal") } } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", { t(lang, "options.signal_browser") } } }
            }
        }
    }
}

/* ------------------------- latest intent panel ------------------------- */

#[component]
fn IntentPanel(
    lang: Language,
    underlying: Signal<String>,
    venue: Signal<String>,
    credential: Signal<Option<String>>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
    ticket_straddle: Signal<bool>,
    order_status: Signal<Option<Result<DisplayResult, String>>>,
    submitting: Signal<bool>,
    positions_refresh: Signal<u32>,
) -> Element {
    let _ = ticket_straddle;
    #[cfg(target_arch = "wasm32")]
    let intent = use_resource(move || {
        let u = underlying();
        let v = venue();
        async move { fetch_intent(&u, &v).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.intent_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.intent_sub") }
            }
            {
                #[cfg(target_arch = "wasm32")]
                match intent.read().as_ref() {
                    Some(Ok(it)) => {
                        if it.has_signal {
                            let dir = it.direction.clone().unwrap_or_default();
                            let dir_label = match dir.as_str() {
                                "short_condor" => t(lang, "options.dir_short_condor"),
                                "long_condor" => t(lang, "options.dir_long_condor"),
                                other => other,
                            };
                            let legs = it.legs.clone();
                            let legs_for_submit = it.legs.clone();
                            let reason = it.reason.clone().unwrap_or_default();
                            let can_submit = legs.len() >= 2 && legs.len() <= 4;
                            rsx! {
                                div { class: "opt-card", style: "margin-bottom:1rem;",
                                    p { class: "opt-card-h", { t(lang, "options.direction") } }
                                    p { class: "opt-card-v", "{dir_label}" }
                                }
                                table { class: "opt-legs-table",
                                    thead { tr {
                                        th { { t(lang, "options.th_instrument") } }
                                        th { { t(lang, "options.th_action") } }
                                        th { { t(lang, "options.th_contracts") } }
                                        th { "" }
                                    }}
                                    tbody {
                                        for leg in legs {
                                            {
                                                let inst = leg.instrument_name.clone();
                                                let action = leg.action.clone();
                                                let inst_for_btn = inst.clone();
                                                let action_for_btn = action.clone();
                                                rsx! {
                                                    tr {
                                                        td { "{inst}" }
                                                        td {
                                                            if action == "sell" {
                                                                span { class: "opt-action-sell", { t(lang, "options.sell") } }
                                                            } else {
                                                                span { class: "opt-action-buy", { t(lang, "options.buy") } }
                                                            }
                                                        }
                                                        td { "{leg.quantity:.2}" }
                                                        td {
                                                            button {
                                                                class: "opt-mini-btn",
                                                                onclick: move |_| {
                                                                    ticket_instrument.set(inst_for_btn.clone());
                                                                    ticket_side.set(action_for_btn.clone());
                                                                },
                                                                { t(lang, "options.load") }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if can_submit {
                                    button {
                                        class: "opt-submit",
                                        style: "margin-top:0.75rem;",
                                        disabled: submitting(),
                                        onclick: move |_| {
                                            #[cfg(target_arch = "wasm32")]
                                            {
                                                let cred_val = match credential() {
                                                    Some(c) => serde_json::json!(c),
                                                    None => serde_json::Value::Null,
                                                };
                                                let legs_json: Vec<serde_json::Value> = legs_for_submit.iter().map(|l| serde_json::json!({
                                                    "instrument_name": l.instrument_name,
                                                    "side": l.action,
                                                    "quantity": l.quantity,
                                                    "order_type": "market",
                                                })).collect();
                                                let body = serde_json::json!({
                                                    "legs": legs_json,
                                                    "strategy": "vrp_condor",
                                                    "venue": venue(),
                                                    "credential_id": cred_val,
                                                }).to_string();
                                                let mut order_status = order_status;
                                                let mut submitting = submitting;
                                                let mut positions_refresh = positions_refresh;
                                                submitting.set(true);
                                                order_status.set(None);
                                                spawn(async move {
                                                    let result = grpc_json::<MultiLegResult>("POST", "/api/options/order/multi", Some(body))
                                                        .await
                                                        .map(|r| DisplayResult {
                                                            ok: r.success,
                                                            paper: r.paper,
                                                            message: r.message,
                                                            lines: r.legs.iter().map(|l| format!(
                                                                "[{}] {} {} x{} @ {:.6}",
                                                                l.status, l.side, l.instrument_name, l.filled_amount, l.average_price
                                                            )).collect(),
                                                        });
                                                    let refetch = matches!(&result, Ok(r) if r.ok);
                                                    order_status.set(Some(result));
                                                    submitting.set(false);
                                                    if refetch { positions_refresh.set(positions_refresh() + 1); }
                                                });
                                            }
                                        },
                                        if submitting() { { t(lang, "options.submitting") } } else { { format!("{} ↓", t(lang, "options.submit_condor")) } }
                                    }
                                }
                                p { class: "opt-reason", "{reason}" }
                            }
                        } else {
                            let z = it.zscore;
                            let z_str = match z { Some(z) => format!("{z:+.2}σ"), None => t(lang, "options.warming_up").to_string() };
                            rsx! {
                                p { class: "opt-note",
                                    { format!("{} {} {}", t(lang, "options.no_signal_pre"), z_str, t(lang, "options.no_signal_post")) }
                                }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", {t(lang, "errors.options.load_intent")} " {e}" } },
                    None => rsx! { p { class: "opt-note", { t(lang, "options.evaluating") } } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", { t(lang, "options.intent_browser") } } }
            }
        }
    }
}

/* ------------------------- order ticket panel ------------------------- */

#[component]
fn OrderTicketPanel(
    lang: Language,
    underlying: Signal<String>,
    venue: Signal<String>,
    credential: Signal<Option<String>>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
    ticket_qty: Signal<String>,
    ticket_type: Signal<String>,
    ticket_price: Signal<String>,
    ticket_straddle: Signal<bool>,
    order_status: Signal<Option<Result<DisplayResult, String>>>,
    submitting: Signal<bool>,
    positions_refresh: Signal<u32>,
) -> Element {
    let _ = underlying;
    let is_limit = ticket_type() == "limit";
    let is_straddle = ticket_straddle();
    let busy = submitting();

    let submit = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let instrument = ticket_instrument();
            let side = ticket_side();
            let order_type = ticket_type();
            let qty_raw = ticket_qty();
            let price_raw = ticket_price();
            let straddle = ticket_straddle();
            let mut order_status = order_status;
            let mut submitting = submitting;
            let mut positions_refresh = positions_refresh;

            if instrument.trim().is_empty() {
                order_status.set(Some(Err(t(lang, "errors.options.instrument_required").to_string())));
                return;
            }
            let qty: f64 = match qty_raw.trim().parse() {
                Ok(q) if q > 0.0 => q,
                _ => {
                    order_status.set(Some(Err(t(lang, "errors.options.quantity_positive").to_string())));
                    return;
                }
            };
            let price: Option<f64> = if order_type == "limit" {
                match price_raw.trim().parse::<f64>() {
                    Ok(p) if p > 0.0 => Some(p),
                    _ => {
                        order_status.set(Some(Err(t(lang, "errors.options.limit_price_positive").to_string())));
                        return;
                    }
                }
            } else {
                None
            };

            let venue_s = venue();
            let cred_val = match credential() {
                Some(c) => serde_json::json!(c),
                None => serde_json::Value::Null,
            };
            let mut leg = serde_json::json!({
                "instrument_name": instrument,
                "side": side,
                "quantity": qty,
                "order_type": order_type,
                "venue": venue_s,
                "credential_id": cred_val,
            });
            if let Some(p) = price {
                leg["price"] = serde_json::json!(p);
            }

            submitting.set(true);
            order_status.set(None);

            if straddle {
                // Build the paired leg (same expiry+strike, opposite call/put)
                // and submit both atomically to the multi-leg endpoint.
                let sibling = match straddle_sibling(&instrument) {
                    Some(s) => s,
                    None => {
                        order_status.set(Some(Err(
                            t(lang, "errors.options.straddle_needs_option").to_string(),
                        )));
                        submitting.set(false);
                        return;
                    }
                };
                let mut leg2 = leg.clone();
                leg2["instrument_name"] = serde_json::json!(sibling);
                let body = serde_json::json!({
                    "legs": [leg, leg2],
                    "strategy": "straddle",
                    "venue": venue_s,
                    "credential_id": cred_val,
                });
                spawn(async move {
                    let result = grpc_json::<MultiLegResult>(
                        "POST",
                        "/api/options/order/multi",
                        Some(body.to_string()),
                    )
                    .await
                    .map(|r| DisplayResult {
                        ok: r.success,
                        paper: r.paper,
                        message: r.message,
                        lines: r
                            .legs
                            .iter()
                            .map(|l| {
                                format!(
                                    "[{}] {} {} x{} @ {:.6}",
                                    l.status, l.side, l.instrument_name, l.filled_amount, l.average_price
                                )
                            })
                            .collect(),
                    });
                    let refetch = matches!(&result, Ok(r) if r.ok);
                    order_status.set(Some(result));
                    submitting.set(false);
                    if refetch {
                        positions_refresh.set(positions_refresh() + 1);
                    }
                });
            } else {
                spawn(async move {
                    let result = grpc_json::<OrderResult>(
                        "POST",
                        "/api/options/order",
                        Some(leg.to_string()),
                    )
                    .await
                    .map(|o| DisplayResult {
                        ok: o.success,
                        paper: o.paper,
                        message: o.message,
                        lines: vec![format!(
                            "{} {} {} @ {:.6} — {} (order {})",
                            o.side, o.filled_amount, o.instrument_name, o.average_price, o.order_state, o.order_id
                        )],
                    });
                    let refetch = matches!(&result, Ok(r) if r.ok);
                    order_status.set(Some(result));
                    submitting.set(false);
                    if refetch {
                        positions_refresh.set(positions_refresh() + 1);
                    }
                });
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (lang, &ticket_instrument, &ticket_side, &ticket_qty, &ticket_type, &ticket_price, &ticket_straddle);
        }
    };

    let submit_label = if busy {
        t(lang, "options.placing")
    } else if is_straddle {
        t(lang, "options.place_straddle")
    } else {
        t(lang, "options.place_order")
    };

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.ticket_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.ticket_sub") }
            }
            div { class: "opt-ticket-grid",
                div { class: "opt-field",
                    label { { t(lang, "options.th_instrument") } }
                    input {
                        value: "{ticket_instrument}",
                        placeholder: "BTC-26JUN26-100000-C",
                        oninput: move |e| ticket_instrument.set(e.value()),
                    }
                }
                div { class: "opt-field",
                    label { { t(lang, "options.side") } }
                    select {
                        value: "{ticket_side}",
                        onchange: move |e| ticket_side.set(e.value()),
                        option { value: "buy", { t(lang, "options.buy") } }
                        option { value: "sell", { t(lang, "options.sell") } }
                    }
                }
                div { class: "opt-field",
                    label { { t(lang, "options.contracts_per_leg") } }
                    input {
                        r#type: "number",
                        min: "0",
                        step: "0.1",
                        value: "{ticket_qty}",
                        oninput: move |e| ticket_qty.set(e.value()),
                    }
                }
                div { class: "opt-field",
                    label { { t(lang, "options.type") } }
                    select {
                        value: "{ticket_type}",
                        onchange: move |e| ticket_type.set(e.value()),
                        option { value: "market", { t(lang, "options.market") } }
                        option { value: "limit", { t(lang, "options.limit") } }
                    }
                }
                if is_limit {
                    div { class: "opt-field",
                        label { { t(lang, "options.limit_price") } }
                        input {
                            r#type: "number",
                            min: "0",
                            step: "0.0001",
                            value: "{ticket_price}",
                            oninput: move |e| ticket_price.set(e.value()),
                        }
                    }
                }
            }
            label { style: "display:flex; align-items:center; gap:0.5rem; margin-top:0.85rem; font-size:0.85rem; color:#d6e0ee; cursor:pointer;",
                input {
                    r#type: "checkbox",
                    checked: is_straddle,
                    onchange: move |e| ticket_straddle.set(e.checked()),
                }
                { t(lang, "options.straddle_checkbox") }
            }
            if is_straddle {
                {
                    let sib = straddle_sibling(&ticket_instrument()).unwrap_or_else(|| "—".to_string());
                    rsx! { p { class: "opt-note", { format!("{} {}", t(lang, "options.paired_leg"), sib) } } }
                }
            }
            button {
                class: "opt-submit",
                disabled: busy,
                onclick: submit,
                "{submit_label}"
            }
            {
                match order_status.read().as_ref() {
                    Some(Ok(o)) => {
                        let cls = if !o.ok { "opt-status err" } else if o.paper { "opt-status paper" } else { "opt-status ok" };
                        let lines = o.lines.clone();
                        rsx! {
                            div { class: "{cls}",
                                div { "{o.message}" }
                                for line in lines {
                                    div { style: "font-family: ui-monospace, monospace; font-size:0.82rem; margin-top:0.2rem;", "{line}" }
                                }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { div { class: "opt-status err", {t(lang, "errors.options.order_failed")} " {e}" } },
                    None => rsx! { div {} },
                }
            }
        }
    }
}

/* ------------------------- positions panel ------------------------- */

#[component]
fn PositionsPanel(lang: Language, venue: Signal<String>, positions_refresh: Signal<u32>) -> Element {
    #[cfg(target_arch = "wasm32")]
    let positions = use_resource(move || {
        let _ = positions_refresh(); // refetch when an order completes
        let v = venue();
        async move { fetch_positions(&v).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.positions_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.positions_sub") }
            }
            {
                #[cfg(target_arch = "wasm32")]
                match positions.read().as_ref() {
                    Some(Ok(p)) => {
                        if p.positions.is_empty() {
                            rsx! { p { class: "opt-note", { t(lang, "options.no_positions") } } }
                        } else {
                            let rows = p.positions.clone();
                            let total_realized: f64 = rows.iter().map(|r| r.realized_pnl).sum();
                            let total_unreal: f64 = rows.iter().filter_map(|r| r.unrealized_pnl).sum();
                            rsx! {
                                table { class: "opt-legs-table",
                                    thead { tr {
                                        th { { t(lang, "options.th_instrument") } }
                                        th { { t(lang, "options.th_net") } }
                                        th { { t(lang, "options.th_avg_entry") } }
                                        th { { t(lang, "options.th_mark") } }
                                        th { { t(lang, "options.th_realized") } }
                                        th { { t(lang, "options.th_unrealized") } }
                                    }}
                                    tbody {
                                        for r in rows {
                                            {
                                                let mark = match r.mark_price { Some(m) => format!("{m:.6}"), None => "—".to_string() };
                                                let unreal = match r.unrealized_pnl { Some(u) => format!("{u:+.6}"), None => "—".to_string() };
                                                let net_cls = if r.net_quantity >= 0.0 { "opt-action-buy" } else { "opt-action-sell" };
                                                rsx! {
                                                    tr { key: "{r.instrument_name}",
                                                        td { "{r.instrument_name}" }
                                                        td { span { class: "{net_cls}", "{r.net_quantity:+.2}" } }
                                                        td { "{r.avg_entry_price:.6}" }
                                                        td { "{mark}" }
                                                        td { "{r.realized_pnl:+.6}" }
                                                        td { "{unreal}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                p { class: "opt-note", { format!("{} {} {:+.6} · {} {:+.6}", t(lang, "options.totals"), t(lang, "options.realized_lc"), total_realized, t(lang, "options.unrealized_lc"), total_unreal) } }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", {t(lang, "errors.options.load_positions")} " {e}" } },
                    None => rsx! { p { class: "opt-note", { t(lang, "options.loading_positions") } } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", { t(lang, "options.positions_browser") } } }
            }
        }
    }
}

/* ------------------------- risk & exit panel ------------------------- */

#[component]
fn RiskPanel(
    lang: Language,
    underlying: Signal<String>,
    venue: Signal<String>,
    credential: Signal<Option<String>>,
    positions_refresh: Signal<u32>,
) -> Element {
    let action_status = use_signal(|| Option::<Result<String, String>>::None);
    let acting = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    let risk = use_resource(move || {
        let u = underlying();
        let v = venue();
        let _ = positions_refresh(); // refetch after a hedge/close/order
        async move { fetch_risk(&u, &v).await }
    });

    let busy = acting();

    let do_hedge = move |_: Event<MouseData>| {
        #[cfg(target_arch = "wasm32")]
        {
            let u = underlying();
            let cred_val = match credential() {
                Some(c) => serde_json::json!(c),
                None => serde_json::Value::Null,
            };
            let mut action_status = action_status;
            let mut acting = acting;
            let mut positions_refresh = positions_refresh;
            acting.set(true);
            action_status.set(None);
            let body = serde_json::json!({ "underlying": u, "venue": venue(), "credential_id": cred_val }).to_string();
            spawn(async move {
                let r = grpc_json::<ActionResult>("POST", "/api/options/hedge", Some(body))
                    .await
                    .map(|a| a.message);
                let ok = r.is_ok();
                action_status.set(Some(r));
                acting.set(false);
                if ok {
                    positions_refresh.set(positions_refresh() + 1);
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&underlying, &venue, &credential, &action_status, &acting, &positions_refresh);
        }
    };

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.risk_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.risk_sub") }
            }
            {
                #[cfg(target_arch = "wasm32")]
                match risk.read().as_ref() {
                    Some(Ok(r)) => {
                        let z_str = match r.zscore { Some(z) => format!("{z:+.2}σ"), None => "—".to_string() };
                        let hedge = r.suggested_hedge.clone();
                        let positions = r.positions.clone();
                        let net_delta = r.net_delta;
                        let net_gamma = r.net_gamma;
                        let net_vega = r.net_vega;
                        let net_theta = r.net_theta;
                        rsx! {
                            div { class: "opt-grid",
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.net_delta") } }
                                    p { class: "opt-card-v", "{net_delta:+.4}" }
                                    p { class: "opt-card-foot", { format!("{} · z {}", t(lang, "options.coin_delta"), z_str) } }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.net_gamma") } }
                                    p { class: "opt-card-v", "{net_gamma:+.5}" }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.net_vega") } }
                                    p { class: "opt-card-v", "{net_vega:+.3}" }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", { t(lang, "options.net_theta") } }
                                    p { class: "opt-card-v", "{net_theta:+.3}" }
                                }
                            }
                            {
                                match hedge {
                                    Some(h) => {
                                        let verb = if h.side == "sell" { t(lang, "options.sell") } else { t(lang, "options.buy") };
                                        let hedge_text = format!(
                                            "{} {} {:.4} {} (~${:.0} {})",
                                            t(lang, "options.suggested_hedge"), verb, h.coin, r.underlying, h.usd_rounded, t(lang, "options.on_the_perp")
                                        );
                                        rsx! {
                                            div { style: "display:flex; align-items:center; gap:1rem; flex-wrap:wrap; margin-bottom:0.5rem;",
                                                span { class: "opt-row-v",
                                                    "{hedge_text}"
                                                }
                                                button {
                                                    class: "opt-submit",
                                                    style: "margin-top:0;",
                                                    disabled: busy,
                                                    onclick: do_hedge,
                                                    if busy { { t(lang, "options.hedging") } } else { { t(lang, "options.hedge_delta") } }
                                                }
                                            }
                                        }
                                    }
                                    None => rsx! { p { class: "opt-note", { t(lang, "options.no_hedge_needed") } } },
                                }
                            }
                            if positions.is_empty() {
                                p { class: "opt-note", { format!("{} {}.", t(lang, "options.no_positions_for"), r.underlying) } }
                            } else {
                                table { class: "opt-legs-table",
                                    thead { tr {
                                        th { { t(lang, "options.th_instrument") } }
                                        th { { t(lang, "options.th_net") } }
                                        th { "Δ" }
                                        th { { t(lang, "options.th_days") } }
                                        th { { t(lang, "options.th_action") } }
                                        th { "" }
                                    }}
                                    tbody {
                                        for p in positions {
                                            {
                                                let inst = p.instrument_name.clone();
                                                let inst_close = inst.clone();
                                                let inst_roll = inst.clone();
                                                let is_opt = inst.ends_with("-C") || inst.ends_with("-P");
                                                let pill = match p.exit_action.as_str() {
                                                    "close" => "opt-pill opt-pill-cheap",
                                                    "roll" => "opt-pill opt-pill-rich",
                                                    _ => "opt-pill opt-pill-neutral",
                                                };
                                                let action_up = p.exit_action.to_uppercase();
                                                let reason = p.exit_reason.clone();
                                                let net_cls = if p.net_quantity >= 0.0 { "opt-action-buy" } else { "opt-action-sell" };
                                                let mut action_status = action_status;
                                                let mut acting2 = acting;
                                                let mut positions_refresh2 = positions_refresh;
                                                rsx! {
                                                    tr { key: "{inst}",
                                                        td { title: "{reason}", "{inst}" }
                                                        td { span { class: "{net_cls}", "{p.net_quantity:+.2}" } }
                                                        td { "{p.delta:+.3}" }
                                                        td { "{p.days_to_expiry:.1}" }
                                                        td { span { class: "{pill}", title: "{reason}", "{action_up}" } }
                                                        td {
                                                            button {
                                                                class: "opt-mini-btn",
                                                                disabled: busy,
                                                                onclick: move |_| {
                                                                    #[cfg(target_arch = "wasm32")]
                                                                    {
                                                                        let body = serde_json::json!({ "instrument_name": inst_close.clone(), "venue": venue(), "credential_id": credential() }).to_string();
                                                                        acting2.set(true);
                                                                        action_status.set(None);
                                                                        spawn(async move {
                                                                            let r = grpc_json::<ActionResult>("POST", "/api/options/positions/close", Some(body))
                                                                                .await
                                                                                .map(|a| a.message);
                                                                            let ok = r.is_ok();
                                                                            action_status.set(Some(r));
                                                                            acting2.set(false);
                                                                            if ok {
                                                                                positions_refresh2.set(positions_refresh2() + 1);
                                                                            }
                                                                        });
                                                                    }
                                                                },
                                                                { t(lang, "options.close") }
                                                            }
                                                            if is_opt {
                                                                button {
                                                                    class: "opt-mini-btn",
                                                                    disabled: busy,
                                                                    onclick: move |_| {
                                                                        #[cfg(target_arch = "wasm32")]
                                                                        {
                                                                            let body = serde_json::json!({ "instrument_name": inst_roll.clone(), "venue": venue(), "credential_id": credential() }).to_string();
                                                                            acting2.set(true);
                                                                            action_status.set(None);
                                                                            spawn(async move {
                                                                                let r = grpc_json::<ActionResult>("POST", "/api/options/positions/roll", Some(body))
                                                                                    .await
                                                                                    .map(|a| a.message);
                                                                                let ok = r.is_ok();
                                                                                action_status.set(Some(r));
                                                                                acting2.set(false);
                                                                                if ok {
                                                                                    positions_refresh2.set(positions_refresh2() + 1);
                                                                                }
                                                                            });
                                                                        }
                                                                    },
                                                                    { t(lang, "options.roll") }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", {t(lang, "errors.options.load_risk")} " {e}" } },
                    None => rsx! { p { class: "opt-note", { t(lang, "options.loading_risk") } } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", { t(lang, "options.risk_browser") } } }
            }
            {
                match action_status.read().as_ref() {
                    Some(Ok(m)) => rsx! { div { class: "opt-status ok", "{m}" } },
                    Some(Err(e)) => rsx! { div { class: "opt-status err", {t(lang, "errors.options.action_failed")} " {e}" } },
                    None => rsx! { div {} },
                }
            }
        }
    }
}

/* ------------------------- option chain panel ------------------------- */

#[component]
fn ChainPanel(
    lang: Language,
    underlying: Signal<String>,
    venue: Signal<String>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
    positions_refresh: Signal<u32>,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    let chain = use_resource(move || {
        let u = underlying();
        let v = venue();
        let _ = positions_refresh(); // auto-refresh marks on the live timer
        async move { fetch_chain(&u, &v).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", { t(lang, "options.chain_h") } }
            p { class: "opt-section-sub",
                { t(lang, "options.chain_sub") }
            }
            {
                #[cfg(target_arch = "wasm32")]
                match chain.read().as_ref() {
                    Some(Ok(c)) => {
                        let spot = c.spot;
                        let atm = c.atm_strike;
                        let expiry = fmt_expiry(c.expiration_ms);
                        let legs = c.legs.clone();
                        let leg_count = legs.len();
                        rsx! {
                            p { class: "opt-note", style: "margin-bottom:0.75rem;",
                                { format!("{} ${:.0} · {} {} · {} ${:.0} · {} {}",
                                    t(lang, "options.spot"), spot,
                                    t(lang, "options.expiry"), expiry,
                                    t(lang, "options.atm_strike"), atm,
                                    leg_count, t(lang, "options.contracts_lc")) }
                            }
                            table { class: "opt-legs-table",
                                thead { tr {
                                    th { { t(lang, "options.th_instrument") } }
                                    th { { t(lang, "options.th_type") } }
                                    th { { t(lang, "options.th_strike") } }
                                    th { { t(lang, "options.th_bid") } }
                                    th { { t(lang, "options.th_ask") } }
                                    th { { t(lang, "options.th_mark") } }
                                    th { { t(lang, "options.th_mark_iv") } }
                                    th { "" }
                                }}
                                tbody {
                                    for leg in legs {
                                        {
                                            let is_atm = (leg.strike - atm).abs() < 1e-6;
                                            let inst = leg.instrument_name.clone();
                                            let inst_buy = inst.clone();
                                            let inst_sell = inst.clone();
                                            let iv_str = match leg.mark_iv { Some(iv) => format!("{iv:.1}%"), None => "—".to_string() };
                                            rsx! {
                                                tr { key: "{inst}", class: if is_atm { "atm" } else { "" },
                                                    td { "{inst}" }
                                                    td { "{leg.kind}" }
                                                    td { "{leg.strike:.0}" }
                                                    td { "{opt_num(leg.bid, 4)}" }
                                                    td { "{opt_num(leg.ask, 4)}" }
                                                    td { "{opt_num(leg.mark, 4)}" }
                                                    td { "{iv_str}" }
                                                    td {
                                                        button {
                                                            class: "opt-mini-btn",
                                                            onclick: move |_| {
                                                                ticket_instrument.set(inst_buy.clone());
                                                                ticket_side.set("buy".to_string());
                                                            },
                                                            { t(lang, "options.buy") }
                                                        }
                                                        button {
                                                            class: "opt-mini-btn",
                                                            onclick: move |_| {
                                                                ticket_instrument.set(inst_sell.clone());
                                                                ticket_side.set("sell".to_string());
                                                            },
                                                            { t(lang, "options.sell") }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", {t(lang, "errors.options.load_chain")} " {e}" } },
                    None => rsx! { p { class: "opt-note", { t(lang, "options.loading_chain") } } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", { t(lang, "options.chain_browser") } } }
            }
        }
    }
}
