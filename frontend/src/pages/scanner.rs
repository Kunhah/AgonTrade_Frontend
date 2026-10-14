//! Market scanner (screener) page.
//!
//! A thin UI over `POST /api/scanner/scan`. The user picks a metric, an
//! operator and a value; we run it across the tier-budgeted universe and show
//! the ranked matches. The honest disclaimer the backend returns is displayed
//! verbatim — a scan is a shortlist, not a signal.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

use crate::app::Route;
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

/// One metric the user can screen on. `params` names the numeric fields the
/// metric needs, so the form can render the right inputs without hardcoding.
#[derive(Clone, Copy)]
struct MetricDef {
    id: &'static str,
    label: &'static str,
    /// (period) or (fast, slow, signal). Empty for `price`.
    params: &'static [&'static str],
    hint: &'static str,
}

const METRICS: &[MetricDef] = &[
    MetricDef {
        id: "rsi",
        label: "RSI",
        params: &["period"],
        hint: "Momentum, 0–100. <30 oversold, >70 overbought.",
    },
    MetricDef {
        id: "change_pct",
        label: "% change",
        params: &["period"],
        hint: "Percent move over N bars.",
    },
    MetricDef {
        id: "volume_ratio",
        label: "Volume spike",
        params: &["period"],
        hint: "Latest volume ÷ N-bar average. >1 is above average.",
    },
    MetricDef {
        id: "atr_pct",
        label: "Volatility (ATR %)",
        params: &["period"],
        hint: "Average range as a % of price.",
    },
    MetricDef {
        id: "adx",
        label: "Trend strength (ADX)",
        params: &["period"],
        hint: "How strong the trend is (not its direction).",
    },
    MetricDef {
        id: "sma_distance_pct",
        label: "Distance from SMA %",
        params: &["period"],
        hint: "How far price is above/below its average.",
    },
    MetricDef {
        id: "ema_distance_pct",
        label: "Distance from EMA %",
        params: &["period"],
        hint: "How far price is above/below its average.",
    },
    MetricDef {
        id: "bollinger_position",
        label: "Bollinger position",
        params: &["period"],
        hint: "0 = lower band, 100 = upper band.",
    },
    MetricDef {
        id: "range_position_pct",
        label: "Range position",
        params: &["period"],
        hint: "0 = N-bar low, 100 = N-bar high.",
    },
    MetricDef {
        id: "price",
        label: "Price",
        params: &[],
        hint: "Latest close price.",
    },
];

const OPS: &[(&str, &str)] = &[
    ("lt", "is below"),
    ("lte", "is at or below"),
    ("gt", "is above"),
    ("gte", "is at or above"),
    ("between", "is between"),
];

#[derive(Debug, Clone, Default, Deserialize)]
struct ScanResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    timeframe: String,
    #[serde(default)]
    sort_by: String,
    #[serde(default)]
    universe_scanned: usize,
    #[serde(default)]
    symbols_with_data: usize,
    #[serde(default)]
    matches: usize,
    #[serde(default)]
    results: Vec<ScanRow>,
    #[serde(default)]
    skipped_symbols: Vec<String>,
    #[serde(default)]
    disclaimer: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
