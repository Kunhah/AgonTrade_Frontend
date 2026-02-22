#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

const DEFAULT_HEIGHT: f64 = 260.0;
const DEFAULT_PADDING: f64 = 16.0;
const GRID_STEPS: usize = 4;
const METRIC_FONT: &str = "\"Space Grotesk\", \"Inter\", \"Segoe UI\", sans-serif";
const VALUE_FONT: &str = "\"IBM Plex Mono\", \"SFMono-Regular\", Consolas, \"Liberation Mono\", monospace";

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

/// Compact, self contained candlestick graph inspired by Dexscreener.
/// Data can be provided by the caller; when omitted a small synthetic series is rendered.
#[component]
pub fn CandleGraph(
    #[props(default = "BTC/USDT".to_string())] pair: String,
    #[props(default = "5m".to_string())] timeframe: String,
    #[props(default = Vec::new())] data: Vec<Candle>,
    #[props(default = DEFAULT_HEIGHT as u32)] height: u32,
) -> Element {
    if data.is_empty() {
        return rsx! {
            div {
                class: "card",
                style: "background: radial-gradient(120% 120% at 10% 20%, #1c2b2f 0%, #0f171c 45%, #0b1114 100%); overflow: hidden;",
                div {
                    style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem;",
                    div {
                        style: "display: flex; align-items: center; gap: 0.75rem;",
                        div {
                            style: "width: 38px; height: 38px; border-radius: 12px; background: linear-gradient(135deg, #1dd29b 0%, #12664f 100%); display: grid; place-items: center; color: #051014; font-weight: 700; font-size: 0.9rem;",
                            {pair.chars().take(3).collect::<String>()}
                        }
                        div {
                            h3 {
                                style: "margin: 0; color: var(--text-light);",
                                "{pair}"
                            }
                            span {
                                style: "color: var(--text-muted); font-size: 0.8rem;",
                                "{timeframe} | Candles"
                            }
                        }
                    }
                    div {
                        style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-muted); font-size: 0.9rem;",
                        span { "Last" }
                        span {
                            style: "color: var(--text-muted); font-weight: 700;",
                            "--"
                        }
                    }
                }
                div {
                    style: "height: 220px; display: grid; place-items: center; color: var(--text-muted); font-size: 0.95rem;",
                    "Waiting for data..."
                }
            }
        };
    }

    let candles = data;
    let inner_height = height as f64 - DEFAULT_PADDING * 2.0;
    let candle_space = 18.0;
    let body_width = 10.0;
    let view_width = DEFAULT_PADDING * 2.0 + candle_space * candles.len() as f64;

    let (min_price, max_price) = price_bounds(&candles);
    let price_span = (max_price - min_price).max(0.0001);

    let price_to_y = |price: f64| {
        DEFAULT_PADDING + (max_price - price) / price_span * inner_height
    };

    let last_close = candles.last().map(|c| c.close).unwrap_or(0.0);
    let last_open = candles.last().map(|c| c.open).unwrap_or(last_close);
    let last_y = price_to_y(last_close);
    let delta = last_close - last_open;
    let delta_pct = if last_open.abs() > f64::EPSILON {
        delta / last_open * 100.0
    } else {
        0.0
    };
    let delta_color = if delta >= 0.0 { "#1dd29b" } else { "#ff7a7a" };

    rsx! {
        div {
            class: "card",
            style: "background: radial-gradient(120% 120% at 10% 20%, #1c2b2f 0%, #0f171c 45%, #0b1114 100%); overflow: hidden;",
            div {
                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem;",
                div {
                    style: "display: flex; align-items: center; gap: 0.75rem;",
                    div {
                        style: "width: 38px; height: 38px; border-radius: 12px; background: linear-gradient(135deg, #1dd29b 0%, #12664f 100%); display: grid; place-items: center; color: #051014; font-weight: 700; font-size: 0.9rem;",
                        {pair.chars().take(3).collect::<String>()}
                    }
                    div {
                        h3 {
                            style: "margin: 0; color: var(--text-light);",
                            "{pair}"
                        }
                        span {
                            style: "color: var(--text-muted); font-size: 0.8rem;",
                            "{timeframe} | Candles"
                        }
                    }
                }
                div {
                    style: "display: flex; flex-direction: column; align-items: flex-end; gap: 0.45rem;",
                    div {
                        style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-muted); font-size: 0.9rem;",
                        span { style: format!("font-family: {};", METRIC_FONT), "Last" }
                        span {
                            style: format!("color: var(--accent-green); font-weight: 700; font-family: {};", VALUE_FONT),
                            {format!("{last_close:.2}")}
                        }
                        span {
                            style: format!("color: {}; font-weight: 700; font-family: {}; font-size: 0.78rem;", delta_color, VALUE_FONT),
                            {format!("{:+.2}%", delta_pct)}
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.4rem;",
                        span {
                            style: format!("padding: 0.24rem 0.52rem; border-radius: 7px; background: rgba(255,255,255,0.06); color: rgba(238,243,255,0.92); font-size: 0.72rem; letter-spacing: 0.05em; font-family: {}; text-transform: uppercase;", METRIC_FONT),
                            "Open"
                        }
                        span {
                            style: format!("padding: 0.24rem 0.52rem; border-radius: 7px; background: rgba(255,255,255,0.06); color: rgba(238,243,255,0.92); font-size: 0.72rem; letter-spacing: 0.05em; font-family: {}; text-transform: uppercase;", METRIC_FONT),
                            "Close"
                        }
                        span {
                            style: format!("color: rgba(231,239,255,0.9); font-size: 0.75rem; font-family: {};", VALUE_FONT),
                            {format!("{last_open:.2}")}
                        }
                        span {
                            style: format!("color: rgba(231,239,255,0.9); font-size: 0.75rem; font-family: {};", VALUE_FONT),
                            {format!("{last_close:.2}")}
                        }
                        span {
                            style: "padding: 0.2rem 0.5rem; border-radius: 6px; background: rgba(29,210,155,0.12); color: var(--accent-green); font-size: 0.75rem;",
                            "Live"
                        }
                    }
                }
            }

            svg {
                width: "100%",
                height: format!("{height}px"),
                view_box: format!("0 0 {view_width} {height}"),
                style: "background: linear-gradient(180deg, rgba(255,255,255,0.02) 0%, rgba(255,255,255,0) 100%); border-radius: 12px;",

                // Grid lines + labels
                for step in 0..=GRID_STEPS {
                    {
                        let y = DEFAULT_PADDING + inner_height * step as f64 / GRID_STEPS as f64;
                        let price = max_price - price_span * step as f64 / GRID_STEPS as f64;

                        rsx! {
                            g {
                                line {
                                    x1: DEFAULT_PADDING,
                                    x2: view_width - DEFAULT_PADDING,
                                    y1: y,
                                    y2: y,
                                    stroke: "rgba(255,255,255,0.06)",
                                    stroke_width: "1",
                                    stroke_dasharray: "4 6",
                                }
                                text {
                                    x: view_width - 4.0,
                                    y: y - 4.0,
                                    fill: "var(--text-muted)",
                                    "text-anchor": "end",
                                    "font-size": "10px",
                                    "font-family": VALUE_FONT,
                                    {format!("{price:.2}")}
                                }
                            }
                        }
                    }
                }

                // Last price marker
                {
                    rsx! {
                        line {
                            x1: DEFAULT_PADDING,
                            x2: view_width - DEFAULT_PADDING,
                            y1: last_y,
                            y2: last_y,
                            stroke: "rgba(29,210,155,0.5)",
                            stroke_width: "1.2",
                            stroke_dasharray: "6 6",
                        }
                        rect {
                            x: view_width - DEFAULT_PADDING + 6.0,
                            y: last_y - 10.0,
                            width: 52.0,
                            height: 20.0,
                            rx: 6.0,
                            fill: "rgba(29,210,155,0.16)",
                            stroke: "rgba(29,210,155,0.8)",
                            "stroke-width": "1",
                        }
                        text {
                            x: view_width - DEFAULT_PADDING + 32.0,
                            y: last_y + 4.0,
                            fill: "var(--accent-green)",
                            "text-anchor": "middle",
                            "font-size": "11px",
                            "font-family": VALUE_FONT,
                            {format!("{last_close:.2}")}
                        }
                    }
                }

                // Candles
                for (idx, candle) in candles.iter().enumerate() {
                    {
                        let x_center = DEFAULT_PADDING + candle_space * idx as f64 + candle_space / 2.0;
                        let wick_y_high = price_to_y(candle.high);
                        let wick_y_low = price_to_y(candle.low);
                        let open_y = price_to_y(candle.open);
                        let close_y = price_to_y(candle.close);

                        let (body_top, body_bottom) = if candle.green() {
                            (close_y, open_y)
                        } else {
                            (open_y, close_y)
                        };

                        let color = if candle.green() { "#1dd29b" } else { "#ff5b6b" };
                        let opacity = if idx + 1 == candles.len() { 0.95 } else { 0.75 };

                        rsx! {
                            g {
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
                                    height: (body_bottom - body_top).abs().max(2.5),
                                    rx: 3.0,
                                    fill: color,
                                    "fill-opacity": opacity,
                                }
                            }
                        }
                    }
                }
            }

            // Mini stats ribbon
            div {
                style: "display: flex; gap: 1rem; margin-top: 0.5rem; font-size: 0.85rem; color: var(--text-muted);",
                {stat_chip("Vol", format!("{:.1}M", total_volume(&candles) / 1_000_000.0), "#6dd6b0")},
                {stat_chip("Range", format!("{:.2} - {:.2}", min_price, max_price), "#1dd29b")},
                {stat_chip("Candles", format!("{}", candles.len()), "#2fb07f")},
            }
        }
    }
}

