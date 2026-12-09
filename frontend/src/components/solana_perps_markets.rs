//! Solana Perps market list: the front door to the venue.
//!
//! One row per perpetual market (price, hourly funding, funding annualized,
//! 24h volume, spread) with a "Create bot" action that opens the bot form
//! already set to this venue and market. Above the table: whether a Solana
//! wallet is connected, and a link to the funding screener for the carry trade.
//!
//! "Solana Perps" is the app's name for Pacifica's perpetual markets. The id
//! in data and requests stays `pacifica`.
//!
//! The rows come from the arbitrage service's latest funding cycle, so opening
//! this view costs the venue no extra requests.

use dioxus::prelude::*;
use serde_json::Value;

use crate::i18n::{t, Language};

const MARKETS_PATH: &str = "/api/arbitrage/api/v1/solana-perps/markets";

const TH: &str = "padding:.45rem .6rem; text-align:right; font-weight:650; color:#94a3b8; font-size:.72rem; white-space:nowrap; cursor:pointer; user-select:none; border-bottom:1px solid rgba(148,163,184,.2);";
const TD: &str = "padding:.42rem .6rem; text-align:right; white-space:nowrap; font-variant-numeric:tabular-nums;";
const DASH: &str = "—";

#[derive(Clone, Copy, PartialEq)]
enum SortKey {
    Market,
    Price,
    Funding,
    Volume,
    Spread,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MarketRow {
    pub symbol: String,
    pub price: f64,
    /// Funding per hour, as a fraction.
    pub hourly_rate: f64,
    pub apr_pct: f64,
    pub volume_usd: f64,
    pub spread_bps: Option<f64>,
}

/// Decimals arrive as JSON strings; plain numbers are accepted too.
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

pub fn parse_rows(view: &Value) -> Vec<MarketRow> {
    view["markets"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let symbol = r["symbol"].as_str()?.to_string();
                    let interval = number(&r["interval_hours"]).filter(|h| *h >= 1.0).unwrap_or(1.0);
                    Some(MarketRow {
                        symbol,
                        price: number(&r["price"])?,
                        hourly_rate: number(&r["funding_rate"]).unwrap_or(0.0) / interval,
                        apr_pct: number(&r["apr_pct"]).unwrap_or(0.0),
                        volume_usd: number(&r["volume_24h_usd"]).unwrap_or(0.0),
                        spread_bps: number(&r["spread_bps"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The symbol the bot form takes for a market of this venue.
pub fn bot_symbol(market: &str) -> String {
    format!("{market}-USDC")
}

/// Enough digits to tell two prices apart at any magnitude.
pub fn price_text(v: f64) -> String {
    let decimals = if v >= 1000.0 {
        1
    } else if v >= 10.0 {
        2
    } else if v >= 1.0 {
        3
    } else if v >= 0.01 {
        5
    } else {
        7
    };
    format!("${v:.decimals$}")
}

fn usd_compact(v: f64) -> String {
    if v >= 1e9 {
        format!("${:.1}B", v / 1e9)
    } else if v >= 1e6 {
        format!("${:.1}M", v / 1e6)
    } else if v >= 1e3 {
        format!("${:.0}k", v / 1e3)
    } else {
        format!("${v:.0}")
    }
}

fn signed_color(v: f64) -> &'static str {
    if v > 0.0 {
        "var(--gain-light, #3fcf9b)"
    } else if v < 0.0 {
        "var(--loss-light, #ff8a94)"
    } else {
        "inherit"
    }
}

fn sorted(mut rows: Vec<MarketRow>, key: SortKey, descending: bool) -> Vec<MarketRow> {
    rows.sort_by(|a, b| {
        let order = match key {
            SortKey::Market => a.symbol.to_lowercase().cmp(&b.symbol.to_lowercase()),
            SortKey::Price => a.price.total_cmp(&b.price),
            SortKey::Funding => a.apr_pct.total_cmp(&b.apr_pct),
            SortKey::Volume => a.volume_usd.total_cmp(&b.volume_usd),
            // Markets with no book read sort as the widest.
            SortKey::Spread => a.spread_bps.unwrap_or(f64::MAX).total_cmp(&b.spread_bps.unwrap_or(f64::MAX)),
        };
        if descending {
            order.reverse()
        } else {
            order
        }
    });
    rows
}

#[cfg(target_arch = "wasm32")]
async fn load() -> Result<Value, String> {
    crate::utils::http::rest_json::<Value>("GET", MARKETS_PATH, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn load() -> Result<Value, String> {
    std::future::pending::<()>().await;
    Err(String::new())
}

#[component]
pub fn SolanaPerpsMarkets(
    lang: Language,
    /// Whether the user already has an active Solana Perps connection.
    connected: bool,
    /// "Connect Solana wallet" was clicked.
    on_connect: EventHandler<()>,
    /// "Create bot" was clicked; carries the bot-form symbol for that market.
    on_trade: EventHandler<String>,
    /// Open the funding scanner for these markets.
    on_funding: EventHandler<()>,
) -> Element {
    let mut search = use_signal(String::new);
    let mut sort = use_signal(|| (SortKey::Volume, true));
    let mut markets = use_resource(load);

    let loaded = markets.read().clone();
    let loading = loaded.is_none();
    let (rows, updated, failed) = match &loaded {
        Some(Ok(view)) => {
            // "2026-12-08T15:17:48.658Z" → "15:17".
            let time = view["screened_at"].as_str().and_then(|s| s.get(11..16)).map(str::to_string);
            (parse_rows(view), time, false)
        }
        Some(Err(_)) => (Vec::new(), None, true),
        None => (Vec::new(), None, false),
    };
    let total = rows.len();
    let needle = search.read().trim().to_lowercase();
    let (key, descending) = *sort.read();
    let shown = sorted(
        rows.into_iter().filter(|r| needle.is_empty() || r.symbol.to_lowercase().contains(&needle)).collect(),
        key,
        descending,
    );
    // Opens the dashboard's Arbitrage tab on Scanners → Funding.

    let mut header = move |label: &'static str, column: SortKey, title: &'static str, left: bool| {
        let arrow = match *sort.read() {
            (k, true) if k == column => " ↓",
            (k, false) if k == column => " ↑",
            _ => "",
        };
        let align = if left { "text-align:left;" } else { "" };
        rsx! {
            th {
                style: "{TH} {align}",
                title: if title.is_empty() { String::new() } else { t(lang, title).to_string() },
                onclick: move |_| {
                    let (current, desc) = *sort.peek();
                    // A second click flips the order; a new column starts descending,
                    // except names, which read naturally A to Z.
                    sort.set(if current == column { (column, !desc) } else { (column, column != SortKey::Market) });
                },
                {t(lang, label)}
                "{arrow}"
            }
        }
    };

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "display:flex; flex-wrap:wrap; gap:.8rem 1.4rem; justify-content:space-between; align-items:flex-start;",
                div { style: "min-width: 16rem; flex: 1 1 24rem;",
                    div { style: "color:#f8fafc; font-weight:800; font-size:1.02rem;", {t(lang, "sp.title")} }
                    p { style: "color:rgba(148,163,184,.8); font-size:.84rem; margin:.3rem 0 .25rem; line-height:1.5; max-width:70ch;",
                        {t(lang, "sp.sub")}
                    }
                    p { style: "color:rgba(148,163,184,.6); font-size:.76rem; margin:0; max-width:70ch;",
                        {t(lang, "solana_perps.connect.source")}
                    }
                }
                div { style: "display:flex; flex-direction:column; gap:.5rem; align-items:flex-start;",
                    if connected {
                        span { style: "color:var(--gain-light, #3fcf9b); font-size:.84rem; font-weight:650;",
                            i { class: "fas fa-check-circle", style: "margin-right:.4rem;", "aria-hidden": "true" }
                            {t(lang, "sp.connected")}
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: "btn btn-primary",
                            onclick: move |_| on_connect.call(()),
                            i { class: "fas fa-wallet", style: "margin-right:.45rem;", "aria-hidden": "true" }
                            {t(lang, "sp.connect")}
                        }
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-link",
                        style: "font-size:.8rem; padding:0;",
                        onclick: move |_| on_funding.call(()),
                        {t(lang, "sp.funding_link")}
                        i { class: "fas fa-arrow-right", style: "margin-left:.4rem; font-size:.7rem;", "aria-hidden": "true" }
                    }
                }
            }

            div { style: "display:flex; flex-wrap:wrap; gap:.6rem 1rem; align-items:center; margin-top:1rem;",
                input {
                    class: "dex-form-control",
                    style: "max-width: 16rem;",
                    r#type: "search",
                    placeholder: t(lang, "sp.search"),
                    "aria-label": t(lang, "sp.search"),
                    value: "{search}",
                    oninput: move |evt| search.set(evt.value()),
                }
                span { style: "color:rgba(148,163,184,.7); font-size:.78rem;",
                    if total > 0 {
                        { t(lang, "sp.count").replace("{n}", &total.to_string()) }
                    }
                    if let Some(time) = updated.as_ref() {
                        " · "
                        { t(lang, "sp.updated").replace("{time}", time) }
                    }
                }
                button {
                    r#type: "button",
                    class: "btn btn-outline-custom",
                    style: "margin-left:auto; font-size:.8rem;",
                    disabled: loading,
                    onclick: move |_| markets.restart(),
                    {t(lang, if loading { "sp.loading" } else { "sp.refresh" })}
                }
            }

            if failed {
                p { style: "margin:1rem 0 0; color:#ffb3ba; font-size:.86rem;", role: "alert", {t(lang, "sp.error")} }
            } else if loading {
                p { style: "margin:1rem 0 0; color:rgba(148,163,184,.8); font-size:.86rem;", {t(lang, "sp.loading")} }
            } else if total == 0 {
                p { style: "margin:1rem 0 0; color:rgba(148,163,184,.8); font-size:.86rem;", {t(lang, "sp.empty")} }
            } else {
                div { style: "margin-top:.8rem; overflow-x:auto; border:1px solid rgba(148,163,184,.16); border-radius:10px;",
                    table { style: "width:100%; border-collapse:collapse; font-size:.82rem;",
                        thead {
                            tr {
                                {header("sp.col.market", SortKey::Market, "", true)}
                                {header("sp.col.price", SortKey::Price, "", false)}
                                {header("sp.col.funding", SortKey::Funding, "sp.col.funding_title", false)}
                                {header("sp.col.apr", SortKey::Funding, "sp.col.apr_title", false)}
                                {header("sp.col.volume", SortKey::Volume, "", false)}
                                {header("sp.col.spread", SortKey::Spread, "sp.col.spread_title", false)}
                                th { style: "{TH} cursor:default;", "" }
                            }
                        }
                        tbody {
                            for row in shown.iter() {
                                {
                                    let funding = format!("{:+.4}%", row.hourly_rate * 100.0);
                                    let apr = format!("{:+.1}%", row.apr_pct);
                                    let spread = row.spread_bps.map(|s| format!("{s:.1}")).unwrap_or_else(|| DASH.to_string());
                                    let color = signed_color(row.apr_pct);
                                    let symbol = bot_symbol(&row.symbol);
                                    rsx! {
                                        tr { key: "{row.symbol}", style: "border-top:1px solid rgba(148,163,184,.08);",
                                            td { style: "{TD} text-align:left; font-weight:700; color:#e2e8f0;", "{row.symbol}" }
                                            td { style: TD, { price_text(row.price) } }
                                            td { style: "{TD} color:{color};", "{funding}" }
                                            td { style: "{TD} color:{color};", "{apr}" }
                                            td { style: TD, { usd_compact(row.volume_usd) } }
                                            td { style: TD, "{spread}" }
                                            td { style: TD,
                                                button {
                                                    r#type: "button",
                                                    class: "btn btn-outline-custom",
                                                    style: "font-size:.76rem; padding:.25rem .7rem;",
                                                    onclick: move |_| on_trade.call(symbol.clone()),
                                                    {t(lang, "sp.trade")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if shown.is_empty() {
                    p { style: "margin:.8rem 0 0; color:rgba(148,163,184,.8); font-size:.84rem;", {t(lang, "sp.no_match")} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn view() -> Value {
        json!({ "screened_at": "2026-12-08T15:17:48.658Z", "markets": [
            { "symbol": "SOL", "base": "SOL", "price": "58.85", "funding_rate": "0.0000125", "interval_hours": 1,
              "apr_pct": "11.0", "volume_24h_usd": "9000000", "spread_bps": "1.7", "next_funding_ms": null },
            { "symbol": "NVDA", "base": "NVDA", "price": 141.2, "funding_rate": "-0.00002", "interval_hours": 1,
              "apr_pct": "-17.5", "volume_24h_usd": "1000", "spread_bps": null, "next_funding_ms": null },
            { "symbol": "BROKEN", "price": null }
        ] })
    }

    #[test]
    fn rows_parse_from_decimal_strings_and_numbers_and_skip_unpriced_markets() {
        let rows = parse_rows(&view());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].symbol, "SOL");
        assert_eq!(rows[0].price, 58.85);
        assert_eq!(rows[0].hourly_rate, 0.0000125);
        assert_eq!(rows[0].spread_bps, Some(1.7));
        assert_eq!(rows[1].price, 141.2);
        assert_eq!(rows[1].spread_bps, None);
        assert!(parse_rows(&json!({})).is_empty());
    }

    #[test]
    fn an_eight_hour_rate_is_shown_per_hour() {
        let rows = parse_rows(&json!({ "markets": [
            { "symbol": "X", "price": "1", "funding_rate": "0.0008", "interval_hours": 8 }
        ] }));
        assert!((rows[0].hourly_rate - 0.0001).abs() < 1e-12);
    }

    #[test]
    fn sorting_puts_markets_without_a_book_last_on_spread() {
        let rows = parse_rows(&view());
        let by_spread = sorted(rows.clone(), SortKey::Spread, false);
        assert_eq!(by_spread[0].symbol, "SOL");
        let by_funding = sorted(rows.clone(), SortKey::Funding, false);
        assert_eq!(by_funding[0].symbol, "NVDA");
        let by_name = sorted(rows, SortKey::Market, false);
        assert_eq!(by_name[0].symbol, "NVDA");
    }

    #[test]
    fn prices_keep_enough_digits_and_the_bot_symbol_names_the_quote() {
        assert_eq!(price_text(97123.456), "$97123.5");
        assert_eq!(price_text(58.846), "$58.85");
        assert_eq!(price_text(1.23456), "$1.235");
        assert_eq!(price_text(0.0123456), "$0.01235");
        assert_eq!(price_text(0.00001234), "$0.0000123");
        assert_eq!(bot_symbol("kPEPE"), "kPEPE-USDC");
    }
}
