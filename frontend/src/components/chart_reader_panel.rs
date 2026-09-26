//! The chart-photo reader, in the browser.
//!
//! Upload a screenshot of a chart; the backend recovers the bars and returns
//! four layers — the indicator panel, the pattern layer, a rules-based trade
//! plan, and the glossary for every label it used.
//!
//! # Two things this screen is arranged around
//!
//! **The plan can say no.** `stand_aside` is rendered as a verdict with its
//! reasons, not as an empty result. The checks the plan passed or failed are on
//! the same card as the verdict, and so is the evidence that pointed the other
//! way — selection is the failure mode of chart reading, and the cheapest
//! defence is keeping the disconfirming case on screen.
//!
//! **Patterns have a fit error, not a confidence.** Nothing here prints a
//! percentage that looks like a probability. A shape reports how far its
//! anchors sit from the ideal, as a fraction of its own height, which is a
//! measurement a reader can argue with.
//!
//! The upload is raw bytes with an image content type and the hints in the
//! query string — deliberately not multipart, so no filename or form metadata
//! reaches the server to be careful about. The photo is never stored.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_upload_binary;

/// Matches the backend's accepted set. An unknown extension is refused here
/// rather than guessed at, because guessing produces a confusing server error.
fn content_type_for(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        Some("image/png")
    } else if lower.ends_with(".webp") {
        Some("image/webp")
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("image/jpeg")
    } else {
        None
    }
}

/// Build the analyze query from the optional hints.
///
/// Returns an error for a one-sided price bound: that is a user mistake worth
/// naming, and it is distinct from "the user chose not to calibrate".
pub fn analyze_query(
    symbol: &str,
    timeframe: &str,
    price_high: &str,
    price_low: &str,
) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();
    let symbol = symbol.trim();
    if !symbol.is_empty() {
        parts.push(format!("symbol={}", encode(symbol)));
    }
    let timeframe = timeframe.trim();
    if !timeframe.is_empty() {
        parts.push(format!("timeframe={}", encode(timeframe)));
    }

    let high = price_high.trim().replace(',', "");
    let low = price_low.trim().replace(',', "");
    match (high.is_empty(), low.is_empty()) {
        (true, true) => {}
        (false, false) => {
            let high: f64 = high.parse().map_err(|_| "The highest price is not a number.".to_string())?;
            let low: f64 = low.parse().map_err(|_| "The lowest price is not a number.".to_string())?;
            if !(high.is_finite() && low.is_finite()) {
                return Err("Prices must be ordinary numbers.".to_string());
            }
            if low <= 0.0 {
                return Err("The lowest price must be greater than zero.".to_string());
            }
            if high <= low {
                return Err("The highest price must be above the lowest price.".to_string());
            }
            parts.push(format!("price_high={high}"));
            parts.push(format!("price_low={low}"));
        }
        _ => {
            return Err(
                "Enter both the highest and the lowest price the chart shows, or leave both blank."
                    .to_string(),
            );
        }
    }
    Ok(if parts.is_empty() { String::new() } else { format!("?{}", parts.join("&")) })
}

fn encode(value: &str) -> String {
    value
        .chars()
        .flat_map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | '~') {
                vec![character]
            } else {
                format!("%{:02X}", character as u32 as u8).chars().collect()
            }
        })
        .collect()
}

