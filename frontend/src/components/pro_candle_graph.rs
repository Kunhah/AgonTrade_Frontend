#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus::html::geometry::WheelDelta;

use super::candle_graph::Candle;
use crate::i18n::{t, Language};

const CHART_WIDTH: f64 = 1100.0;
const PADDING_LEFT: f64 = 8.0;
const PADDING_RIGHT: f64 = 72.0;
const PADDING_TOP: f64 = 12.0;
const PADDING_BOTTOM: f64 = 26.0;
const VOLUME_RATIO: f64 = 0.22;
const MIN_VISIBLE_CANDLES: f64 = 5.0;
const VALUE_FONT: &str =
    "\"IBM Plex Mono\", \"SFMono-Regular\", Consolas, \"Liberation Mono\", monospace";
const METRIC_FONT: &str = "\"Space Grotesk\", \"Inter\", \"Segoe UI\", sans-serif";

#[derive(Clone, Copy, Debug, PartialEq)]
struct VisibleRange {
    start: f64,
    end: f64,
}

impl VisibleRange {
    fn span(&self) -> f64 {
        (self.end - self.start).max(MIN_VISIBLE_CANDLES)
    }

    fn clamp_to(&mut self, total: f64) {
        let span = self.span();
        if span > total {
            self.start = 0.0;
            self.end = total.max(MIN_VISIBLE_CANDLES);
            return;
        }
        if self.start < 0.0 {
            self.end -= self.start;
            self.start = 0.0;
        }
        if self.end > total {
            let shift = self.end - total;
            self.start = (self.start - shift).max(0.0);
            self.end = total;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CrosshairState {
    x: f64,
    y: f64,
    candle_idx: usize,
    visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DragState {
    start_x: f64,
    range_start: f64,
    range_end: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct IndicatorToggles {
    ma_fast: bool,
    ma_slow: bool,
    ema_short: bool,
    ema_long: bool,
    bollinger: bool,
    vwap: bool,
    volume: bool,
}

impl Default for IndicatorToggles {
    fn default() -> Self {
        Self {
            ma_fast: true,
            ma_slow: true,
            ema_short: false,
            ema_long: false,
            bollinger: false,
            vwap: false,
            volume: true,
        }
    }
}

#[component]
pub fn ProCandleGraph(
    #[props(default = Language::EnUs)] lang: Language,
    #[props(default = "BTC/USDT".to_string())] pair: String,
    #[props(default = "5m".to_string())] timeframe: String,
    #[props(default = Vec::new())] data: Vec<Candle>,
    #[props(default = 520)] height: u32,
    #[props(default = String::new())] status_label: String,
    #[props(default = false)] is_connected: bool,
    #[props(default = false)] is_connecting: bool,
    #[props(default = vec!["1m".to_string(), "5m".to_string(), "15m".to_string(), "1h".to_string(), "4h".to_string(), "1d".to_string()])]
    available_intervals: Vec<String>,
    #[props(default)] on_interval_change: Option<EventHandler<String>>,
) -> Element {
    let height_f = height as f64;
    let chart_height = height_f - PADDING_TOP - PADDING_BOTTOM;
    let volume_height = (chart_height * VOLUME_RATIO).max(40.0);
    let price_height = chart_height - volume_height - 6.0;
    let chart_top = PADDING_TOP;
    let price_bottom = chart_top + price_height;
    let volume_top = price_bottom + 6.0;
    let volume_bottom = volume_top + volume_height;

    let total = data.len() as f64;

    let mut visible_range = use_signal(|| Option::<VisibleRange>::None);
    let mut last_data_len = use_signal(|| 0usize);
    // Tracks whether the user has manually zoomed/panned. While false, the
    // chart auto-fits to ALL available candles (fully zoomed out) — even as
    // more data streams in. Once the user scrolls/drags we flip this to true
    // and respect their viewport. Reset zoom button flips it back to false.
    let mut user_zoomed = use_signal(|| false);
    let mut crosshair = use_signal(|| Option::<CrosshairState>::None);
    let mut drag_state = use_signal(|| Option::<DragState>::None);
    let mut indicators = use_signal(IndicatorToggles::default);

    {
        let data_len = data.len();
        use_effect(use_reactive!(|data_len| {
            let prev = *last_data_len.peek();
            last_data_len.set(data_len);

            if data_len == 0 {
                // Fresh dataset (e.g. interval changed and the WS reconnected).
                // Drop any preserved viewport so the next non-empty data shows
                // fully zoomed out again.
                visible_range.set(None);
                user_zoomed.set(false);
                return;
            }

            let total = data_len as f64;
            let zoomed = *user_zoomed.peek();

            visible_range.with_mut(|maybe_range| {
                let mut range = maybe_range.unwrap_or(VisibleRange {
                    start: 0.0,
                    end: total.max(MIN_VISIBLE_CANDLES),
                });
                if !zoomed {
                    // Auto-fit: keep the full range visible regardless of how
                    // data grows in (REST batch landing, WS appending one at a
                    // time, bot-WS bulk replacement, etc.).
                    range = VisibleRange {
                        start: 0.0,
                        end: total.max(MIN_VISIBLE_CANDLES),
                    };
                } else if data_len > prev && range.end as usize >= prev {
                    // User had zoomed in and was at the live edge — follow it.
                    let span = range.end - range.start;
                    range.end = total;
                    range.start = (total - span).max(0.0);
                }
                range.clamp_to(total);
                *maybe_range = Some(range);
            });
        }));
    }

    // Reconciliation of `visible_range` against `data` happens in the effect
    // above, which fires *after* this render. On the frame where `data` shrinks
    // (WS bulk replace, refresh that briefly empties the series) the stored
    // range is still the old, larger one — leaving it unclamped here yields
    // inverted indices like `&data[279..0]`, which panics and poisons the whole
    // WASM module (every button stops working). Clamp against the current total
    // before any slicing so the render path can never see a stale range.
    let range = {
        let mut r = visible_range.read().unwrap_or(VisibleRange {
            start: 0.0,
            end: total.max(MIN_VISIBLE_CANDLES),
        });
        r.clamp_to(total.max(MIN_VISIBLE_CANDLES));
        r
    };
    let span = range.span().max(MIN_VISIBLE_CANDLES);
    let chart_inner_width = CHART_WIDTH - PADDING_LEFT - PADDING_RIGHT;
    let candle_space = chart_inner_width / span;
    let body_width = (candle_space * 0.62).clamp(1.5, 14.0);

    let (min_price, max_price) = price_bounds(&data, range.start, range.end);
    let price_span = (max_price - min_price).max(1e-6);
    let price_to_y = |p: f64| price_bottom - (p - min_price) / price_span * price_height;
    let y_to_price = |y: f64| max_price - (y - chart_top) / price_height * price_span;

    let max_volume = visible_volume_max(&data, range.start, range.end);
    let volume_to_y = |v: f64| volume_bottom - (v / max_volume.max(1e-9)) * (volume_height - 6.0);

    let last_candle = data.last().cloned();
    let last_close = last_candle.as_ref().map(|c| c.close).unwrap_or(0.0);
    let prev_close = if data.len() >= 2 {
        data[data.len() - 2].close
    } else {
        last_close
    };
    let delta = last_close - prev_close;
    let delta_pct = if prev_close.abs() > f64::EPSILON {
        delta / prev_close * 100.0
    } else {
        0.0
    };
    let delta_color = if delta >= 0.0 { "#1dd29b" } else { "#ff6b7c" };

    let visible_high = visible_extreme(&data, range.start, range.end, true);
    let visible_low = visible_extreme(&data, range.start, range.end, false);

    let toggles = *indicators.read();
    let crosshair_value = *crosshair.read();
    let cross_candle = crosshair_value
        .filter(|c| c.visible)
        .and_then(|c| data.get(c.candle_idx).cloned());

    let candle_x_center = move |idx: f64, span_local: f64| -> f64 {
        let pos = (idx - range.start + 0.5) / span_local;
        PADDING_LEFT + pos * chart_inner_width
    };

    let interval_buttons = available_intervals.clone();
    let active_interval = timeframe.clone();

    rsx! {
        div {
            class: "pro-candle-wrapper",
            style: "background: linear-gradient(180deg, #0d141d 0%, #070b11 100%); border-radius: 18px; border: 1px solid rgba(118,138,160,0.16); overflow: hidden; box-shadow: inset 0 1px 0 rgba(255,255,255,0.03);",

            // --- Header bar --------------------------------------------------------
            div {
                style: "display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: 0.85rem 1rem 0.55rem; border-bottom: 1px solid rgba(255,255,255,0.04); flex-wrap: wrap;",
                div {
                    style: "display: flex; align-items: center; gap: 0.85rem; min-width: 0;",
                    div {
                        style: "width: 38px; height: 38px; border-radius: 12px; background: linear-gradient(135deg, #19d79b 0%, #0f6f54 100%); display: grid; place-items: center; color: #071015; font-weight: 700; font-size: 0.85rem;",
                        {pair.chars().filter(|ch| ch.is_alphanumeric()).take(3).collect::<String>()}
                    }
                    div {
                        style: "min-width: 0;",
                        div {
                            style: "display: flex; align-items: baseline; gap: 0.55rem; flex-wrap: wrap;",
                            h3 { style: "margin: 0; color: var(--text-light); font-size: 1.05rem;", "{pair}" }
                            span {
                                style: format!("font-family: {}; color: rgba(189,202,216,0.78); font-size: 0.74rem; letter-spacing: 0.06em; text-transform: uppercase;", METRIC_FONT),
                                "{active_interval}"
                            }
                        }
                        div {
                            style: "display: flex; align-items: baseline; gap: 0.55rem; flex-wrap: wrap; margin-top: 0.15rem;",
                            span {
                                style: format!("font-family: {}; color: #eef3ff; font-size: 1.4rem; font-weight: 700; line-height: 1;", VALUE_FONT),
                                {format!("{last_close:.4}")}
                            }
                            span {
                                style: format!("font-family: {}; color: {}; font-size: 0.85rem; font-weight: 700;", VALUE_FONT, delta_color),
                                {format!("{:+.4} ({:+.2}%)", delta, delta_pct)}
                            }
                        }
                    }
                }
                div {
                    style: "display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap;",
                    span {
                        style: format!(
                            "display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.32rem 0.55rem; border-radius: 999px; background: rgba(255,255,255,0.04); color: {}; font-size: 0.75rem; font-weight: 600;",
                            if is_connected { "#86f1c7" } else if is_connecting { "#ffd784" } else { "#ff9aa6" }
                        ),
                        span {
                            style: format!(
                                "width: 7px; height: 7px; border-radius: 50%; background: {};",
                                if is_connected { "#1dd29b" } else if is_connecting { "#ffc107" } else { "#ff5b6b" }
                            ),
                        }
                        if status_label.is_empty() {
                            span { { t(lang, "chart.pro.idle") } }
                        } else {
                            span { "{status_label}" }
                        }
                    }
                }
            }

            // --- Toolbar -----------------------------------------------------------
            div {
                style: "display: flex; align-items: center; justify-content: space-between; gap: 0.85rem; padding: 0.55rem 1rem; border-bottom: 1px solid rgba(255,255,255,0.04); flex-wrap: wrap;",
                // Interval selector
                div {
                    style: "display: inline-flex; gap: 0.25rem; padding: 0.18rem; background: rgba(255,255,255,0.04); border-radius: 999px;",
                    for interval in interval_buttons.iter().cloned() {
                        {
                            let label = interval.clone();
                            let cb_value = interval.clone();
                            let is_active = label.eq_ignore_ascii_case(&active_interval);
                            let on_change = on_interval_change.clone();
                            rsx! {
                                button {
                                    r#type: "button",
                                    style: format!(
                                        "border: none; cursor: pointer; padding: 0.32rem 0.68rem; border-radius: 999px; font-size: 0.74rem; font-weight: 600; font-family: {}; color: {}; background: {}; transition: background 0.15s;",
                                        VALUE_FONT,
                                        if is_active { "#0a1118" } else { "rgba(226,234,244,0.85)" },
                                        if is_active { "#1dd29b" } else { "transparent" }
                                    ),
                                    onclick: move |_| {
                                        if let Some(handler) = on_change.as_ref() {
                                            handler.call(cb_value.clone());
                                        }
                                    },
                                    "{label}"
                                }
                            }
                        }
                    }
                }
                // Indicator toggles
                div {
                    style: "display: inline-flex; gap: 0.25rem; flex-wrap: wrap;",
                    {indicator_chip("MA 7", "#f9b44d", toggles.ma_fast, move |v| indicators.with_mut(|t| t.ma_fast = v))}
                    {indicator_chip("MA 21", "#53b7ff", toggles.ma_slow, move |v| indicators.with_mut(|t| t.ma_slow = v))}
                    {indicator_chip("EMA 12", "#c08bff", toggles.ema_short, move |v| indicators.with_mut(|t| t.ema_short = v))}
                    {indicator_chip("EMA 26", "#ffa3d0", toggles.ema_long, move |v| indicators.with_mut(|t| t.ema_long = v))}
                    {indicator_chip("BB", "#7ad3ff", toggles.bollinger, move |v| indicators.with_mut(|t| t.bollinger = v))}
                    {indicator_chip("VWAP", "#ffe17a", toggles.vwap, move |v| indicators.with_mut(|t| t.vwap = v))}
                    {indicator_chip(t(lang, "chart.pro.vol"), "#cfb3ff", toggles.volume, move |v| indicators.with_mut(|t| t.volume = v))}
                    button {
                        r#type: "button",
                        style: format!(
                            "border: 1px solid rgba(255,255,255,0.08); background: rgba(255,255,255,0.04); color: rgba(226,234,244,0.85); cursor: pointer; padding: 0.28rem 0.6rem; border-radius: 8px; font-size: 0.74rem; font-weight: 600; font-family: {};",
                            METRIC_FONT
                        ),
                        title: t(lang, "chart.pro.reset_zoom").to_string(),
                        onclick: move |_| {
                            visible_range.set(Some(VisibleRange { start: 0.0, end: total.max(MIN_VISIBLE_CANDLES) }));
                            user_zoomed.set(false);
                        },
                        { t(lang, "chart.pro.reset") }
                    }
                }
            }

            // --- Chart SVG ---------------------------------------------------------
            div {
                style: "position: relative; width: 100%; overflow: hidden;",
                svg {
                    width: format!("{}", CHART_WIDTH),
                    height: format!("{}", height_f),
                    view_box: format!("0 0 {} {}", CHART_WIDTH, height_f),
                    // "none" stretches viewBox content to exactly fill the rendered
                    // box on both axes — combined with the CSS aspect-ratio below
                    // there's no distortion, and mouse coords map directly via
                    // separate x/y scale factors (no letterbox math required).
                    preserve_aspect_ratio: "none",
                    style: format!(
                        "display: block; width: 100%; height: auto; aspect-ratio: {} / {}; cursor: crosshair; user-select: none; touch-action: none;",
                        CHART_WIDTH, height_f
                    ),
                    onmousemove: {
                        let total_len = data.len();
                        let candle_space_local = candle_space;
                        move |evt: MouseEvent| {
                            let Some((svg_x, svg_y)) = svg_point_from_mouse(&evt, height_f) else {
                                return;
                            };

                            // Drag-pan when mouse held
                            if let Some(start) = *drag_state.read() {
                                let dx = svg_x - start.start_x;
                                let candles_dx = dx / candle_space_local;
                                let new_start = start.range_start - candles_dx;
                                let new_end = start.range_end - candles_dx;
                                let mut next = VisibleRange { start: new_start, end: new_end };
                                next.clamp_to(total_len as f64);
                                visible_range.set(Some(next));
                                user_zoomed.set(true);
                                return;
                            }

                            if total_len == 0 || svg_x < PADDING_LEFT || svg_x > CHART_WIDTH - PADDING_RIGHT
                                || svg_y < chart_top || svg_y > volume_bottom {
                                if crosshair.read().is_some() {
                                    crosshair.set(None);
                                }
                                return;
                            }

                            let frac = (svg_x - PADDING_LEFT) / chart_inner_width;
                            let idx_f = range.start + frac * span;
                            let idx = idx_f.floor().clamp(0.0, (total_len.saturating_sub(1)) as f64) as usize;
                            crosshair.set(Some(CrosshairState {
                                x: svg_x,
                                y: svg_y,
                                candle_idx: idx,
                                visible: true,
                            }));
                        }
                    },
                    onmouseleave: move |_| {
                        crosshair.set(None);
                        drag_state.set(None);
                    },
                    onmousedown: move |evt: MouseEvent| {
                        if let Some((svg_x, _)) = svg_point_from_mouse(&evt, height_f) {
                            drag_state.set(Some(DragState {
                                start_x: svg_x,
                                range_start: range.start,
                                range_end: range.end,
                            }));
                        }
                    },
                    onmouseup: move |_| {
                        drag_state.set(None);
                    },
                    onwheel: {
                        let total_len = data.len();
                        move |evt: WheelEvent| {
                            evt.stop_propagation();
                            evt.prevent_default();
                            // Zooming needs at least MIN_VISIBLE_CANDLES of data; with fewer
                            // (e.g. the offline preview's empty series) the clamp below would be
                            // clamp(5.0, 0.0) and f64::clamp panics on min > max, taking the SPA
                            // down with a BorrowMutError cascade. Nothing to zoom — bail.
                            if (total_len as f64) < MIN_VISIBLE_CANDLES {
                                return;
                            }
                            let Some((svg_x, _)) = svg_point_from_wheel(&evt, height_f) else {
                                return;
                            };
                            let delta_y = match evt.delta() {
                                WheelDelta::Pixels(v) => v.y,
                                WheelDelta::Lines(v) => v.y * 28.0,
                                WheelDelta::Pages(v) => v.y * 380.0,
                            };
                            let factor = if delta_y > 0.0 { 1.18 } else { 1.0 / 1.18 };
                            let frac = ((svg_x - PADDING_LEFT) / chart_inner_width).clamp(0.0, 1.0);
                            let pivot_idx = range.start + frac * span;
                            let new_span = (span * factor).clamp(MIN_VISIBLE_CANDLES, total_len as f64);
                            let mut new_start = pivot_idx - frac * new_span;
                            let mut new_end = new_start + new_span;
                            if new_start < 0.0 {
                                new_end -= new_start;
                                new_start = 0.0;
                            }
                            if new_end > total_len as f64 {
                                let shift = new_end - total_len as f64;
                                new_start = (new_start - shift).max(0.0);
                                new_end = total_len as f64;
                            }
                            visible_range.set(Some(VisibleRange { start: new_start, end: new_end }));
                            user_zoomed.set(true);
                        }
                    },

                    // Background panel
                    rect {
                        x: 0.0,
                        y: 0.0,
                        width: CHART_WIDTH,
                        height: height_f,
                        fill: "transparent",
                    }

                    // Horizontal price grid
                    {
                        let steps = 5;
                        rsx! {
                            for s in 0..=steps {
                                {
                                    let t = s as f64 / steps as f64;
                                    let y = chart_top + t * price_height;
                                    let p = max_price - t * price_span;
                                    rsx! {
                                        line {
                                            x1: PADDING_LEFT,
                                            x2: CHART_WIDTH - PADDING_RIGHT + 6.0,
                                            y1: y,
                                            y2: y,
                                            stroke: "rgba(255,255,255,0.05)",
                                            stroke_width: "1",
                                            stroke_dasharray: "3 5",
                                        }
                                        text {
                                            x: CHART_WIDTH - PADDING_RIGHT + 12.0,
                                            y: y + 3.5,
                                            fill: "rgba(216,224,235,0.78)",
                                            "font-size": "10.5px",
                                            "font-family": VALUE_FONT,
                                            {format_price(p)}
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Volume separator
                    line {
                        x1: PADDING_LEFT,
                        x2: CHART_WIDTH - PADDING_RIGHT + 6.0,
                        y1: volume_top - 1.0,
                        y2: volume_top - 1.0,
                        stroke: "rgba(255,255,255,0.07)",
                        stroke_width: "1",
                    }

                    // Candles & volume — iterate only the visible slice instead
                    // of the whole 1000-candle buffer. Crosshair re-renders fire
                    // on every mousemove; iterating all 1000 was burning enough
                    // CPU that interval changes appeared to lock up the page.
                    {
                        let vis_start = range.start.floor().max(0.0) as usize;
                        let vis_end = (range.end.ceil() as usize).min(data.len());
                        // Decimate when fully zoomed out: with ~1px per candle
                        // there's no point drawing every one.
                        let stride = if candle_space < 1.5 {
                            (1.5 / candle_space).ceil() as usize
                        } else {
                            1
                        };
                        let last_idx = data.len().saturating_sub(1);
                        rsx! {
                            for idx in (vis_start..vis_end).step_by(stride.max(1)) {
                                {
                                    let candle = &data[idx];
                                    let x = candle_x_center(idx as f64, span);
                                    let high_y = price_to_y(candle.high);
                                    let low_y = price_to_y(candle.low);
                                    let open_y = price_to_y(candle.open);
                                    let close_y = price_to_y(candle.close);
                                    let (body_top, body_bottom) = if candle.close >= candle.open {
                                        (close_y, open_y)
                                    } else {
                                        (open_y, close_y)
                                    };
                                    let color = if candle.close >= candle.open { "#1dd29b" } else { "#ff6275" };
                                    let opacity = if idx == last_idx { 1.0 } else { 0.92 };
                                    let vol_top = volume_to_y(candle.volume);
                                    let vol_h = (volume_bottom - vol_top).max(1.0);
                                    rsx! {
                                        g {
                                            if toggles.volume {
                                                rect {
                                                    x: x - body_width / 2.0,
                                                    y: vol_top,
                                                    width: body_width,
                                                    height: vol_h,
                                                    rx: 1.5,
                                                    fill: color,
                                                    "fill-opacity": "0.42",
                                                }
                                            }
                                            line {
                                                x1: x,
                                                x2: x,
                                                y1: high_y,
                                                y2: low_y,
                                                stroke: color,
                                                "stroke-width": "1.2",
                                                "stroke-linecap": "round",
                                                "stroke-opacity": opacity,
                                            }
                                            rect {
                                                x: x - body_width / 2.0,
                                                y: body_top,
                                                width: body_width.max(1.0),
                                                height: (body_bottom - body_top).abs().max(1.5),
                                                rx: 1.5,
                                                fill: color,
                                                "fill-opacity": opacity,
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Indicator overlays
                    if toggles.ma_fast {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#f9b44d", IndicatorKind::Sma(7))}
                    }
                    if toggles.ma_slow {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#53b7ff", IndicatorKind::Sma(21))}
                    }
                    if toggles.ema_short {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#c08bff", IndicatorKind::Ema(12))}
                    }
                    if toggles.ema_long {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#ffa3d0", IndicatorKind::Ema(26))}
                    }
                    if toggles.vwap {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#ffe17a", IndicatorKind::Vwap)}
                    }
                    if toggles.bollinger {
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#7ad3ff", IndicatorKind::BollingerUpper(20, 2.0))}
                        {indicator_polyline(&data, range, span, candle_x_center, price_to_y, "#7ad3ff", IndicatorKind::BollingerLower(20, 2.0))}
                    }

                    // Last price tag
                    if let Some(_) = last_candle.as_ref() {
                        {
                            let last_y = price_to_y(last_close);
                            rsx! {
                                line {
                                    x1: PADDING_LEFT,
                                    x2: CHART_WIDTH - PADDING_RIGHT + 6.0,
                                    y1: last_y,
                                    y2: last_y,
                                    stroke: "rgba(29,210,155,0.55)",
                                    "stroke-width": "1",
                                    stroke_dasharray: "5 5",
                                }
                                rect {
                                    x: CHART_WIDTH - PADDING_RIGHT + 8.0,
                                    y: last_y - 9.0,
                                    width: 60.0,
                                    height: 18.0,
                                    rx: 4.0,
                                    fill: "rgba(29,210,155,0.18)",
                                    stroke: "rgba(29,210,155,0.85)",
                                    "stroke-width": "1",
                                }
                                text {
                                    x: CHART_WIDTH - PADDING_RIGHT + 38.0,
                                    y: last_y + 3.5,
                                    fill: "#86f1c7",
                                    "text-anchor": "middle",
                                    "font-size": "10.5px",
                                    "font-family": VALUE_FONT,
                                    {format_price(last_close)}
                                }
                            }
                        }
                    }

                    // X-axis time labels (pixel-spaced so they never overlap)
                    {
                        let step = label_step_for_space(candle_space);
                        let start_idx = range.start.floor().max(0.0) as usize;
                        let end_idx = (range.end.ceil() as usize).min(data.len());
                        let daily = span_is_daily_or_longer(&data, start_idx, end_idx);
                        rsx! {
                            for idx in (start_idx..end_idx).step_by(step) {
                                {
                                    let x = candle_x_center(idx as f64, span);
                                    let candle = &data[idx];
                                    rsx! {
                                        text {
                                            x: x,
                                            y: height_f - 8.0,
                                            fill: "rgba(172,184,198,0.78)",
                                            "text-anchor": "middle",
                                            "font-size": "10px",
                                            "font-family": VALUE_FONT,
                                            {x_axis_label(&candle.time, daily)}
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Crosshair overlay
                    if let Some(cs) = crosshair_value {
                        if cs.visible {
                            {
                                let snap_x = if let Some(_c) = data.get(cs.candle_idx) {
                                    candle_x_center(cs.candle_idx as f64, span)
                                } else {
                                    cs.x
                                };
                                let price_at_y = y_to_price(cs.y.clamp(chart_top, price_bottom));
                                rsx! {
                                    g {
                                        line {
                                            x1: snap_x,
                                            x2: snap_x,
                                            y1: chart_top,
                                            y2: volume_bottom,
                                            stroke: "rgba(226,234,244,0.4)",
                                            "stroke-width": "1",
                                            stroke_dasharray: "3 3",
                                        }
                                        line {
                                            x1: PADDING_LEFT,
                                            x2: CHART_WIDTH - PADDING_RIGHT + 6.0,
                                            y1: cs.y.clamp(chart_top, volume_bottom),
                                            y2: cs.y.clamp(chart_top, volume_bottom),
                                            stroke: "rgba(226,234,244,0.4)",
                                            "stroke-width": "1",
                                            stroke_dasharray: "3 3",
                                        }
                                        if cs.y >= chart_top && cs.y <= price_bottom {
                                            rect {
                                                x: CHART_WIDTH - PADDING_RIGHT + 8.0,
                                                y: cs.y - 9.0,
                                                width: 60.0,
                                                height: 18.0,
                                                rx: 4.0,
                                                fill: "rgba(15,22,30,0.95)",
                                                stroke: "rgba(226,234,244,0.4)",
                                                "stroke-width": "1",
                                            }
                                            text {
                                                x: CHART_WIDTH - PADDING_RIGHT + 38.0,
                                                y: cs.y + 3.5,
                                                fill: "#eef3ff",
                                                "text-anchor": "middle",
                                                "font-size": "10.5px",
                                                "font-family": VALUE_FONT,
                                                {format_price(price_at_y)}
                                            }
                                        }
                                        if let Some(c) = data.get(cs.candle_idx) {
                                            {
                                                // Always show the full timestamp on hover so
                                                // user knows exactly when this candle is.
                                                let label = c.time.clone();
                                                let lw = (label.len() as f64 * 6.0 + 14.0).max(48.0);
                                                rsx! {
                                                    rect {
                                                        x: snap_x - lw / 2.0,
                                                        y: height_f - PADDING_BOTTOM + 4.0,
                                                        width: lw,
                                                        height: 16.0,
                                                        rx: 4.0,
                                                        fill: "rgba(15,22,30,0.95)",
                                                        stroke: "rgba(226,234,244,0.4)",
                                                        "stroke-width": "1",
                                                    }
                                                    text {
                                                        x: snap_x,
                                                        y: height_f - PADDING_BOTTOM + 15.5,
                                                        fill: "#eef3ff",
                                                        "text-anchor": "middle",
                                                        "font-size": "10px",
                                                        "font-family": VALUE_FONT,
                                                        "{label}"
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

                // OHLC tooltip (HTML overlay so it can sit above SVG with rounded corners)
                if let Some(c) = cross_candle.as_ref() {
                    {
                        let cs = crosshair_value.unwrap();
                        let left_pct = (cs.x / CHART_WIDTH * 100.0).clamp(2.0, 70.0);
                        let body_color = if c.close >= c.open { "#1dd29b" } else { "#ff6275" };
                        let chg = c.close - c.open;
                        let chg_pct = if c.open.abs() > f64::EPSILON { chg / c.open * 100.0 } else { 0.0 };
                        rsx! {
                            div {
                                style: format!(
                                    "position: absolute; top: 8px; left: {left_pct}%; transform: translateX(0); pointer-events: none; background: rgba(8,12,18,0.9); border: 1px solid rgba(226,234,244,0.16); border-radius: 10px; padding: 0.5rem 0.65rem; min-width: 168px; backdrop-filter: blur(10px); font-family: {VALUE_FONT}; font-size: 0.74rem; color: rgba(226,234,244,0.92); box-shadow: 0 12px 24px rgba(0,0,0,0.35); z-index: 5;"
                                ),
                                div { style: "font-family: {METRIC_FONT}; color: rgba(189,202,216,0.78); font-size: 0.68rem; letter-spacing: 0.06em; text-transform: uppercase; margin-bottom: 0.35rem;",
                                    {format!("{} • {}", c.time, active_interval)}
                                }
                                div { style: "display: grid; grid-template-columns: auto auto; column-gap: 0.6rem; row-gap: 0.18rem;",
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.open") } }
                                    span { style: "text-align: right;", {format_price(c.open)} }
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.high") } }
                                    span { style: "text-align: right;", {format_price(c.high)} }
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.low") } }
                                    span { style: "text-align: right;", {format_price(c.low)} }
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.close") } }
                                    span { style: format!("text-align: right; color: {body_color}; font-weight: 700;"), {format_price(c.close)} }
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.change") } }
                                    span { style: format!("text-align: right; color: {body_color};"),
                                        {format!("{:+.4} ({:+.2}%)", chg, chg_pct)}
                                    }
                                    span { style: "color: rgba(189,202,216,0.78);", { t(lang, "chart.pro.volume") } }
                                    span { style: "text-align: right;", {format_volume(c.volume)} }
                                }
                            }
                        }
                    }
                }
            }

            // --- Footer stats -----------------------------------------------------
            div {
                style: "display: flex; justify-content: space-between; gap: 0.65rem; padding: 0.55rem 1rem 0.75rem; border-top: 1px solid rgba(255,255,255,0.04); flex-wrap: wrap;",
                div {
                    style: format!("display: flex; gap: 0.85rem; flex-wrap: wrap; font-family: {};", VALUE_FONT),
                    span { style: "color: rgba(189,202,216,0.78); font-size: 0.74rem;", {format!("{} {}", t(lang, "chart.pro.visible"), (range.end - range.start).round() as i64)} }
                    span { style: "color: rgba(189,202,216,0.78); font-size: 0.74rem;", {format!("{} {}", t(lang, "chart.pro.range_high"), format_price(visible_high))} }
                    span { style: "color: rgba(189,202,216,0.78); font-size: 0.74rem;", {format!("{} {}", t(lang, "chart.pro.range_low"), format_price(visible_low))} }
                }
                div {
                    style: format!("display: flex; gap: 0.85rem; flex-wrap: wrap; font-family: {}; color: rgba(172,184,198,0.78); font-size: 0.7rem;", METRIC_FONT),
                    span { { t(lang, "chart.pro.controls_hint") } }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum IndicatorKind {
    Sma(usize),
    Ema(usize),
    Vwap,
    BollingerUpper(usize, f64),
    BollingerLower(usize, f64),
}

fn indicator_polyline(
    data: &[Candle],
    range: VisibleRange,
    span: f64,
    x_center: impl Fn(f64, f64) -> f64,
    price_to_y: impl Fn(f64) -> f64,
    color: &str,
    kind: IndicatorKind,
) -> Element {
    let series: Vec<Option<f64>> = match kind {
        IndicatorKind::Sma(p) => sma_series(data, p),
        IndicatorKind::Ema(p) => ema_full_series(data, p),
        IndicatorKind::Vwap => vwap_series(data),
        IndicatorKind::BollingerUpper(p, m) => bollinger_series(data, p, m, true),
        IndicatorKind::BollingerLower(p, m) => bollinger_series(data, p, m, false),
    };
    let start_idx = range.start.floor().max(0.0) as usize;
    let end_idx = (range.end.ceil() as usize).min(data.len());
    let pts: Vec<String> = (start_idx..end_idx)
        .filter_map(|idx| {
            series.get(idx).copied().flatten().map(|v| {
                let x = x_center(idx as f64, span);
                let y = price_to_y(v);
                format!("{x:.2},{y:.2}")
            })
        })
        .collect();
    if pts.is_empty() {
        return rsx! { g {} };
    }
    let pts_str = pts.join(" ");
    rsx! {
        polyline {
            points: pts_str,
            fill: "none",
            stroke: color,
            "stroke-width": "1.4",
            "stroke-linejoin": "round",
            "stroke-linecap": "round",
            "stroke-opacity": "0.92",
        }
    }
}

fn indicator_chip(
    label: &'static str,
    color: &'static str,
    active: bool,
    mut on_toggle: impl FnMut(bool) + 'static,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            style: format!(
                "border: 1px solid {}; cursor: pointer; padding: 0.28rem 0.55rem; border-radius: 8px; display: inline-flex; align-items: center; gap: 0.32rem; font-size: 0.72rem; font-weight: 600; font-family: {}; color: {}; background: {};",
                if active { color } else { "rgba(255,255,255,0.08)" },
                METRIC_FONT,
                if active { "#0a1118" } else { "rgba(226,234,244,0.78)" },
                if active { color } else { "transparent" }
            ),
            onclick: move |_| on_toggle(!active),
            span { style: format!("width: 6px; height: 6px; border-radius: 50%; background: {};", if active { "#0a1118" } else { color }) }
            "{label}"
        }
    }
}

fn price_bounds(data: &[Candle], start: f64, end: f64) -> (f64, f64) {
    let s = start.floor().max(0.0) as usize;
    let e = (end.ceil() as usize).min(data.len());
    // Guard against s > e which panics on the slice. Happens when the
    // dashboard auto-selects a freshly-created bot whose kline data
    // hasn't loaded yet but the chart still has a stale viewport from
    // the previous bot (start/end pointing past the new empty data).
    if s >= e {
        return (0.0, 1.0);
    }
    let mut lo = f64::MAX;
    let mut hi = f64::MIN;
    for c in &data[s..e] {
        lo = lo.min(c.low);
        hi = hi.max(c.high);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return (0.0, 1.0);
    }
    let pad = (hi - lo).max(1e-6) * 0.06;
    (lo - pad, hi + pad)
}

fn visible_volume_max(data: &[Candle], start: f64, end: f64) -> f64 {
    let s = start.floor().max(0.0) as usize;
    let e = (end.ceil() as usize).min(data.len());
    // Same guard as price_bounds — avoid s > e slice panic when the bot
    // selection changes faster than the kline data loads.
    if s >= e {
        return 1e-9;
    }
    data[s..e].iter().map(|c| c.volume).fold(1e-9, f64::max)
}

fn visible_extreme(data: &[Candle], start: f64, end: f64, high: bool) -> f64 {
    let s = start.floor().max(0.0) as usize;
    let e = (end.ceil() as usize).min(data.len());
    if s >= e {
        return if high { f64::MIN } else { f64::MAX };
    }
    if high {
        data[s..e].iter().map(|c| c.high).fold(f64::MIN, f64::max)
    } else {
        data[s..e].iter().map(|c| c.low).fold(f64::MAX, f64::min)
    }
}

fn sma_series(data: &[Candle], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; data.len()];
    if period == 0 || data.len() < period {
        return out;
    }
    let mut sum = 0.0;
    for (i, c) in data.iter().enumerate() {
        sum += c.close;
        if i >= period {
            sum -= data[i - period].close;
        }
        if i + 1 >= period {
            out[i] = Some(sum / period as f64);
        }
    }
    out
}

fn ema_full_series(data: &[Candle], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; data.len()];
    if period == 0 || data.len() < period {
        return out;
    }
    let k = 2.0 / (period as f64 + 1.0);
    let seed: f64 = data[..period].iter().map(|c| c.close).sum::<f64>() / period as f64;
    out[period - 1] = Some(seed);
    let mut prev = seed;
    for i in period..data.len() {
        let next = data[i].close * k + prev * (1.0 - k);
        out[i] = Some(next);
        prev = next;
    }
    out
}

fn vwap_series(data: &[Candle]) -> Vec<Option<f64>> {
    let mut out = vec![None; data.len()];
    let mut tp_vol = 0.0;
    let mut vol = 0.0;
    for (i, c) in data.iter().enumerate() {
        let tp = (c.high + c.low + c.close) / 3.0;
        tp_vol += tp * c.volume;
        vol += c.volume;
        if vol > 0.0 {
            out[i] = Some(tp_vol / vol);
        }
    }
    out
}

fn bollinger_series(data: &[Candle], period: usize, mult: f64, upper: bool) -> Vec<Option<f64>> {
    let mut out = vec![None; data.len()];
    if period == 0 || data.len() < period {
        return out;
    }
    for i in period - 1..data.len() {
        let slice = &data[i + 1 - period..=i];
        let mean: f64 = slice.iter().map(|c| c.close).sum::<f64>() / period as f64;
        let var: f64 = slice
            .iter()
            .map(|c| {
                let d = c.close - mean;
                d * d
            })
            .sum::<f64>()
            / period as f64;
        let sd = var.sqrt();
        out[i] = Some(if upper { mean + mult * sd } else { mean - mult * sd });
    }
    out
}

// Pixel-based label step. Aim for at least ~MIN_LABEL_PX viewBox pixels between
// labels, which is wide enough that "MM-DD" or "HH:MM" labels never overlap at
// any zoom level.
const MIN_LABEL_PX: f64 = 78.0;
fn label_step_for_space(candle_space: f64) -> usize {
    if candle_space <= 0.0 {
        return 1;
    }
    ((MIN_LABEL_PX / candle_space).ceil() as usize).max(1)
}

// Pick the most informative substring of a "YYYY-MM-DD HH:MM" timestamp for
// display on the x-axis given the visible time-span. Daily+ intervals (where
// HH:MM repeats as "00:00") show the date; intraday shows the time.
fn x_axis_label(value: &str, daily_or_longer: bool) -> String {
    if daily_or_longer {
        // "YYYY-MM-DD HH:MM" → "MM-DD" (drop year + drop time)
        if let Some((date, _)) = value.split_once(' ') {
            return date.get(5..).unwrap_or(date).to_string();
        }
        value.to_string()
    } else {
        // "YYYY-MM-DD HH:MM" → "HH:MM"
        value
            .rsplit_once(' ')
            .map(|(_, tail)| tail.to_string())
            .unwrap_or_else(|| value.to_string())
    }
}

// Heuristic: if all visible candles share the same HH:MM, this is a daily+
// dataset and we should show the date on the axis instead of the (constant) time.
fn span_is_daily_or_longer(data: &[Candle], start: usize, end: usize) -> bool {
    // Defensive: callers derive `start`/`end` from a float range that can lag a
    // frame behind `data`, so an inverted or out-of-bounds window must never
    // panic (a panic here takes the whole SPA down).
    if start >= end || end > data.len() {
        return false;
    }
    let slice = &data[start..end];
    if slice.len() < 2 {
        return false;
    }
    let first_time = slice
        .first()
        .and_then(|c| c.time.rsplit_once(' '))
        .map(|(_, t)| t);
    let last_time = slice
        .last()
        .and_then(|c| c.time.rsplit_once(' '))
        .map(|(_, t)| t);
    matches!((first_time, last_time), (Some(a), Some(b)) if a == b)
}

fn format_price(p: f64) -> String {
    let abs = p.abs();
    if abs >= 1000.0 {
        format!("{p:.2}")
    } else if abs >= 1.0 {
        format!("{p:.4}")
    } else if abs >= 0.01 {
        format!("{p:.5}")
    } else if abs == 0.0 {
        "0".to_string()
    } else {
        format!("{p:.8}")
    }
}

fn format_volume(v: f64) -> String {
    if v >= 1_000_000_000.0 {
        format!("{:.2}B", v / 1_000_000_000.0)
    } else if v >= 1_000_000.0 {
        format!("{:.2}M", v / 1_000_000.0)
    } else if v >= 1_000.0 {
        format!("{:.2}K", v / 1_000.0)
    } else {
        format!("{v:.2}")
    }
}

// Map a mouse/wheel event to viewBox coordinates of the SVG.
//
// We **cannot** use Dioxus's `element_coordinates()` (which calls JS
// `offsetX/Y`): those values are relative to the **event target**, i.e. the
// child SVG shape under the cursor (rects, lines, polylines), not the parent
// SVG element. As the mouse moves across different child shapes the offsets
// reset relative to each shape's own bounding box, producing severe crosshair
// jitter / misalignment.
//
// Instead we use viewport-relative `clientX/Y` and subtract the SVG element's
// `getBoundingClientRect().left/top` to get a position relative to the SVG,
// then scale into viewBox units using the rect's actual rendered size.
#[cfg(target_arch = "wasm32")]
fn svg_point_from_mouse(evt: &MouseEvent, height_f: f64) -> Option<(f64, f64)> {
    use dioxus_web::WebEventExt;
    use wasm_bindgen::JsCast;
    let web_evt = evt.try_as_web_event()?;
    let el = web_evt
        .current_target()?
        .dyn_into::<web_sys::Element>()
        .ok()?;
    let rect = el.get_bounding_client_rect();
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let client = evt.client_coordinates();
    let svg_x = (client.x - rect.left()) * (CHART_WIDTH / w);
    let svg_y = (client.y - rect.top()) * (height_f / h);
    Some((svg_x, svg_y))
}

#[cfg(not(target_arch = "wasm32"))]
fn svg_point_from_mouse(_evt: &MouseEvent, _height_f: f64) -> Option<(f64, f64)> {
    None
}

#[cfg(target_arch = "wasm32")]
fn svg_point_from_wheel(evt: &WheelEvent, height_f: f64) -> Option<(f64, f64)> {
    use dioxus_web::WebEventExt;
    use wasm_bindgen::JsCast;
    let web_evt = evt.try_as_web_event()?;
    let el = web_evt
        .current_target()?
        .dyn_into::<web_sys::Element>()
        .ok()?;
    let rect = el.get_bounding_client_rect();
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let client = evt.client_coordinates();
    let svg_x = (client.x - rect.left()) * (CHART_WIDTH / w);
    let svg_y = (client.y - rect.top()) * (height_f / h);
    Some((svg_x, svg_y))
}

#[cfg(not(target_arch = "wasm32"))]
fn svg_point_from_wheel(_evt: &WheelEvent, _height_f: f64) -> Option<(f64, f64)> {
    None
}
