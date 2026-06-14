//! Arbitrage panel.
//!
//! Front door to the `EpochalQuant_Arbitrage` service — a standalone Rust
//! container that runs cross-venue spot arbitrage, maker-rebate arbitrage, and
//! the fused **cash-and-carry** (spot-perp funding) strategy. The browser calls
//! `/api/arbitrage/...` same-origin; the frontend server reverse-proxies those
//! to the container with the caller's EpochalQuant session token (see
//! `backend/src/arbitrage_proxy.rs`). All data here is read live from that
//! service's Axum API (`/api/v1/...`).
//!
//! Branding follows EpochalQuant's accent system (`--accent-green` and friends)
//! so white-label tenants re-skin it for free, while the layout draws on the
//! mint/teal arbitrage design language the feature shipped with.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
use serde_json::Value;

use crate::i18n::Language;
use crate::seo::{apply_seo, dashboard_seo};

const PAGE_CSS: &str = r#"
    .arb-shell {
        max-width: 1240px;
        margin: 0 auto;
        padding: 1.5rem clamp(0.75rem, 2vw, 1.5rem) 4rem;
        color: #e8edf4;
    }
    .arb-hero {
        position: relative;
        border: 1px solid rgba(63, 207, 155, 0.28);
        border-radius: 16px;
        padding: 1.6rem 1.5rem;
        margin-bottom: 1.5rem;
        background:
            radial-gradient(1200px 220px at 0% 0%, var(--accent-green-glow, rgba(63, 207, 155, 0.18)), transparent 60%),
            linear-gradient(180deg, rgba(12, 55, 42, 0.45), rgba(0, 5, 16, 0.25));
        overflow: hidden;
    }
    .arb-eyebrow {
        text-transform: uppercase;
        letter-spacing: 0.18em;
        font-size: 0.72rem;
        font-weight: 700;
        color: var(--accent-green, #3fcf9b);
        margin: 0 0 0.4rem 0;
    }
    .arb-h {
        font-size: clamp(1.6rem, 3.2vw, 2.4rem);
        font-weight: 750;
        margin: 0 0 0.35rem 0;
        line-height: 1.1;
    }
    .arb-sub {
        color: #9fb2c2;
        margin: 0;
        font-size: 0.97rem;
        max-width: 70ch;
    }
    .arb-plan {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.5rem 1.1rem;
        margin-top: 1rem;
        padding-top: 0.9rem;
        border-top: 1px solid rgba(255, 255, 255, 0.08);
        font-size: 0.84rem;
        color: #9fb2c2;
    }
    .arb-plan .tier {
        font-weight: 700;
        color: #04150e;
        background: var(--accent-green, #3fcf9b);
        padding: 0.12rem 0.6rem;
        border-radius: 999px;
        font-size: 0.78rem;
    }
    .arb-plan .meter { color: #c6d2de; }
    .arb-plan .meter b { color: #fff; font-variant-numeric: tabular-nums; }
    .arb-plan .live-on { color: var(--accent-green, #3fcf9b); font-weight: 600; }
    .arb-plan .live-off { color: #f7931a; font-weight: 600; }
    .arb-tabs {
        display: flex;
        flex-wrap: wrap;
        gap: 0.4rem;
        margin: 1.25rem 0 1.25rem;
    }
    .arb-tab {
        appearance: none;
        border: 1px solid rgba(255, 255, 255, 0.08);
        background: rgba(255, 255, 255, 0.03);
        color: #c6d2de;
        padding: 0.5rem 1rem;
        border-radius: 999px;
        font-size: 0.9rem;
        font-weight: 600;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-tab:hover { border-color: rgba(63, 207, 155, 0.4); color: #fff; }
    .arb-tab.active {
        background: var(--accent-green, #3fcf9b);
        border-color: var(--accent-green, #3fcf9b);
        color: #04150e;
    }
    .arb-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
        gap: 0.9rem;
    }
    .arb-card {
        border: 1px solid rgba(255, 255, 255, 0.08);
        border-radius: 14px;
        padding: 1.1rem 1.15rem;
        background: linear-gradient(180deg, rgba(255, 255, 255, 0.035), rgba(255, 255, 255, 0.01));
    }
    .arb-card h3 { margin: 0 0 0.35rem 0; font-size: 1.02rem; }
    .arb-card p { margin: 0; color: #9fb2c2; font-size: 0.88rem; line-height: 1.45; }
    .arb-metric { display: flex; align-items: baseline; gap: 0.5rem; margin-top: 0.6rem; }
    .arb-metric .v { font-size: 1.5rem; font-weight: 720; color: var(--accent-green, #3fcf9b); }
    .arb-metric .l { color: #8295a6; font-size: 0.8rem; }
    .arb-section-h { font-size: 1.1rem; font-weight: 700; margin: 1.4rem 0 0.7rem; }
    .arb-table { width: 100%; border-collapse: collapse; font-size: 0.86rem; }
    .arb-table th {
        text-align: left;
        color: #8295a6;
        font-weight: 600;
        padding: 0.5rem 0.65rem;
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        text-transform: uppercase;
        letter-spacing: 0.04em;
        font-size: 0.72rem;
    }
    .arb-table td {
        padding: 0.55rem 0.65rem;
        border-bottom: 1px solid rgba(255, 255, 255, 0.045);
        font-variant-numeric: tabular-nums;
    }
    .arb-pill {
        display: inline-block;
        padding: 0.12rem 0.55rem;
        border-radius: 999px;
        font-size: 0.74rem;
        font-weight: 600;
        border: 1px solid rgba(63, 207, 155, 0.35);
        color: var(--accent-green, #3fcf9b);
    }
    .arb-pill.warn { border-color: rgba(247, 147, 26, 0.4); color: #f7931a; }
    .arb-empty {
        border: 1px dashed rgba(255, 255, 255, 0.12);
        border-radius: 14px;
        padding: 1.6rem;
        text-align: center;
        color: #8295a6;
        font-size: 0.92rem;
    }
    .arb-chips { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.6rem; }
    .arb-chip {
        font-size: 0.78rem;
        padding: 0.2rem 0.6rem;
        border-radius: 8px;
        background: rgba(63, 207, 155, 0.1);
        border: 1px solid rgba(63, 207, 155, 0.2);
        color: #bfeadb;
    }
    .arb-note {
        margin-top: 1.5rem;
        border-left: 3px solid var(--accent-green, #3fcf9b);
        padding: 0.4rem 0 0.4rem 0.9rem;
        color: #9fb2c2;
        font-size: 0.86rem;
    }
    /* Status-filter chips above the trade table. Reuse the .arb-tab pill look
       at a slightly smaller scale so the active chip matches the page's
       active-pill styling everywhere else. */
    .arb-filters {
        display: flex;
        flex-wrap: wrap;
        gap: 0.4rem;
        margin: 0.2rem 0 0.9rem;
    }
    .arb-filter {
        appearance: none;
        border: 1px solid rgba(255, 255, 255, 0.08);
        background: rgba(255, 255, 255, 0.03);
        color: #c6d2de;
        padding: 0.3rem 0.75rem;
        border-radius: 999px;
        font-size: 0.8rem;
        font-weight: 600;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-filter:hover { border-color: rgba(63, 207, 155, 0.4); color: #fff; }
    .arb-filter.active {
        background: var(--accent-green, #3fcf9b);
        border-color: var(--accent-green, #3fcf9b);
        color: #04150e;
    }
    /* Small stat cards used by the realized-by-cause row under the PnL grid. */
    .arb-stat-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
        gap: 0.65rem;
        margin-top: 0.7rem;
    }
    .arb-stat {
        border: 1px solid rgba(255, 255, 255, 0.08);
        border-radius: 12px;
        padding: 0.7rem 0.8rem;
        background: linear-gradient(180deg, rgba(255, 255, 255, 0.03), rgba(255, 255, 255, 0.008));
    }
    .arb-stat .sl {
        color: #8295a6;
        font-size: 0.72rem;
        text-transform: uppercase;
        letter-spacing: 0.05em;
        margin: 0 0 0.25rem 0;
    }
    .arb-stat .sv { font-size: 1.12rem; font-weight: 700; font-variant-numeric: tabular-nums; }
    .arb-stat .sv.pos { color: var(--accent-green, #3fcf9b); }
    .arb-stat .sv.neg { color: #f76b6b; }
    .arb-stat .sv.flat { color: #c6d2de; }
    .arb-stat .sh { color: #8295a6; font-size: 0.74rem; margin: 0.2rem 0 0 0; }
    .arb-loadmore {
        appearance: none;
        margin-top: 0.9rem;
        border: 1px solid rgba(255, 255, 255, 0.12);
        background: rgba(255, 255, 255, 0.03);
        color: #c6d2de;
        padding: 0.45rem 1.1rem;
        border-radius: 999px;
        font-size: 0.84rem;
        font-weight: 600;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-loadmore:hover:not(:disabled) { border-color: rgba(63, 207, 155, 0.4); color: #fff; }
    .arb-loadmore:disabled { opacity: 0.5; cursor: default; }
    .arb-num { text-align: right; font-variant-numeric: tabular-nums; }
    .arb-num.pos { color: var(--accent-green, #3fcf9b); }
    .arb-num.neg { color: #f76b6b; }
    .arb-num.flat { color: #c6d2de; }
    .arb-table tr.bad td { background: rgba(247, 107, 107, 0.06); }
    .arb-drop {
        margin-left: 0.4rem;
        font-size: 0.66rem;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.04em;
        color: #f76b6b;
        border: 1px solid rgba(247, 107, 107, 0.4);
        border-radius: 999px;
        padding: 0.02rem 0.4rem;
    }
"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArbTab {
    Overview,
    Exchanges,
    Accounts,
    Bots,
    Carry,
    Trades,
}

#[component]
pub fn ArbitragePage(lang: Language) -> Element {
    let seo = dashboard_seo(lang);
    use_effect(move || apply_seo(&seo));

    let mut tab = use_signal(|| ArbTab::Overview);
    let entitlement = use_resource(|| async move { fetch("/api/arbitrage/api/v1/entitlement").await });

    rsx! {
        style { {PAGE_CSS} }
        div { class: "arb-shell",
            header { class: "arb-hero",
                p { class: "arb-eyebrow", "EpochalQuant · Arbitrage Desk" }
                h1 { class: "arb-h", "Cross-venue & cash-and-carry arbitrage" }
                p { class: "arb-sub",
                    "Delta-neutral, market-structure strategies that don't bet on direction: spot price "
                    "dislocations across exchanges, maker-rebate capture, and spot-perp funding carry. "
                    "Bots run in a dedicated EpochalQuant service and default to paper mode until you opt in."
                }
                { render_plan(&entitlement) }
            }

            nav { class: "arb-tabs",
                ArbTabButton { tab, this: ArbTab::Overview, label: "Overview" }
                ArbTabButton { tab, this: ArbTab::Exchanges, label: "Exchanges" }
                ArbTabButton { tab, this: ArbTab::Accounts, label: "Exchange Accounts" }
                ArbTabButton { tab, this: ArbTab::Bots, label: "Arbitrage Bots" }
                ArbTabButton { tab, this: ArbTab::Carry, label: "Cash & Carry" }
                ArbTabButton { tab, this: ArbTab::Trades, label: "Trades" }
            }

            {
                match tab() {
                    ArbTab::Overview => rsx!( OverviewTab {} ),
                    ArbTab::Exchanges => rsx!( ExchangesTab {} ),
                    ArbTab::Accounts => rsx!( AccountsTab {} ),
                    ArbTab::Bots => rsx!( BotsTab {} ),
                    ArbTab::Carry => rsx!( CarryTab {} ),
                    ArbTab::Trades => rsx!( TradesTab {} ),
                }
            }
        }
    }
}

#[component]
fn ArbTabButton(mut tab: Signal<ArbTab>, this: ArbTab, label: String) -> Element {
    let active = tab() == this;
    rsx! {
        button {
            class: if active { "arb-tab active" } else { "arb-tab" },
            onclick: move |_| tab.set(this),
            "{label}"
        }
    }
}

#[component]
fn OverviewTab() -> Element {
    rsx! {
        div { class: "arb-grid",
            div { class: "arb-card",
                h3 { "Cross-venue spot" }
                p { "Buy the cheap book, sell the rich one when the spread clears fees, slippage and latency. Maker-then-hedge mode earns the rebate on stablecoin pairs." }
            }
            div { class: "arb-card",
                h3 { "Cash & carry (funding)" }
                p { "Long spot + short perp of equal notional — delta-neutral. Collect the perpetual funding each interval while it stays positive. Not a latency race; a durable edge for non-colocated players." }
            }
            div { class: "arb-card",
                h3 { "Risk-gated by default" }
                p { "Per-trade and daily-loss caps, leverage ceilings, collateral budget, and a kill switch. Carry opens are refused above 3× leverage or past the notional cap." }
            }
            div { class: "arb-card",
                h3 { "Paper first" }
                p { "Every strategy simulates fills against the live order book until you explicitly enable live execution. Backtest and record modes replay real captured market data." }
            }
        }
        p { class: "arb-note",
            "The cash-and-carry engine here is the fused best-of-both: EpochalQuant's funding-yield portfolio "
            "allocator (top-funder selection + budget split + coin-selection gate) running on top of a full "
            "position lifecycle (net-APR scoring, funding accrual, and exits on funding flip / APR decay / "
            "basis blowout / max hold) with restart-safe persistence."
        }

        // Realized PnL breakdown + projected return + per-pair/-exchange performance.
        PnlBreakdownPanel {}
    }
}

#[component]
fn ExchangesTab() -> Element {
    let exchanges = use_resource(|| async move { fetch("/api/arbitrage/api/v1/exchanges").await });

    rsx! {
        h2 { class: "arb-section-h", "Supported venues" }
        { render_resource(&exchanges, "Loading venues…", |v| {
            let trading = array_at(v, "exchanges");
            rsx! {
                p { class: "arb-sub", "Exchanges the arbitrage service can quote, route and trade on." }
                div { class: "arb-chips",
                    for ex in trading {
                        span { class: "arb-chip", { value_text(&ex) } }
                    }
                }
            }
        }) }
    }
}

#[component]
fn AccountsTab() -> Element {
    let accounts = use_resource(|| async move { fetch("/api/arbitrage/api/v1/accounts").await });

    rsx! {
        h2 { class: "arb-section-h", "Exchange accounts" }
        p { class: "arb-sub", "API credentials are encrypted at rest and only ever decrypted inside the arbitrage service to place orders." }
        { render_resource(&accounts, "Loading accounts…", |v| {
            let rows = top_array(v);
            if rows.is_empty() {
                rsx!( div { class: "arb-empty", "No exchange accounts connected yet. Add API keys to start an arbitrage bot." } )
            } else {
                rsx! {
                    table { class: "arb-table",
                        thead { tr { th { "Label" } th { "Exchange" } th { "Mode" } } }
                        tbody {
                            for a in rows {
                                tr {
                                    td { { str_field(&a, "label") } }
                                    td { { str_field(&a, "exchange_type") } }
                                    td {
                                        if bool_field(&a, "is_testnet") {
                                            span { class: "arb-pill warn", "Testnet" }
                                        } else {
                                            span { class: "arb-pill", "Live keys" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }) }
    }
}

#[component]
fn BotsTab() -> Element {
    let profiles = use_resource(|| async move { fetch("/api/arbitrage/api/v1/profiles").await });

    rsx! {
        h2 { class: "arb-section-h", "Arbitrage bots" }
        p { class: "arb-sub", "Each bot is a profile: a set of symbols, venues, execution style and risk limits." }
        { render_resource(&profiles, "Loading bots…", |v| {
            let rows = top_array(v);
            if rows.is_empty() {
                rsx!( div { class: "arb-empty", "No arbitrage bots yet. Create one once an exchange account is connected." } )
            } else {
                rsx! {
                    div { class: "arb-grid",
                        for p in rows {
                            div { class: "arb-card",
                                h3 { { str_field(&p, "name") } }
                                p { { str_field(&p, "description") } }
                                div { class: "arb-metric",
                                    if bool_field(&p, "is_active") {
                                        span { class: "arb-pill", "Active" }
                                    } else {
                                        span { class: "arb-pill warn", "Paused" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }) }
    }
}

#[component]
fn CarryTab() -> Element {
    let carry = use_resource(|| async move { fetch("/api/arbitrage/api/v1/carry-positions").await });

    rsx! {
        h2 { class: "arb-section-h", "Cash & carry positions" }
        { render_resource(&carry, "Loading carry positions…", |v| {
            let open = num_text(v, "open_count");
            let accrued = str_field(v, "total_accrued_funding_usd");
            let rows = array_at(v, "positions");
            rsx! {
                div { class: "arb-grid",
                    div { class: "arb-card",
                        h3 { "Open positions" }
                        div { class: "arb-metric", span { class: "v", { open } } span { class: "l", "delta-neutral legs" } }
                    }
                    div { class: "arb-card",
                        h3 { "Funding collected" }
                        div { class: "arb-metric", span { class: "v", "$" { accrued } } span { class: "l", "accrued, all positions" } }
                    }
                }
                if rows.is_empty() {
                    div { class: "arb-empty", "No carry positions yet. The manager opens long-spot/short-perp legs when funding clears the net-APR floor." }
                } else {
                    table { class: "arb-table",
                        thead { tr { th { "Symbol" } th { "Spot" } th { "Perp" } th { "Notional" } th { "Funding APR" } th { "Status" } } }
                        tbody {
                            for c in rows {
                                tr {
                                    td { { str_field(&c, "symbol") } }
                                    td { { str_field(&c, "spot_exchange") } }
                                    td { { str_field(&c, "perp_exchange") } }
                                    td { "$" { str_field(&c, "notional_usd") } }
                                    td { { str_field(&c, "entry_funding_apr_pct") } "%" }
                                    td {
                                        span {
                                            class: if str_field(&c, "status") == "open" { "arb-pill" } else { "arb-pill warn" },
                                            { str_field(&c, "status") }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }) }
    }
}

/// The status-filter chips shown above the trade table, in display order.
///
/// `value` is the EXACT lowercase status string the bot persists; it is passed
/// straight through as the `status` query param the backend chain threads to
/// the Rust `/api/v1/trades` `TradeFilter.status` (`AND status = $n`). The
/// "All" chip uses an empty value, which we map to *no* `status` param.
///
/// Buy hedge / Sell hedge are TWO separate chips — the backend filter is a
/// single exact match, so there is no combined "Hedged" chip. No counts on the
/// chips (they'd mislead under cursor pagination).
const TRADE_STATUS_FILTERS: &[(&str, &str)] = &[
    ("", "All"),
    ("success", "Success"),
    ("skipped", "Skipped"),
    ("buy_only_held", "Held"),
    ("buy_only_hedged", "Buy hedge"),
    ("sell_only_hedged", "Sell hedge"),
    ("failed", "Failed"),
];

/// How many trades a page pulls. Matches the source dashboard's page size and
/// is also the "is there more?" probe: a short page means we hit the end.
const TRADES_PAGE_LIMIT: u64 = 50;

#[component]
fn TradesTab() -> Element {
    // Active status filter (the chip's exact lowercase value; "" = All).
    let mut status_filter = use_signal(String::new);
    // Accumulated rows across pages, the cursor for the next page, and the
    // loading / reached-end flags. Mirrors the source `load()` state machine.
    let mut rows = use_signal(Vec::<Value>::new);
    let mut cursor = use_signal(|| None::<i64>);
    let mut loading = use_signal(|| false);
    let mut reached_end = use_signal(|| false);
    // Bumped to force the initial-load effect to re-run when the filter
    // changes; the effect resets the list and fetches page one.
    let reset_token = use_signal(|| 0u32);

    // Reset + load page one whenever the active filter changes. Server-side
    // filtering: the new status value is sent as the `status` query param.
    use_effect(move || {
        let status = status_filter();
        let _ = reset_token(); // subscribe so a manual bump also re-runs
        rows.set(Vec::new());
        cursor.set(None);
        reached_end.set(false);
        loading.set(true);
        spawn(async move {
            let page = fetch_trades(&status, None).await;
            apply_trades_page(page, true, rows, cursor, reached_end);
            loading.set(false);
        });
    });

    let active = status_filter();
    let active_label = TRADE_STATUS_FILTERS
        .iter()
        .find(|(value, _)| *value == active.as_str())
        .map(|(_, label)| *label)
        .unwrap_or("All");
    let current_rows = rows();
    let is_loading = loading();
    let at_end = reached_end();
    let has_more = cursor().is_some() && !at_end;

    rsx! {
        h2 { class: "arb-section-h", "Recent trades" }

        // Status-filter chips — isolate a single execution status server-side.
        div { class: "arb-filters",
            for (value, label) in TRADE_STATUS_FILTERS.iter().copied() {
                button {
                    class: if active == value { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| status_filter.set(value.to_string()),
                    "{label}"
                }
            }
        }

        if current_rows.is_empty() {
            if is_loading {
                div { class: "arb-empty", "Loading trades…" }
            } else if active.is_empty() {
                div { class: "arb-empty", "No trades yet. Bots log every fill and near-miss here once running." }
            } else {
                div { class: "arb-empty", "No {active_label} trades recorded yet." }
            }
        } else {
            table { class: "arb-table",
                thead { tr { th { "Symbol" } th { "Buy venue" } th { "Sell venue" } th { "Edge (bps)" } th { "Status" } } }
                tbody {
                    for row in current_rows.iter().cloned() {
                        tr {
                            td { { str_field(&row, "symbol") } }
                            td { { str_field(&row, "buy_exchange") } }
                            td { { str_field(&row, "sell_exchange") } }
                            td { { str_field(&row, "realized_edge_bps") } }
                            td { { str_field(&row, "status") } }
                        }
                    }
                }
            }

            // "Load more" keeps the active filter (it reuses `status_filter`)
            // and threads the cursor so pagination composes with filtering.
            if has_more {
                button {
                    class: "arb-loadmore",
                    disabled: is_loading,
                    onclick: move |_| {
                        if loading() { return; }
                        let status = status_filter();
                        let before = cursor();
                        loading.set(true);
                        spawn(async move {
                            let page = fetch_trades(&status, before).await;
                            apply_trades_page(page, false, rows, cursor, reached_end);
                            loading.set(false);
                        });
                    },
                    if is_loading { "Loading…" } else { "Load more" }
                }
            } else if !current_rows.is_empty() {
                div { class: "arb-note", "End of history for this filter." }
            }
        }
    }
}

/// How many pages of trades the PnL breakdown walks back (cursor pagination,
/// no `since` on the endpoint). 200/page × 20 pages = up to 4,000 most-recent
/// trades — enough for the realized ledger without an unbounded crawl.
const BREAKDOWN_PAGE_LIMIT: u64 = 200;
const BREAKDOWN_MAX_PAGES: usize = 20;

/// Scope windows shared by every analytics section. Rolling windows off `now`
/// ("Today" = last 24h — avoids per-timezone midnight math). "all" = no cutoff.
const ANALYTICS_SCOPES: &[(&str, &str)] = &[
    ("today", "Today"),
    ("7d", "7d"),
    ("30d", "30d"),
    ("all", "All"),
];

/// Assets treated as ≈ $1 when valuing free balances into deployed capital.
const USD_STABLES: &[&str] = &[
    "USDT", "USDC", "USD", "DAI", "FDUSD", "TUSD", "BUSD", "USDD", "USDP", "PYUSD",
];

/// Overview analytics panel: realized PnL breakdown by cause, a projected-return
/// estimate, and per-pair / per-exchange performance — all computed client-side
/// off ONE fetched trades ledger, filtered by the shared scope toggle.
///
/// Bucketing ORDER MATTERS in the by-cause split: the hedge statuses are tested
/// FIRST, then `from_hold`, then everything else falls through to Arbitrage — so
/// a deferred resell (also `status == "success"`) isn't miscounted.
#[component]
fn PnlBreakdownPanel() -> Element {
    // Shared scope toggle for every section below.
    let mut scope = use_signal(|| "all".to_string());

    // Walk the trades ledger back over a bounded number of pages on mount.
    let ledger = use_resource(|| async move {
        let mut collected: Vec<Value> = Vec::new();
        let mut before: Option<i64> = None;
        let mut reachable = false;
        for _ in 0..BREAKDOWN_MAX_PAGES {
            let mut path = format!("/api/arbitrage/api/v1/trades?limit={BREAKDOWN_PAGE_LIMIT}");
            if let Some(c) = before {
                path.push_str("&before=");
                path.push_str(&c.to_string());
            }
            let Some(page) = fetch(&path).await else { break };
            reachable = true;
            let incoming = array_at(&page, "trades");
            let next = page.get("next_cursor").and_then(|v| v.as_i64());
            let short = incoming.len() < BREAKDOWN_PAGE_LIMIT as usize;
            collected.extend(incoming);
            before = next;
            if next.is_none() || short {
                break;
            }
        }
        if reachable {
            Some(collected)
        } else {
            None
        }
    });

    // Live snapshot — only used for the projection denominator (deployed capital
    // = free balances valued in USD). Absent → projection degrades gracefully.
    let state = use_resource(|| async move { fetch("/api/arbitrage/api/v1/state").await });

    let ledger_read = ledger.read();
    let trades_all = match ledger_read.as_ref() {
        Some(Some(trades)) => trades,
        Some(None) => return rsx!(),
        None => return rsx!( div { class: "arb-empty", "Loading analytics…" } ),
    };

    // Filter the fetched ledger by the active scope window (client-side; the
    // endpoint has no `since`). "all" keeps everything.
    let active = scope();
    let now = now_ms();
    let window = scope_window_ms(&active);
    let trades: Vec<Value> = match window {
        Some(w) => trades_all
            .iter()
            .filter(|t| trade_ts_ms(t).map(|ts| now - ts <= w).unwrap_or(false))
            .cloned()
            .collect(),
        None => trades_all.clone(),
    };
    let scope_label = ANALYTICS_SCOPES
        .iter()
        .find(|(v, _)| *v == active.as_str())
        .map(|(_, l)| *l)
        .unwrap_or("All");

    // One pass over the scoped ledger feeds every section.
    let breakdown = compute_breakdown(&trades);
    let state_read = state.read();
    let capital = state_read
        .as_ref()
        .and_then(|opt| opt.as_ref())
        .and_then(total_capital_usd);
    let estimate = compute_return_estimate(&trades, breakdown.realized, capital, now);
    let pair_perf = compute_pair_perf(&trades);
    let exchange_perf = compute_exchange_perf(&trades);

    rsx! {
        // Shared scope toggle.
        div { class: "arb-filters",
            for (value, label) in ANALYTICS_SCOPES.iter().copied() {
                button {
                    class: if active == value { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| scope.set(value.to_string()),
                    "{label}"
                }
            }
        }

        { render_breakdown_section(&breakdown, &estimate, scope_label, capital) }

        section { class: "arb-perf-section",
            { perf_table(
                "Performance by pair",
                "Realized net P&L grouped by pair, worst-first — net-negative pairs are removal candidates. Return % is each pair's share of whole-book return (same capital denominator), not an isolated per-pair ROI.",
                &pair_perf,
                capital,
                "Pair",
            ) }
        }

        section { class: "arb-perf-section",
            { perf_table(
                "Performance by exchange",
                "Each trade is credited to BOTH the venue it buys on and the venue it sells on (participation), so these nets intentionally don't sum to the realized total.",
                &exchange_perf,
                capital,
                "Exchange",
            ) }
        }
    }
}

/// By-cause subtotals of a scoped realized ledger. The four cause buckets sum
/// back to `realized` exactly (only non-zero-P&L rows are counted).
struct Breakdown {
    realized: f64,
    realized_count: u32,
    arb_usd: f64,
    arb_count: u32,
    hold_usd: f64,
    hold_count: u32,
    buy_hedge_usd: f64,
    buy_hedge_count: u32,
    sell_hedge_usd: f64,
    sell_hedge_count: u32,
}

fn compute_breakdown(trades: &[Value]) -> Breakdown {
    let mut b = Breakdown {
        realized: 0.0,
        realized_count: 0,
        arb_usd: 0.0,
        arb_count: 0,
        hold_usd: 0.0,
        hold_count: 0,
        buy_hedge_usd: 0.0,
        buy_hedge_count: 0,
        sell_hedge_usd: 0.0,
        sell_hedge_count: 0,
    };
    for trade in trades {
        // Only non-zero realized-P&L rows count, so the buckets sum to the
        // realized total exactly (matches the source's win/loss split).
        let Some(pnl) = trade_pnl(trade) else { continue };
        if pnl == 0.0 {
            continue;
        }
        b.realized += pnl;
        b.realized_count += 1;

        // ORDER MATTERS: hedge statuses first, then from-hold, then arbitrage.
        let status = str_field(trade, "status");
        if status == "buy_only_hedged" {
            b.buy_hedge_usd += pnl;
            b.buy_hedge_count += 1;
        } else if status == "sell_only_hedged" {
            b.sell_hedge_usd += pnl;
            b.sell_hedge_count += 1;
        } else if from_hold(trade) {
            b.hold_usd += pnl;
            b.hold_count += 1;
        } else {
            b.arb_usd += pnl;
            b.arb_count += 1;
        }
    }
    b
}

/// Render the PnL-breakdown section (composition + by-cause cards) with the
/// projected-return block appended inside it.
fn render_breakdown_section(
    b: &Breakdown,
    estimate: &Option<ReturnEstimate>,
    scope_label: &str,
    capital: Option<f64>,
) -> Element {
    rsx! {
        h2 { class: "arb-section-h", "PnL breakdown" }
        p { class: "arb-sub",
            "Realized P&L from settled trades, post-fee at actual size — and below it the same "
            "realized total attributed by cause, so you can see what drove it. The four cause "
            "buckets sum back to the realized total."
        }

        div { class: "arb-stat-grid",
            { stat_card("Realized (trades)", b.realized, Some(b.realized_count), "post-fee, actual size") }
        }
        div { class: "arb-stat-grid",
            { stat_card("Arbitrage", b.arb_usd, Some(b.arb_count), "clean two-leg cross-venue") }
            { stat_card("Holding", b.hold_usd, Some(b.hold_count), "resold from a held lot") }
            { stat_card("Buy-only hedge", b.buy_hedge_usd, Some(b.buy_hedge_count), "buy filled, sell missed") }
            { stat_card("Sell-only hedge", b.sell_hedge_usd, Some(b.sell_hedge_count), "sell filled, buy missed") }
        }

        { render_projection(estimate, scope_label, capital) }
    }
}

/// Linear extrapolation of the window's realized net P&L to a daily / monthly /
/// yearly rate off current deployed capital. `None` when capital ≤ 0 or there
/// are no realized trades; the day/month/year cards show "—" under ~1h.
struct ReturnEstimate {
    period_pct: f64,
    daily_pct: Option<f64>,
    monthly_pct: Option<f64>,
    yearly_pct: Option<f64>,
    trades: u32,
    elapsed_days: f64,
}

fn compute_return_estimate(
    trades: &[Value],
    net_usd: f64,
    capital: Option<f64>,
    now: f64,
) -> Option<ReturnEstimate> {
    let capital = capital?;
    if capital <= 0.0 {
        return None;
    }
    // Count realized rows + find the earliest scored trade in the window.
    let mut count = 0u32;
    let mut earliest: Option<f64> = None;
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        count += 1;
        if let Some(ts) = trade_ts_ms(t) {
            earliest = Some(earliest.map_or(ts, |e| e.min(ts)));
        }
    }
    if count == 0 {
        return None;
    }
    let period_pct = net_usd / capital * 100.0;
    // Real accrual span = now − earliest scored trade (captures idle time too).
    let elapsed_days = match earliest {
        Some(e) if now > e => (now - e) / 86_400_000.0,
        _ => 0.0,
    };
    // Under ~1h of history the rate is meaningless — show the period only.
    let (daily, monthly, yearly) = if elapsed_days >= 1.0 / 24.0 {
        let d = period_pct / elapsed_days;
        (Some(d), Some(d * 30.0), Some(d * 365.0))
    } else {
        (None, None, None)
    };
    Some(ReturnEstimate {
        period_pct,
        daily_pct: daily,
        monthly_pct: monthly,
        yearly_pct: yearly,
        trades: count,
        elapsed_days,
    })
}

fn render_projection(
    estimate: &Option<ReturnEstimate>,
    scope_label: &str,
    capital: Option<f64>,
) -> Element {
    match estimate {
        Some(e) => rsx! {
            h3 { class: "arb-section-h", "Projected return (estimate)" }
            p { class: "arb-sub",
                "Linear (not compounded) extrapolation of this window's realized net P&L off current "
                "deployed capital. Based on {e.trades} trades over ≈{format_span(e.elapsed_days)}. "
                "Short windows are noisy and exclude held/unrealized P&L."
            }
            div { class: "arb-stat-grid",
                { pct_card(&format!("Return ({scope_label})"), Some(e.period_pct), "realized ÷ capital") }
                { pct_card("≈ Per day", e.daily_pct, "period ÷ days") }
                { pct_card("≈ Per month (est.)", e.monthly_pct, "× 30 days") }
                { pct_card("≈ Per year (est.)", e.yearly_pct, "× 365 days") }
            }
        },
        None => {
            let reason = match capital {
                None => "live balances are unavailable, so deployed capital can't be measured",
                Some(c) if c <= 0.0 => "deployed capital is zero",
                _ => "there are no realized trades in this window yet",
            };
            rsx! {
                h3 { class: "arb-section-h", "Projected return (estimate)" }
                p { class: "arb-note", "Projection unavailable — {reason}. (Projections also exclude held/unrealized P&L.)" }
            }
        }
    }
}

/// One realized-performance group (a pair or a venue).
struct PerfRow {
    name: String,
    net_usd: f64,
    wins: u32,
    losses: u32,
    count: u32,
}

#[derive(Default)]
struct PerfAccum {
    net: f64,
    wins: u32,
    losses: u32,
    count: u32,
}

impl PerfAccum {
    fn add(&mut self, pnl: f64) {
        self.net += pnl;
        self.count += 1;
        if pnl > 0.0 {
            self.wins += 1;
        } else if pnl < 0.0 {
            self.losses += 1;
        }
    }
}

fn accum_to_rows(map: std::collections::HashMap<String, PerfAccum>) -> Vec<PerfRow> {
    let mut rows: Vec<PerfRow> = map
        .into_iter()
        .map(|(name, a)| PerfRow {
            name,
            net_usd: a.net,
            wins: a.wins,
            losses: a.losses,
            count: a.count,
        })
        .collect();
    // Worst-first so removal candidates surface at the top.
    rows.sort_by(|a, b| {
        a.net_usd
            .partial_cmp(&b.net_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows
}

/// Group the realized ledger by `symbol` — one bucket per pair so the nets
/// reconcile with the realized total.
fn compute_pair_perf(trades: &[Value]) -> Vec<PerfRow> {
    let mut map: std::collections::HashMap<String, PerfAccum> = std::collections::HashMap::new();
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        let symbol = str_field(t, "symbol");
        if symbol.is_empty() {
            continue;
        }
        map.entry(symbol).or_default().add(pnl);
    }
    accum_to_rows(map)
}

/// Group the realized ledger by venue, crediting each trade to BOTH its buy and
/// sell venue (participation attribution). A same-venue guard avoids counting
/// one exchange twice on a single trade — so the nets don't sum to the total.
fn compute_exchange_perf(trades: &[Value]) -> Vec<PerfRow> {
    let mut map: std::collections::HashMap<String, PerfAccum> = std::collections::HashMap::new();
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        let buy = str_field(t, "buy_exchange");
        let sell = str_field(t, "sell_exchange");
        if !buy.is_empty() {
            map.entry(buy.clone()).or_default().add(pnl);
        }
        if !sell.is_empty() && sell != buy {
            map.entry(sell).or_default().add(pnl);
        }
    }
    accum_to_rows(map)
}

/// Render a performance table (pair or exchange). Net-negative rows are tinted
/// and tagged "drop?". `Return %` (when capital is known) is the group's share
/// of whole-book return.
fn perf_table(
    title: &str,
    caption: &str,
    rows: &[PerfRow],
    capital: Option<f64>,
    name_header: &str,
) -> Element {
    if rows.is_empty() {
        return rsx! {
            h3 { class: "arb-section-h", "{title}" }
            div { class: "arb-empty", "No realized trades in this window yet." }
        };
    }
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", "{caption}" }
        table { class: "arb-table",
            thead { tr {
                th { "{name_header}" }
                th { class: "arb-num", "Net" }
                th { class: "arb-num", "Win rate" }
                th { class: "arb-num", "Return %" }
                th { class: "arb-num", "Trades" }
            } }
            tbody {
                for r in rows.iter() {
                    { perf_row(r, capital) }
                }
            }
        }
    }
}

fn perf_row(r: &PerfRow, capital: Option<f64>) -> Element {
    let bad = r.net_usd < 0.0;
    let tone = if r.net_usd > 0.0 {
        "pos"
    } else if r.net_usd < 0.0 {
        "neg"
    } else {
        "flat"
    };
    let win_rate = if r.count > 0 {
        r.wins as f64 / r.count as f64 * 100.0
    } else {
        0.0
    };
    let return_pct = capital
        .filter(|c| *c > 0.0)
        .map(|c| format_signed_pct(r.net_usd / c * 100.0))
        .unwrap_or_else(|| "—".to_string());
    rsx! {
        tr { class: if bad { "bad" } else { "" },
            td {
                "{r.name}"
                if bad { span { class: "arb-drop", "drop?" } }
            }
            td { class: "arb-num {tone}", { format_signed_usd(r.net_usd) } }
            td { class: "arb-num", { format!("{win_rate:.0}% ({}/{})", r.wins, r.count) } }
            td { class: "arb-num", "{return_pct}" }
            td { class: "arb-num", "{r.count}" }
        }
    }
}

/// A percent stat card (sibling of `stat_card`). `None` → "—".
fn pct_card(label: &str, value: Option<f64>, hint: &str) -> Element {
    let (tone, text) = match value {
        Some(v) if v > 0.0 => ("sv pos", format_signed_pct(v)),
        Some(v) if v < 0.0 => ("sv neg", format_signed_pct(v)),
        Some(_) => ("sv flat", "+0.00%".to_string()),
        None => ("sv flat", "—".to_string()),
    };
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "{tone}", "{text}" }
            p { class: "sh", "{hint}" }
        }
    }
}

fn format_signed_usd(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "−" };
    format!("{sign}${:.2}", v.abs())
}

fn format_signed_pct(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "−" };
    format!("{sign}{:.2}%", v.abs())
}

/// "≈X days" / "≈Xh" basis label for the projection.
fn format_span(days: f64) -> String {
    if days < 1.0 {
        format!("{:.1}h", days * 24.0)
    } else {
        format!("{days:.1} days")
    }
}

/// Scope window length in ms, or `None` for "all" (no cutoff).
fn scope_window_ms(scope: &str) -> Option<f64> {
    match scope {
        "today" => Some(86_400_000.0),
        "7d" => Some(7.0 * 86_400_000.0),
        "30d" => Some(30.0 * 86_400_000.0),
        _ => None,
    }
}

fn is_usd_stable(asset: &str) -> bool {
    USD_STABLES.iter().any(|s| s.eq_ignore_ascii_case(asset))
}

/// Current wall-clock in ms since epoch. Browser-only; on native/SSR the panel
/// never renders real data (fetch parks), so 0.0 is fine there.
#[cfg(target_arch = "wasm32")]
fn now_ms() -> f64 {
    js_sys::Date::now()
}
#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    0.0
}

/// Parse an RFC3339 timestamp string to ms since epoch via the browser's
/// `Date.parse`. `None` on a non-wasm build or an unparseable string.
#[cfg(target_arch = "wasm32")]
fn parse_iso_ms(s: &str) -> Option<f64> {
    let v = js_sys::Date::parse(s);
    if v.is_nan() {
        None
    } else {
        Some(v)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn parse_iso_ms(_s: &str) -> Option<f64> {
    None
}

/// A trade's timestamp (ms since epoch), preferring `detected_at` and falling
/// back to `recorded_at`.
fn trade_ts_ms(row: &Value) -> Option<f64> {
    row.get("detected_at")
        .and_then(|v| v.as_str())
        .and_then(parse_iso_ms)
        .or_else(|| {
            row.get("recorded_at")
                .and_then(|v| v.as_str())
                .and_then(parse_iso_ms)
        })
}

/// Deployed capital = sum of free balances across the bot's exchanges, valued
/// in USD: stablecoins at $1, everything else via a USD-quoted snapshot quote.
/// Assets with no USD price are skipped (best-effort). `None` if nothing could
/// be valued. NOTE: there is no stored "deployed capital" field — this live
/// free-balance total drifts as balances move and counts idle funds; swap in a
/// configured figure here if one is ever added.
fn total_capital_usd(state: &Value) -> Option<f64> {
    let exchanges = state.get("exchanges")?.as_array()?;
    // BASE → USD price from any USD-quoted quote (first wins).
    let mut price: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    if let Some(quotes) = state.get("quotes").and_then(|q| q.as_array()) {
        for q in quotes {
            let sym = str_field(q, "symbol");
            let Some((base, quote)) = sym.split_once('/') else { continue };
            if !is_usd_stable(quote) {
                continue;
            }
            if let Some(bid) = num_opt(q, "best_bid") {
                if bid > 0.0 {
                    price.entry(base.to_uppercase()).or_insert(bid);
                }
            }
        }
    }
    let mut total = 0.0_f64;
    let mut valued_any = false;
    for ex in exchanges {
        let Some(balances) = ex.get("balances").and_then(|b| b.as_array()) else { continue };
        for bal in balances {
            let asset = str_field(bal, "asset");
            let free = match num_opt(bal, "free") {
                Some(f) if f > 0.0 => f,
                _ => continue,
            };
            if is_usd_stable(&asset) {
                total += free;
                valued_any = true;
            } else if let Some(p) = price.get(&asset.to_uppercase()) {
                total += free * p;
                valued_any = true;
            }
        }
    }
    if valued_any && total > 0.0 {
        Some(total)
    } else {
        None
    }
}

/// One small stat card: a label, a signed USD value (tinted by sign), an
/// optional count, and a one-line hint.
fn stat_card(label: &str, usd: f64, count: Option<u32>, hint: &str) -> Element {
    let tone = if usd > 0.0 {
        "sv pos"
    } else if usd < 0.0 {
        "sv neg"
    } else {
        "sv flat"
    };
    let sign = if usd >= 0.0 { "+" } else { "−" };
    let value = format!("{sign}${:.2}", usd.abs());
    let hint_text = match count {
        Some(n) => format!("{n} trade{} · {hint}", if n == 1 { "" } else { "s" }),
        None => hint.to_string(),
    };
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "{tone}", "{value}" }
            p { class: "sh", "{hint_text}" }
        }
    }
}

/// Fetch one page of trades, threading the active `status` filter and an
/// optional `before` cursor as query params. An empty `status` sends no
/// `status` param (the "All" chip). Returns the decoded page JSON, or `None`
/// if the service was unreachable.
async fn fetch_trades(status: &str, before: Option<i64>) -> Option<Value> {
    let mut path = format!("/api/arbitrage/api/v1/trades?limit={TRADES_PAGE_LIMIT}");
    if !status.is_empty() {
        path.push_str("&status=");
        path.push_str(status);
    }
    if let Some(c) = before {
        path.push_str("&before=");
        path.push_str(&c.to_string());
    }
    fetch(&path).await
}

/// Merge a fetched trades page into the accumulating row list. `reset` replaces
/// the list (filter change / first page); otherwise it appends (Load more).
/// A page shorter than the limit, a null cursor, or an unreachable service all
/// flag the end of history so the "Load more" button hides.
fn apply_trades_page(
    page: Option<Value>,
    reset: bool,
    mut rows: Signal<Vec<Value>>,
    mut cursor: Signal<Option<i64>>,
    mut reached_end: Signal<bool>,
) {
    let Some(page) = page else {
        // Service unreachable — keep whatever we have and stop paginating.
        reached_end.set(true);
        return;
    };
    let incoming = array_at(&page, "trades");
    let next = page.get("next_cursor").and_then(|v| v.as_i64());
    let short_page = incoming.len() < TRADES_PAGE_LIMIT as usize;
    if reset {
        rows.set(incoming);
    } else {
        let mut current = rows();
        current.extend(incoming);
        rows.set(current);
    }
    cursor.set(next);
    if next.is_none() || short_page {
        reached_end.set(true);
    }
}

// --- Fetch + render glue. The REST client only runs in the browser; on
// native/SSR builds `fetch` parks forever so the resource stays in its loading
// state and the WASM hydrate is what actually pulls + renders the data.

#[cfg(target_arch = "wasm32")]
async fn fetch(path: &str) -> Option<Value> {
    rest_json::<Value>("GET", path, None).await.ok()
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch(_path: &str) -> Option<Value> {
    std::future::pending::<()>().await;
    None
}

/// Render a `use_resource` of fetched JSON: a placeholder while loading, an
/// error note if the service was unreachable, else the caller's view of the
/// decoded value.
fn render_resource(
    res: &Resource<Option<Value>>,
    loading: &str,
    view: impl FnOnce(&Value) -> Element,
) -> Element {
    match res.read().as_ref() {
        Some(Some(v)) => view(v),
        Some(None) => rsx!( div { class: "arb-empty", "Could not reach the arbitrage service. Make sure you're signed in." } ),
        None => rsx!( div { class: "arb-empty", "{loading}" } ),
    }
}

/// Plan + usage strip in the hero, from `GET /entitlement`. Renders nothing
/// until the entitlement resolves (avoids a flash of wrong limits).
fn render_plan(res: &Resource<Option<Value>>) -> Element {
    let Some(Some(v)) = res.read().as_ref().cloned() else {
        return rsx!();
    };
    let tier = str_field(&v, "tier");
    let limits = v.get("limits").cloned().unwrap_or(Value::Null);
    let usage = v.get("usage").cloned().unwrap_or(Value::Null);
    let allow_live = bool_field(&limits, "allow_live");

    let bots = format!(
        "{}/{}",
        num_text(&usage, "profiles"),
        num_text(&limits, "max_profiles")
    );
    let active = format!(
        "{}/{}",
        num_text(&usage, "active_profiles"),
        num_text(&limits, "max_active_profiles")
    );
    let accounts = format!(
        "{}/{}",
        num_text(&usage, "exchange_accounts"),
        num_text(&limits, "max_exchange_accounts")
    );
    let notional = str_field(&limits, "max_trade_notional_usd");

    rsx! {
        div { class: "arb-plan",
            span { class: "tier", { tier } " plan" }
            span { class: "meter", "Bots " b { { bots } } }
            span { class: "meter", "Active " b { { active } } }
            span { class: "meter", "Accounts " b { { accounts } } }
            span { class: "meter", "Max notional " b { "$" { notional } } }
            if allow_live {
                span { class: "live-on", "Live trading available" }
            } else {
                span { class: "live-off", "Paper only — upgrade to trade live" }
            }
        }
    }
}

// --- Per-trade P&L + attribution. Mirrors `describeTrade` in the source
// `format.ts`: realized P&L is computed from the actual fills minus each leg's
// fee (charged once), and a trade is flagged `from_hold` when it's a deferred
// resell of a previously-held lot.

/// Marker the bot stamps on `failure_reason` for a row that represents the
/// deferred-resell loop closing a previously-held lot. Must stay in sync with
/// the string written in the bot's execution path (`run_resell_loop`); the
/// source `format.ts` keys its `fromHold` flag on the same literal.
const DEFERRED_RESELL_MARKER: &str = "Deferred resell of held position";

/// Parse a JSON field that may be a number or a decimal string into `f64`.
fn num_opt(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if !s.is_empty() => s.parse::<f64>().ok(),
        _ => None,
    }
}

/// Same as `num_opt`, but for a field nested inside the `metadata` blob.
fn meta_num(v: &Value, key: &str) -> Option<f64> {
    v.get("metadata").and_then(|m| num_opt(m, key))
}

/// `true` when the row is a `success` that came from the deferred-resell loop
/// closing a previously-held lot (detected via the `failure_reason` marker),
/// rather than a clean cross-venue arbitrage.
fn from_hold(row: &Value) -> bool {
    str_field(row, "status") == "success"
        && row
            .get("failure_reason")
            .and_then(|v| v.as_str())
            .map(|r| r.contains(DEFERRED_RESELL_MARKER))
            .unwrap_or(false)
}

/// Realized P&L in the pair's quote currency, from the actual executed
/// quantity, both fill prices, and each leg's fee (charged once). `None` when
/// a trade didn't realize a P&L (failed/skipped/still-holding) or its fees are
/// unknown — matching the source so the subtotals reconcile with the History
/// tab's figures.
fn trade_pnl(row: &Value) -> Option<f64> {
    let qty = num_opt(row, "quantity")?;
    let buy_exec = num_opt(row, "buy_executed_price")?;
    let sell_exec = num_opt(row, "sell_executed_price")?;
    let buy_fee_bps = meta_num(row, "buy_fee_bps")?;
    let sell_fee_bps = meta_num(row, "sell_fee_bps")?;
    let pnl =
        qty * (sell_exec * (1.0 - sell_fee_bps / 10_000.0) - buy_exec * (1.0 + buy_fee_bps / 10_000.0));
    if pnl.is_finite() {
        Some(pnl)
    } else {
        None
    }
}

// --- Defensive JSON helpers. The API shapes are stable, but a missing field
// should never blank the whole panel.

fn top_array(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn array_at(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::from("—"),
    }
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).map(value_text).unwrap_or_else(|| "—".into())
}

fn num_text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "0".into())
}

fn bool_field(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