/// The reader, wherever it is mounted.
///
/// `endpoint` exists because the same panel serves two callers: the signed-in
/// workspace, which posts to the metered `/api/chart-reader/analyze`, and the
/// free online tool, which posts to `/api/free-tools/chart-reader/analyze` and
/// is counted per browser instead of per account. Everything else about a
/// reading is identical, so the screen is one component rather than two that
/// drift.
#[component]
pub fn ChartReaderPanel(
    /// Defaults to the authenticated route.
    #[props(default)]
    endpoint: Option<String>,
    /// Fired after every completed request, successful or not, so a metered
    /// caller can refresh the allowance it just spent.
    #[props(default)]
    on_finished: Option<EventHandler<()>>,
) -> Element {
    let endpoint = endpoint.unwrap_or_else(|| "/api/chart-reader/analyze".to_string());
    let mut symbol = use_signal(String::new);
    let mut timeframe = use_signal(String::new);
    let mut price_high = use_signal(String::new);
    let mut price_low = use_signal(String::new);
    let mut result = use_signal(|| None::<Value>);
    let mut status = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut file_name = use_signal(String::new);

    let value = result.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Chart reader" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "Upload a screenshot of any chart. The backend measures the candles, recovers the bars, and runs the same detectors and indicators the rest of the platform uses. The image is decoded in memory and discarded when the request finishes — it is not stored, not logged, and not used to train anything."
            }

            div { style: "display:flex; gap:0.6rem; flex-wrap:wrap; align-items:flex-end; margin-bottom:0.7rem;",
                HintField { label: "Symbol (optional)", value: symbol, placeholder: "BTCUSDT" }
                HintField { label: "Timeframe (optional)", value: timeframe, placeholder: "4h" }
                HintField { label: "Chart's highest price", value: price_high, placeholder: "70500" }
                HintField { label: "Chart's lowest price", value: price_low, placeholder: "61000" }
            }
            p { style: "color: rgba(148,163,184,0.55); font-size:0.72rem; margin:0 0 0.7rem;",
                "Without the two prices the reader publishes the series in panel units and withholds every indicator that needs a real price scale, rather than quoting one off arbitrary units. The shapes are found either way — pattern detection uses proportions, not prices."
            }

            input {
                r#type: "file",
                accept: "image/png,image/jpeg,image/webp",
                onchange: move |event| {
                    let files = event.files();
                    let query = analyze_query(
                        &symbol.read(),
                        &timeframe.read(),
                        &price_high.read(),
                        &price_low.read(),
                    );
                    let endpoint = endpoint.clone();
                    spawn(async move {
                        let query = match query {
                            Ok(query) => query,
                            Err(problem) => {
                                status.set(problem);
                                return;
                            }
                        };
                        let Some(file) = files.into_iter().next() else { return };
                        let name = file.name();
                        let Some(content_type) = content_type_for(&name) else {
                            status.set(
                                "That file type is not one the reader accepts. Use a PNG, JPEG or WebP screenshot."
                                    .to_string(),
                            );
                            return;
                        };
                        file_name.set(name);
                        status.set("Reading the chart…".to_string());
                        busy.set(true);
                        result.set(None);
                        #[cfg(target_arch = "wasm32")]
                        {
                            match file.read_bytes().await {
                                Ok(bytes) => {
                                    let url = format!("{endpoint}{query}");
                                    // `read_bytes` hands back a `Bytes`; the
                                    // upload helper takes an owned buffer.
                                    match rest_upload_binary(&url, bytes.to_vec(), content_type).await {
                                        Ok(body) => match serde_json::from_slice::<Value>(&body) {
                                            Ok(parsed) => {
                                                result.set(Some(parsed));
                                                status.set(String::new());
                                            }
                                            Err(error) => status.set(format!("Unreadable reply: {error}")),
                                        },
                                        Err(error) => status.set(error),
                                    }
                                }
                                Err(error) => status.set(format!("Could not read the file: {error}")),
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        {
                            let _ = (content_type, query);
                        }
                        busy.set(false);
                        // Fires on every outcome, including a refusal: the
                        // quota moved either way, and a badge that only
                        // updates on success is a badge that lies after the
                        // last read.
                        if let Some(handler) = on_finished {
                            handler.call(());
                        }
                    });
                },
            }
            if !file_name.read().is_empty() {
                p { style: "color: rgba(148,163,184,0.6); font-size:0.72rem;", "{file_name}" }
            }
            if !status.read().is_empty() {
                p { style: "color: rgba(148,163,184,0.9); font-size:0.82rem;",
                    if *busy.read() { "⏳ " }
                    "{status}"
                }
            }

            if let Some(value) = value {
                ReadingResult { value }
            }
        }
    }
}

