//! Pool check on the swap page: before swapping, what the pools for this pair
//! look like and what the trade does to the deepest one.
//!
//! Reads `GET /api/evm/pool-check` (the bot's `api::pool_check`): pools across
//! DEXes from DexScreener, the deepest Uniswap-v3-style pool's liquidity read
//! from the chain, the trade walked tick by tick through it, and plain checks.
//! Uses the quote form's chain, tokens and amount (base units, as the quote).

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::Value;

use crate::i18n::{t, Language};

const PATH: &str = "/api/evm/pool-check";

fn tf(lang: Language, key: &'static str, args: &[(&str, String)]) -> String {
    let mut out = t(lang, key).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn usd(x: f64) -> String {
    if x >= 1e9 {
        format!("${:.1}B", x / 1e9)
    } else if x >= 1e6 {
        format!("${:.1}M", x / 1e6)
    } else if x >= 1e3 {
        format!("${:.0}k", x / 1e3)
    } else {
        format!("${x:.0}")
    }
}

/// A price with digits that suit its size.
fn px(x: f64) -> String {
    if !x.is_finite() || x <= 0.0 {
        "—".into()
    } else if x >= 1000.0 {
        format!("{x:.2}")
    } else if x >= 1.0 {
        format!("{x:.4}")
    } else {
        format!("{:.6}", x)
    }
}

fn amount(x: f64) -> String {
    if x >= 1000.0 { format!("{x:.2}") } else if x >= 1.0 { format!("{x:.4}") } else { format!("{x:.6}") }
}

fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(target_arch = "wasm32")]
async fn fetch(path: &str) -> Result<Value, String> {
    crate::utils::http::rest_json::<Value>("GET", path, None).await.map_err(|e| {
        serde_json::from_str::<Value>(&e)
            .ok()
            .and_then(|v| v.get("error").and_then(Value::as_str).map(String::from))
            .unwrap_or(e)
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch(_path: &str) -> Result<Value, String> {
    Err(String::new())
}

fn check_text(lang: Language, c: &Value, from: &str, to: &str) -> String {
    let p = |k: &str| c.pointer(&format!("/params/{k}")).and_then(Value::as_str).unwrap_or("").to_string();
    let args = [
        ("pct", p("pct")),
        ("dex", p("dex")),
        ("days", p("days")),
        ("x", p("x")),
        ("sells", p("sells")),
        ("buys", p("buys")),
        ("total", p("total").parse::<f64>().map(usd).unwrap_or_default()),
        ("from", from.to_string()),
        ("to", to.to_string()),
    ];
    let key = match s(c, "code").as_str() {
        "no_pools" => "evm.pc.check.no_pools",
        "thin_liquidity" => "evm.pc.check.thin_liquidity",
        "high_impact" => "evm.pc.check.high_impact",
        "depth_exhausted" => "evm.pc.check.depth_exhausted",
        "new_pool" => "evm.pc.check.new_pool",
        "price_spread" => "evm.pc.check.price_spread",
        "volume_spike" => "evm.pc.check.volume_spike",
        "sell_heavy" => "evm.pc.check.sell_heavy",
        "quiet_pool" => "evm.pc.check.quiet_pool",
        _ => return s(c, "code"),
    };
    tf(lang, key, &args)
}

#[component]
pub fn PoolCheckPanel(lang: Language, chain: String, from: String, to: String, amount_raw: String) -> Element {
    let mut result = use_signal(|| None::<Result<Value, String>>);
    let mut busy = use_signal(|| false);
    let ready = !from.trim().is_empty() && !to.trim().is_empty();

    let run = move |_| {
        let path = format!(
            "{PATH}?chain={}&from={}&to={}&amount={}",
            encode(&chain),
            encode(from.trim()),
            encode(to.trim()),
            encode(amount_raw.trim())
        );
        busy.set(true);
        spawn(async move {
            result.set(Some(fetch(&path).await));
            busy.set(false);
        });
    };

    rsx! {
        div { class: "evm-pc",
            div { class: "evm-form",
                button {
                    class: "evm-btn evm-btn-secondary",
                    disabled: busy() || !ready,
                    title: t(lang, "evm.pc.button_tip"),
                    onclick: run,
                    { t(lang, if busy() { "evm.pc.checking" } else { "evm.pc.button" }) }
                }
                span { class: "evm-note", { t(lang, "evm.pc.button_note") } }
            }
            match result() {
                None => rsx! {},
                Some(Err(e)) => {
                    let line = tf(lang, "evm.pc.failed", &[("e", e)]);
                    rsx! { div { class: "evm-error", "{line}" } }
                }
                Some(Ok(v)) => rsx! { PoolCheckResult { lang, v } },
            }
        }
    }
}

#[component]
fn PoolCheckResult(lang: Language, v: Value) -> Element {
    let from = v.get("from").cloned().unwrap_or(Value::Null);
    let to = v.get("to").cloned().unwrap_or(Value::Null);
    let (fs, ts) = (s(&from, "symbol"), s(&to, "symbol"));
    let (fs, ts) = (if fs.is_empty() { "FROM".into() } else { fs }, if ts.is_empty() { "TO".into() } else { ts });
    let checks: Vec<Value> = v.get("checks").and_then(Value::as_array).cloned().unwrap_or_default();
    let pools: Vec<Value> = v.get("pools").and_then(Value::as_array).cloned().unwrap_or_default();
    let depth = v.get("depth").cloned().filter(|d| !d.is_null());
    let depth_note = s(&v, "depth_note");

    rsx! {
        h3 { class: "evm-pc-h", { tf(lang, "evm.pc.title", &[("from", fs.clone()), ("to", ts.clone())]) } }
        if checks.is_empty() {
            div { class: "evm-pc-check ok", { t(lang, "evm.pc.no_flags") } }
        }
        for (i, c) in checks.iter().enumerate() {
            div { key: "{i}", class: "evm-pc-check {s(c, \"level\")}", { check_text(lang, c, &fs, &ts) } }
        }
        if let Some(d) = depth.as_ref() {
            DepthView { lang, d: d.clone(), from_sym: fs.clone(), to_sym: ts.clone() }
        } else if !depth_note.is_empty() {
            p { class: "evm-note", { tf(lang, "evm.pc.no_depth", &[("why", depth_note.clone())]) } }
        }
        if !pools.is_empty() {
            h4 { class: "evm-pc-sub", { tf(lang, "evm.pc.pools_h", &[("n", pools.len().to_string())]) } }
            div { style: "overflow-x: auto;",
                table { class: "evm-table",
                    thead { tr {
                        th { { t(lang, "evm.pc.col.pool") } }
                        th { { t(lang, "evm.pc.col.liquidity") } }
                        th { { t(lang, "evm.pc.col.volume") } }
                        th { title: t(lang, "evm.pc.col.turnover_tip"), { t(lang, "evm.pc.col.turnover") } }
                        th { title: t(lang, "evm.pc.col.fee_apr_tip"), { t(lang, "evm.pc.col.fee_apr") } }
                        th { { tf(lang, "evm.pc.col.price", &[("from", fs.clone()), ("to", ts.clone())]) } }
                        th { title: t(lang, "evm.pc.col.dev_tip"), { t(lang, "evm.pc.col.dev") } }
                        th { { t(lang, "evm.pc.col.trades") } }
                        th { { t(lang, "evm.pc.col.age") } }
                    } }
                    tbody {
                        for p in pools.iter().take(12) {
                            {
                                let fee = f(p, "fee_bps").map(|b| format!(" {:.2}%", b / 100.0)).unwrap_or_default();
                                let label = p.get("label").and_then(Value::as_str).map(|l| format!(" {l}")).unwrap_or_default();
                                let name = format!("{}{label}{fee}", s(p, "dex"));
                                let url = s(p, "url");
                                let dev = f(p, "price_dev_pct");
                                let dev_class = if dev.is_some_and(|d| d.abs() >= 1.0) { "evm-pc-warn" } else { "" };
                                let trades = format!("{} / {}", p.get("buys_24h").and_then(Value::as_u64).unwrap_or(0), p.get("sells_24h").and_then(Value::as_u64).unwrap_or(0));
                                let age = f(p, "age_days").map(|a| if a < 1.0 { format!("{:.0} h", a * 24.0) } else { format!("{a:.0} d") }).unwrap_or_else(|| "—".into());
                                rsx! {
                                    tr { key: "{s(p, \"address\")}",
                                        td {
                                            if url.is_empty() { "{name}" } else { a { href: "{url}", target: "_blank", rel: "noopener noreferrer", style: "color: #33bfff;", "{name}" } }
                                        }
                                        td { { usd(f(p, "liquidity_usd").unwrap_or(0.0)) } }
                                        td { { usd(f(p, "volume_24h").unwrap_or(0.0)) } }
                                        td { { format!("{:.2}×", f(p, "turnover_24h").unwrap_or(0.0)) } }
                                        td { { f(p, "fee_apr_pct").map(|x| format!("{x:.1}%")).unwrap_or_else(|| "—".into()) } }
                                        td { { f(p, "price").map(px).unwrap_or_else(|| "—".into()) } }
                                        td { class: "{dev_class}", { dev.map(|d| format!("{d:+.2}%")).unwrap_or_else(|| "—".into()) } }
                                        td { "{trades}" }
                                        td { "{age}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        p { class: "evm-note", { t(lang, "evm.pc.footer") } }
    }
}

#[component]
fn DepthView(lang: Language, d: Value, from_sym: String, to_sym: String) -> Element {
    let bands: Vec<Value> = d.get("bands").and_then(Value::as_array).cloned().unwrap_or_default();
    let price = f(&d, "price").unwrap_or(0.0);
    let trade = d.get("trade").cloned().filter(|t| !t.is_null());
    let after = trade.as_ref().and_then(|t| f(t, "price_after"));
    let pool_name = format!("{} {:.2}%", s(&d, "dex"), f(&d, "fee_bps").unwrap_or(0.0) / 100.0);
    let (lo, hi) = (
        bands.first().and_then(|b| f(b, "price_lo")).unwrap_or(0.0),
        bands.last().and_then(|b| f(b, "price_hi")).unwrap_or(1.0),
    );
    let max_v = bands.iter().filter_map(|b| f(b, "value_usd")).fold(0.0f64, f64::max).max(1e-9);
    const W: f64 = 600.0;
    const H: f64 = 140.0;
    let n = bands.len().max(1) as f64;
    let bw = W / n;
    // Price -> x on the band axis (bands are equal in log price).
    let x_of = move |p: f64| if p > 0.0 && lo > 0.0 && hi > lo { ((p / lo).ln() / (hi / lo).ln() * W).clamp(0.0, W) } else { 0.0 };
    let summary = trade.as_ref().map(|t| {
        tf(lang, "evm.pc.trade", &[
            ("in", amount(f(t, "amount_in").unwrap_or(0.0))),
            ("from", from_sym.clone()),
            ("usd", f(t, "value_usd").map(usd).unwrap_or_else(|| "—".into())),
            ("pool", pool_name.clone()),
            ("out", amount(f(t, "amount_out").unwrap_or(0.0))),
            ("to", to_sym.clone()),
            ("avg", px(f(t, "avg_price").unwrap_or(0.0))),
            ("impact", format!("{:.3}", f(t, "impact_pct").unwrap_or(0.0))),
            ("fee", format!("{:.2}", f(t, "fee_pct").unwrap_or(0.0))),
            ("after", px(f(t, "price_after").unwrap_or(0.0))),
        ])
    });

    rsx! {
        h4 { class: "evm-pc-sub", { tf(lang, "evm.pc.depth_h", &[("pool", pool_name.clone())]) } }
        if let Some(line) = summary {
            p { class: "evm-pc-trade", "{line}" }
        } else {
            p { class: "evm-note", { t(lang, "evm.pc.no_amount") } }
        }
        svg {
            class: "evm-pc-chart",
            view_box: "0 0 {W} {H + 18.0}",
            preserve_aspect_ratio: "none",
            role: "img",
            "aria-label": tf(lang, "evm.pc.chart_label", &[("pool", pool_name.clone())]),
            for (i, b) in bands.iter().enumerate() {
                {
                    let v = f(b, "value_usd").unwrap_or(0.0);
                    let h = (v / max_v * H).max(if v > 0.0 { 1.0 } else { 0.0 });
                    let tip = format!("{} – {} {}/{}: {}", px(f(b, "price_lo").unwrap_or(0.0)), px(f(b, "price_hi").unwrap_or(0.0)), to_sym, from_sym, usd(v));
                    rsx! {
                        rect { key: "{i}", x: "{i as f64 * bw + 0.5:.1}", y: "{H - h:.1}", width: "{(bw - 1.0).max(0.5):.1}", height: "{h:.1}", fill: "#199e70",
                            title { "{tip}" }
                        }
                    }
                }
            }
            line { x1: "{x_of(price):.1}", x2: "{x_of(price):.1}", y1: "0", y2: "{H}", stroke: "#ffffff", stroke_width: "2" }
            if let Some(a) = after {
                line { x1: "{x_of(a):.1}", x2: "{x_of(a):.1}", y1: "0", y2: "{H}", stroke: "#f7b12a", stroke_width: "2", stroke_dasharray: "4 3" }
            }
            text { x: "0", y: "{H + 14.0}", fill: "#93a4b8", font_size: "11", { px(lo) } }
            text { x: "{W / 2.0}", y: "{H + 14.0}", fill: "#93a4b8", font_size: "11", text_anchor: "middle", { px(price) } }
            text { x: "{W}", y: "{H + 14.0}", fill: "#93a4b8", font_size: "11", text_anchor: "end", { px(hi) } }
        }
        p { class: "evm-note",
            span { style: "color: #fff;", "│ " } { tf(lang, "evm.pc.legend_now", &[("from", from_sym.clone()), ("to", to_sym.clone())]) }
            if after.is_some() { span { style: "color: #f7b12a; margin-left: 0.8rem;", "┆ " } { t(lang, "evm.pc.legend_after") } }
        }
    }
}

pub const POOL_CHECK_CSS: &str = r#"
    .evm-pc { margin-top: 1rem; border-top: 1px solid rgba(255,255,255,0.06); padding-top: 0.6rem; }
    .evm-pc-h { font-size: 1rem; color: #fff; margin: 0.9rem 0 0.5rem; }
    .evm-pc-sub { font-size: 0.85rem; color: #e8edf4; margin: 1rem 0 0.4rem; font-weight: 600; }
    .evm-pc-check { font-size: 0.85rem; padding: 0.4rem 0.6rem; border-radius: 8px; margin: 0.3rem 0; border-left: 3px solid; }
    .evm-pc-check.alert { color: #ffb4b4; background: rgba(255,118,118,0.08); border-color: #ff7676; }
    .evm-pc-check.warn { color: #f7d38a; background: rgba(247,177,42,0.08); border-color: #f7b12a; }
    .evm-pc-check.info { color: #b9c6d6; background: rgba(147,164,184,0.08); border-color: #93a4b8; }
    .evm-pc-check.ok { color: #9fe3c8; background: rgba(25,158,112,0.08); border-color: #199e70; }
    .evm-pc-trade { color: #e8edf4; font-size: 0.88rem; margin: 0.2rem 0 0.5rem; }
    .evm-pc-chart { width: 100%; height: 170px; display: block; }
    .evm-pc-warn { color: #f7b12a !important; }
"#;
