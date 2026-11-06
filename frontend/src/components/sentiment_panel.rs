//! The market sentiment index, taken apart.
//!
//! Reads `/api/market/sentiment`, the same cached reading a bot's sentiment
//! gate acts on, and shows everything that produced it on one screen: the
//! value against the fear/greed bands, how it has moved, each component's
//! score, weight, contribution and raw input with the history it was ranked
//! against, how far to trust the reading (coverage, agreement, crowding), and
//! the third-party index beside it.
//!
//! [`SentimentReadout`] is the one-line version the bot form shows next to the
//! gate's thresholds.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

const SENTIMENT_PATH: &str = "/api/market/sentiment";
/// The server recomputes every two minutes; polling faster only re-reads it.
#[cfg(target_arch = "wasm32")]
const POLL_MS: u32 = 120_000;

// Diverging scale: fear and greed poles with a neutral gray midpoint.
const FEAR: &str = "#f87171";
const NEUTRAL: &str = "#94a3b8";
const GREED: &str = "#34d399";
const INK: &str = "#f8fafc";
const MUTED: &str = "rgba(148,163,184,0.72)";
const LINE: &str = "rgba(148,163,184,0.22)";

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// Pole color for a 0–100 reading: fear below 40, greed above 60.
pub fn tone_color(value: f64) -> &'static str {
    if value < 40.0 {
        FEAR
    } else if value >= 60.0 {
        GREED
    } else {
        NEUTRAL
    }
}

pub fn label_text(label: &str) -> String {
    match label {
        "extreme_fear" => "Extreme fear",
        "fear" => "Fear",
        "neutral" => "Neutral",
        "greed" => "Greed",
        "extreme_greed" => "Extreme greed",
        _ => "Unavailable",
    }
    .to_string()
}

fn crowding_text(crowding: &str) -> &'static str {
    match crowding {
        "longs_crowded" => "Longs crowded",
        "shorts_crowded" => "Shorts crowded",
        _ => "Positioning balanced",
    }
}

fn signed(v: f64) -> String {
    if v > 0.0 { format!("+{v:.1}") } else { format!("{v:.1}") }
}

fn raw_text(value: Option<f64>, unit: &str) -> String {
    match value {
        None => "—".into(),
        Some(v) => match unit {
            "pct" => format!("{v:+.1}%"),
            "pct_daily" => format!("{v:.2}%/day"),
            "bps" => format!("{v:+.2} bps"),
            "ratio" => format!("{v:.2}"),
            "net_pct" => format!("{v:+.0}% net"),
            _ => format!("{v:.2}"),
        },
    }
}

/// SVG polyline points for `history` (oldest first) in a `w`×`h` box, y = 0–100.
pub fn sparkline_points(history: &[(i64, f64)], w: f64, h: f64) -> Vec<(f64, f64)> {
    if history.len() < 2 {
        return Vec::new();
    }
    let first = history.first().map(|p| p.0).unwrap_or(0) as f64;
    let last = history.last().map(|p| p.0).unwrap_or(0) as f64;
    let span = (last - first).max(1.0);
    history
        .iter()
        .map(|(at, value)| {
            let x = (*at as f64 - first) / span * w;
            let y = h - value.clamp(0.0, 100.0) / 100.0 * h;
            (x, y)
        })
        .collect()
}

fn fmt_age(now_ms: i64, at_ms: i64) -> String {
    let mins = ((now_ms - at_ms).max(0) / 60_000) as i64;
    if mins >= 60 { format!("{}h {:02}m ago", mins / 60, mins % 60) } else { format!("{mins}m ago") }
}