#[component]
fn HintField(label: String, value: Signal<String>, placeholder: String) -> Element {
    let mut value = value;
    rsx! {
        div { style: "display:flex; flex-direction:column; gap:0.15rem;",
            span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "{label}" }
            input {
                class: "dex-trade-input",
                style: "max-width:150px;",
                value: "{value}",
                placeholder: "{placeholder}",
                oninput: move |event| value.set(event.value()),
            }
        }
    }
}

#[component]
fn ReadingResult(value: Value) -> Element {
    let reading = value.get("reading").cloned().unwrap_or(Value::Null);
    let plan = value.get("plan").cloned().unwrap_or(Value::Null);
    let patterns = value.get("patterns").cloned().unwrap_or(Value::Null);
    let scanner = value.get("scanner").cloned().unwrap_or(Value::Null);

    let quality = reading.get("quality").and_then(Value::as_f64).unwrap_or(0.0);
    let calibrated = reading.get("price_basis").and_then(Value::as_str) == Some("absolute");
    let bars = reading.get("bars").and_then(Value::as_array).map(|bars| bars.len()).unwrap_or(0);
    let chart_type = reading.get("chart_type").and_then(Value::as_str).unwrap_or("").to_string();
    let warnings = reading.get("warnings").and_then(Value::as_array).cloned().unwrap_or_default();

    rsx! {
        div { style: "border-top:1px solid rgba(148,163,184,0.18); margin-top:0.9rem; padding-top:0.8rem;",
            // Quality first. A caveat placed after the conclusion is a caveat
            // nobody reads.
            div { style: "display:flex; justify-content:space-between; align-items:center; gap:0.6rem; flex-wrap:wrap;",
                div { style: "color:#f8fafc; font-weight:800;",
                    "{quality_verdict(quality)} · {bars} bars · {chart_type}"
                }
                span { style: quality_chip(quality), "{(quality * 100.0):.0}%" }
            }
            if !calibrated {
                div { style: "border-left:3px solid #fbbf24; background:rgba(27,22,8,0.9); padding:0.6rem 0.75rem; border-radius:0 10px 10px 0; margin:0.5rem 0; font-size:0.8rem;",
                    b { "No price scale. " }
                    "The prices below are panel units, not currency. Every shape was still detected — pattern tolerances are proportions of the chart's own range — but a target of 118.4 means 118.4 units up the panel. Enter the chart's high and low above and re-upload to make them real."
                }
            }
            for warning in warnings.iter() {
                p { style: "color:rgba(251,191,36,0.9); font-size:0.78rem; margin:0.2rem 0;",
                    "• {warning.as_str().unwrap_or_default()}"
                }
            }

            PlanCard { plan }
            PatternList { patterns: patterns.clone() }
            LevelList { patterns }
            MetricList { scanner }
        }
    }
}

