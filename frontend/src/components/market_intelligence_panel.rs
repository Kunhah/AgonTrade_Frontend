//! The derivatives board: the Markets workspace's landing panel.
//!
//! One wide, sortable matrix of every symbol the deployment's collector
//! records — price, open interest, funding, liquidations and top-of-book —
//! with a "what stands out" list above it and a per-symbol drill-down below.
//!
//! Served by `GET /api/market-intelligence/overview` on the bot. Recorded
//! series and live venue figures arrive side by side, and the panel keeps them
//! visibly distinct: a recorded value that is missing says so, it is never
//! filled in from the live ticker.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

use crate::utils::http::rest_json;

const WINDOWS: [(u64, &str); 4] = [(15, "15m"), (60, "1h"), (240, "4h"), (1440, "24h")];
const AUTO_REFRESH_MS: u32 = 60_000;
const NOTABLE_LIMIT: usize = 8;

// ----- API shape -------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Overview {
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub live_source: String,
    #[serde(default)]
    pub window_minutes: u64,
    #[serde(default)]
    pub generated_at_ms: i64,
    #[serde(default)]
    pub symbols: Vec<SymbolRow>,
    #[serde(default)]
    pub disclaimer: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct SymbolRow {
    #[serde(default)]
    pub symbol: String,
    pub price: Option<Price>,
    pub open_interest: Option<OpenInterest>,
    pub funding: Option<Funding>,
    pub microstructure: Option<Microstructure>,
    #[serde(default)]
    pub liquidations: Liquidations,
    #[serde(default)]
    pub readings: Vec<Reading>,
    #[serde(default)]
    pub coverage: Coverage,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Price {
    pub last: f64,
    pub change_24h_pct: f64,
    #[serde(default)]
    pub high_24h: f64,
    #[serde(default)]
    pub low_24h: f64,
    #[serde(default)]
    pub quote_volume_24h: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Point {
    pub t: i64,
    pub v: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct OpenInterest {
    pub value: f64,
    pub value_usd: Option<f64>,
    #[serde(default)]
    pub observed_at_ms: i64,
    pub change_24h_pct: Option<f64>,
    pub change_7d_pct: Option<f64>,
    pub oi_to_volume: Option<f64>,
    #[serde(default)]
    pub history: Vec<Point>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Funding {
    pub rate_bps: f64,
    #[serde(default)]
    pub observed_at_ms: i64,
    pub interval_hours: Option<f64>,
    pub annualized_pct: Option<f64>,
    pub avg_7d_bps: Option<f64>,
    pub predicted_bps: Option<f64>,
    pub next_funding_ms: Option<i64>,
    #[serde(default)]
    pub history: Vec<Point>,
}

impl Funding {
    /// The live predicted rate when the venue answered, else the last print.
    fn current_bps(&self) -> f64 {
        self.predicted_bps.unwrap_or(self.rate_bps)
    }

    /// `current_bps` as a yearly percentage at the recorded interval.
    fn current_apr(&self) -> f64 {
        let hours = self.interval_hours.unwrap_or(8.0).max(1.0);
        self.current_bps() / 100.0 * (24.0 / hours) * 365.0
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Microstructure {
    pub spread_bps: Option<f64>,
    pub top_imbalance: Option<f64>,
    pub order_flow_imbalance: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Bucket {
    #[serde(default)]
    pub start_ms: i64,
    #[serde(default)]
    pub long_usd: f64,
    #[serde(default)]
    pub short_usd: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Liquidations {
    #[serde(default)]
    pub long_usd: f64,
    #[serde(default)]
    pub short_usd: f64,
    #[serde(default)]
    pub events: usize,
    #[serde(default)]
    pub largest_usd: f64,
    #[serde(default)]
    pub buckets: Vec<Bucket>,
    #[serde(default)]
    pub window_partial: bool,
}

impl Liquidations {
    fn total(&self) -> f64 {
        self.long_usd + self.short_usd
    }

    fn long_share(&self) -> Option<f64> {
        let total = self.total();
        (total > 0.0).then(|| self.long_usd / total)
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Reading {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub notability: String,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub evidence: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Coverage {
    #[serde(default)]
    pub open_interest_available: bool,
    #[serde(default)]
    pub liquidations_available: bool,
    pub open_interest_age_seconds: Option<i64>,
    pub liquidation_age_seconds: Option<i64>,
    pub funding_age_seconds: Option<i64>,
    pub microstructure_age_seconds: Option<i64>,
    pub open_interest_since_ms: Option<i64>,
    #[serde(default)]
    pub price_available: bool,
}

// ----- Sorting ---------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Symbol,
    Price24h,
    OiUsd,
    Oi24h,
    Oi7d,
    OiToVolume,
    Funding,
    FundingApr,
    LongLiq,
    ShortLiq,
    LongShare,
    Events,
    Spread,
    Flow,
}

impl SortKey {
    pub fn value(self, row: &SymbolRow) -> Option<f64> {
        let oi = row.open_interest.as_ref();
        let funding = row.funding.as_ref();
        let micro = row.microstructure.as_ref();
        match self {
            SortKey::Symbol => None,
            SortKey::Price24h => row.price.as_ref().map(|p| p.change_24h_pct),
            SortKey::OiUsd => oi.and_then(|o| o.value_usd),
            SortKey::Oi24h => oi.and_then(|o| o.change_24h_pct),
            SortKey::Oi7d => oi.and_then(|o| o.change_7d_pct),
            SortKey::OiToVolume => oi.and_then(|o| o.oi_to_volume),
            SortKey::Funding => funding.map(Funding::current_bps),
            SortKey::FundingApr => funding.map(Funding::current_apr),
            SortKey::LongLiq => Some(row.liquidations.long_usd),
            SortKey::ShortLiq => Some(row.liquidations.short_usd),
            SortKey::LongShare => row.liquidations.long_share(),
            SortKey::Events => Some(row.liquidations.events as f64),
            SortKey::Spread => micro.and_then(|m| m.spread_bps),
            SortKey::Flow => micro.and_then(|m| m.order_flow_imbalance),
        }
    }
}

/// Sort rows in place. Missing values always sink to the bottom, whichever
/// direction is chosen, so "not recorded" never masquerades as an extreme.
pub fn sort_rows(rows: &mut [SymbolRow], key: SortKey, descending: bool) {
    if key == SortKey::Symbol {
        rows.sort_by(|a, b| a.symbol.cmp(&b.symbol));
        if descending {
            rows.reverse();
        }
        return;
    }
    rows.sort_by(|a, b| match (key.value(a), key.value(b)) {
        (Some(x), Some(y)) => {
            let order = x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal);
            if descending { order.reverse() } else { order }
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.symbol.cmp(&b.symbol),
    });
}

// ----- Formatting ------------------------------------------------------------

pub fn compact(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude >= 1_000_000_000.0 {
        format!("{:.2}B", value / 1_000_000_000.0)
    } else if magnitude >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if magnitude >= 1_000.0 {
        format!("{:.1}K", value / 1_000.0)
    } else {
        format!("{value:.0}")
    }
}

fn usd(value: f64) -> String {
    format!("${}", compact(value))
}

fn price_label(value: f64) -> String {
    if value >= 1_000.0 {
        format!("{value:.1}")
    } else if value >= 1.0 {
        format!("{value:.3}")
    } else {
        format!("{value:.6}")
    }
}

fn signed_pct(value: f64) -> String {
    format!("{value:+.2}%")
}

pub fn age_label(seconds: i64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else if seconds < 2 * 86_400 {
        format!("{}h", seconds / 3600)
    } else {
        format!("{}d", seconds / 86_400)
    }
}

const DASH: &str = "—";

/// Cell background for a signed value: green up, red down, intensity scaled
/// to `cap`. The same scale is used in every column it appears in.
pub fn heat(value: f64, cap: f64) -> String {
    if !value.is_finite() || cap <= 0.0 {
        return String::new();
    }
    let alpha = (value.abs() / cap).min(1.0) * 0.42;
    if alpha < 0.03 {
        return String::new();
    }
    if value > 0.0 {
        format!("background: rgba(16,185,129,{alpha:.2});")
    } else {
        format!("background: rgba(239,68,68,{alpha:.2});")
    }
}

fn tone_color(tone: &str) -> &'static str {
    match tone {
        "long" => "#6ee7b7",
        "short" => "#fca5a5",
        "data" => "#fcd34d",
        _ => "#93c5fd",
    }
}

fn notability_badge(notability: &str) -> &'static str {
    match notability {
        "high" => "background:rgba(239,68,68,.18); color:#fecaca; border:1px solid rgba(239,68,68,.45);",
        "medium" => "background:rgba(245,158,11,.14); color:#fde68a; border:1px solid rgba(245,158,11,.4);",
        _ => "background:rgba(148,163,184,.12); color:#cbd5e1; border:1px solid rgba(148,163,184,.3);",
    }
}

/// Freshness of the slowest recorded series, as a colour and a label.
fn freshness(coverage: &Coverage) -> (&'static str, String) {
    let ages = [
        coverage.open_interest_age_seconds.map(|age| (age, 3 * 3600)),
        coverage.liquidation_age_seconds.map(|age| (age, 12 * 3600)),
        coverage.funding_age_seconds.map(|age| (age, 17 * 3600)),
    ];
    let recorded: Vec<(i64, i64)> = ages.into_iter().flatten().collect();
    if recorded.is_empty() {
        return ("#64748b", "No recorded series".to_string());
    }
    let stale = recorded.iter().filter(|(age, limit)| age > limit).count();
    let label = format!(
        "OI {} · liq {} · funding {}",
        coverage.open_interest_age_seconds.map(age_label).unwrap_or_else(|| DASH.into()),
        coverage.liquidation_age_seconds.map(age_label).unwrap_or_else(|| DASH.into()),
        coverage.funding_age_seconds.map(age_label).unwrap_or_else(|| DASH.into()),
    );
    if stale == 0 && recorded.len() == 3 {
        ("#34d399", label)
    } else if stale < recorded.len() {
        ("#fbbf24", label)
    } else {
        ("#f87171", label)
    }
}

// ----- Small charts ----------------------------------------------------------

fn polyline(values: &[f64], width: f64, height: f64, pad: f64) -> Option<String> {
    if values.len() < 2 {
        return None;
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if (max - min).abs() < f64::EPSILON { 1.0 } else { max - min };
    Some(
        values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = pad + (width - 2.0 * pad) * i as f64 / (values.len() - 1) as f64;
                let y = pad + (height - 2.0 * pad) * (1.0 - (v - min) / span);
                format!("{x:.1},{y:.1}")
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[component]
fn Sparkline(values: Vec<f64>, label: String, #[props(default = 90.0)] width: f64, #[props(default = 22.0)] height: f64) -> Element {
    let Some(points) = polyline(&values, width, height, 2.0) else {
        return rsx! { span { style: "color:#64748b; font-size:.72rem;", "building" } };
    };
    let rising = values.last() >= values.first();
    let stroke = if rising { "#34d399" } else { "#f87171" };
    rsx! {
        svg {
            view_box: "0 0 {width} {height}",
            width: "{width}",
            height: "{height}",
            role: "img",
            "aria-label": "{label}",
            title { "{label}" }
            polyline {
                points: "{points}",
                fill: "none",
                stroke: "{stroke}",
                stroke_width: "1.5",
                stroke_linejoin: "round",
            }
        }
    }
}

/// Signed bars around a zero line (funding prints).
#[component]
fn SignedBars(values: Vec<f64>, label: String, #[props(default = 90.0)] width: f64, #[props(default = 22.0)] height: f64) -> Element {
    if values.is_empty() {
        return rsx! { span { style: "color:#64748b; font-size:.72rem;", "{DASH}" } };
    }
    let peak = values.iter().map(|v| v.abs()).fold(0.0_f64, f64::max).max(1e-9);
    let slot = width / values.len() as f64;
    let mid = height / 2.0;
    let bars: Vec<(f64, f64, f64, &str)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let h = (v.abs() / peak * (mid - 1.0)).max(0.6);
            let y = if *v >= 0.0 { mid - h } else { mid };
            (i as f64 * slot + 0.5, y, h, if *v >= 0.0 { "#34d399" } else { "#f87171" })
        })
        .collect();
    let bar_width = (slot - 1.0).max(0.8);
    rsx! {
        svg {
            view_box: "0 0 {width} {height}",
            width: "{width}",
            height: "{height}",
            role: "img",
            "aria-label": "{label}",
            title { "{label}" }
            line { x1: "0", x2: "{width}", y1: "{mid}", y2: "{mid}", stroke: "rgba(148,163,184,.35)", stroke_width: "0.5" }
            for (x, y, h, fill) in bars.into_iter() {
                rect { x: "{x:.1}", y: "{y:.1}", width: "{bar_width:.1}", height: "{h:.1}", fill: "{fill}" }
            }
        }
    }
}

/// Liquidation timeline: longs stacked above the axis, shorts below.
#[component]
fn LiquidationBars(buckets: Vec<Bucket>, label: String, #[props(default = 90.0)] width: f64, #[props(default = 22.0)] height: f64) -> Element {
    let peak = buckets
        .iter()
        .map(|b| b.long_usd.max(b.short_usd))
        .fold(0.0_f64, f64::max);
    if buckets.is_empty() || peak <= 0.0 {
        return rsx! { span { style: "color:#64748b; font-size:.72rem;", "none" } };
    }
    let slot = width / buckets.len() as f64;
    let mid = height / 2.0;
    let bar_width = (slot - 1.0).max(0.8);
    let bars: Vec<(f64, f64, f64)> = buckets
        .iter()
        .enumerate()
        .map(|(i, b)| {
            (
                i as f64 * slot + 0.5,
                b.long_usd / peak * (mid - 0.5),
                b.short_usd / peak * (mid - 0.5),
            )
        })
        .collect();
    rsx! {
        svg {
            view_box: "0 0 {width} {height}",
            width: "{width}",
            height: "{height}",
            role: "img",
            "aria-label": "{label}",
            title { "{label}" }
            for (x, long_h, short_h) in bars.into_iter() {
                rect { x: "{x:.1}", y: "{mid - long_h:.1}", width: "{bar_width:.1}", height: "{long_h:.1}", fill: "#f87171" }
                rect { x: "{x:.1}", y: "{mid:.1}", width: "{bar_width:.1}", height: "{short_h:.1}", fill: "#60a5fa" }
            }
        }
    }
}

// ----- Panel -----------------------------------------------------------------

const TH: &str = "padding:.4rem .5rem; text-align:right; font-weight:650; color:#94a3b8; font-size:.72rem; white-space:nowrap; cursor:pointer; user-select:none; border-bottom:1px solid rgba(148,163,184,.2);";
const TH_GROUP: &str = "padding:.3rem .5rem; text-align:center; font-weight:700; color:#cbd5e1; font-size:.68rem; letter-spacing:.06em; text-transform:uppercase; border-bottom:1px solid rgba(148,163,184,.12); border-left:1px solid rgba(148,163,184,.12);";
const TD: &str = "padding:.38rem .5rem; text-align:right; white-space:nowrap; font-variant-numeric:tabular-nums;";
const GROUP_EDGE: &str = "border-left:1px solid rgba(148,163,184,.12);";

#[component]
pub fn MarketIntelligencePanel() -> Element {
    let mut window = use_signal(|| 60_u64);
    let mut auto_refresh = use_signal(|| true);
    let mut sort = use_signal(|| (SortKey::OiUsd, true));
    let mut selected = use_signal(|| Option::<String>::None);

    let mut overview = use_resource(move || async move {
        let minutes = window();
        rest_json::<Overview>(
            "GET",
            &format!("/api/market-intelligence/overview?window_minutes={minutes}"),
            None,
        )
        .await
    });

    #[cfg(target_arch = "wasm32")]
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(AUTO_REFRESH_MS).await;
            if *auto_refresh.peek() {
                overview.restart();
            }
        }
    });

    // Keep the last good response on screen while a refresh is in flight.
    let mut last_good = use_signal(Overview::default);
    let mut error = use_signal(String::new);
    use_effect(move || match &*overview.read() {
        Some(Ok(response)) => {
            last_good.set(response.clone());
            error.set(String::new());
        }
        Some(Err(message)) => error.set(message.clone()),
        None => {}
    });
    let loading = overview.read().is_none();

    let data = last_good.read().clone();
    let (sort_key, descending) = *sort.read();
    let mut rows = data.symbols.clone();
    sort_rows(&mut rows, sort_key, descending);

    // Board-wide aggregates.
    let total_oi: f64 = rows.iter().filter_map(|r| r.open_interest.as_ref()?.value_usd).sum();
    let long_total: f64 = rows.iter().map(|r| r.liquidations.long_usd).sum();
    let short_total: f64 = rows.iter().map(|r| r.liquidations.short_usd).sum();
    let liq_total = long_total + short_total;
    let long_share_all = if liq_total > 0.0 { long_total / liq_total } else { 0.5 };
    let weighted_apr = {
        let (sum, weight) = rows.iter().fold((0.0, 0.0), |(sum, weight), r| {
            match (r.funding.as_ref(), r.open_interest.as_ref().and_then(|o| o.value_usd)) {
                (Some(f), Some(w)) => (sum + f.current_apr() * w, weight + w),
                _ => (sum, weight),
            }
        });
        (weight > 0.0).then(|| sum / weight)
    };
    let mut notable: Vec<(String, Reading)> = rows
        .iter()
        .flat_map(|r| r.readings.iter().filter(|x| x.tone != "data").map(|x| (r.symbol.clone(), x.clone())))
        .collect();
    let rank = |n: &str| match n {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    };
    notable.sort_by_key(|(_, reading)| rank(&reading.notability));
    let notable_count = notable.len();
    notable.truncate(NOTABLE_LIMIT);
    let data_warnings: Vec<(String, Reading)> = rows
        .iter()
        .flat_map(|r| r.readings.iter().filter(|x| x.tone == "data").map(|x| (r.symbol.clone(), x.clone())))
        .collect();
    let window_minutes = data.window_minutes.max(1);
    let window_text = WINDOWS
        .iter()
        .find(|(minutes, _)| *minutes == window_minutes)
        .map(|(_, label)| label.to_string())
        .unwrap_or_else(|| format!("{window_minutes}m"));
    let updated = updated_label(data.generated_at_ms);

    let selected_row = selected
        .read()
        .as_ref()
        .and_then(|symbol| rows.iter().find(|r| &r.symbol == symbol).cloned());

    let header = move |label: &'static str, key: SortKey, title: &'static str| {
        let (current, desc) = *sort.read();
        let arrow = if current == key { if desc { " ▾" } else { " ▴" } } else { "" };
        rsx! {
            th {
                style: if key == SortKey::Symbol { format!("{TH} text-align:left;") } else { TH.to_string() },
                title: "{title}",
                onclick: move |_| {
                    let (current, desc) = *sort.peek();
                    sort.set(if current == key { (key, !desc) } else { (key, key != SortKey::Symbol) });
                },
                "{label}{arrow}"
            }
        }
    };

    rsx! {
        section { class: "dex-research-card", style: "margin-top:12px;",
            // ---- Header and controls ----
            div { style: "display:flex; align-items:flex-start; justify-content:space-between; gap:1rem; flex-wrap:wrap;",
                div {
                    span { style: "color:#93c5fd; font-size:.72rem; font-weight:750; letter-spacing:.07em; text-transform:uppercase;", "Market intelligence · recorded + live" }
                    h2 { style: "margin:.25rem 0; font-size:1.1rem; color:#f8fafc;", "Derivatives board" }
                    p { style: "margin:0; color:var(--text-muted); font-size:.82rem; max-width:80ch; line-height:1.45;",
                        "Positioning and forced flow for every market the collector records. Open interest, settled funding and liquidations are this deployment's own recordings; price, turnover and predicted funding are live Binance figures. Click a column to sort, a row to drill down."
                    }
                }
                div { style: "display:flex; gap:.4rem; align-items:center; flex-wrap:wrap;",
                    div { role: "group", "aria-label": "Liquidation window", style: "display:flex; gap:.25rem;",
                        for (minutes, label) in WINDOWS.iter() {
                            button {
                                r#type: "button",
                                class: if *window.read() == *minutes { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                "aria-pressed": *window.read() == *minutes,
                                onclick: {
                                    let minutes = *minutes;
                                    move |_| window.set(minutes)
                                },
                                "{label}"
                            }
                        }
                    }
                    label { style: "display:flex; align-items:center; gap:.3rem; font-size:.78rem; color:var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: *auto_refresh.read(),
                            onchange: move |event| auto_refresh.set(event.checked()),
                        }
                        "Auto 60s"
                    }
                    button {
                        r#type: "button",
                        class: "dex-workspace-tab",
                        disabled: loading,
                        onclick: move |_| overview.restart(),
                        i { class: "fas fa-refresh", style: "margin-right:.35rem;" }
                        if loading { "Refreshing…" } else { "Refresh" }
                    }
                }
            }

            if !error.read().is_empty() {
                p { style: "margin:.7rem 0 0; color:#fca5a5; font-size:.84rem;", "{error}" }
            }

            if data.success {
                // ---- Summary strip ----
                div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(170px,1fr)); gap:.6rem; margin-top:.9rem;",
                    SummaryTile { label: "Markets covered", value: format!("{}", rows.len()), detail: format!("{} with live price · updated {updated}", rows.iter().filter(|r| r.coverage.price_available).count()) }
                    SummaryTile { label: "Open interest", value: if total_oi > 0.0 { usd(total_oi) } else { DASH.to_string() }, detail: "sum across the board, at live price".to_string() }
                    div { style: "padding:.65rem .75rem; border:1px solid rgba(148,163,184,.16); border-radius:10px; background:rgba(2,6,23,.35);",
                        span { style: "display:block; color:var(--text-muted); font-size:.72rem;", "Liquidations · last {window_text}" }
                        strong { style: "display:block; font-size:1.05rem; margin:.15rem 0;", "{usd(liq_total)}" }
                        div { style: "display:flex; height:6px; border-radius:3px; overflow:hidden; background:rgba(148,163,184,.2);",
                            title: "Longs {usd(long_total)} · shorts {usd(short_total)}",
                            if liq_total > 0.0 {
                                div { style: "width:{long_share_all * 100.0:.1}%; background:#f87171;" }
                                div { style: "flex:1; background:#60a5fa;" }
                            }
                        }
                        span { style: "display:block; color:var(--text-muted); font-size:.7rem; margin-top:.25rem;",
                            span { style: "color:#fca5a5;", "longs {usd(long_total)}" }
                            " · "
                            span { style: "color:#93c5fd;", "shorts {usd(short_total)}" }
                        }
                    }
                    SummaryTile {
                        label: "Funding, OI-weighted",
                        value: weighted_apr.map(|v| format!("{v:+.1}% APR")).unwrap_or_else(|| DASH.to_string()),
                        detail: "positive: longs pay shorts".to_string(),
                    }
                    SummaryTile { label: "Readings", value: format!("{notable_count}"), detail: format!("{} coverage warnings", data_warnings.len()) }
                }

                // ---- What stands out ----
                div { style: "margin-top:.9rem;",
                    h3 { style: "margin:0 0 .45rem; font-size:.86rem; color:#e2e8f0;", "What stands out" }
                    if notable.is_empty() {
                        p { style: "margin:0; color:var(--text-muted); font-size:.8rem;", "Nothing unusual across the board in this window: open interest, funding and liquidations are within their normal ranges." }
                    } else {
                        div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(300px,1fr)); gap:.45rem;",
                            for (symbol, reading) in notable.into_iter() {
                                button {
                                    r#type: "button",
                                    style: "text-align:left; padding:.5rem .6rem; border:1px solid rgba(148,163,184,.16); border-left:3px solid {tone_color(&reading.tone)}; border-radius:8px; background:rgba(2,6,23,.3); color:inherit; cursor:pointer; font:inherit;",
                                    onclick: {
                                        let symbol = symbol.clone();
                                        move |_| selected.set(Some(symbol.clone()))
                                    },
                                    div { style: "display:flex; gap:.4rem; align-items:center; margin-bottom:.2rem;",
                                        span { style: "font-size:.64rem; padding:.05rem .35rem; border-radius:999px; text-transform:uppercase; letter-spacing:.05em; {notability_badge(&reading.notability)}", "{reading.notability}" }
                                        strong { style: "font-size:.78rem;", "{symbol}" }
                                    }
                                    span { style: "display:block; font-size:.8rem; line-height:1.35;", "{reading.headline}" }
                                    span { style: "display:block; font-size:.72rem; color:var(--text-muted); margin-top:.15rem;", "{reading.evidence}" }
                                }
                            }
                        }
                    }
                    if !data_warnings.is_empty() {
                        details { style: "margin-top:.45rem; font-size:.76rem; color:#fcd34d;",
                            summary { style: "cursor:pointer;", "{data_warnings.len()} coverage warnings" }
                            ul { style: "margin:.3rem 0 0; padding-left:1.1rem; color:var(--text-muted);",
                                for (symbol, reading) in data_warnings.into_iter() {
                                    li { "{symbol}: {reading.evidence}" }
                                }
                            }
                        }
                    }
                }

                // ---- The board ----
                div { style: "margin-top:.9rem; overflow-x:auto; border:1px solid rgba(148,163,184,.16); border-radius:10px;",
                    table { style: "width:100%; border-collapse:collapse; font-size:.8rem;",
                        thead {
                            tr {
                                th { style: "{TH_GROUP} border-left:none;", colspan: "1", "" }
                                th { style: TH_GROUP, colspan: "2", "Price" }
                                th { style: TH_GROUP, colspan: "5", "Open interest" }
                                th { style: TH_GROUP, colspan: "3", "Funding" }
                                th { style: TH_GROUP, colspan: "5", "Liquidations · {window_text}" }
                                th { style: TH_GROUP, colspan: "3", "Book" }
                                th { style: TH_GROUP, colspan: "1", "Data" }
                            }
                            tr {
                                {header("Market", SortKey::Symbol, "Sort by symbol")}
                                th { style: "{TH} {GROUP_EDGE} cursor:default;", "Last" }
                                {header("24h", SortKey::Price24h, "Live 24h price change")}
                                {header("OI $", SortKey::OiUsd, "Recorded open interest at the live price")}
                                {header("24h", SortKey::Oi24h, "Open-interest change over 24h")}
                                {header("7d", SortKey::Oi7d, "Open-interest change over 7 days")}
                                th { style: "{TH} cursor:default;", "7d trend" }
                                {header("OI/Vol", SortKey::OiToVolume, "Open interest divided by 24h turnover — higher means more crowded")}
                                {header("Now", SortKey::Funding, "Live predicted funding for the next settlement, bps per interval")}
                                {header("APR", SortKey::FundingApr, "Current funding as a yearly rate")}
                                th { style: "{TH} cursor:default;", "Last 21" }
                                {header("Longs", SortKey::LongLiq, "Long positions force-closed")}
                                {header("Shorts", SortKey::ShortLiq, "Short positions force-closed")}
                                {header("Long %", SortKey::LongShare, "Share of liquidated notional that was long")}
                                {header("Events", SortKey::Events, "Force-orders recorded")}
                                th { style: "{TH} cursor:default;", "Timeline" }
                                {header("Spread", SortKey::Spread, "Top-of-book spread, bps")}
                                th { style: "{TH} cursor:default;", title: "Share of displayed top-of-book size on the bid", "Bid %" }
                                {header("Flow", SortKey::Flow, "Aggressive buy minus sell volume, −1 to +1")}
                                th { style: "{TH} {GROUP_EDGE} cursor:default;", "Age" }
                            }
                        }
                        tbody {
                            for row in rows.iter().cloned() {
                                BoardRow {
                                    key: "{row.symbol}",
                                    selected: selected.read().as_deref() == Some(row.symbol.as_str()),
                                    window_text: window_text.clone(),
                                    on_select: move |symbol: String| {
                                        let same = selected.peek().as_deref() == Some(symbol.as_str());
                                        selected.set(if same { None } else { Some(symbol) });
                                    },
                                    row,
                                }
                            }
                        }
                    }
                }
                div { style: "display:flex; gap:1rem; flex-wrap:wrap; margin-top:.4rem; font-size:.7rem; color:var(--text-muted);",
                    span { span { style: "color:#f87171;", "■" } " longs liquidated (above axis)" }
                    span { span { style: "color:#60a5fa;", "■" } " shorts liquidated (below axis)" }
                    span { "Cell shading: green up, red down, deeper = larger move" }
                    span { "“building”: the collector has not recorded enough history yet" }
                }

                if let Some(row) = selected_row {
                    SymbolDetail { row, window_text: window_text.clone(), on_close: move |_| selected.set(None) }
                }

                p { style: "margin:.75rem 0 0; color:var(--text-muted); font-size:.72rem; line-height:1.45;",
                    "{data.disclaimer} Sources: {data.source}; {data.live_source}."
                }
            } else if loading {
                p { style: "margin:.9rem 0 0; color:var(--text-muted); font-size:.84rem;", "Loading the board…" }
            }
        }
    }
}

fn updated_label(generated_at_ms: i64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        if generated_at_ms > 0 {
            let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(generated_at_ms as f64));
            return format!("{:02}:{:02}:{:02}", date.get_hours(), date.get_minutes(), date.get_seconds());
        }
    }
    let _ = generated_at_ms;
    DASH.to_string()
}