struct ScanRow {
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    metrics: BTreeMap<String, f64>,
    #[serde(default)]
    bars_used: usize,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct SetupScanResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    timeframe: String,
    #[serde(default)]
    universe_scanned: usize,
    #[serde(default)]
    symbols_with_data: usize,
    #[serde(default)]
    matches: usize,
    #[serde(default)]
    results: Vec<SetupScanRow>,
    #[serde(default)]
    disclaimer: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct SetupScanRow {
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    bars_used: usize,
    #[serde(default)]
    setup: SetupDetection,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct SetupDetection {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    direction: String,
    #[serde(default)]
    score: f64,
    #[serde(default)]
    trigger_price: f64,
    #[serde(default)]
    invalidation_price: f64,
    #[serde(default)]
    compression_ratio: f64,
    #[serde(default)]
    breakout_pct: f64,
    #[serde(default)]
    volume_ratio: f64,
    #[serde(default)]
    explanation: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct UniverseResponse {
    #[serde(default)]
    tier_universe_limit: usize,
    #[serde(default)]
    total_universe: usize,
}

#[component]
pub fn ScannerPage(lang: Language) -> Element {
    let mut metric_id = use_signal(|| "rsi".to_string());
    let mut period = use_signal(|| "14".to_string());
    let mut fast = use_signal(|| "12".to_string());
    let mut slow = use_signal(|| "26".to_string());
    let mut signal_p = use_signal(|| "9".to_string());
    let mut op = use_signal(|| "lt".to_string());
    let mut value = use_signal(|| "30".to_string());
    let mut value2 = use_signal(|| "70".to_string());
    let mut timeframe = use_signal(|| "1h".to_string());

    let mut result = use_signal(ScanResponse::default);
    let mut status = use_signal(String::new);
    let mut running = use_signal(|| false);
    let mut setup_result = use_signal(SetupScanResponse::default);
    let mut setup_status = use_signal(String::new);
    let mut setup_running = use_signal(|| false);
    let universe = use_signal(UniverseResponse::default);

    // Load the tier universe budget once, so the header can say "scanning N of M
    // markets" — this is where the tier shows up for the user.
    {
        #[cfg(target_arch = "wasm32")]
        {
            let mut universe = universe;
            use_effect(move || {
                spawn(async move {
                    if let Ok(resp) =
                        rest_json::<UniverseResponse>("GET", "/api/scanner/universe", None).await
                    {
                        universe.set(resp);
                    }
                });
            });
        }
    }

    let current_metric = METRICS
        .iter()
        .find(|m| m.id == *metric_id.read())
        .copied()
        .unwrap_or(METRICS[0]);
    let is_macd = current_metric.id == "macd_histogram_pct";
    let needs_period = current_metric.params.contains(&"period");
    let is_between = *op.read() == "between";

    let run_scan = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let metric = current_metric;
            let op_val = op.read().clone();
            let tf = timeframe.read().trim().to_string();

            // Build the metric object from whichever params this metric uses.
            let mut metric_obj = json!({ "metric": metric.id });
            if needs_period {
                let p: usize = period.read().trim().parse().unwrap_or(14);
                metric_obj["period"] = json!(p);
            }
            if is_macd {
                metric_obj["fast"] = json!(fast.read().trim().parse::<usize>().unwrap_or(12));
                metric_obj["slow"] = json!(slow.read().trim().parse::<usize>().unwrap_or(26));
                metric_obj["signal"] = json!(signal_p.read().trim().parse::<usize>().unwrap_or(9));
            }

            let v: f64 = value.read().trim().parse().unwrap_or(0.0);
            let mut filter = metric_obj.clone();
            filter["op"] = json!(op_val);
            filter["value"] = json!(v);
            if is_between {
                filter["value2"] = json!(value2.read().trim().parse::<f64>().unwrap_or(v));
            }

            let body = json!({
                "filters": [filter],
                "timeframe": tf,
                "sort_by": metric_key(&metric, &period.read(), &fast.read(), &slow.read(), &signal_p.read()),
                "descending": op_val == "gt" || op_val == "gte",
                "limit": 50,
            })
            .to_string();

            running.set(true);
            status.set("Scanning the market…".to_string());
            spawn(async move {
                match rest_json::<ScanResponse>("POST", "/api/scanner/scan", Some(body)).await {
                    Ok(resp) => {
                        status.set(String::new());
                        result.set(resp);
                    }
                    Err(e) => status.set(e),
                }
                running.set(false);
            });
        }
    };

    let run_setup_scan = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let tf = timeframe.read().trim().to_string();
            setup_running.set(true);
            setup_status.set("Scanning for confirmed setups…".to_string());
            spawn(async move {
                let body = json!({ "timeframe": tf, "limit": 50 }).to_string();
                match rest_json::<SetupScanResponse>("POST", "/api/setup-scanner/scan", Some(body))
                    .await
                {
                    Ok(response) => {
                        setup_status.set(String::new());
                        setup_result.set(response);
                    }
                    Err(error) => setup_status.set(error),
                }
                setup_running.set(false);
            });
        }
    };

    let res = result.read();
    let uni = universe.read();

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { style: "max-width: 1100px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            div { style: "margin-bottom: 1.25rem;",
                span { style: "display:inline-block; padding:0.25rem 0.65rem; border:1px solid rgba(96,165,250,0.45); color:#bfdbfe; border-radius:999px; font-size:0.75rem; text-transform:uppercase; letter-spacing:0.04em;",
                    "Market scanner" }
                h1 { style: "margin:0.5rem 0 0.25rem; font-size:1.85rem;", "Find markets that match your rules" }
                p { style: "margin:0; color:var(--text-muted); max-width:65ch;",
                    "Screen every supported market at once for a condition — oversold RSI, a volume spike, a breakout — and get a ranked shortlist. "
                    if uni.tier_universe_limit > 0 {
                        span { style: "color:#9ca3af;",
                            "Your plan scans {uni.tier_universe_limit} of {uni.total_universe} markets per run." }
                    }
                }
            }

            // Open interest, funding and liquidations moved to the derivatives
            // board in the Markets workspace; this keeps the way there.
            Link {
                to: Route::MarketsRoute { lang },
                style: "display:flex; align-items:center; justify-content:space-between; gap:1rem; margin-bottom:1.25rem; padding:0.75rem 1rem; border:1px solid rgba(96,165,250,0.32); border-radius:12px; background:rgba(30,58,138,0.18); color:#dbeafe; text-decoration:none; font-size:0.88rem;",
                span { "Open interest, funding and liquidations for every recorded market now live on the derivatives board." }
                span { style: "white-space:nowrap; font-weight:650;", "Open Markets →" }
            }

            // ---- Filter builder ----
            section { style: "padding:1.25rem; border:1px solid rgba(148,163,184,0.18); border-radius:12px; background:rgba(15,23,42,0.45); display:flex; flex-wrap:wrap; gap:0.85rem; align-items:flex-end;",
                label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                    "Metric"
                    select {
                        style: SELECT_STYLE,
                        value: "{metric_id}",
                        onchange: move |e| metric_id.set(e.value()),
                        for m in METRICS.iter() {
                            option { value: m.id, "{m.label}" }
                        }
                    }
                }
                if needs_period {
                    label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                        "Period"
                        input { style: INPUT_STYLE, r#type: "number", value: "{period}", oninput: move |e| period.set(e.value()) }
                    }
                }
                label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                    "Condition"
                    select {
                        style: SELECT_STYLE,
                        value: "{op}",
                        onchange: move |e| op.set(e.value()),
                        for (id, label) in OPS.iter() {
                            option { value: *id, "{label}" }
                        }
                    }
                }
                label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                    "Value"
                    input { style: INPUT_STYLE, r#type: "number", value: "{value}", oninput: move |e| value.set(e.value()) }
                }
                if is_between {
                    label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                        "and"
                        input { style: INPUT_STYLE, r#type: "number", value: "{value2}", oninput: move |e| value2.set(e.value()) }
                    }
                }
                label { style: "display:flex; flex-direction:column; gap:0.3rem; font-size:0.8rem; color:var(--text-muted);",
                    "Timeframe"
                    select {
                        style: SELECT_STYLE,
                        value: "{timeframe}",
                        onchange: move |e| timeframe.set(e.value()),
                        for tf in ["15m", "1h", "4h", "1d"].iter() {
                            option { value: *tf, "{tf}" }
                        }
                    }
                }
                button {
                    r#type: "button",
                    disabled: *running.read(),
                    style: "padding:0.6rem 1.2rem; border:none; border-radius:8px; background:#60a5fa; color:#02110b; font-weight:600; cursor:pointer;",
                    onclick: run_scan,
                    if *running.read() { "Scanning…" } else { "Run scan" }
                }
            }
            p { style: "margin:0.5rem 0 0; color:var(--text-muted); font-size:0.8rem;", "{current_metric.hint}" }

            // ---- Deterministic setup scanner ----
            section { style: "margin-top:1.25rem; padding:1.25rem; border:1px solid rgba(52,211,153,0.28); border-radius:12px; background:rgba(6,78,59,0.13);",
                div { style: "display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:0.9rem;",
                    div {
                        span { style: "color:#6ee7b7; font-size:0.75rem; font-weight:700; letter-spacing:0.06em; text-transform:uppercase;", "Setup detector · paper only" }
                        h2 { style: "margin:0.28rem 0; font-size:1.15rem;", "Chart reader: completed price patterns" }
                        p { style: "margin:0; color:var(--text-muted); max-width:70ch; font-size:0.88rem; line-height:1.45;",
                            "Reads completed OHLCV patterns: volume-confirmed range-compression breakouts plus double tops and bottoms after their neckline breaks. Every result shows the measured trigger, invalidation, and rule—no image-theme-dependent black box." }
                    }
                    button {
                        r#type: "button",
                        disabled: *setup_running.read(),
                        style: "padding:0.6rem 1.2rem; border:none; border-radius:8px; background:#34d399; color:#022c22; font-weight:700; cursor:pointer; white-space:nowrap;",
                        onclick: run_setup_scan,
                        if *setup_running.read() { "Scanning…" } else { "Read charts" }
                    }
                }
                if !setup_status.read().is_empty() {
                    p { style: "margin:0.75rem 0 0; color:#fca5a5; font-size:0.9rem;", "{setup_status}" }
                }
                if setup_result.read().success {
                    SetupResults { response: setup_result.read().clone(), lang }
                }
            }

            if !status.read().is_empty() {
                p { style: "margin-top:0.75rem; color:#fca5a5; font-size:0.9rem;", "{status}" }
            }

            // ---- Results ----
            if res.success {
                section { style: "margin-top:1.5rem;",
                    p { style: "color:var(--text-muted); font-size:0.85rem; margin:0 0 0.75rem;",
                        "{res.matches} match(es) across {res.symbols_with_data} markets scanned (of {res.universe_scanned}). Sorted by {res.sort_by}, {res.timeframe}." }

                    if res.results.is_empty() {
                        div { style: "padding:1.5rem; text-align:center; color:var(--text-muted); border:1px dashed rgba(148,163,184,0.25); border-radius:10px;",
                            "No markets matched. Loosen the condition and try again." }
                    } else {
                        div { style: "overflow-x:auto; border:1px solid rgba(148,163,184,0.18); border-radius:10px;",
                            table { style: "width:100%; border-collapse:collapse; font-size:0.9rem;",
                                thead {
                                    tr { style: "background:rgba(15,23,42,0.6); text-align:left;",
                                        th { style: TH_STYLE, "#" }
                                        th { style: TH_STYLE, "Market" }
                                        th { style: TH_STYLE, "Values" }
                                    }
                                }
                                tbody {
                                    for (i, row) in res.results.iter().enumerate() {
                                        tr { style: "border-top:1px solid rgba(148,163,184,0.12);",
                                            td { style: TD_STYLE, "{i + 1}" }
                                            td { style: "{TD_STYLE} font-weight:600; color:#e2e8f0;",
                                                "{row.symbol}"
                                                br {}
                                                a {
                                                    href: format!("/{}/bots/new?asset={}", lang.as_path(), crate::pages::bot_wizard::normalize_asset(&row.symbol)),
                                                    style: "font-weight: 500; font-size: 0.78rem; color: var(--accent-brand);",
                                                    { crate::i18n::t(lang, "scanner.create_bot_here") }
                                                }
                                            }
                                            td { style: TD_STYLE,
                                                for (k, v) in row.metrics.iter() {
                                                    span { style: "display:inline-block; margin-right:0.75rem; color:var(--text-secondary);",
                                                        "{k}: " span { style:"color:#93c5fd;", "{format_num(*v)}" } }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if !res.disclaimer.is_empty() {
                        p { style: "margin-top:1rem; padding:0.75rem 1rem; background:rgba(250,204,21,0.08); border:1px solid rgba(250,204,21,0.25); border-radius:8px; color:#fde68a; font-size:0.82rem; line-height:1.5;",
                            "{res.disclaimer}" }
                    }
                }
            }
        }
    }
}

#[component]
fn SetupResults(response: SetupScanResponse, lang: Language) -> Element {
    rsx! {
        div { style: "margin-top:1rem;",
            p { style: "margin:0 0 0.7rem; color:var(--text-muted); font-size:0.82rem;",
                "{response.matches} setup(s) across {response.symbols_with_data} markets with data (of {response.universe_scanned}), {response.timeframe}. Ranked by observable setup quality, not expected return." }
            if response.results.is_empty() {
                p { style: "margin:0; color:var(--text-muted); font-size:0.88rem;", "No confirmed setup right now. That is a valid result—not an invitation to loosen the rule." }
            } else {
                div { style: "display:grid; grid-template-columns:repeat(auto-fit, minmax(260px, 1fr)); gap:0.75rem;",
                    for row in response.results.iter() {
                        article { style: "padding:0.9rem; background:rgba(2,44,34,0.5); border:1px solid rgba(110,231,183,0.18); border-radius:9px;",
                            div { style: "display:flex; justify-content:space-between; gap:0.5rem; align-items:baseline;",
                                strong { "{row.symbol}" }
                                span { style: "color:#6ee7b7; font-size:0.8rem;", "{row.setup.direction} · score {format_num(row.setup.score)}" }
                            }
                            a {
                                href: format!("/{}/bots/new?asset={}", lang.as_path(), crate::pages::bot_wizard::normalize_asset(&row.symbol)),
                                style: "font-size: 0.78rem; color: var(--accent-brand);",
                                { crate::i18n::t(lang, "scanner.create_bot_here") }
                            }
                            p { style: "margin:0.3rem 0 0.6rem; color:#a7f3d0; font-size:0.8rem;", "{row.setup.kind}" }
                            div { style: "display:grid; grid-template-columns:1fr 1fr; gap:0.35rem; font-size:0.78rem; color:var(--text-muted);",
                                span { "Trigger: " span { style: "color:#e2e8f0;", "{format_num(row.setup.trigger_price)}" } }
                                span { "Invalidation: " span { style: "color:#e2e8f0;", "{format_num(row.setup.invalidation_price)}" } }
                                span { "Compression: " span { style: "color:#e2e8f0;", "{format_num(row.setup.compression_ratio * 100.0)}%" } }
                                span { "Volume: " span { style: "color:#e2e8f0;", "{format_num(row.setup.volume_ratio)}x" } }
                            }
                            p { style: "margin:0.65rem 0 0; color:var(--text-muted); font-size:0.75rem; line-height:1.4;", "{row.setup.explanation}" }
                        }
                    }
                }
            }
            if !response.disclaimer.is_empty() {
                p { style: "margin:0.85rem 0 0; color:#fde68a; font-size:0.78rem; line-height:1.45;", "{response.disclaimer}" }
            }
        }
    }
}

const SELECT_STYLE: &str = "padding:0.5rem 0.6rem; border-radius:8px; border:1px solid rgba(148,163,184,0.3); background:#0b1220; color:#e2e8f0; min-width:140px;";
const INPUT_STYLE: &str = "padding:0.5rem 0.6rem; border-radius:8px; border:1px solid rgba(148,163,184,0.3); background:#0b1220; color:#e2e8f0; width:110px;";
const TH_STYLE: &str = "padding:0.6rem 0.85rem; font-size:0.78rem; text-transform:uppercase; letter-spacing:0.03em; color:var(--text-muted);";
const TD_STYLE: &str = "padding:0.6rem 0.85rem; color:var(--text-secondary);";

fn format_num(v: f64) -> String {
    if v.abs() >= 1000.0 {
        format!("{v:.0}")
    } else if v.abs() >= 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.4}")
    }
}

/// The metric key must match `ScanMetric::key()` on the backend so `sort_by`
/// addresses the value the scan actually computed.
fn metric_key(m: &MetricDef, period: &str, fast: &str, slow: &str, signal: &str) -> String {
    let p = period.trim();
    match m.id {
        "price" => "price".to_string(),
        "macd_histogram_pct" => format!(
            "macd_histogram_pct_{}_{}_{}",
            fast.trim(),
            slow.trim(),
            signal.trim()
        ),
        other => format!("{other}_{p}"),
    }
}