#[component]
fn PlanCard(plan: Value) -> Element {
    let bias = plan.get("bias").and_then(Value::as_str).unwrap_or("stand_aside").to_string();
    let conviction = plan.get("conviction").and_then(Value::as_str).unwrap_or("thin").to_string();
    let actionable = bias == "long" || bias == "short";
    let checks = plan.get("checks").and_then(Value::as_array).cloned().unwrap_or_default();
    let reasoning = plan.get("reasoning").and_then(Value::as_array).cloned().unwrap_or_default();
    let against = plan.get("against").and_then(Value::as_array).cloned().unwrap_or_default();
    let targets = plan.get("targets").and_then(Value::as_array).cloned().unwrap_or_default();

    rsx! {
        div { style: "background:rgba(20,33,50,0.7); border:1px solid rgba(148,163,184,0.15); border-radius:12px; padding:0.75rem; margin:0.7rem 0;",
            div { style: "display:flex; justify-content:space-between; align-items:center; gap:0.6rem; flex-wrap:wrap;",
                div { style: "color:#f8fafc; font-weight:800; font-size:0.95rem;", "Trade plan" }
                span { style: bias_chip(&bias), "{bias.replace('_', \" \")} · {conviction}" }
            }
            if !actionable {
                p { style: "color:rgba(226,232,240,0.85); font-size:0.82rem; margin:0.4rem 0;",
                    "Standing aside is this plan's answer, not a missing one: the observations do not agree enough to define a level worth risking money at. The checks below say which gate it failed."
                }
            }
            if actionable {
                div { style: "display:grid; grid-template-columns:repeat(auto-fill,minmax(150px,1fr)); gap:0.45rem; margin:0.5rem 0;",
                    if let Some(entry) = plan.get("entry") {
                        PlanStat {
                            label: "Entry".to_string(),
                            value: number(entry.get("reference_price")),
                            note: entry.get("style").and_then(Value::as_str).unwrap_or("").replace('_', " "),
                        }
                    }
                    if let Some(stop) = plan.get("stop") {
                        PlanStat {
                            label: "Stop".to_string(),
                            value: number(stop.get("price")),
                            note: format!(
                                "{} · {:.1}x median bar",
                                stop.get("basis").and_then(Value::as_str).unwrap_or("").replace('_', " "),
                                stop.get("noise_multiple").and_then(Value::as_f64).unwrap_or(0.0)
                            ),
                        }
                    }
                    for target in targets.iter() {
                        PlanStat {
                            label: "Target".to_string(),
                            value: number(target.get("price")),
                            note: target.get("basis").and_then(Value::as_str).unwrap_or("").replace('_', " "),
                        }
                    }
                    PlanStat {
                        label: "Reward to risk".to_string(),
                        value: plan
                            .get("best_reward_risk")
                            .and_then(Value::as_f64)
                            .map(|value| format!("{value:.2}:1"))
                            .unwrap_or_else(|| "—".to_string()),
                        note: format!(
                            "nearest {}",
                            plan.get("reward_risk")
                                .and_then(Value::as_f64)
                                .map(|value| format!("{value:.2}:1"))
                                .unwrap_or_else(|| "—".to_string())
                        ),
                    }
                }
                if let Some(summary) = plan.get("invalidation_summary").and_then(Value::as_str) {
                    p { style: "color:rgba(148,163,184,0.85); font-size:0.78rem; margin:0.3rem 0;", "{summary}" }
                }
            }

            // The checks, always — a downgraded plan says which gate it failed
            // rather than just showing a quieter verdict.
            for check in checks.iter() {
                div { style: "display:flex; gap:0.5rem; align-items:flex-start; padding:0.35rem 0; border-top:1px solid rgba(148,163,184,0.1);",
                    span { style: if check.get("passed").and_then(Value::as_bool).unwrap_or(false) { pass_chip() } else { fail_chip() },
                        if check.get("passed").and_then(Value::as_bool).unwrap_or(false) { "pass" } else { "fail" }
                    }
                    span { style: "color:rgba(148,163,184,0.85); font-size:0.76rem; line-height:1.45;",
                        "{check.get(\"detail\").and_then(Value::as_str).unwrap_or_default()}"
                    }
                }
            }

            details { style: "margin-top:0.5rem;",
                summary { style: "color:#34d399; font-size:0.8rem; cursor:pointer; font-weight:600;",
                    "The case for and the case against"
                }
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.78rem; margin-top:0.5rem;", "For" }
                for line in reasoning.iter() {
                    p { style: "color:rgba(148,163,184,0.85); font-size:0.76rem; margin:0.15rem 0;",
                        "• {line.as_str().unwrap_or_default()}"
                    }
                }
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.78rem; margin-top:0.5rem;", "Against" }
                for line in against.iter() {
                    p { style: "color:rgba(148,163,184,0.85); font-size:0.76rem; margin:0.15rem 0;",
                        "• {line.as_str().unwrap_or_default()}"
                    }
                }
            }
        }
    }
}

