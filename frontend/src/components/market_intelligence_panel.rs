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
//!
//! Markets the collector does not record can be on the board too (`top=`):
//! their open interest and funding are the venue's published history, and the
//! Data column labels them "live" rather than "recorded". Every label goes
//! through `t()`; readings are re-worded here from their `key` and the row's
//! own figures, so they follow the interface language.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
use crate::utils::http::rest_json;

const WINDOWS: [(u64, &str); 4] = [(15, "15m"), (60, "1h"), (240, "4h"), (1440, "24h")];
const AUTO_REFRESH_MS: u32 = 60_000;
const NOTABLE_LIMIT: usize = 8;
/// Board sizes offered; 0 asks for the recorded markets only.
const BOARD_SIZES: [(usize, &str); 3] = [(10, "mi.size.top10"), (20, "mi.size.top20"), (0, "mi.size.recorded")];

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
    /// `recorded` or `venue`; absent when neither answered.
    pub open_interest_source: Option<String>,
    pub funding_source: Option<String>,
}

impl Coverage {
    /// True when the board's positioning figures come from the venue rather
    /// than this deployment's collector.
    fn is_venue(&self) -> bool {
        self.open_interest_source.as_deref() == Some("venue")
            || (self.open_interest_source.is_none() && self.funding_source.as_deref() == Some("venue"))
    }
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
fn freshness(lang: Language, coverage: &Coverage) -> (&'static str, String) {
    let ages = [
        coverage.open_interest_age_seconds.map(|age| (age, 3 * 3600)),
        coverage.liquidation_age_seconds.map(|age| (age, 12 * 3600)),
        coverage.funding_age_seconds.map(|age| (age, 17 * 3600)),
    ];
    let recorded: Vec<(i64, i64)> = ages.into_iter().flatten().collect();
    if recorded.is_empty() {
        return ("#64748b", t(lang, "mi.fresh.none").to_string());
    }
    let stale = recorded.iter().filter(|(age, limit)| age > limit).count();
    let age = |value: Option<i64>| value.map(age_label).unwrap_or_else(|| DASH.into());
    let label = fill(lang, "mi.fresh.label", &[
        ("oi", &age(coverage.open_interest_age_seconds)),
        ("liq", &age(coverage.liquidation_age_seconds)),
        ("funding", &age(coverage.funding_age_seconds)),
    ]);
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
fn Sparkline(lang: Language, values: Vec<f64>, label: String, #[props(default = 90.0)] width: f64, #[props(default = 22.0)] height: f64) -> Element {
    let Some(points) = polyline(&values, width, height, 2.0) else {
        return rsx! { span { style: "color:#64748b; font-size:.72rem;", {t(lang, "mi.building")} } };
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
fn LiquidationBars(lang: Language, buckets: Vec<Bucket>, label: String, #[props(default = 90.0)] width: f64, #[props(default = 22.0)] height: f64) -> Element {
    let peak = buckets
        .iter()
        .map(|b| b.long_usd.max(b.short_usd))
        .fold(0.0_f64, f64::max);
    if buckets.is_empty() || peak <= 0.0 {
        return rsx! { span { style: "color:#64748b; font-size:.72rem;", {t(lang, "mi.none")} } };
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

// ----- Plain-language reading ------------------------------------------------

/// `t()` with `{name}` placeholders filled in.
fn fill(lang: Language, key: &'static str, args: &[(&str, &str)]) -> String {
    args.iter()
        .fold(t(lang, key).to_string(), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}

fn base_symbol(symbol: &str) -> &str {
    symbol.strip_suffix("USDT").unwrap_or(symbol)
}

/// Price and open interest over 24h read together: the textbook four-way
/// split of who is driving a move. Small moves in either read as quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    NewLongs,
    ShortCovering,
    NewShorts,
    LongUnwind,
    Quiet,
}

impl Regime {
    pub fn of(row: &SymbolRow) -> Option<Regime> {
        let price = row.price.as_ref()?.change_24h_pct;
        let oi = row.open_interest.as_ref()?.change_24h_pct?;
        if price.abs() < 1.0 || oi.abs() < 2.0 {
            return Some(Regime::Quiet);
        }
        Some(match (price > 0.0, oi > 0.0) {
            (true, true) => Regime::NewLongs,
            (true, false) => Regime::ShortCovering,
            (false, true) => Regime::NewShorts,
            (false, false) => Regime::LongUnwind,
        })
    }

    fn label(self) -> &'static str {
        match self {
            Regime::NewLongs => "mi.regime.new_longs",
            Regime::ShortCovering => "mi.regime.short_covering",
            Regime::NewShorts => "mi.regime.new_shorts",
            Regime::LongUnwind => "mi.regime.long_unwind",
            Regime::Quiet => "mi.regime.quiet",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Regime::NewLongs => "mi.regime.new_longs_hint",
            Regime::ShortCovering => "mi.regime.short_covering_hint",
            Regime::NewShorts => "mi.regime.new_shorts_hint",
            Regime::LongUnwind => "mi.regime.long_unwind_hint",
            Regime::Quiet => "mi.regime.quiet_hint",
        }
    }

    fn color(self) -> &'static str {
        match self {
            Regime::NewLongs => "#6ee7b7",
            Regime::ShortCovering => "#93c5fd",
            Regime::NewShorts => "#fca5a5",
            Regime::LongUnwind => "#fcd34d",
            Regime::Quiet => "#94a3b8",
        }
    }
}

/// Which side funding says is crowded, at the same thresholds the bot's
/// readings use (per 8h: ≥ 3 bps longs, ≤ −1 bp shorts).
fn crowded_side(funding: &Funding) -> Option<&'static str> {
    let per_8h = funding.current_bps() * 8.0 / funding.interval_hours.unwrap_or(8.0).max(1.0);
    if per_8h >= 3.0 {
        Some("long")
    } else if per_8h <= -1.0 {
        Some("short")
    } else {
        None
    }
}

/// A reading's headline and evidence in the interface language, rebuilt from
/// its key and the row's own figures. Unknown keys keep the server's English.
fn reading_text(lang: Language, row: &SymbolRow, reading: &Reading, window_text: &str) -> (String, String) {
    let symbol = base_symbol(&row.symbol);
    let headline = |key: &'static str| fill(lang, key, &[("symbol", symbol), ("window", window_text)]);
    let oi = row.open_interest.as_ref();
    let funding = row.funding.as_ref();
    let liq = &row.liquidations;
    let localized: Option<(String, String)> = match reading.key.as_str() {
        "oi_price_regime" => (|| {
            let oi_change = oi?.change_24h_pct?;
            let price_change = row.price.as_ref()?.change_24h_pct;
            let key = match (oi_change > 0.0, price_change > 0.0) {
                (true, true) => "mi.read.regime_up_up",
                (true, false) => "mi.read.regime_up_down",
                (false, true) => "mi.read.regime_down_up",
                (false, false) => "mi.read.regime_down_down",
            };
            Some((
                headline(key),
                fill(lang, "mi.ev.oi_price", &[("oi", &format!("{oi_change:+.1}%")), ("price", &format!("{price_change:+.1}%"))]),
            ))
        })(),
        "oi_crowding" => oi.and_then(|o| o.oi_to_volume).map(|ratio| {
            (headline("mi.read.crowding"), fill(lang, "mi.ev.crowding", &[("ratio", &format!("{ratio:.1}"))]))
        }),
        "funding_hot" | "funding_negative" => funding.map(|f| {
            let key = if reading.key == "funding_hot" { "mi.read.funding_hot" } else { "mi.read.funding_negative" };
            let label = if f.predicted_bps.is_some() { t(lang, "mi.funding.predicted") } else { t(lang, "mi.funding.settled") };
            (
                headline(key),
                fill(lang, "mi.ev.funding", &[
                    ("label", label),
                    ("bps", &format!("{:+.2}", f.current_bps())),
                    ("apr", &format!("{:+.0}", f.current_apr())),
                ]),
            )
        }),
        "funding_shift" => funding.and_then(|f| Some((f.predicted_bps?, f.avg_7d_bps?))).map(|(predicted, avg)| {
            (
                headline("mi.read.funding_shift"),
                fill(lang, "mi.ev.funding_shift", &[("predicted", &format!("{predicted:+.2}")), ("avg", &format!("{avg:+.2}"))]),
            )
        }),
        "liquidation_skew" => liq.long_share().map(|long_share| {
            let (key, share) = if long_share >= 0.5 {
                ("mi.read.liq_longs", long_share)
            } else {
                ("mi.read.liq_shorts", 1.0 - long_share)
            };
            (
                headline(key),
                fill(lang, "mi.ev.liq_skew", &[
                    ("share", &format!("{:.0}", share * 100.0)),
                    ("total", &usd(liq.total())),
                    ("window", window_text),
                    ("events", &liq.events.to_string()),
                ]),
            )
        }),
        "liquidation_large" => Some((headline("mi.read.liq_large"), fill(lang, "mi.ev.liq_large", &[("usd", &usd(liq.largest_usd))]))),
        "order_flow" => row.microstructure.as_ref().and_then(|m| m.order_flow_imbalance).map(|flow| {
            let key = if flow > 0.0 { "mi.read.flow_buying" } else { "mi.read.flow_selling" };
            (headline(key), fill(lang, "mi.ev.flow", &[("flow", &format!("{flow:+.2}"))]))
        }),
        "stale_series" => {
            let coverage = &row.coverage;
            let (series, age) = if reading.headline.contains("open interest") {
                ("mi.series.oi", coverage.open_interest_age_seconds)
            } else if reading.headline.contains("liquidations") {
                ("mi.series.liquidations", coverage.liquidation_age_seconds)
            } else {
                ("mi.series.funding", coverage.funding_age_seconds)
            };
            age.map(|age| {
                (
                    fill(lang, "mi.read.stale", &[("symbol", symbol), ("series", t(lang, series))]),
                    fill(lang, "mi.ev.stale", &[("age", &age_label(age))]),
                )
            })
        }
        _ => None,
    };
    localized.unwrap_or_else(|| (reading.headline.clone(), reading.evidence.clone()))
}

fn notability_label(lang: Language, notability: &str) -> &'static str {
    match notability {
        "high" => t(lang, "mi.notability.high"),
        "medium" => t(lang, "mi.notability.medium"),
        _ => t(lang, "mi.notability.low"),
    }
}

fn error_text(lang: Language, raw: &str) -> String {
    if raw.contains("401") || raw.contains("403") {
        t(lang, "mi.error.session").to_string()
    } else if raw.contains("429") {
        t(lang, "mi.error.rate").to_string()
    } else {
        fill(lang, "mi.error.generic", &[("detail", raw)])
    }
}

// ----- Panel -----------------------------------------------------------------

const TH: &str = "padding:.4rem .5rem; text-align:right; font-weight:650; color:#94a3b8; font-size:.72rem; white-space:nowrap; cursor:pointer; user-select:none; border-bottom:1px solid rgba(148,163,184,.2);";
const TH_GROUP: &str = "padding:.3rem .5rem; text-align:center; font-weight:700; color:#cbd5e1; font-size:.68rem; letter-spacing:.06em; text-transform:uppercase; border-bottom:1px solid rgba(148,163,184,.12); border-left:1px solid rgba(148,163,184,.12);";
const TD: &str = "padding:.38rem .5rem; text-align:right; white-space:nowrap; font-variant-numeric:tabular-nums;";
const GROUP_EDGE: &str = "border-left:1px solid rgba(148,163,184,.12);";
/// The market column stays put while the wide board scrolls sideways.
const STICKY: &str = "position:sticky; left:0; z-index:1; background:#0b1220;";
const TILE: &str = "padding:.65rem .75rem; border:1px solid rgba(148,163,184,.16); border-radius:10px; background:rgba(2,6,23,.35);";

#[component]
pub fn MarketIntelligencePanel(lang: Language) -> Element {
    let mut window = use_signal(|| 60_u64);
    let mut board_size = use_signal(|| 20_usize);
    let mut search = use_signal(String::new);
    let mut auto_refresh = use_signal(|| true);
    let mut sort = use_signal(|| (SortKey::OiUsd, true));
    let mut selected = use_signal(|| Option::<String>::None);

    let mut overview = use_resource(move || async move {
        let minutes = window();
        let top = board_size();
        let path = if top > 0 {
            format!("/api/market-intelligence/overview?window_minutes={minutes}&top={top}")
        } else {
            format!("/api/market-intelligence/overview?window_minutes={minutes}")
        };
        rest_json::<Overview>("GET", &path, None).await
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
    let mut all_rows = data.symbols.clone();
    sort_rows(&mut all_rows, sort_key, descending);
    let query = search.read().trim().to_uppercase();
    let rows: Vec<SymbolRow> = all_rows
        .iter()
        .filter(|r| query.is_empty() || r.symbol.contains(&query))
        .cloned()
        .collect();

    // Board-wide aggregates, over every market rather than the filtered view.
    let total_oi: f64 = all_rows.iter().filter_map(|r| r.open_interest.as_ref()?.value_usd).sum();
    let long_total: f64 = all_rows.iter().map(|r| r.liquidations.long_usd).sum();
    let short_total: f64 = all_rows.iter().map(|r| r.liquidations.short_usd).sum();
    let liq_total = long_total + short_total;
    let long_share_all = if liq_total > 0.0 { long_total / liq_total } else { 0.5 };
    let weighted_apr = {
        let (sum, weight) = all_rows.iter().fold((0.0, 0.0), |(sum, weight), r| {
            match (r.funding.as_ref(), r.open_interest.as_ref().and_then(|o| o.value_usd)) {
                (Some(f), Some(w)) => (sum + f.current_apr() * w, weight + w),
                _ => (sum, weight),
            }
        });
        (weight > 0.0).then(|| sum / weight)
    };
    let venue_count = all_rows.iter().filter(|r| r.coverage.is_venue()).count();
    let recorded_count = all_rows.len() - venue_count;
    let liq_markets = all_rows.iter().filter(|r| r.coverage.liquidations_available).count();
    let mut notable: Vec<(SymbolRow, Reading)> = all_rows
        .iter()
        .flat_map(|r| r.readings.iter().filter(|x| x.tone != "data").map(move |x| (r.clone(), x.clone())))
        .collect();
    let rank = |n: &str| match n {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    };
    notable.sort_by_key(|(_, reading)| rank(&reading.notability));
    let notable_count = notable.len();
    notable.truncate(NOTABLE_LIMIT);
    let data_warnings: Vec<(SymbolRow, Reading)> = all_rows
        .iter()
        .flat_map(|r| r.readings.iter().filter(|x| x.tone == "data").map(move |x| (r.clone(), x.clone())))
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
        .and_then(|symbol| all_rows.iter().find(|r| &r.symbol == symbol).cloned());

    let header = move |label: &'static str, key: SortKey, title: &'static str| {
        let (current, desc) = *sort.read();
        let arrow = if current == key { if desc { " ▾" } else { " ▴" } } else { "" };
        let style = if key == SortKey::Symbol { format!("{TH} {STICKY} text-align:left;") } else { TH.to_string() };
        rsx! {
            th {
                style: "{style}",
                title: t(lang, title),
                "aria-sort": if current == key { if desc { "descending" } else { "ascending" } } else { "none" },
                onclick: move |_| {
                    let (current, desc) = *sort.peek();
                    sort.set(if current == key { (key, !desc) } else { (key, key != SortKey::Symbol) });
                },
                {t(lang, label)}
                "{arrow}"
            }
        }
    };

    rsx! {
        section { class: "dex-research-card", style: "margin-top:12px;",
            // ---- Header and controls ----
            div { style: "display:flex; align-items:flex-start; justify-content:space-between; gap:1rem; flex-wrap:wrap;",
                div { style: "flex:1 1 360px; min-width:0;",
                    span { style: "color:#93c5fd; font-size:.72rem; font-weight:750; letter-spacing:.07em; text-transform:uppercase;", {t(lang, "mi.eyebrow")} }
                    h2 { style: "margin:.25rem 0; font-size:1.1rem; color:#f8fafc;", {t(lang, "mi.title")} }
                    p { style: "margin:0; color:var(--text-muted); font-size:.82rem; max-width:80ch; line-height:1.45;",
                        {t(lang, "mi.subtitle")}
                    }
                }
                div { style: "display:flex; gap:.5rem; align-items:center; flex-wrap:wrap;",
                    label { style: "display:flex; align-items:center; gap:.3rem; font-size:.78rem; color:var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: *auto_refresh.read(),
                            onchange: move |event| auto_refresh.set(event.checked()),
                        }
                        {t(lang, "mi.auto")}
                    }
                    button {
                        r#type: "button",
                        class: "dex-workspace-tab",
                        disabled: loading,
                        onclick: move |_| overview.restart(),
                        i { class: "fas fa-sync-alt", style: "margin-right:.35rem;" }
                        if loading { {t(lang, "mi.refreshing")} } else { {t(lang, "mi.refresh")} }
                    }
                }
            }

            div { style: "display:flex; gap:.6rem 1.2rem; align-items:center; flex-wrap:wrap; margin-top:.8rem;",
                div { role: "group", "aria-label": t(lang, "mi.size.label"), style: "display:flex; gap:.25rem; align-items:center; flex-wrap:wrap;",
                    span { style: "font-size:.74rem; color:var(--text-muted); margin-right:.2rem;", {t(lang, "mi.size.label")} }
                    for (size, key) in BOARD_SIZES.iter() {
                        button {
                            r#type: "button",
                            class: if *board_size.read() == *size { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            style: "padding:.3rem .7rem; font-size:.78rem;",
                            "aria-pressed": *board_size.read() == *size,
                            onclick: {
                                let size = *size;
                                move |_| board_size.set(size)
                            },
                            {t(lang, key)}
                        }
                    }
                }
                div { role: "group", "aria-label": t(lang, "mi.window.label"), style: "display:flex; gap:.25rem; align-items:center; flex-wrap:wrap;",
                    span { style: "font-size:.74rem; color:var(--text-muted); margin-right:.2rem;", {t(lang, "mi.window.label")} }
                    for (minutes, label) in WINDOWS.iter() {
                        button {
                            r#type: "button",
                            class: if *window.read() == *minutes { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            style: "padding:.3rem .7rem; font-size:.78rem;",
                            "aria-pressed": *window.read() == *minutes,
                            onclick: {
                                let minutes = *minutes;
                                move |_| window.set(minutes)
                            },
                            "{label}"
                        }
                    }
                }
                input {
                    r#type: "search",
                    class: "dex-form-control",
                    style: "max-width:200px; padding:.35rem .6rem; font-size:.8rem;",
                    placeholder: t(lang, "mi.search"),
                    "aria-label": t(lang, "mi.search"),
                    value: "{search}",
                    oninput: move |event| search.set(event.value()),
                }
            }

            if !error.read().is_empty() {
                p { role: "alert", style: "margin:.7rem 0 0; color:#fca5a5; font-size:.84rem;", {error_text(lang, &error.read())} }
            }

            HowToRead { lang }

            if data.success {
                // ---- Summary strip ----
                div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(170px,1fr)); gap:.6rem; margin-top:.9rem;",
                    SummaryTile {
                        label: t(lang, "mi.tile.markets"),
                        value: format!("{}", all_rows.len()),
                        detail: fill(lang, "mi.tile.markets_detail", &[("recorded", &recorded_count.to_string()), ("venue", &venue_count.to_string()), ("time", &updated)]),
                    }
                    SummaryTile {
                        label: t(lang, "mi.tile.oi"),
                        value: if total_oi > 0.0 { usd(total_oi) } else { DASH.to_string() },
                        detail: t(lang, "mi.tile.oi_detail").to_string(),
                    }
                    div { style: TILE,
                        span { style: "display:block; color:var(--text-muted); font-size:.72rem;", {fill(lang, "mi.tile.liq", &[("window", &window_text)])} }
                        strong { style: "display:block; font-size:1.05rem; margin:.15rem 0;",
                            if liq_markets > 0 { "{usd(liq_total)}" } else { "{DASH}" }
                        }
                        div { style: "display:flex; height:6px; border-radius:3px; overflow:hidden; background:rgba(148,163,184,.2);",
                            if liq_total > 0.0 {
                                div { style: "width:{long_share_all * 100.0:.1}%; background:#f87171;" }
                                div { style: "flex:1; background:#60a5fa;" }
                            }
                        }
                        span { style: "display:block; color:var(--text-muted); font-size:.7rem; margin-top:.25rem;",
                            span { style: "color:#fca5a5;", {fill(lang, "mi.tile.liq_longs", &[("usd", &usd(long_total))])} }
                            " · "
                            span { style: "color:#93c5fd;", {fill(lang, "mi.tile.liq_shorts", &[("usd", &usd(short_total))])} }
                        }
                        span { style: "display:block; color:var(--text-muted); font-size:.68rem; margin-top:.15rem;",
                            {fill(lang, "mi.tile.liq_coverage", &[("n", &liq_markets.to_string())])}
                        }
                    }
                    SummaryTile {
                        label: t(lang, "mi.tile.funding"),
                        value: weighted_apr.map(|v| fill(lang, "mi.apr_value", &[("v", &format!("{v:+.1}"))])).unwrap_or_else(|| DASH.to_string()),
                        detail: t(lang, "mi.tile.funding_detail").to_string(),
                    }
                    SummaryTile {
                        label: t(lang, "mi.tile.readings"),
                        value: format!("{notable_count}"),
                        detail: fill(lang, "mi.tile.readings_detail", &[("n", &data_warnings.len().to_string())]),
                    }
                }

                // ---- What stands out ----
                div { style: "margin-top:.9rem;",
                    h3 { style: "margin:0 0 .45rem; font-size:.86rem; color:#e2e8f0;", {t(lang, "mi.standout")} }
                    if notable.is_empty() {
                        p { style: "margin:0; color:var(--text-muted); font-size:.8rem;", {t(lang, "mi.standout.none")} }
                    } else {
                        div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(min(300px,100%),1fr)); gap:.45rem;",
                            for (row, reading) in notable.into_iter() {
                                {
                                    let (headline, evidence) = reading_text(lang, &row, &reading, &window_text);
                                    let symbol = row.symbol.clone();
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            style: "text-align:left; padding:.5rem .6rem; border:1px solid rgba(148,163,184,.16); border-left:3px solid {tone_color(&reading.tone)}; border-radius:8px; background:rgba(2,6,23,.3); color:inherit; cursor:pointer; font:inherit;",
                                            onclick: move |_| selected.set(Some(symbol.clone())),
                                            div { style: "display:flex; gap:.4rem; align-items:center; margin-bottom:.2rem;",
                                                span { style: "font-size:.64rem; padding:.05rem .35rem; border-radius:999px; text-transform:uppercase; letter-spacing:.05em; {notability_badge(&reading.notability)}", {notability_label(lang, &reading.notability)} }
                                                strong { style: "font-size:.78rem;", {base_symbol(&row.symbol)} }
                                            }
                                            span { style: "display:block; font-size:.8rem; line-height:1.35;", "{headline}" }
                                            span { style: "display:block; font-size:.72rem; color:var(--text-muted); margin-top:.15rem;", "{evidence}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !data_warnings.is_empty() {
                        details { style: "margin-top:.45rem; font-size:.76rem; color:#fcd34d;",
                            summary { style: "cursor:pointer;", {fill(lang, "mi.warnings", &[("n", &data_warnings.len().to_string())])} }
                            ul { style: "margin:.3rem 0 0; padding-left:1.1rem; color:var(--text-muted);",
                                for (row, reading) in data_warnings.into_iter() {
                                    {
                                        let (headline, evidence) = reading_text(lang, &row, &reading, &window_text);
                                        rsx! { li { "{headline} — {evidence}" } }
                                    }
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
                                th { style: "{TH_GROUP} {STICKY} border-left:none;", "" }
                                th { style: TH_GROUP, colspan: "1", {t(lang, "mi.group.read")} }
                                th { style: TH_GROUP, colspan: "2", {t(lang, "mi.group.price")} }
                                th { style: TH_GROUP, colspan: "5", {t(lang, "mi.group.oi")} }
                                th { style: TH_GROUP, colspan: "3", {t(lang, "mi.group.funding")} }
                                th { style: TH_GROUP, colspan: "5", {fill(lang, "mi.group.liq", &[("window", &window_text)])} }
                                th { style: TH_GROUP, colspan: "3", {t(lang, "mi.group.book")} }
                                th { style: TH_GROUP, colspan: "1", {t(lang, "mi.group.data")} }
                            }
                            tr {
                                {header("mi.col.market", SortKey::Symbol, "mi.col.market_title")}
                                th { style: "{TH} {GROUP_EDGE} text-align:left; cursor:default;", title: t(lang, "mi.col.read_title"), {t(lang, "mi.col.read")} }
                                th { style: "{TH} {GROUP_EDGE} cursor:default;", {t(lang, "mi.col.last")} }
                                {header("mi.col.24h", SortKey::Price24h, "mi.col.price24h_title")}
                                {header("mi.col.oi_usd", SortKey::OiUsd, "mi.col.oi_usd_title")}
                                {header("mi.col.24h", SortKey::Oi24h, "mi.col.oi24h_title")}
                                {header("mi.col.7d", SortKey::Oi7d, "mi.col.oi7d_title")}
                                th { style: "{TH} cursor:default;", {t(lang, "mi.col.trend")} }
                                {header("mi.col.oi_vol", SortKey::OiToVolume, "mi.col.oi_vol_title")}
                                {header("mi.col.now", SortKey::Funding, "mi.col.now_title")}
                                {header("mi.col.apr", SortKey::FundingApr, "mi.col.apr_title")}
                                th { style: "{TH} cursor:default;", {t(lang, "mi.col.last21")} }
                                {header("mi.col.longs", SortKey::LongLiq, "mi.col.longs_title")}
                                {header("mi.col.shorts", SortKey::ShortLiq, "mi.col.shorts_title")}
                                {header("mi.col.long_pct", SortKey::LongShare, "mi.col.long_pct_title")}
                                {header("mi.col.events", SortKey::Events, "mi.col.events_title")}
                                th { style: "{TH} cursor:default;", {t(lang, "mi.col.timeline")} }
                                {header("mi.col.spread", SortKey::Spread, "mi.col.spread_title")}
                                th { style: "{TH} cursor:default;", title: t(lang, "mi.col.bid_title"), {t(lang, "mi.col.bid")} }
                                {header("mi.col.flow", SortKey::Flow, "mi.col.flow_title")}
                                th { style: "{TH} {GROUP_EDGE} cursor:default;", {t(lang, "mi.col.source")} }
                            }
                        }
                        tbody {
                            if rows.is_empty() {
                                tr {
                                    td { colspan: "21", style: "padding:1rem; text-align:center; color:var(--text-muted);", {t(lang, "mi.no_match")} }
                                }
                            }
                            for row in rows.iter().cloned() {
                                BoardRow {
                                    key: "{row.symbol}",
                                    lang,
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
                div { style: "display:flex; gap:.4rem 1rem; flex-wrap:wrap; margin-top:.4rem; font-size:.7rem; color:var(--text-muted);",
                    span { span { style: "color:#f87171;", "■" } " " {t(lang, "mi.legend.longs")} }
                    span { span { style: "color:#60a5fa;", "■" } " " {t(lang, "mi.legend.shorts")} }
                    span { {t(lang, "mi.legend.shading")} }
                    span { {t(lang, "mi.legend.sources")} }
                }

                if let Some(row) = selected_row {
                    SymbolDetail { lang, row, window_text: window_text.clone(), on_close: move |_| selected.set(None) }
                }

                p { style: "margin:.75rem 0 0; color:var(--text-muted); font-size:.72rem; line-height:1.45;",
                    {t(lang, "mi.disclaimer")}
                }
            } else if loading {
                p { style: "margin:.9rem 0 0; color:var(--text-muted); font-size:.84rem;", {t(lang, "mi.loading")} }
            }
        }
    }
}

/// The short primer for someone who has never read a derivatives board.
#[component]
fn HowToRead(lang: Language) -> Element {
    let regimes = [Regime::NewLongs, Regime::ShortCovering, Regime::NewShorts, Regime::LongUnwind];
    let terms = [
        ("mi.guide.oi", "mi.guide.oi_body"),
        ("mi.guide.funding", "mi.guide.funding_body"),
        ("mi.guide.liq", "mi.guide.liq_body"),
        ("mi.guide.oi_vol", "mi.guide.oi_vol_body"),
    ];
    rsx! {
        details { style: "margin-top:.8rem; border:1px solid rgba(96,165,250,.28); border-radius:10px; background:rgba(30,58,138,.12); padding:.55rem .75rem;",
            summary { style: "cursor:pointer; font-size:.84rem; font-weight:650; color:#bfdbfe;",
                i { class: "fas fa-question-circle", style: "margin-right:.4rem;" }
                {t(lang, "mi.guide.title")}
            }
            p { style: "margin:.55rem 0 .6rem; font-size:.8rem; color:var(--text-muted); line-height:1.5; max-width:90ch;", {t(lang, "mi.guide.intro")} }
            div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(min(220px,100%),1fr)); gap:.5rem;",
                for regime in regimes {
                    div { style: "padding:.5rem .6rem; border-radius:8px; border:1px solid rgba(148,163,184,.16); border-top:3px solid {regime.color()}; background:rgba(2,6,23,.35);",
                        strong { style: "display:block; font-size:.8rem; color:{regime.color()};", {t(lang, regime.label())} }
                        span { style: "display:block; font-size:.76rem; color:var(--text-muted); line-height:1.45; margin-top:.2rem;", {t(lang, regime.hint())} }
                    }
                }
            }
            dl { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr)); gap:.5rem 1rem; margin:.75rem 0 0;",
                for (term, body) in terms {
                    div {
                        dt { style: "font-size:.78rem; font-weight:700; color:#e2e8f0;", {t(lang, term)} }
                        dd { style: "margin:.15rem 0 0; font-size:.76rem; color:var(--text-muted); line-height:1.45;", {t(lang, body)} }
                    }
                }
            }
            p { style: "margin:.7rem 0 0; font-size:.74rem; color:#fcd34d;", {t(lang, "mi.guide.caution")} }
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
        div { style: TILE,
            span { style: "display:block; color:var(--text-muted); font-size:.72rem;", "{label}" }
            strong { style: "display:block; font-size:1.05rem; margin:.15rem 0;", "{value}" }
            span { style: "display:block; color:var(--text-muted); font-size:.7rem;", "{detail}" }
        }
    }
}

#[component]
fn BoardRow(lang: Language, row: SymbolRow, selected: bool, window_text: String, on_select: EventHandler<String>) -> Element {
    let price = row.price.as_ref();
    let oi = row.open_interest.as_ref();
    let funding = row.funding.as_ref();
    let micro = row.microstructure.as_ref();
    let liq = &row.liquidations;
    let liq_known = row.coverage.liquidations_available;
    let venue = row.coverage.is_venue();
    let (fresh_color, fresh_label) = freshness(lang, &row.coverage);
    let top_tone = row.readings.iter().find(|r| r.tone != "data").map(|r| tone_color(&r.tone));
    let regime = Regime::of(&row);
    let crowd = funding.and_then(crowded_side);
    let oi_values: Vec<f64> = oi.map(|o| o.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let funding_values: Vec<f64> = funding.map(|f| f.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let row_style = if selected {
        "cursor:pointer; background:rgba(59,130,246,.14); border-top:1px solid rgba(148,163,184,.08);"
    } else {
        "cursor:pointer; border-top:1px solid rgba(148,163,184,.08);"
    };
    let symbol = row.symbol.clone();
    let opt = |value: Option<f64>, f: fn(f64) -> String| value.map(f).unwrap_or_else(|| DASH.to_string());
    let building = || if oi.is_some() { t(lang, "mi.building").to_string() } else { DASH.to_string() };
    let base = base_symbol(&row.symbol).to_string();
    let oi_title = oi.map(|o| fill(lang, "mi.coins", &[("n", &compact(o.value))])).unwrap_or_default();
    let funding_title = funding
        .map(|f| {
            let avg = f.avg_7d_bps.map(|v| format!("{v:+.2}")).unwrap_or_else(|| DASH.into());
            fill(lang, "mi.funding_title", &[("last", &format!("{:+.2}", f.rate_bps)), ("avg", &avg)])
        })
        .unwrap_or_default();
    let not_recorded = t(lang, "mi.liq.not_recorded");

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
            td { style: "{TD} {STICKY} text-align:left; font-weight:700;",
                if let Some(color) = top_tone {
                    span { style: "display:inline-block; width:6px; height:6px; border-radius:50%; background:{color}; margin-right:.35rem; vertical-align:middle;", title: t(lang, "mi.has_reading") }
                }
                "{base}"
            }
            // Plain-language read
            td { style: "{TD} {GROUP_EDGE} text-align:left;",
                div { style: "display:flex; gap:.25rem; flex-wrap:nowrap;",
                    if let Some(regime) = regime {
                        span {
                            style: "font-size:.7rem; padding:.08rem .45rem; border-radius:999px; border:1px solid {regime.color()}55; color:{regime.color()}; background:{regime.color()}14;",
                            title: t(lang, regime.hint()),
                            {t(lang, regime.label())}
                        }
                    } else {
                        span { style: "color:#64748b; font-size:.72rem;", "{DASH}" }
                    }
                    if let Some(side) = crowd {
                        span {
                            style: "font-size:.7rem; padding:.08rem .45rem; border-radius:999px; border:1px solid rgba(245,158,11,.4); color:#fde68a; background:rgba(245,158,11,.1);",
                            title: t(lang, if side == "long" { "mi.crowd.long_hint" } else { "mi.crowd.short_hint" }),
                            {t(lang, if side == "long" { "mi.crowd.long" } else { "mi.crowd.short" })}
                        }
                    }
                }
            }
            // Price
            td { style: "{TD} {GROUP_EDGE}", { opt(price.map(|p| p.last), price_label) } }
            td { style: "{TD} {heat(price.map(|p| p.change_24h_pct).unwrap_or(0.0), 8.0)}", { opt(price.map(|p| p.change_24h_pct), signed_pct) } }
            // Open interest
            td { style: "{TD} {GROUP_EDGE}", title: "{oi_title}",
                { opt(oi.and_then(|o| o.value_usd), usd) }
            }
            td { style: "{TD} {heat(oi.and_then(|o| o.change_24h_pct).unwrap_or(0.0), 10.0)}",
                { oi.and_then(|o| o.change_24h_pct).map(signed_pct).unwrap_or_else(building) }
            }
            td { style: "{TD} {heat(oi.and_then(|o| o.change_7d_pct).unwrap_or(0.0), 25.0)}",
                { oi.and_then(|o| o.change_7d_pct).map(signed_pct).unwrap_or_else(building) }
            }
            td { style: TD, Sparkline { lang, values: oi_values, label: fill(lang, "mi.aria.oi7d", &[("symbol", &base)]) } }
            td { style: "{TD} {heat(oi.and_then(|o| o.oi_to_volume).unwrap_or(0.0), 3.0)}", { opt(oi.and_then(|o| o.oi_to_volume), |v| format!("{v:.2}×")) } }
            // Funding
            td { style: "{TD} {GROUP_EDGE} {heat(funding.map(|f| f.current_bps()).unwrap_or(0.0), 5.0)}",
                title: "{funding_title}",
                { opt(funding.map(Funding::current_bps), |v| format!("{v:+.2}")) }
            }
            td { style: TD, { opt(funding.map(Funding::current_apr), |v| format!("{v:+.1}%")) } }
            td { style: TD, SignedBars { values: funding_values, label: fill(lang, "mi.aria.funding", &[("symbol", &base)]) } }
            // Liquidations: only markets the collector records have any.
            if liq_known {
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
                td { style: TD, title: fill(lang, "mi.largest", &[("usd", &usd(liq.largest_usd))]), "{liq.events}" }
                td { style: TD, LiquidationBars { lang, buckets: liq.buckets.clone(), label: fill(lang, "mi.aria.liq", &[("symbol", &base), ("window", &window_text)]) } }
            } else {
                td { style: "{TD} {GROUP_EDGE} color:#64748b;", title: not_recorded, "{DASH}" }
                td { style: "{TD} color:#64748b;", title: not_recorded, "{DASH}" }
                td { style: "{TD} color:#64748b;", title: not_recorded, "{DASH}" }
                td { style: "{TD} color:#64748b;", title: not_recorded, "{DASH}" }
                td { style: "{TD} color:#64748b; font-size:.72rem;", title: not_recorded, {t(lang, "mi.not_recorded_short")} }
            }
            // Book
            td { style: "{TD} {GROUP_EDGE}", { opt(micro.and_then(|m| m.spread_bps), |v| format!("{v:.2}")) } }
            td { style: TD, { opt(micro.and_then(|m| m.top_imbalance), |v| format!("{:.0}%", v * 100.0)) } }
            td { style: "{TD} {heat(micro.and_then(|m| m.order_flow_imbalance).unwrap_or(0.0), 1.0)}", { opt(micro.and_then(|m| m.order_flow_imbalance), |v| format!("{v:+.2}")) } }
            // Data
            td { style: "{TD} {GROUP_EDGE}",
                if venue {
                    span {
                        style: "font-size:.68rem; padding:.05rem .4rem; border-radius:999px; border:1px solid rgba(96,165,250,.4); color:#93c5fd;",
                        title: t(lang, "mi.source.venue_hint"),
                        {t(lang, "mi.source.venue")}
                    }
                } else {
                    span {
                        style: "display:inline-flex; align-items:center; gap:.3rem; font-size:.68rem; color:var(--text-muted);",
                        title: "{fresh_label}",
                        span { style: "display:inline-block; width:8px; height:8px; border-radius:50%; background:{fresh_color};" }
                        {t(lang, "mi.source.recorded")}
                    }
                }
                if liq.window_partial {
                    span { style: "margin-left:.3rem; color:#fcd34d; font-size:.68rem;", title: t(lang, "mi.partial_title"), {t(lang, "mi.partial")} }
                }
            }
        }
    }
}

#[component]
fn SymbolDetail(lang: Language, row: SymbolRow, window_text: String, on_close: EventHandler<()>) -> Element {
    let oi_values: Vec<f64> = row.open_interest.as_ref().map(|o| o.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let funding_values: Vec<f64> = row.funding.as_ref().map(|f| f.history.iter().map(|p| p.v).collect()).unwrap_or_default();
    let next_funding = row.funding.as_ref().and_then(|f| f.next_funding_ms).map(countdown_label);
    let coverage = &row.coverage;
    let base = base_symbol(&row.symbol).to_string();
    let price = row.price.clone();
    let range = price
        .as_ref()
        .filter(|p| p.high_24h > p.low_24h)
        .map(|p| ((p.last - p.low_24h) / (p.high_24h - p.low_24h)).clamp(0.0, 1.0));
    let regime = Regime::of(&row);
    let ago = |age: Option<i64>, source: Option<&str>| match (source, age) {
        (Some("venue"), _) => t(lang, "mi.cov.venue").to_string(),
        (_, Some(age)) => fill(lang, "mi.cov.ago", &[("age", &age_label(age))]),
        _ => t(lang, "mi.cov.not_recorded").to_string(),
    };
    let series_rows: Vec<(&str, String)> = vec![
        (t(lang, "mi.series.oi_cap"), ago(coverage.open_interest_age_seconds, coverage.open_interest_source.as_deref())),
        (t(lang, "mi.series.liquidations_cap"), ago(coverage.liquidation_age_seconds, None)),
        (t(lang, "mi.series.funding_cap"), ago(coverage.funding_age_seconds, coverage.funding_source.as_deref())),
        (t(lang, "mi.series.micro_cap"), ago(coverage.microstructure_age_seconds, None)),
        (t(lang, "mi.series.price_cap"), if coverage.price_available { t(lang, "mi.cov.answered").to_string() } else { t(lang, "mi.cov.no_answer").to_string() }),
    ];

    rsx! {
        div { style: "margin-top:.9rem; padding:.9rem 1rem; border:1px solid rgba(96,165,250,.32); border-radius:12px; background:linear-gradient(120deg,rgba(30,58,138,.16),rgba(15,23,42,.5));",
            div { style: "display:flex; justify-content:space-between; align-items:baseline; gap:1rem; flex-wrap:wrap;",
                h3 { style: "margin:0; font-size:1rem; color:#f8fafc;", "{row.symbol}" }
                if let Some(p) = price.as_ref() {
                    span { style: "font-size:.82rem; color:var(--text-muted);",
                        {fill(lang, "mi.detail.price_line", &[("price", &price_label(p.last)), ("change", &signed_pct(p.change_24h_pct)), ("turnover", &usd(p.quote_volume_24h))])}
                    }
                }
                button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| on_close.call(()), {t(lang, "mi.close")} }
            }
            if let Some(regime) = regime {
                p { style: "margin:.55rem 0 0; font-size:.82rem; line-height:1.45;",
                    strong { style: "color:{regime.color()};", {t(lang, regime.label())} }
                    " — "
                    span { style: "color:var(--text-muted);", {t(lang, regime.hint())} }
                }
            }
            if let Some(position) = range {
                div { style: "margin-top:.55rem; font-size:.72rem; color:var(--text-muted);",
                    {t(lang, "mi.detail.range")}
                    div { style: "position:relative; height:6px; margin-top:.25rem; border-radius:3px; background:linear-gradient(90deg,rgba(239,68,68,.5),rgba(148,163,184,.3),rgba(16,185,129,.5));",
                        div { style: "position:absolute; left:calc({position * 100.0:.1}% - 4px); top:-3px; width:8px; height:12px; border-radius:2px; background:#f8fafc;" }
                    }
                }
            }

            div { style: "display:grid; grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr)); gap:.8rem; margin-top:.8rem;",
                // Readings
                div {
                    h4 { style: "margin:0 0 .4rem; font-size:.8rem; color:#e2e8f0;", {t(lang, "mi.tile.readings")} }
                    if row.readings.is_empty() {
                        p { style: "margin:0; font-size:.78rem; color:var(--text-muted);", {t(lang, "mi.detail.no_readings")} }
                    }
                    for reading in row.readings.iter() {
                        {
                            let (headline, evidence) = reading_text(lang, &row, reading, &window_text);
                            rsx! {
                                div { style: "margin-bottom:.4rem; padding-left:.5rem; border-left:3px solid {tone_color(&reading.tone)};",
                                    span { style: "display:block; font-size:.79rem; line-height:1.35;", "{headline}" }
                                    span { style: "display:block; font-size:.71rem; color:var(--text-muted);", "{evidence} · " {notability_label(lang, &reading.notability)} }
                                }
                            }
                        }
                    }
                }
                // Charts
                div {
                    h4 { style: "margin:0 0 .3rem; font-size:.8rem; color:#e2e8f0;", {t(lang, "mi.detail.oi7d")} }
                    Sparkline { lang, values: oi_values, label: fill(lang, "mi.aria.oi7d", &[("symbol", &base)]), width: 260.0, height: 54.0 }
                    h4 { style: "margin:.5rem 0 .3rem; font-size:.8rem; color:#e2e8f0;",
                        {t(lang, "mi.detail.funding21")}
                        if let Some(next) = next_funding.as_ref() {
                            span { style: "font-weight:400; color:var(--text-muted);", {fill(lang, "mi.detail.next_settle", &[("in", next)])} }
                        }
                    }
                    SignedBars { values: funding_values, label: fill(lang, "mi.aria.funding", &[("symbol", &base)]), width: 260.0, height: 40.0 }
                }
                div {
                    h4 { style: "margin:0 0 .3rem; font-size:.8rem; color:#e2e8f0;", {fill(lang, "mi.detail.liq", &[("window", &window_text)])} }
                    if coverage.liquidations_available {
                        LiquidationBars { lang, buckets: row.liquidations.buckets.clone(), label: fill(lang, "mi.aria.liq", &[("symbol", &base), ("window", &window_text)]), width: 260.0, height: 54.0 }
                        p { style: "margin:.3rem 0 0; font-size:.72rem; color:var(--text-muted);",
                            {fill(lang, "mi.detail.liq_line", &[("events", &row.liquidations.events.to_string()), ("usd", &usd(row.liquidations.largest_usd))])}
                        }
                    } else {
                        p { style: "margin:0; font-size:.74rem; color:var(--text-muted);", {t(lang, "mi.liq.not_recorded")} }
                    }
                    h4 { style: "margin:.6rem 0 .3rem; font-size:.8rem; color:#e2e8f0;", {t(lang, "mi.detail.coverage")} }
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

    fn moving(price: f64, oi: f64) -> SymbolRow {
        SymbolRow {
            symbol: "SOLUSDT".to_string(),
            price: Some(Price { last: 1.0, change_24h_pct: price, ..Default::default() }),
            open_interest: Some(OpenInterest { value: 1.0, change_24h_pct: Some(oi), ..Default::default() }),
            ..Default::default()
        }
    }

    #[test]
    fn regime_reads_price_and_open_interest_together() {
        assert_eq!(Regime::of(&moving(3.0, 5.0)), Some(Regime::NewLongs));
        assert_eq!(Regime::of(&moving(3.0, -5.0)), Some(Regime::ShortCovering));
        assert_eq!(Regime::of(&moving(-3.0, 5.0)), Some(Regime::NewShorts));
        assert_eq!(Regime::of(&moving(-3.0, -5.0)), Some(Regime::LongUnwind));
        assert_eq!(Regime::of(&moving(0.2, 9.0)), Some(Regime::Quiet));
        assert_eq!(Regime::of(&row("X", None)), None, "no price or OI history, no read");
    }

    #[test]
    fn crowding_uses_the_funding_interval() {
        let hot = Funding { rate_bps: 3.5, interval_hours: Some(8.0), ..Default::default() };
        assert_eq!(crowded_side(&hot), Some("long"));
        // 1 bp per hour is 8 bps per 8h.
        let hourly = Funding { rate_bps: 1.0, interval_hours: Some(1.0), ..Default::default() };
        assert_eq!(crowded_side(&hourly), Some("long"));
        let negative = Funding { rate_bps: -1.5, ..Default::default() };
        assert_eq!(crowded_side(&negative), Some("short"));
        assert_eq!(crowded_side(&Funding { rate_bps: 1.0, ..Default::default() }), None);
    }

    #[test]
    fn venue_coverage_is_told_apart_from_recordings() {
        let venue = Coverage { open_interest_source: Some("venue".into()), ..Default::default() };
        assert!(venue.is_venue());
        let recorded = Coverage { open_interest_source: Some("recorded".into()), funding_source: Some("venue".into()), ..Default::default() };
        assert!(!recorded.is_venue());
    }

    #[test]
    fn compact_handles_negative_and_large_values() {
        assert_eq!(compact(2_500_000.0), "2.50M");
        assert_eq!(compact(-1_500.0), "-1.5K");
        assert_eq!(compact(12.0), "12");
    }
}
