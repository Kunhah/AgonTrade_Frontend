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

use crate::i18n::Language;
use crate::seo::{apply_seo, dashboard_seo};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

/* ----------------------------- wire types ----------------------------- */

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

/* ------------------------------ fetchers ------------------------------ */

#[cfg(target_arch = "wasm32")]
async fn fetch_vrp(underlying: &str) -> Result<VrpData, String> {
    grpc_json("GET", &format!("/api/options/vrp?underlying={underlying}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_chain(underlying: &str) -> Result<ChainData, String> {
    grpc_json("GET", &format!("/api/options/chain?underlying={underlying}"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_intent(underlying: &str) -> Result<IntentData, String> {
    grpc_json("GET", &format!("/api/options/intent?underlying={underlying}"), None).await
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
    .opt-toggle.active { background: rgba(76,217,180,0.18); border-color: rgba(76,217,180,0.5); color: #4cd9b4; }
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
    .opt-pill-rich { background: rgba(0,200,150,0.15); color: #4cd9b4; }
    .opt-pill-cheap { background: rgba(255,120,80,0.15); color: #ff9a7a; }
    .opt-pill-neutral { background: rgba(255,255,255,0.08); color: #d6e0ee; }
    .opt-legs-table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
    .opt-legs-table th, .opt-legs-table td { text-align: left; padding: 0.5rem 0.5rem; border-bottom: 1px solid rgba(255,255,255,0.05); }
    .opt-legs-table th { color: #93a4b8; font-weight: 500; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; }
    .opt-legs-table td { color: #fff; font-variant-numeric: tabular-nums; }
    .opt-legs-table tr.atm td { background: rgba(76,217,180,0.06); }
    .opt-action-sell { color: #ff9a7a; font-weight: 600; }
    .opt-action-buy { color: #4cd9b4; font-weight: 600; }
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
    .opt-status.ok { color: #4cd9b4; }
    .opt-status.paper { color: #ffc56b; }
    .opt-status.err { color: #ff9a7a; }
"#;

#[component]
pub fn OptionsDashboardPage(lang: Language) -> Element {
    apply_seo(&dashboard_seo(lang));
    let _ = lang;

    let underlying = use_signal(|| "BTC".to_string());

    // Order-ticket state (shared across panels via callbacks).
    let ticket_instrument = use_signal(String::new);
    let ticket_side = use_signal(|| "buy".to_string());
    let ticket_qty = use_signal(|| "1".to_string());
    let ticket_type = use_signal(|| "market".to_string());
    let ticket_price = use_signal(String::new);
    let order_status = use_signal(|| Option::<Result<OrderResult, String>>::None);
    let submitting = use_signal(|| false);

    rsx! {
        style { dangerous_inner_html: "{PAGE_CSS}" }
        div { class: "opt-shell",
            h1 { class: "opt-h", "Options Trading" }
            p { class: "opt-sub",
                "Crypto-options strategy driven by the IV–RV spread (variance risk premium). \
                 Live Deribit market data; orders route to Deribit when credentials are set, \
                 otherwise fill on paper at the live mark."
            }

            UnderlyingToggle { underlying }
            VrpSignalPanel { underlying }
            IntentPanel {
                underlying,
                ticket_instrument,
                ticket_side,
            }
            OrderTicketPanel {
                underlying,
                ticket_instrument,
                ticket_side,
                ticket_qty,
                ticket_type,
                ticket_price,
                order_status,
                submitting,
            }
            ChainPanel {
                underlying,
                ticket_instrument,
                ticket_side,
            }
        }
    }
}

#[component]
fn UnderlyingToggle(underlying: Signal<String>) -> Element {
    let current = underlying();
    rsx! {
        div { class: "opt-toolbar",
            span { class: "opt-card-h", style: "margin:0;", "Underlying" }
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
fn VrpSignalPanel(underlying: Signal<String>) -> Element {
    #[cfg(target_arch = "wasm32")]
    let vrp = use_resource(move || {
        let u = underlying();
        async move { fetch_vrp(&u).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", "Current VRP signal" }
            p { class: "opt-section-sub",
                "ATM 30-day implied vol (Deribit DVOL) vs. 30-day realized vol, z-scored against ~2 months of history."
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
                            "rich" => ("Rich — sell-vol regime", "opt-pill opt-pill-rich"),
                            "cheap" => ("Cheap — buy-vol regime", "opt-pill opt-pill-cheap"),
                            _ => ("Neutral — no signal", "opt-pill opt-pill-neutral"),
                        };
                        let z_str = match z { Some(z) => format!("{z:+.2}σ"), None => "warming up".to_string() };
                        rsx! {
                            div { class: "opt-grid",
                                div { class: "opt-card",
                                    p { class: "opt-card-h", "Implied vol (IV)" }
                                    p { class: "opt-card-v", "{iv_pct:.1}%" }
                                    p { class: "opt-card-foot", "Deribit DVOL" }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", "Realized vol (RV)" }
                                    p { class: "opt-card-v", "{rv_pct:.1}%" }
                                    p { class: "opt-card-foot", "30d close-to-close" }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", "Spread (IV − RV)" }
                                    p { class: "opt-card-v", "{spread_pct:+.1} vol pts" }
                                    p { class: "opt-card-foot", "Variance risk premium" }
                                }
                                div { class: "opt-card",
                                    p { class: "opt-card-h", "Z-score" }
                                    p { class: "opt-card-v", "{z_str}" }
                                    p { class: "opt-card-foot",
                                        span { class: "{verdict_class}", "{verdict_label}" }
                                    }
                                }
                            }
                            p { class: "opt-note", "Built from {v.samples} daily (IV, RV) samples." }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", "Could not load VRP signal: {e}" } },
                    None => rsx! { p { class: "opt-note", "Loading signal…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", "Signal loads in the browser." } }
            }
        }
    }
}

/* ------------------------- latest intent panel ------------------------- */

#[component]
fn IntentPanel(
    underlying: Signal<String>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    let intent = use_resource(move || {
        let u = underlying();
        async move { fetch_intent(&u).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", "Strategy trade intent" }
            p { class: "opt-section-sub",
                "What the VRP straddle strategy would route given the live signal. Click a leg to load it into the ticket."
            }
            {
                #[cfg(target_arch = "wasm32")]
                match intent.read().as_ref() {
                    Some(Ok(it)) => {
                        if it.has_signal {
                            let dir = it.direction.clone().unwrap_or_default();
                            let dir_label = match dir.as_str() {
                                "short_straddle" => "Short straddle (net short vol)",
                                "long_straddle" => "Long straddle (net long vol)",
                                other => other,
                            };
                            let legs = it.legs.clone();
                            let reason = it.reason.clone().unwrap_or_default();
                            rsx! {
                                div { class: "opt-card", style: "margin-bottom:1rem;",
                                    p { class: "opt-card-h", "Direction" }
                                    p { class: "opt-card-v", "{dir_label}" }
                                }
                                table { class: "opt-legs-table",
                                    thead { tr {
                                        th { "Instrument" }
                                        th { "Action" }
                                        th { "Contracts" }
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
                                                                span { class: "opt-action-sell", "Sell" }
                                                            } else {
                                                                span { class: "opt-action-buy", "Buy" }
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
                                                                "Load"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                p { class: "opt-reason", "{reason}" }
                            }
                        } else {
                            let z = it.zscore;
                            let z_str = match z { Some(z) => format!("{z:+.2}σ"), None => "warming up".to_string() };
                            rsx! {
                                p { class: "opt-note",
                                    "No signal right now — z-score {z_str} sits between the entry thresholds (≥ +1.50σ short, ≤ −1.00σ long). The chain below is open for manual trades."
                                }
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { p { class: "opt-err", "Could not load intent: {e}" } },
                    None => rsx! { p { class: "opt-note", "Evaluating strategy…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", "Intent loads in the browser." } }
            }
        }
    }
}

/* ------------------------- order ticket panel ------------------------- */

#[component]
fn OrderTicketPanel(
    underlying: Signal<String>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
    ticket_qty: Signal<String>,
    ticket_type: Signal<String>,
    ticket_price: Signal<String>,
    order_status: Signal<Option<Result<OrderResult, String>>>,
    submitting: Signal<bool>,
) -> Element {
    let _ = underlying;
    let is_limit = ticket_type() == "limit";
    let busy = submitting();

    let submit = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let instrument = ticket_instrument();
            let side = ticket_side();
            let order_type = ticket_type();
            let qty_raw = ticket_qty();
            let price_raw = ticket_price();
            let mut order_status = order_status;
            let mut submitting = submitting;

            if instrument.trim().is_empty() {
                order_status.set(Some(Err("Pick an instrument from the chain first.".to_string())));
                return;
            }
            let qty: f64 = match qty_raw.trim().parse() {
                Ok(q) if q > 0.0 => q,
                _ => {
                    order_status.set(Some(Err("Quantity must be a positive number.".to_string())));
                    return;
                }
            };
            let price: Option<f64> = if order_type == "limit" {
                match price_raw.trim().parse::<f64>() {
                    Ok(p) if p > 0.0 => Some(p),
                    _ => {
                        order_status.set(Some(Err("Limit orders need a positive price.".to_string())));
                        return;
                    }
                }
            } else {
                None
            };

            let mut body = serde_json::json!({
                "instrument_name": instrument,
                "side": side,
                "quantity": qty,
                "order_type": order_type,
            });
            if let Some(p) = price {
                body["price"] = serde_json::json!(p);
            }

            submitting.set(true);
            order_status.set(None);
            spawn(async move {
                let result = grpc_json::<OrderResult>(
                    "POST",
                    "/api/options/order",
                    Some(body.to_string()),
                )
                .await;
                order_status.set(Some(result));
                submitting.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&ticket_instrument, &ticket_side, &ticket_qty, &ticket_type, &ticket_price);
        }
    };

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", "Order ticket" }
            p { class: "opt-section-sub",
                "Route a single option leg to Deribit. Use the chain or intent buttons to fill the instrument."
            }
            div { class: "opt-ticket-grid",
                div { class: "opt-field",
                    label { "Instrument" }
                    input {
                        value: "{ticket_instrument}",
                        placeholder: "BTC-26JUN26-100000-C",
                        oninput: move |e| ticket_instrument.set(e.value()),
                    }
                }
                div { class: "opt-field",
                    label { "Side" }
                    select {
                        value: "{ticket_side}",
                        onchange: move |e| ticket_side.set(e.value()),
                        option { value: "buy", "Buy" }
                        option { value: "sell", "Sell" }
                    }
                }
                div { class: "opt-field",
                    label { "Contracts" }
                    input {
                        r#type: "number",
                        min: "0",
                        step: "0.1",
                        value: "{ticket_qty}",
                        oninput: move |e| ticket_qty.set(e.value()),
                    }
                }
                div { class: "opt-field",
                    label { "Type" }
                    select {
                        value: "{ticket_type}",
                        onchange: move |e| ticket_type.set(e.value()),
                        option { value: "market", "Market" }
                        option { value: "limit", "Limit" }
                    }
                }
                if is_limit {
                    div { class: "opt-field",
                        label { "Limit price" }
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
            button {
                class: "opt-submit",
                disabled: busy,
                onclick: submit,
                if busy { "Placing…" } else { "Place order" }
            }
            {
                match order_status.read().as_ref() {
                    Some(Ok(o)) => {
                        let cls = if o.paper { "opt-status paper" } else { "opt-status ok" };
                        rsx! {
                            div { class: "{cls}",
                                "{o.side} {o.filled_amount} {o.instrument_name} @ {o.average_price} — {o.order_state} (order {o.order_id}). {o.message}"
                            }
                        }
                    }
                    Some(Err(e)) => rsx! { div { class: "opt-status err", "Order failed: {e}" } },
                    None => rsx! { div {} },
                }
            }
        }
    }
}

/* ------------------------- option chain panel ------------------------- */

#[component]
fn ChainPanel(
    underlying: Signal<String>,
    ticket_instrument: Signal<String>,
    ticket_side: Signal<String>,
) -> Element {
    #[cfg(target_arch = "wasm32")]
    let chain = use_resource(move || {
        let u = underlying();
        async move { fetch_chain(&u).await }
    });

    rsx! {
        section { class: "opt-section",
            h2 { class: "opt-section-h", "Option chain" }
            p { class: "opt-section-sub",
                "Nearest expiry to the 30-day target. The ATM strike is highlighted; click Buy/Sell to load a leg into the ticket."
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
                                "Spot ${spot:.0} · Expiry {expiry} · ATM strike ${atm:.0} · {leg_count} contracts"
                            }
                            table { class: "opt-legs-table",
                                thead { tr {
                                    th { "Instrument" }
                                    th { "Type" }
                                    th { "Strike" }
                                    th { "Bid" }
                                    th { "Ask" }
                                    th { "Mark" }
                                    th { "Mark IV" }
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
                                                            "Buy"
                                                        }
                                                        button {
                                                            class: "opt-mini-btn",
                                                            onclick: move |_| {
                                                                ticket_instrument.set(inst_sell.clone());
                                                                ticket_side.set("sell".to_string());
                                                            },
                                                            "Sell"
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
                    Some(Err(e)) => rsx! { p { class: "opt-err", "Could not load chain: {e}" } },
                    None => rsx! { p { class: "opt-note", "Loading chain…" } },
                }
                #[cfg(not(target_arch = "wasm32"))]
                rsx! { p { class: "opt-note", "Chain loads in the browser." } }
            }
        }
    }
}