#[component]
fn PlanStat(label: String, value: String, note: String) -> Element {
    rsx! {
        div { style: "background:rgba(14,24,38,0.8); border:1px solid rgba(148,163,184,0.12); border-radius:10px; padding:0.45rem 0.55rem;",
            div { style: "color:rgba(148,163,184,0.7); font-size:0.66rem; text-transform:uppercase; letter-spacing:0.03em;", "{label}" }
            div { style: "color:#f8fafc; font-weight:800; font-variant-numeric:tabular-nums;", "{value}" }
            if !note.trim().is_empty() {
                div { style: "color:rgba(148,163,184,0.6); font-size:0.68rem;", "{note}" }
            }
        }
    }
}

#[component]
fn PatternList(patterns: Value) -> Element {
    let shapes = patterns.get("chart_patterns").and_then(Value::as_array).cloned().unwrap_or_default();
    let candles = patterns.get("candlesticks").and_then(Value::as_array).cloned().unwrap_or_default();
    let structure = patterns.get("structure").cloned().unwrap_or(Value::Null);

    rsx! {
        div { style: "margin:0.7rem 0;",
            div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.85rem;",
                "Market structure"
            }
            p { style: "color:rgba(148,163,184,0.85); font-size:0.78rem; margin:0.2rem 0 0.6rem;",
                "{structure.get(\"summary\").and_then(Value::as_str).unwrap_or(\"—\")}"
            }

            div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.85rem;",
                "Chart patterns ({shapes.len()})"
            }
            if shapes.is_empty() {
                p { style: "color:rgba(148,163,184,0.7); font-size:0.78rem;",
                    "None. The detectors look for twenty-odd classical shapes with stated tolerances — finding nothing is a real answer."
                }
            }
            for shape in shapes.iter() {
                div { style: "border-top:1px solid rgba(148,163,184,0.1); padding:0.5rem 0;",
                    div { style: "display:flex; justify-content:space-between; gap:0.5rem; flex-wrap:wrap;",
                        div { style: "color:#e2e8f0; font-weight:700; font-size:0.83rem;",
                            "{shape.get(\"label\").and_then(Value::as_str).unwrap_or_default()}"
                        }
                        span { style: status_chip(shape.get("status").and_then(Value::as_str).unwrap_or("forming")),
                            "{shape.get(\"status\").and_then(Value::as_str).unwrap_or_default()}"
                        }
                    }
                    p { style: "color:rgba(148,163,184,0.8); font-size:0.75rem; margin:0.2rem 0; font-variant-numeric:tabular-nums;",
                        "{shape.get(\"direction\").and_then(Value::as_str).unwrap_or_default()} · "
                        "{shape.get(\"bars_span\").and_then(Value::as_u64).unwrap_or(0)} bars · "
                        "fit error {shape.get(\"fit_error_pct\").and_then(Value::as_f64).unwrap_or(0.0):.0}% of its own height · "
                        "trigger {number(shape.get(\"trigger_price\"))} · invalid at {number(shape.get(\"invalidation_price\"))}"
                    }
                    p { style: "color:rgba(148,163,184,0.7); font-size:0.74rem; margin:0.15rem 0;",
                        "{shape.get(\"what_would_invalidate\").and_then(Value::as_str).unwrap_or_default()}"
                    }
                }
            }

            if !candles.is_empty() {
                div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.85rem; margin-top:0.7rem;",
                    "Candlestick formations"
                }
                div { style: "display:flex; flex-wrap:wrap; gap:0.35rem; margin-top:0.3rem;",
                    for candle in candles.iter().take(10) {
                        span { style: "font-size:0.7rem; padding:0.15rem 0.5rem; border-radius:999px; background:rgba(20,33,50,0.9); border:1px solid rgba(148,163,184,0.2); color:rgba(226,232,240,0.9);",
                            "{candle.get(\"label\").and_then(Value::as_str).unwrap_or_default()}"
                            " · {candle.get(\"bars_ago\").and_then(Value::as_u64).unwrap_or(0)} ago"
                            if !candle.get("context_confirms").and_then(Value::as_bool).unwrap_or(false) {
                                " · without its context"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LevelList(patterns: Value) -> Element {
    let levels = patterns.get("levels").and_then(Value::as_array).cloned().unwrap_or_default();
    if levels.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "margin:0.7rem 0;",
            div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.85rem;",
                "Support and resistance"
            }
            for level in levels.iter() {
                div { style: "display:flex; justify-content:space-between; gap:0.5rem; padding:0.3rem 0; border-top:1px solid rgba(148,163,184,0.1);",
                    div { style: "color:rgba(148,163,184,0.85); font-size:0.77rem;",
                        "{level.get(\"role\").and_then(Value::as_str).unwrap_or_default()} · "
                        "{level.get(\"touches\").and_then(Value::as_u64).unwrap_or(0)} touches · "
                        "strength {level.get(\"strength\").and_then(Value::as_f64).unwrap_or(0.0):.0}/100"
                    }
                    div { style: "color:#f8fafc; font-weight:700; font-variant-numeric:tabular-nums;",
                        "{number(level.get(\"price\"))}"
                    }
                }
            }
        }
    }
}

#[component]
fn MetricList(scanner: Value) -> Element {
    let metrics = scanner.get("metrics").and_then(Value::as_array).cloned().unwrap_or_default();
    if metrics.is_empty() {
        return rsx! {};
    }
    let available: Vec<&Value> = metrics.iter().filter(|metric| !metric.get("value").unwrap_or(&Value::Null).is_null()).collect();
    let withheld: Vec<&Value> = metrics.iter().filter(|metric| metric.get("value").unwrap_or(&Value::Null).is_null()).collect();

    rsx! {
        div { style: "margin:0.7rem 0;",
            div { style: "color:rgba(226,232,240,0.9); font-weight:700; font-size:0.85rem;", "Indicators" }
            div { style: "display:grid; grid-template-columns:repeat(auto-fill,minmax(170px,1fr)); gap:0.4rem; margin-top:0.35rem;",
                for metric in available.iter() {
                    div { style: "background:rgba(14,24,38,0.8); border:1px solid rgba(148,163,184,0.12); border-radius:10px; padding:0.4rem 0.55rem;",
                        div { style: "color:rgba(148,163,184,0.7); font-size:0.66rem; text-transform:uppercase;",
                            "{metric.get(\"key\").and_then(Value::as_str).unwrap_or_default().replace('_', \" \")}"
                        }
                        div { style: "color:#f8fafc; font-weight:700; font-variant-numeric:tabular-nums;",
                            "{number(metric.get(\"value\"))}"
                        }
                    }
                }
            }
            if !withheld.is_empty() {
                p { style: "color:rgba(148,163,184,0.65); font-size:0.74rem; margin-top:0.45rem; line-height:1.5;",
                    b { "Withheld: " }
                    {withheld.iter().filter_map(|metric| metric.get("key").and_then(Value::as_str)).collect::<Vec<_>>().join(", ")}
                    ". These depend on a real price scale and are withheld with a reason rather than quoted off arbitrary units."
                }
            }
        }
    }
}

fn number(value: Option<&Value>) -> String {
    let Some(number) = value.and_then(Value::as_f64) else { return "—".to_string() };
    if !number.is_finite() {
        return "—".to_string();
    }
    let magnitude = number.abs();
    if magnitude >= 1_000.0 {
        format!("{number:.0}")
    } else if magnitude >= 10.0 {
        format!("{number:.2}")
    } else if magnitude >= 0.1 {
        format!("{number:.4}")
    } else {
        format!("{number:.6}")
    }
}

fn quality_verdict(quality: f64) -> &'static str {
    if quality >= 0.8 {
        "Clear reading"
    } else if quality >= 0.6 {
        "Usable, with caveats"
    } else {
        "Rough reading"
    }
}

fn quality_chip(quality: f64) -> &'static str {
    if quality >= 0.8 {
        "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d;"
    } else if quality >= 0.6 {
        "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#fbbf24; background:rgba(42,32,7,0.9); border:1px solid #4d3a0c;"
    } else {
        "font-size:0.7rem; font-weight:800; padding:0.15rem 0.5rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d;"
    }
}