#[component]
fn SummaryTile(label: String, value: String, detail: String) -> Element {
    rsx! {
        div { style: "padding:.65rem .75rem; border:1px solid rgba(148,163,184,.16); border-radius:10px; background:rgba(2,6,23,.35);",
            span { style: "display:block; color:var(--text-muted); font-size:.72rem;", "{label}" }
            strong { style: "display:block; font-size:1.05rem; margin:.15rem 0;", "{value}" }
            span { style: "display:block; color:var(--text-muted); font-size:.7rem;", "{detail}" }
        }
    }
}

#[component]
fn BoardRow(row: SymbolRow, selected: bool, window_text: String, on_select: EventHandler<String>) -> Element {
    let price = row.price.as_ref();
    let oi = row.open_interest.as_ref();
    let funding = row.funding.as_ref();
    let micro = row.microstructure.as_ref();
    let liq = &row.liquidations;
    let (fresh_color, fresh_label) = freshness(&row.coverage);
    let top_tone = row.readings.iter().find(|r| r.tone != "data").map(|r| tone_color(&r.tone));
    let oi_values: Vec<f64> = oi.map(|o| o.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let funding_values: Vec<f64> = funding.map(|f| f.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let row_style = if selected {
        "cursor:pointer; background:rgba(59,130,246,.14); border-top:1px solid rgba(148,163,184,.08);"
    } else {
        "cursor:pointer; border-top:1px solid rgba(148,163,184,.08);"
    };
    let symbol = row.symbol.clone();
    let opt = |value: Option<f64>, f: fn(f64) -> String| value.map(f).unwrap_or_else(|| DASH.to_string());
    let base = row.symbol.trim_end_matches("USDT").to_string();
    let oi_title = oi.map(|o| format!("{} coins", compact(o.value))).unwrap_or_default();
    let funding_title = funding
        .map(|f| {
            let avg = f.avg_7d_bps.map(|v| format!("{v:+.2} bps")).unwrap_or_else(|| DASH.into());
            format!("last settled {:+.2} bps · 7d avg {avg}", f.rate_bps)
        })
        .unwrap_or_default();

    rsx! {
        tr {
            style: "{row_style}",
            tabindex: "0",
            "aria-selected": selected,
            onclick: move |_| on_select.call(symbol.clone()),
            onkeydown: {
                let symbol = row.symbol.clone();
                move |event: KeyboardEvent| {
                    if event.key() == Key::Enter {
                        on_select.call(symbol.clone());
                    }
                }
            },
            td { style: "{TD} text-align:left; font-weight:700;",
                if let Some(color) = top_tone {
                    span { style: "display:inline-block; width:6px; height:6px; border-radius:50%; background:{color}; margin-right:.35rem; vertical-align:middle;", title: "Has a notable reading" }
                }
                "{base}"
            }
            // Price
            td { style: "{TD} {GROUP_EDGE}", { opt(price.map(|p| p.last), price_label) } }
            td { style: "{TD} {heat(price.map(|p| p.change_24h_pct).unwrap_or(0.0), 8.0)}", { opt(price.map(|p| p.change_24h_pct), signed_pct) } }
            // Open interest
            td { style: "{TD} {GROUP_EDGE}", title: "{oi_title}",
                { opt(oi.and_then(|o| o.value_usd), usd) }
            }
            td { style: "{TD} {heat(oi.and_then(|o| o.change_24h_pct).unwrap_or(0.0), 10.0)}",
                { oi.and_then(|o| o.change_24h_pct).map(signed_pct).unwrap_or_else(|| if oi.is_some() { "building".into() } else { DASH.into() }) }
            }
            td { style: "{TD} {heat(oi.and_then(|o| o.change_7d_pct).unwrap_or(0.0), 25.0)}",
                { oi.and_then(|o| o.change_7d_pct).map(signed_pct).unwrap_or_else(|| if oi.is_some() { "building".into() } else { DASH.into() }) }
            }
            td { style: TD, Sparkline { values: oi_values, label: format!("{} open interest, last 7 days", row.symbol) } }
            td { style: "{TD} {heat(oi.and_then(|o| o.oi_to_volume).unwrap_or(0.0), 3.0)}", { opt(oi.and_then(|o| o.oi_to_volume), |v| format!("{v:.2}×")) } }
            // Funding
            td { style: "{TD} {GROUP_EDGE} {heat(funding.map(|f| f.current_bps()).unwrap_or(0.0), 5.0)}",
                title: "{funding_title}",
                { opt(funding.map(Funding::current_bps), |v| format!("{v:+.2}")) }
            }
            td { style: TD, { opt(funding.map(Funding::current_apr), |v| format!("{v:+.1}%")) } }
            td { style: TD, SignedBars { values: funding_values, label: format!("{} settled funding, last 21 prints", row.symbol) } }
            // Liquidations
            td { style: "{TD} {GROUP_EDGE} color:#fca5a5;", "{usd(liq.long_usd)}" }
            td { style: "{TD} color:#93c5fd;", "{usd(liq.short_usd)}" }
            td { style: TD,
                if let Some(share) = liq.long_share() {
                    div { style: "display:flex; align-items:center; gap:.3rem; justify-content:flex-end;",
                        div { style: "width:38px; height:5px; border-radius:3px; overflow:hidden; display:flex; background:#60a5fa;",
                            div { style: "width:{share * 100.0:.0}%; background:#f87171;" }
                        }
                        span { "{share * 100.0:.0}%" }
                    }
                } else {
                    "{DASH}"
                }
            }
            td { style: TD, title: "largest {usd(liq.largest_usd)}", "{liq.events}" }
            td { style: TD, LiquidationBars { buckets: liq.buckets.clone(), label: format!("{} liquidations over the last {window_text}", row.symbol) } }
            // Book
            td { style: "{TD} {GROUP_EDGE}", { opt(micro.and_then(|m| m.spread_bps), |v| format!("{v:.2}")) } }
            td { style: TD, { opt(micro.and_then(|m| m.top_imbalance), |v| format!("{:.0}%", v * 100.0)) } }
            td { style: "{TD} {heat(micro.and_then(|m| m.order_flow_imbalance).unwrap_or(0.0), 1.0)}", { opt(micro.and_then(|m| m.order_flow_imbalance), |v| format!("{v:+.2}")) } }
            // Data
            td { style: "{TD} {GROUP_EDGE}", title: "{fresh_label}",
                span { style: "display:inline-block; width:8px; height:8px; border-radius:50%; background:{fresh_color};" }
                if liq.window_partial {
                    span { style: "margin-left:.3rem; color:#fcd34d; font-size:.68rem;", title: "The window starts before the oldest retained row", "partial" }
                }
            }
        }
    }
}

#[component]
fn SymbolDetail(row: SymbolRow, window_text: String, on_close: EventHandler<()>) -> Element {
    let oi_values: Vec<f64> = row.open_interest.as_ref().map(|o| o.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let funding_values: Vec<f64> = row.funding.as_ref().map(|f| f.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let next_funding = row.funding.as_ref().and_then(|f| f.next_funding_ms).map(countdown_label);
    let coverage = &row.coverage;
    let price = row.price.clone();
    let range = price
        .as_ref()
        .filter(|p| p.high_24h > p.low_24h)
        .map(|p| ((p.last - p.low_24h) / (p.high_24h - p.low_24h)).clamp(0.0, 1.0));
    let series_rows: Vec<(&str, String)> = vec![
        ("Open interest", coverage.open_interest_age_seconds.map(|a| format!("{} ago", age_label(a))).unwrap_or_else(|| "not recorded".into())),
        ("Liquidations", coverage.liquidation_age_seconds.map(|a| format!("{} ago", age_label(a))).unwrap_or_else(|| "not recorded".into())),
        ("Settled funding", coverage.funding_age_seconds.map(|a| format!("{} ago", age_label(a))).unwrap_or_else(|| "not recorded".into())),
        ("Microstructure", coverage.microstructure_age_seconds.map(|a| format!("{} ago", age_label(a))).unwrap_or_else(|| "not recorded".into())),
        ("Live price", if coverage.price_available { "answered".into() } else { "venue did not answer".into() }),
    ];

    rsx! {
        div { style: "margin-top:.9rem; padding:.9rem 1rem; border:1px solid rgba(96,165,250,.32); border-radius:12px; background:linear-gradient(120deg,rgba(30,58,138,.16),rgba(15,23,42,.5));",
            div { style: "display:flex; justify-content:space-between; align-items:baseline; gap:1rem; flex-wrap:wrap;",
                h3 { style: "margin:0; font-size:1rem; color:#f8fafc;", "{row.symbol}" }
                if let Some(p) = price.as_ref() {
                    span { style: "font-size:.82rem; color:var(--text-muted);",
                        "{price_label(p.last)} · 24h {signed_pct(p.change_24h_pct)} · turnover {usd(p.quote_volume_24h)}"
                    }
                }
                button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| on_close.call(()), "Close" }
            }
            if let Some(position) = range {
                div { style: "margin-top:.55rem; font-size:.72rem; color:var(--text-muted);",
                    "Position in 24h range"
                    div { style: "position:relative; height:6px; margin-top:.25rem; border-radius:3px; background:linear-gradient(90deg,rgba(239,68,68,.5),rgba(148,163,184,.3),rgba(16,185,129,.5));",
                        div { style: "position:absolute; left:calc({position * 100.0:.1}% - 4px); top:-3px; width:8px; height:12px; border-radius:2px; background:#f8fafc;" }
                    }
                }
            }

            div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(260px,1fr)); gap:.8rem; margin-top:.8rem;",
                // Readings
                div {
                    h4 { style: "margin:0 0 .4rem; font-size:.8rem; color:#e2e8f0;", "Readings" }
                    if row.readings.is_empty() {
                        p { style: "margin:0; font-size:.78rem; color:var(--text-muted);", "No notable condition in this window." }
                    }
                    for reading in row.readings.iter() {
                        div { style: "margin-bottom:.4rem; padding-left:.5rem; border-left:3px solid {tone_color(&reading.tone)};",
                            span { style: "display:block; font-size:.79rem; line-height:1.35;", "{reading.headline}" }
                            span { style: "display:block; font-size:.71rem; color:var(--text-muted);", "{reading.evidence} · {reading.notability}" }
                        }
                    }
                }
                // Charts
                div {
                    h4 { style: "margin:0 0 .3rem; font-size:.8rem; color:#e2e8f0;", "Open interest, 7 days" }
                    Sparkline { values: oi_values, label: format!("{} open interest, 7 days", row.symbol), width: 260.0, height: 54.0 }
                    h4 { style: "margin:.5rem 0 .3rem; font-size:.8rem; color:#e2e8f0;",
                        "Settled funding, last 21"
                        if let Some(next) = next_funding.as_ref() {
                            span { style: "font-weight:400; color:var(--text-muted);", " · next settles in {next}" }
                        }
                    }
                    SignedBars { values: funding_values, label: format!("{} settled funding", row.symbol), width: 260.0, height: 40.0 }
                }
                div {
                    h4 { style: "margin:0 0 .3rem; font-size:.8rem; color:#e2e8f0;", "Liquidations, last {window_text}" }
                    LiquidationBars { buckets: row.liquidations.buckets.clone(), label: format!("{} liquidations", row.symbol), width: 260.0, height: 54.0 }
                    p { style: "margin:.3rem 0 0; font-size:.72rem; color:var(--text-muted);",
                        "{row.liquidations.events} events · largest {usd(row.liquidations.largest_usd)}"
                    }
                    h4 { style: "margin:.6rem 0 .3rem; font-size:.8rem; color:#e2e8f0;", "Data coverage" }
                    table { style: "font-size:.74rem; border-collapse:collapse;",
                        for (series, status) in series_rows.into_iter() {
                            tr {
                                td { style: "padding:.1rem .6rem .1rem 0; color:var(--text-muted);", "{series}" }
                                td { "{status}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn countdown_label(next_ms: i64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let seconds = ((next_ms as f64 - js_sys::Date::now()) / 1000.0).max(0.0) as i64;
        return format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60);
    }
    #[allow(unreachable_code)]
    {
        let _ = next_ms;
        DASH.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(symbol: &str, oi_usd: Option<f64>) -> SymbolRow {
        SymbolRow {
            symbol: symbol.to_string(),
            open_interest: oi_usd.map(|value_usd| OpenInterest { value: 1.0, value_usd: Some(value_usd), ..Default::default() }),
            ..Default::default()
        }
    }

    #[test]
    fn missing_values_sink_whichever_way_the_board_is_sorted() {
        let mut rows = vec![row("A", None), row("B", Some(2.0)), row("C", Some(5.0))];
        sort_rows(&mut rows, SortKey::OiUsd, true);
        assert_eq!(rows.iter().map(|r| r.symbol.as_str()).collect::<Vec<_>>(), ["C", "B", "A"]);
        sort_rows(&mut rows, SortKey::OiUsd, false);
        assert_eq!(rows.iter().map(|r| r.symbol.as_str()).collect::<Vec<_>>(), ["B", "C", "A"]);
    }

    #[test]
    fn funding_apr_uses_the_recorded_interval() {
        let funding = Funding { rate_bps: 1.0, interval_hours: Some(4.0), ..Default::default() };
        assert!((funding.current_apr() - 0.01 * 6.0 * 365.0).abs() < 1e-9);
        let predicted = Funding { predicted_bps: Some(2.0), ..funding };
        assert!((predicted.current_bps() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn heat_is_signed_and_capped() {
        assert!(heat(5.0, 10.0).contains("16,185,129"));
        assert!(heat(-5.0, 10.0).contains("239,68,68"));
        assert_eq!(heat(100.0, 10.0), heat(10.0, 10.0));
        assert!(heat(0.0, 10.0).is_empty());
    }

    #[test]
    fn the_older_response_shape_still_parses() {
        let body = r#"{"success":true,"window_minutes":60,"symbols":[{"symbol":"BTCUSDT","open_interest":{"value":1.0,"observed_at_ms":1,"change_24h_pct":null},"liquidations":{"long_usd":1,"short_usd":2,"events":3,"window_partial":false},"coverage":{}}],"disclaimer":"x"}"#;
        let parsed: Overview = serde_json::from_str(body).unwrap();
        assert_eq!(parsed.symbols[0].liquidations.events, 3);
        assert!(parsed.symbols[0].readings.is_empty());
    }

    #[test]
    fn compact_handles_negative_and_large_values() {
        assert_eq!(compact(2_500_000.0), "2.50M");
        assert_eq!(compact(-1_500.0), "-1.5K");
        assert_eq!(compact(12.0), "12");
    }
}