fn stat_chip(label: &str, value: String, color: &str) -> Element {
    rsx! {
        div {
            style: "display: inline-flex; align-items: center; gap: 0.35rem; padding: 0.35rem 0.55rem; border-radius: 8px; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.05);",
            span { style: "color: var(--text-muted);", "{label}" }
            span { style: format!("color: {}; font-weight: 700;", color), "{value}" }
        }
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
        (min_price, max_price)
    }
}

fn total_volume(candles: &[Candle]) -> f64 {
    candles.iter().map(|c| c.volume).sum()
}

fn mock_candles() -> Vec<Candle> {
    vec![
        Candle { time: "09:00".into(), open: 219.4, high: 224.8, low: 216.1, close: 223.2, volume: 1_120_000.0 },
        Candle { time: "09:05".into(), open: 223.2, high: 228.5, low: 221.8, close: 227.4, volume: 1_480_000.0 },
        Candle { time: "09:10".into(), open: 227.4, high: 229.1, low: 222.6, close: 223.9, volume: 1_060_000.0 },
        Candle { time: "09:15".into(), open: 223.9, high: 226.0, low: 219.3, close: 220.4, volume: 940_000.0 },
        Candle { time: "09:20".into(), open: 220.4, high: 224.4, low: 218.8, close: 224.0, volume: 1_210_000.0 },
        Candle { time: "09:25".into(), open: 224.0, high: 232.6, low: 223.7, close: 231.2, volume: 1_890_000.0 },
        Candle { time: "09:30".into(), open: 231.2, high: 234.9, low: 229.8, close: 234.2, volume: 2_040_000.0 },
        Candle { time: "09:35".into(), open: 234.2, high: 236.6, low: 230.9, close: 231.1, volume: 1_560_000.0 },
        Candle { time: "09:40".into(), open: 231.1, high: 233.0, low: 228.2, close: 228.8, volume: 1_320_000.0 },
        Candle { time: "09:45".into(), open: 228.8, high: 232.0, low: 226.7, close: 231.7, volume: 1_470_000.0 },
        Candle { time: "09:50".into(), open: 231.7, high: 237.4, low: 230.5, close: 236.8, volume: 2_210_000.0 },
        Candle { time: "09:55".into(), open: 236.8, high: 240.6, low: 235.2, close: 239.5, volume: 2_540_000.0 },
    ]
}