fn bias_chip(bias: &str) -> &'static str {
    match bias {
        "long" => "font-size:0.72rem; font-weight:800; padding:0.15rem 0.55rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d;",
        "short" => "font-size:0.72rem; font-weight:800; padding:0.15rem 0.55rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d;",
        _ => "font-size:0.72rem; font-weight:800; padding:0.15rem 0.55rem; border-radius:999px; color:#fbbf24; background:rgba(42,32,7,0.9); border:1px solid #4d3a0c;",
    }
}

fn status_chip(status: &str) -> &'static str {
    match status {
        "confirmed" => "font-size:0.66rem; font-weight:800; padding:0.1rem 0.45rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d;",
        "invalidated" => "font-size:0.66rem; font-weight:800; padding:0.1rem 0.45rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d;",
        _ => "font-size:0.66rem; font-weight:800; padding:0.1rem 0.45rem; border-radius:999px; color:#94a3b8; background:rgba(20,33,50,0.9); border:1px solid rgba(148,163,184,0.25);",
    }
}

fn pass_chip() -> &'static str {
    "font-size:0.62rem; font-weight:800; padding:0.1rem 0.4rem; border-radius:999px; color:#34d399; background:rgba(5,46,29,0.9); border:1px solid #14532d; flex:0 0 auto;"
}