fn spawn_load(mut data: Signal<Option<Value>>, mut status: Signal<String>) {
    #[cfg(target_arch = "wasm32")]
    spawn(async move {
        match rest_json::<Value>("GET", SENTIMENT_PATH, None).await {
            Ok(value) => {
                data.set(Some(value));
                status.set(String::new());
            }
            Err(error) => status.set(error),
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut data, &mut status);
    }
}

/// Load once, then refresh on the server's cadence while mounted.
fn use_sentiment() -> (Signal<Option<Value>>, Signal<String>) {
    let data = use_signal(|| None::<Value>);
    let status = use_signal(String::new);
    #[cfg(target_arch = "wasm32")]
    use_future(move || async move {
        loop {
            spawn_load(data, status);
            gloo_timers::future::TimeoutFuture::new(POLL_MS).await;
        }
    });
    (data, status)
}

#[component]
pub fn SentimentPanel() -> Element {
    let (data, status) = use_sentiment();
    let value = data.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "display:flex; justify-content:space-between; gap:0.6rem; flex-wrap:wrap; align-items:baseline;",
                div { style: "color: {INK}; font-weight: 800; font-size: 1.02rem;", "Market sentiment index" }
                button {
                    r#type: "button",
                    class: "dex-workspace-tab",
                    onclick: move |_| spawn_load(data, status),
                    i { class: "fas fa-sync-alt", style: "margin-right:0.35rem;" }
                    "Refresh"
                }
            }
            p { style: "color: {MUTED}; font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "A summary of market state built only from inputs this platform measures, each ranked against its own recent history. This is the exact reading a bot's sentiment gate acts on. It has no predictive validation: use it to choose when a strategy participates, not as a signal."
            }
            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }
            match value {
                None => rsx! { p { style: "color:{MUTED}; font-size:0.82rem;", "Loading…" } },
                Some(v) => rsx! { SentimentBody { value: v } },
            }
        }
    }
}

