#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::{t, Language};

const DEFAULT_HEIGHT: f64 = 360.0;
const DEFAULT_PADDING_LEFT: f64 = 16.0;
const DEFAULT_PADDING_RIGHT: f64 = 84.0;
const DEFAULT_PADDING_TOP: f64 = 20.0;
const DEFAULT_PADDING_BOTTOM: f64 = 18.0;
const GRID_STEPS: usize = 5;
const METRIC_FONT: &str = "\"Space Grotesk\", \"Inter\", \"Segoe UI\", sans-serif";
const VALUE_FONT: &str = "\"IBM Plex Mono\", \"SFMono-Regular\", Consolas, \"Liberation Mono\", monospace";
const PRICE_RATIO: f64 = 0.76;

#[derive(Clone, Debug, PartialEq)]
pub struct Candle {
    pub time: String,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

impl Candle {
    fn green(&self) -> bool {
        self.close >= self.open
    }
}

#[component]
pub fn CandleGraph(
    #[props(default = Language::EnUs)] lang: Language,
    #[props(default = "BTC/USDT".to_string())] pair: String,
    #[props(default = "5m".to_string())] timeframe: String,
    #[props(default = Vec::new())] data: Vec<Candle>,
    #[props(default = DEFAULT_HEIGHT as u32)] height: u32,
) -> Element {
    if data.is_empty() {
        return rsx! {
            div {
                class: "card",
                style: "background: linear-gradient(180deg, #111a24 0%, #0a1118 100%); border-radius: 22px; overflow: hidden; border: 1px solid rgba(118, 138, 160, 0.14); box-shadow: inset 0 1px 0 rgba(255,255,255,0.03);",
                div {
                    style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; padding: 1rem 1rem 0.8rem;",
                    div {
                        style: "display: flex; align-items: center; gap: 0.85rem;",
                        div {
                            style: "width: 42px; height: 42px; border-radius: 14px; background: linear-gradient(135deg, #19d79b 0%, #0f6f54 100%); display: grid; place-items: center; color: #071015; font-weight: 700; font-size: 0.92rem;",
                            {pair.chars().filter(|ch| ch.is_alphanumeric()).take(3).collect::<String>()}
                        }
                        div {
                            h3 { style: "margin: 0; color: var(--text-light); font-size: 1.1rem;", "{pair}" }
                            p { style: "margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.78rem; letter-spacing: 0.06em; text-transform: uppercase;", {format!("{} {}", timeframe, t(lang, "chart.candle.live_market_view"))} }
                        }
                    }
                    span {
                        style: "padding: 0.4rem 0.65rem; border-radius: 999px; background: rgba(255,255,255,0.05); color: var(--text-muted); font-size: 0.76rem;",
                        { t(lang, "chart.candle.waiting_for_candles") }
                    }
                }
                div {
                    style: format!("height: {}px; display: grid; place-items: center; color: var(--text-muted); font-size: 0.95rem; background: linear-gradient(180deg, rgba(255,255,255,0.015) 0%, rgba(255,255,255,0) 100%);", height),
                    { t(lang, "chart.candle.no_candles") }
                }
                div {
                    style: "display: flex; justify-content: space-between; gap: 0.8rem; flex-wrap: wrap; padding: 0.85rem 1rem 1rem; border-top: 1px solid rgba(255,255,255,0.05);",
                    div {
                        style: "display: flex; gap: 0.55rem; flex-wrap: wrap;",
                        {legend_badge(t(lang, "chart.candle.legend_candles"), "#1dd29b")}
                        {legend_badge("MA 7", "#f9b44d")}
                        {legend_badge("MA 21", "#53b7ff")}
                        {legend_badge(t(lang, "chart.candle.legend_volume"), "#cfb3ff")}
                    }
                    div {
                        style: format!("display: flex; gap: 0.7rem; flex-wrap: wrap; font-family: {};", VALUE_FONT),
                        span { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} --", t(lang, "chart.candle.high"))} }
                        span { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} --", t(lang, "chart.candle.low"))} }
                    }
                }
            }
        };
    }

    let candles = data;
    let chart_height = height as f64;
    let price_height = (chart_height * PRICE_RATIO).max(180.0);
    let volume_height = (chart_height - price_height - DEFAULT_PADDING_BOTTOM).max(52.0);
    let candle_space = if candles.len() > 72 { 8.5 } else if candles.len() > 48 { 10.5 } else { 13.0 };
    let body_width = (candle_space * 0.58_f64).clamp(4.0_f64, 9.0_f64);
    let view_width = DEFAULT_PADDING_LEFT + DEFAULT_PADDING_RIGHT + candle_space * candles.len() as f64;

    let (min_price, max_price) = price_bounds(&candles);
    let price_span = (max_price - min_price).max(0.0001);
    let price_to_y = |price: f64| {
        DEFAULT_PADDING_TOP + (max_price - price) / price_span * (price_height - DEFAULT_PADDING_TOP)
    };

    let volume_base_y = price_height + volume_height;
    let max_volume = candles
        .iter()
        .map(|candle| candle.volume)
        .fold(0.0, f64::max)
        .max(1.0);
    let volume_to_y = |volume: f64| volume_base_y - (volume / max_volume) * (volume_height - 12.0);

    let ma_fast = moving_average(&candles, 7);
    let ma_slow = moving_average(&candles, 21);
    let last_close = candles.last().map(|c| c.close).unwrap_or(0.0);
    let prev_close = candles
        .iter()
        .rev()
        .nth(1)
        .map(|candle| candle.close)
        .unwrap_or(last_close);
    let delta = last_close - prev_close;
    let delta_pct = if prev_close.abs() > f64::EPSILON {
        delta / prev_close * 100.0
    } else {
        0.0
    };
    let delta_color = if delta >= 0.0 { "#1dd29b" } else { "#ff6b7c" };
    let highest = candles.iter().map(|c| c.high).fold(f64::MIN, f64::max);
    let lowest = candles.iter().map(|c| c.low).fold(f64::MAX, f64::min);
    let last_volume = candles.last().map(|c| c.volume).unwrap_or(0.0);
    let fast_value = ma_fast.last().and_then(|value| *value).unwrap_or(last_close);
    let slow_value = ma_slow.last().and_then(|value| *value).unwrap_or(last_close);
    let time_start = candles.first().map(|c| c.time.clone()).unwrap_or_default();
    let time_end = candles.last().map(|c| c.time.clone()).unwrap_or_default();
    let last_y = price_to_y(last_close);

    rsx! {
        div {
            class: "card",
            style: "background: linear-gradient(180deg, #111a24 0%, #0a1118 100%); border-radius: 22px; overflow: hidden; border: 1px solid rgba(118, 138, 160, 0.14); box-shadow: inset 0 1px 0 rgba(255,255,255,0.03);",
            div {
                style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; padding: 1rem 1rem 0.8rem;",
                div {
                    style: "display: flex; align-items: center; gap: 0.85rem;",
                    div {
                        style: "width: 42px; height: 42px; border-radius: 14px; background: linear-gradient(135deg, #19d79b 0%, #0f6f54 100%); display: grid; place-items: center; color: #071015; font-weight: 700; font-size: 0.92rem;",
                        {pair.chars().filter(|ch| ch.is_alphanumeric()).take(3).collect::<String>()}
                    }
                    div {
                        h3 { style: "margin: 0; color: var(--text-light); font-size: 1.1rem;", "{pair}" }
                        p { style: "margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.78rem; letter-spacing: 0.06em; text-transform: uppercase;", {format!("{} {}", timeframe, t(lang, "chart.candle.live_market_view"))} }
                    }
                }
                div {
                    style: "display: flex; align-items: baseline; gap: 0.65rem; flex-wrap: wrap;",
                    span {
                        style: format!("font-family: {}; color: #eef3ff; font-size: 1.55rem; font-weight: 700;", VALUE_FONT),
                        {format!("{last_close:.4}")}
                    }
                    span {
                        style: format!("font-family: {}; color: {}; font-size: 0.88rem; font-weight: 700;", VALUE_FONT, delta_color),
                        {format!("{:+.4} ({:+.2}%)", delta, delta_pct)}
                    }
                    span {
                        style: "padding: 0.36rem 0.62rem; border-radius: 999px; background: rgba(29,210,155,0.12); color: #86f1c7; font-size: 0.74rem; font-weight: 700;",
                        { t(lang, "chart.candle.live") }
                    }
                }
            }

            svg {
                width: "100%",
                height: format!("{height}px"),
                view_box: format!("0 0 {view_width} {height}"),
                style: "display: block; background: linear-gradient(180deg, rgba(255,255,255,0.015) 0%, rgba(255,255,255,0) 100%);",

                for step in 0..=GRID_STEPS {
                    {
                        let y = DEFAULT_PADDING_TOP + (price_height - DEFAULT_PADDING_TOP) * step as f64 / GRID_STEPS as f64;
                        let price = max_price - price_span * step as f64 / GRID_STEPS as f64;
                        rsx! {
                            g {
                                line {
                                    x1: DEFAULT_PADDING_LEFT,
                                    x2: view_width - DEFAULT_PADDING_RIGHT + 10.0,
                                    y1: y,
                                    y2: y,
                                    stroke: "rgba(255,255,255,0.06)",
                                    stroke_width: "1",
                                    stroke_dasharray: "4 6",
                                }
                                text {
                                    x: view_width - 8.0,
                                    y: y + 4.0,
                                    fill: "rgba(216,224,235,0.82)",
                                    "text-anchor": "end",
                                    "font-size": "11px",
                                    "font-family": VALUE_FONT,
                                    {format!("{price:.4}")}
                                }
                            }
                        }
                    }
                }

                line {
                    x1: DEFAULT_PADDING_LEFT,
                    x2: view_width - DEFAULT_PADDING_RIGHT + 10.0,
                    y1: price_height + 8.0,
                    y2: price_height + 8.0,
                    stroke: "rgba(255,255,255,0.08)",
                    stroke_width: "1",
                }

                {polyline_overlay(&ma_slow, &candles, candle_space, price_to_y, "#53b7ff", view_width)}
                {polyline_overlay(&ma_fast, &candles, candle_space, price_to_y, "#f9b44d", view_width)}

                line {
                    x1: DEFAULT_PADDING_LEFT,
                    x2: view_width - DEFAULT_PADDING_RIGHT + 10.0,
                    y1: last_y,
                    y2: last_y,
                    stroke: "rgba(29,210,155,0.52)",
                    stroke_width: "1.2",
                    stroke_dasharray: "6 6",
                }
                rect {
                    x: view_width - DEFAULT_PADDING_RIGHT + 12.0,
                    y: last_y - 11.0,
                    width: 70.0,
                    height: 22.0,
                    rx: 8.0,
                    fill: "rgba(29,210,155,0.16)",
                    stroke: "rgba(29,210,155,0.82)",
                    "stroke-width": "1",
                }
                text {
                    x: view_width - DEFAULT_PADDING_RIGHT + 47.0,
                    y: last_y + 4.0,
                    fill: "#89f0c5",
                    "text-anchor": "middle",
                    "font-size": "11px",
                    "font-family": VALUE_FONT,
                    {format!("{last_close:.4}")}
                }

                for (idx, candle) in candles.iter().enumerate() {
                    {
                        let x_center = DEFAULT_PADDING_LEFT + candle_space * idx as f64 + candle_space / 2.0;
                        let wick_y_high = price_to_y(candle.high);
                        let wick_y_low = price_to_y(candle.low);
                        let open_y = price_to_y(candle.open);
                        let close_y = price_to_y(candle.close);
                        let (body_top, body_bottom) = if candle.green() { (close_y, open_y) } else { (open_y, close_y) };
                        let color = if candle.green() { "#1dd29b" } else { "#ff6275" };
                        let opacity = if idx + 1 == candles.len() { 0.98 } else { 0.8 };
                        let volume_top = volume_to_y(candle.volume);

                        rsx! {
                            g {
                                rect {
                                    x: x_center - body_width / 2.0,
                                    y: volume_top,
                                    width: body_width,
                                    height: (volume_base_y - volume_top).max(2.0),
                                    rx: 2.0,
                                    fill: color,
                                    "fill-opacity": "0.22",
                                }
                                line {
                                    x1: x_center,
                                    x2: x_center,
                                    y1: wick_y_high,
                                    y2: wick_y_low,
                                    stroke: color,
                                    "stroke-width": "1.4",
                                    "stroke-linecap": "round",
                                    "stroke-opacity": opacity,
                                }
                                rect {
                                    x: x_center - body_width / 2.0,
                                    y: body_top,
                                    width: body_width,
                                    height: (body_bottom - body_top).abs().max(2.4),
                                    rx: 2.5,
                                    fill: color,
                                    "fill-opacity": opacity,
                                }
                            }
                        }
                    }
                }

                for (idx, candle) in candles.iter().enumerate().step_by(label_step(candles.len())) {
                    {
                        let x = DEFAULT_PADDING_LEFT + candle_space * idx as f64 + candle_space / 2.0;
                        rsx! {
                            text {
                                x: x,
                                y: chart_height - 4.0,
                                fill: "rgba(172,184,198,0.78)",
                                "text-anchor": "middle",
                                "font-size": "10px",
                                "font-family": VALUE_FONT,
                                {short_time_label(&candle.time)}
                            }
                        }
                    }
                }
            }

            div {
                style: "display: flex; justify-content: space-between; gap: 0.8rem; flex-wrap: wrap; padding: 0.85rem 1rem 1rem; border-top: 1px solid rgba(255,255,255,0.05);",
                div {
                    style: "display: flex; gap: 0.55rem; flex-wrap: wrap;",
                    {legend_badge(t(lang, "chart.candle.legend_candles"), "#1dd29b")}
                    {legend_badge("MA 7", "#f9b44d")}
                    {legend_badge("MA 21", "#53b7ff")}
                    {legend_badge(t(lang, "chart.candle.legend_volume"), "#cfb3ff")}
                }
                div {
                    style: format!("display: flex; gap: 0.7rem; flex-wrap: wrap; font-family: {};", VALUE_FONT),
                    span { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {:.4}", t(lang, "chart.candle.high"), highest)} }
                    span { style: "color: var(--text-muted); font-size: 0.78rem;", {format!("{} {:.4}", t(lang, "chart.candle.low"), lowest)} }
                }
            }
        }
    }
}

fn info_chip(label: &str, value: String, color: &str) -> Element {
    rsx! {
        div {
            style: "padding: 0.6rem 0.7rem; border-radius: 14px; background: rgba(255,255,255,0.035); border: 1px solid rgba(255,255,255,0.05); min-height: 62px;",
            div {
                style: format!("font-family: {}; color: rgba(189,202,216,0.72); font-size: 0.68rem; letter-spacing: 0.06em; text-transform: uppercase;", METRIC_FONT),
                "{label}"
            }
            div {
                style: format!("margin-top: 0.3rem; font-family: {}; color: {}; font-size: 0.84rem; font-weight: 700; line-height: 1.25;", VALUE_FONT, color),
                "{value}"
            }
        }
    }
}

fn legend_badge(label: &str, color: &str) -> Element {
    rsx! {
        div {
            style: "display: inline-flex; align-items: center; gap: 0.4rem; padding: 0.34rem 0.55rem; border-radius: 999px; background: rgba(255,255,255,0.04);",
            span {
                style: format!("width: 8px; height: 8px; border-radius: 999px; background: {};", color),
            }
            span {
                style: "font-size: 0.76rem; color: rgba(226,234,244,0.9);",
                "{label}"
            }
        }
    }
}

fn polyline_overlay(
    values: &[Option<f64>],
    candles: &[Candle],
    candle_space: f64,
    price_to_y: impl Fn(f64) -> f64,
    color: &str,
    view_width: f64,
) -> Element {
    let points = values
        .iter()
        .enumerate()
        .filter_map(|(idx, value)| {
            value.map(|price| {
                let x = DEFAULT_PADDING_LEFT + candle_space * idx as f64 + candle_space / 2.0;
                let y = price_to_y(price);
                format!("{x:.2},{y:.2}")
            })
        })
        .collect::<Vec<_>>()
        .join(" ");

    if points.is_empty() || candles.is_empty() {
        return rsx! { g {} };
    }

    rsx! {
        g {
            polyline {
                points: points,
                fill: "none",
                stroke: color,
                "stroke-width": "2",
                "stroke-linejoin": "round",
                "stroke-linecap": "round",
                "stroke-opacity": "0.92",
            }
            line {
                x1: view_width - DEFAULT_PADDING_RIGHT + 18.0,
                x2: view_width - DEFAULT_PADDING_RIGHT + 34.0,
                y1: 18.0,
                y2: 18.0,
                stroke: color,
                "stroke-width": "2",
            }
        }
    }
}

fn moving_average(candles: &[Candle], period: usize) -> Vec<Option<f64>> {
    if period == 0 {
        return vec![None; candles.len()];
    }

    let mut out = Vec::with_capacity(candles.len());
    let mut rolling_sum = 0.0;

    for (idx, candle) in candles.iter().enumerate() {
        rolling_sum += candle.close;
        if idx >= period {
            rolling_sum -= candles[idx - period].close;
        }

        if idx + 1 >= period {
            out.push(Some(rolling_sum / period as f64));
        } else {
            out.push(None);
        }
    }

    out
}

fn compact_number(value: f64) -> String {
    if value >= 1_000_000_000.0 {
        format!("{:.2}B", value / 1_000_000_000.0)
    } else if value >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("{:.2}K", value / 1_000.0)
    } else {
        format!("{value:.2}")
    }
}

fn short_time_label(value: &str) -> String {
    value
        .rsplit_once(' ')
        .map(|(_, tail)| tail.to_string())
        .unwrap_or_else(|| value.to_string())
}

fn label_step(candle_count: usize) -> usize {
    if candle_count > 72 {
        12
    } else if candle_count > 48 {
        8
    } else if candle_count > 24 {
        4
    } else {
        2
    }
}

fn price_bounds(candles: &[Candle]) -> (f64, f64) {
    let mut min_price = f64::MAX;
    let mut max_price = f64::MIN;

    for candle in candles {
        min_price = min_price.min(candle.low);
        max_price = max_price.max(candle.high);
    }

    if !min_price.is_finite() || !max_price.is_finite() {
        (0.0, 1.0)
    } else {
        let padding = (max_price - min_price).max(0.0001) * 0.06;
        (min_price - padding, max_price + padding)
    }
}