fn fail_chip() -> &'static str {
    "font-size:0.62rem; font-weight:800; padding:0.1rem 0.4rem; border-radius:999px; color:#f87171; background:rgba(42,15,15,0.9); border:1px solid #4c1d1d; flex:0 0 auto;"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_accepted_image_types_are_uploaded() {
        assert_eq!(content_type_for("chart.PNG"), Some("image/png"));
        assert_eq!(content_type_for("a.jpeg"), Some("image/jpeg"));
        assert_eq!(content_type_for("a.jpg"), Some("image/jpeg"));
        assert_eq!(content_type_for("a.webp"), Some("image/webp"));
        assert_eq!(content_type_for("screenshot.heic"), None);
        assert_eq!(content_type_for("noextension"), None);
    }

    #[test]
    fn blank_hints_produce_no_query() {
        assert_eq!(analyze_query("", "", "", ""), Ok(String::new()));
    }

    #[test]
    fn hints_are_encoded_and_bounds_parsed() {
        let query = analyze_query("BTC/USDT", "4h", " 70,500.25 ", "61000").expect("query");
        assert!(query.contains("symbol=BTC%2FUSDT"), "{query}");
        assert!(query.contains("timeframe=4h"), "{query}");
        assert!(query.contains("price_high=70500.25"), "{query}");
        assert!(query.contains("price_low=61000"), "{query}");
    }

    /// A one-sided bound is a user mistake worth naming, and is different from
    /// choosing not to calibrate at all.
    #[test]
    fn one_sided_and_impossible_bounds_are_rejected() {
        assert!(analyze_query("", "", "100", "").is_err());
        assert!(analyze_query("", "", "", "100").is_err());
        assert!(analyze_query("", "", "10", "20").is_err());
        assert!(analyze_query("", "", "10", "0").is_err());
        assert!(analyze_query("", "", "abc", "1").is_err());
    }

    #[test]
    fn numbers_degrade_to_a_dash_rather_than_zero() {
        assert_eq!(number(None), "—");
        assert_eq!(number(Some(&Value::Null)), "—");
        assert_eq!(number(Some(&serde_json::json!(64250.4))), "64250");
        assert_eq!(number(Some(&serde_json::json!(0.5432198))), "0.5432");
    }

    #[test]
    fn the_three_bias_chips_are_distinct() {
        assert_ne!(bias_chip("long"), bias_chip("short"));
        assert_ne!(bias_chip("long"), bias_chip("stand_aside"));
        assert_ne!(bias_chip("short"), bias_chip("stand_aside"));
    }
}