#[component]
fn SentimentBody(value: Value) -> Element {
    let reading = num(&value, "value");
    let label = text(&value, "label");
    let trading = value.get("trading").cloned().unwrap_or(Value::Null);
    let external = value.get("external").filter(|e| !e.is_null()).cloned();
    let components: Vec<Value> = value.get("components").and_then(Value::as_array).cloned().unwrap_or_default();
    let history: Vec<(i64, f64)> = value
        .get("history")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|r| Some((r.get("at_ms")?.as_i64()?, r.get("value")?.as_f64()?)))
                .collect()
        })
        .unwrap_or_default();
    let generated = value.get("generated_at_ms").and_then(Value::as_i64).unwrap_or(0);
    let total_weight: f64 = components.iter().filter(|c| num(c, "score").is_some()).filter_map(|c| num(c, "weight")).sum();
    let failures: Vec<Value> = value
        .get("coverage")
        .and_then(|c| c.get("venues_failed"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let Some(reading) = reading else {
        return rsx! {
            p { style: "color:#fca5a5; font-size:0.86rem;",
                "Unavailable: none of the index's inputs could be fetched. Bots with a sentiment gate are holding entries unless they opted to trade through it."
            }
        };
    };
    let color = tone_color(reading);

    rsx! {
        // ── Headline: value, regime, movement, trust ──────────────────────
        div { style: "display:grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap:0.6rem;",
            Tile { label: "Index", value: format!("{reading:.0}"), sub: label_text(&label), color: color.to_string() }
            Tile {
                label: "Change 1h / 24h",
                value: format!(
                    "{} / {}",
                    num(&value, "change_1h").map(signed).unwrap_or_else(|| "—".into()),
                    num(&value, "change_24h").map(signed).unwrap_or_else(|| "—".into()),
                ),
                sub: "Against this server's recent readings".to_string(),
                color: INK.to_string(),
            }
            Tile {
                label: "Confidence",
                value: num(&trading, "confidence").map(|c| format!("{c:.0}")).unwrap_or_else(|| "—".into()),
                sub: format!(
                    "{:.0}% of weight available · components {}",
                    num(&trading, "weight_available_pct").unwrap_or(0.0),
                    text(&trading, "agreement"),
                ),
                color: INK.to_string(),
            }
            Tile {
                label: "Crowding",
                value: crowding_text(&text(&trading, "crowding")).to_string(),
                sub: "Funding and long/short both leaning the same way".to_string(),
                color: INK.to_string(),
            }
            Tile {
                label: "alternative.me (third party)",
                value: external.as_ref().and_then(|e| num(e, "value")).map(|v| format!("{v:.0}")).unwrap_or_else(|| "—".into()),
                sub: external.as_ref().map(|e| format!("{} · method unpublished", text(e, "classification"))).unwrap_or_else(|| "Could not be fetched".into()),
                color: INK.to_string(),
            }
        }

        Gauge { value: reading, external: external.as_ref().and_then(|e| num(e, "value")) }

        if let Some(d) = value.get("disagreement").and_then(Value::as_str) {
            p { style: "color:#fde68a; font-size:0.8rem; margin:0.5rem 0 0; line-height:1.5;", "{d}" }
        }
        if !text(&trading, "reading").is_empty() {
            p { style: "color:{INK}; font-size:0.84rem; margin:0.6rem 0 0; line-height:1.5;", "{text(&trading, \"reading\")}" }
        }

        // ── History ────────────────────────────────────────────────────────
        div { style: "margin-top:1rem;",
            div { style: "color:{INK}; font-weight:700; font-size:0.88rem;", "Recent readings" }
            if history.len() < 2 {
                p { style: "color:{MUTED}; font-size:0.78rem; margin:0.25rem 0 0;",
                    "History builds up from the server's own readings, one point every five minutes; it starts empty after a restart rather than inventing a past."
                }
            } else {
                Sparkline { history: history.clone(), now_ms: generated }
            }
        }

        // ── Components ─────────────────────────────────────────────────────
        div { style: "margin-top:1rem; overflow-x:auto;",
            table { style: "width:100%; border-collapse:collapse; font-size:0.8rem; min-width:720px;",
                thead {
                    tr { style: "color:{MUTED}; text-align:left; font-size:0.7rem; text-transform:uppercase; letter-spacing:0.06em;",
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE};", "Component" }
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE}; min-width:140px;", "Score" }
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE};", "Weight" }
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE};", "Contributes" }
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE};", "Raw input" }
                        th { style: "padding:0.45rem 0.5rem; border-bottom:1px solid {LINE};", "Ranked against" }
                    }
                }
                tbody {
                    for c in components.iter().cloned() {
                        {
                            let score = num(&c, "score");
                            let weight = num(&c, "weight").unwrap_or(0.0);
                            let contribution = match (score, total_weight > 0.0) {
                                (Some(s), true) => format!("{:.1} pts", s * weight / total_weight),
                                _ => "dropped".into(),
                            };
                            rsx! {
                                tr { style: "color:{INK}; vertical-align:top;",
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE};",
                                        div { style: "font-weight:600;", "{text(&c, \"label\")}" }
                                        div { style: "color:{MUTED}; font-size:0.74rem; margin-top:0.15rem; line-height:1.4; max-width:42ch;", "{text(&c, \"note\")}" }
                                    }
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE};",
                                        if let Some(s) = score {
                                            div { style: "display:flex; align-items:center; gap:0.45rem;",
                                                div { style: "flex:1; height:6px; background:{LINE}; border-radius:3px; overflow:hidden;", title: "{s:.1} / 100",
                                                    div { style: "width:{s.clamp(0.0, 100.0):.1}%; height:100%; background:{tone_color(s)}; border-radius:0 3px 3px 0;" }
                                                }
                                                span { style: "font-variant-numeric:tabular-nums; min-width:2.2em; text-align:right;", "{s:.0}" }
                                            }
                                        } else {
                                            span { style: "color:{MUTED};", "no data" }
                                        }
                                    }
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE}; font-variant-numeric:tabular-nums;", "{weight * 100.0:.0}%" }
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE}; font-variant-numeric:tabular-nums;", "{contribution}" }
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE}; font-variant-numeric:tabular-nums;",
                                        { raw_text(num(&c, "raw_value"), &text(&c, "raw_unit")) }
                                    }
                                    td { style: "padding:0.5rem; border-bottom:1px solid {LINE}; color:{MUTED}; font-size:0.74rem; line-height:1.4; max-width:36ch;",
                                        span { style: "color:{INK}; font-weight:600;", "{text(&c, \"scoring\")}" }
                                        " · {text(&c, \"reference\")}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if !failures.is_empty() {
            p { style: "color:#fde68a; font-size:0.78rem; margin:0.6rem 0 0;",
                "Inputs that failed this round: "
                { failures.iter().map(|f| format!("{} ({})", text(f, "venue"), text(f, "reason"))).collect::<Vec<_>>().join("; ") }
            }
        }
        p { style: "color:{MUTED}; font-size:0.76rem; margin:0.8rem 0 0; line-height:1.5; max-width:110ch;",
            b { "Method. " } "{text(&value, \"method\")}"
        }
        p { style: "color:{MUTED}; font-size:0.76rem; margin:0.35rem 0 0; line-height:1.5; max-width:110ch;",
            b { "Caveat. " } "{text(&value, \"caveat\")}"
        }
    }
}

#[component]
fn Tile(label: String, value: String, sub: String, color: String) -> Element {
    rsx! {
        div { style: "border:1px solid {LINE}; border-radius:10px; padding:0.65rem 0.75rem;",
            div { style: "color:{MUTED}; font-size:0.7rem; text-transform:uppercase; letter-spacing:0.06em;", "{label}" }
            div { style: "color:{color}; font-size:1.35rem; font-weight:800; font-variant-numeric:tabular-nums; margin-top:0.15rem;", "{value}" }
            div { style: "color:{MUTED}; font-size:0.74rem; margin-top:0.15rem; line-height:1.35;", "{sub}" }
        }
    }
}

/// 0–100 track split into the five bands, with a marker for this index and,
/// when available, the third-party one.
#[component]
fn Gauge(value: f64, external: Option<f64>) -> Element {
    let bands = [(0.0, 20.0, FEAR, "Extreme fear"), (20.0, 40.0, FEAR, "Fear"), (40.0, 60.0, NEUTRAL, "Neutral"), (60.0, 80.0, GREED, "Greed"), (80.0, 100.0, GREED, "Extreme greed")];
    rsx! {
        div { style: "margin-top:0.9rem;", role: "img", "aria-label": "Index {value:.0} of 100",
            div { style: "position:relative; height:10px; display:flex; gap:2px;",
                for (from, to, color, name) in bands {
                    {
                        // The extreme bands read stronger than the inner ones.
                        let opacity = if from == 0.0 || to == 100.0 { 0.55 } else { 0.28 };
                        rsx! {
                            div {
                                title: "{name}: {from:.0}–{to:.0}",
                                style: "flex:1; background:{color}; opacity:{opacity}; border-radius:2px;",
                            }
                        }
                    }
                }
                div {
                    title: "This index: {value:.0}",
                    style: "position:absolute; left:calc({value.clamp(0.0, 100.0):.1}% - 2px); top:-5px; width:4px; height:20px; background:{INK}; border-radius:2px; box-shadow:0 0 0 2px #0b1220;",
                }
                if let Some(ext) = external {
                    div {
                        title: "alternative.me: {ext:.0}",
                        style: "position:absolute; left:calc({ext.clamp(0.0, 100.0):.1}% - 4px); top:12px; width:0; height:0; border-left:4px solid transparent; border-right:4px solid transparent; border-bottom:7px solid {MUTED};",
                    }
                }
            }
            div { style: "display:flex; justify-content:space-between; color:{MUTED}; font-size:0.7rem; margin-top:0.55rem;",
                span { "0 · fear" }
                span { "50" }
                span { "greed · 100" }
            }
            if external.is_some() {
                div { style: "color:{MUTED}; font-size:0.7rem; margin-top:0.15rem;", "Bar: this index. Triangle: alternative.me." }
            }
        }
    }
}

#[component]
fn Sparkline(history: Vec<(i64, f64)>, now_ms: i64) -> Element {
    const W: f64 = 600.0;
    const H: f64 = 80.0;
    let points = sparkline_points(&history, W, H);
    let path = points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
    let last = history.last().map(|p| p.1).unwrap_or(50.0);
    let lo = history.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let hi = history.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    rsx! {
        svg {
            view_box: "0 0 {W} {H}",
            preserve_aspect_ratio: "none",
            style: "width:100%; height:90px; display:block; margin-top:0.4rem; overflow:visible;",
            role: "img",
            "aria-label": "Index over the last {history.len()} readings, from {lo:.0} to {hi:.0}",
            // Band guides at 40 and 60, recessive.
            line { x1: "0", x2: "{W}", y1: "{H * 0.4}", y2: "{H * 0.4}", stroke: "{LINE}", stroke_dasharray: "3 4" }
            line { x1: "0", x2: "{W}", y1: "{H * 0.6}", y2: "{H * 0.6}", stroke: "{LINE}", stroke_dasharray: "3 4" }
            polyline { points: "{path}", fill: "none", stroke: "{tone_color(last)}", stroke_width: "2", vector_effect: "non-scaling-stroke", stroke_linejoin: "round" }
            // Hover targets wider than the mark; native tooltip per reading.
            for ((x, _), (at, v)) in points.iter().copied().zip(history.iter().copied()) {
                rect { x: "{x - 4.0}", y: "0", width: "8", height: "{H}", fill: "transparent",
                    title { "{v:.1} · {fmt_age(now_ms, at)}" }
                }
            }
        }
        div { style: "display:flex; justify-content:space-between; color:{MUTED}; font-size:0.7rem;",
            span { { history.first().map(|p| fmt_age(now_ms, p.0)).unwrap_or_default() } }
            span { "range {lo:.0}–{hi:.0}" }
            span { "now {last:.0}" }
        }
    }
}

/// Always-visible reading for the dashboard chrome: value, regime, 24h move
/// and confidence. Clicking opens the full breakdown.
#[component]
pub fn SentimentChip(on_open: EventHandler<()>) -> Element {
    let (data, status) = use_sentiment();
    let value = data.read().clone();
    let reading = value.as_ref().and_then(|v| num(v, "value"));
    let (main, detail, color) = match (&value, reading) {
        (Some(v), Some(r)) => {
            let trading = v.get("trading").cloned().unwrap_or(Value::Null);
            let change = num(v, "change_24h").map(|c| format!(" · 24h {}", signed(c))).unwrap_or_default();
            let confidence = num(&trading, "confidence").map(|c| format!(" · conf {c:.0}")).unwrap_or_default();
            (format!("{r:.0} {}", label_text(&text(v, "label"))), format!("{change}{confidence}"), tone_color(r))
        }
        (Some(_), None) => ("Unavailable".to_string(), String::new(), MUTED),
        (None, _) if !status.read().is_empty() => ("Unavailable".to_string(), String::new(), MUTED),
        (None, _) => ("…".to_string(), String::new(), MUTED),
    };
    rsx! {
        button {
            r#type: "button",
            class: "dex-workspace-tab",
            title: "Market sentiment index — the reading a bot's sentiment gate acts on. Open the full breakdown.",
            style: "display:inline-flex; align-items:center; gap:0.45rem;",
            onclick: move |_| on_open.call(()),
            i { class: "fas fa-tachometer-alt", style: "opacity:0.85;" }
            span { style: "color:{MUTED};", "Sentiment" }
            b { style: "color:{color}; font-variant-numeric:tabular-nums;", "{main}" }
            if !detail.is_empty() {
                span { style: "color:{MUTED}; font-size:0.78em; font-variant-numeric:tabular-nums;", "{detail}" }
            }
        }
    }
}

/// One-line live reading for the bot form, beside the gate's thresholds.
#[component]
pub fn SentimentReadout(min_index: Option<f64>, max_index: Option<f64>) -> Element {
    let (data, status) = use_sentiment();
    let value = data.read().clone();
    let Some(v) = value else {
        let msg = if status.read().is_empty() { "Loading the current reading…".to_string() } else { format!("Current reading unavailable: {}", status.read()) };
        return rsx! { div { style: "color:{MUTED}; font-size:0.8rem;", "{msg}" } };
    };
    let Some(reading) = num(&v, "value") else {
        return rsx! { div { style: "color:#fca5a5; font-size:0.8rem;", "The index is unavailable right now." } };
    };
    let trading = v.get("trading").cloned().unwrap_or(Value::Null);
    let blocked = min_index.is_some_and(|m| reading < m) || max_index.is_some_and(|m| reading > m);
    rsx! {
        div { style: "display:flex; gap:0.75rem; align-items:center; flex-wrap:wrap; font-size:0.82rem; color:{INK};",
            span { "Now: " b { style: "color:{tone_color(reading)};", "{reading:.0}" } " ({label_text(&text(&v, \"label\"))})" }
            span { style: "color:{MUTED};", "confidence {num(&trading, \"confidence\").unwrap_or(0.0):.0} · {crowding_text(&text(&trading, \"crowding\")).to_lowercase()}" }
            if min_index.is_some() || max_index.is_some() {
                span { style: if blocked { "color:#fde68a; font-weight:600;" } else { "color:#9edcff; font-weight:600;" },
                    if blocked { "Your band would hold entries right now" } else { "Your band would allow entries right now" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_follow_the_bands() {
        assert_eq!(tone_color(10.0), FEAR);
        assert_eq!(tone_color(50.0), NEUTRAL);
        assert_eq!(tone_color(75.0), GREED);
    }

    #[test]
    fn sparkline_spans_the_box_and_inverts_y() {
        let pts = sparkline_points(&[(0, 0.0), (50, 50.0), (100, 100.0)], 200.0, 80.0);
        assert_eq!(pts, vec![(0.0, 80.0), (100.0, 40.0), (200.0, 0.0)]);
        assert!(sparkline_points(&[(0, 1.0)], 200.0, 80.0).is_empty());
    }

    #[test]
    fn raw_values_carry_their_units() {
        assert_eq!(raw_text(Some(12.345), "pct"), "+12.3%");
        assert_eq!(raw_text(Some(1.5), "bps"), "+1.50 bps");
        assert_eq!(raw_text(None, "pct"), "—");
    }
}
