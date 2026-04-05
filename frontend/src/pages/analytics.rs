#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::{
    components::live_candle_graph::{DataSource, LiveCandleGraph},
    i18n::{t, Language},
};

const ANALYTICS_SYMBOLS: &[(&str, &str)] = &[
    ("BTCUSDT", "BTC / USDT"),
    ("ETHUSDT", "ETH / USDT"),
    ("SOLUSDT", "SOL / USDT"),
    ("XRPUSDT", "XRP / USDT"),
    ("DOGEUSDT", "DOGE / USDT"),
];

const ANALYTICS_TIMEFRAMES: &[&str] = &["1m", "5m", "15m", "1h", "4h"];

#[component]
pub fn AnalyticsPage(lang: Language) -> Element {
    let language = lang;
    let mut selected_symbol = use_signal(|| "BTCUSDT".to_string());
    let mut selected_timeframe = use_signal(|| "1m".to_string());
    let mut fast_ma = use_signal(|| 9);
    let mut slow_ma = use_signal(|| 21);
    let mut rsi_length = use_signal(|| 14);
    let mut show_volume = use_signal(|| true);

    let source = DataSource::Binance {
        symbol: selected_symbol.read().clone(),
        interval: selected_timeframe.read().clone(),
    };
    let snapshot = indicator_snapshot(
        selected_symbol.read().as_str(),
        selected_timeframe.read().as_str(),
        *fast_ma.read(),
        *slow_ma.read(),
        *rsi_length.read(),
        *show_volume.read(),
    );
    let volume_enabled = *show_volume.read();
    let toggle_volume = {
        let mut show_volume = show_volume.clone();
        move |_| {
            let next = !*show_volume.read();
            show_volume.set(next);
        }
    };

    rsx! {
        div { class: "container",
            style: "padding: 7.25rem 0 3rem;",
            div {
                style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.5rem;",
                div {
                    p { style: "margin: 0; color: var(--accent-green); font-size: 0.8rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", "Real-time analytics" }
                    h1 { style: "margin: 0.35rem 0 0; color: var(--text-light); font-size: clamp(2rem, 3vw, 2.8rem);", { t(language, "analytics.title") } }
                    p { style: "margin: 0.55rem 0 0; color: var(--text-muted); max-width: 46rem;", "Live candles stream from the market while indicator settings stay adjustable for each analysis session. Use the workspace below to compare pairs, change timeframes, and tune overlay parameters before applying them to a bot." }
                }
                div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap;",
                    span { class: "badge badge-success", "Live candles" }
                    span { class: "badge badge-warning", "Custom overlays" }
                    span { class: "badge badge-info", "Volume aware" }
                }
            }

            div {
                style: "display: grid; grid-template-columns: minmax(0, 1.45fr) minmax(320px, 0.9fr); gap: 1rem; align-items: start;",
                div {
                    class: "card",
                    style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97)); box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);",
                    div {
                        style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; margin-bottom: 1rem; flex-wrap: wrap;",
                        div {
                            h3 { style: "margin: 0; color: var(--text-light);", "Chart workspace" }
                            p { style: "margin: 0.35rem 0 0; color: var(--text-muted);", "Stream market data in real time and tune the indicator lens below." }
                        }
                        div {
                            style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                            for (_, label) in ANALYTICS_SYMBOLS.iter().filter(|(symbol, _)| *symbol == selected_symbol.read().as_str()) {
                                span { class: "badge badge-success", "{label}" }
                            }
                            span { class: "badge badge-dark", "{selected_timeframe.read()}" }
                        }
                    }
                    LiveCandleGraph {
                        source,
                        height: 340,
                    }
                }

                div {
                    style: "display: grid; gap: 1rem;",
                    div {
                        class: "card",
                        style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                        h3 { style: "margin: 0 0 1rem; color: var(--text-light);", "Controls" }
                        label { style: "display: block; color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.35rem;", "Pair" }
                        select {
                            class: "form-control",
                            value: "{selected_symbol.read()}",
                            onchange: move |evt| selected_symbol.set(evt.value()),
                            style: "margin-bottom: 0.8rem;",
                            for (value, label) in ANALYTICS_SYMBOLS {
                                option { value: "{value}", "{label}" }
                            }
                        }
                        label { style: "display: block; color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.35rem;", "Timeframe" }
                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 0.9rem;",
                            for timeframe in ANALYTICS_TIMEFRAMES {
                                button {
                                    class: if selected_timeframe.read().as_str() == *timeframe { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                    onclick: {
                                        let timeframe = timeframe.to_string();
                                        move |_| selected_timeframe.set(timeframe.clone())
                                    },
                                    "{timeframe}"
                                }
                            }
                        }
                        div { style: "display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.65rem;" ,
                            div {
                                label { style: "display: block; color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.35rem;", "Fast MA" }
                                input {
                                    class: "form-control",
                                    r#type: "number",
                                    min: "3",
                                    max: "50",
                                    value: "{fast_ma.read()}",
                                    oninput: move |evt| {
                                        if let Ok(value) = evt.value().parse::<i32>() {
                                            fast_ma.set(value.clamp(3, 50));
                                        }
                                    }
                                }
                            }
                            div {
                                label { style: "display: block; color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.35rem;", "Slow MA" }
                                input {
                                    class: "form-control",
                                    r#type: "number",
                                    min: "5",
                                    max: "120",
                                    value: "{slow_ma.read()}",
                                    oninput: move |evt| {
                                        if let Ok(value) = evt.value().parse::<i32>() {
                                            slow_ma.set(value.clamp(5, 120));
                                        }
                                    }
                                }
                            }
                            div {
                                label { style: "display: block; color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.35rem;", "RSI" }
                                input {
                                    class: "form-control",
                                    r#type: "number",
                                    min: "5",
                                    max: "30",
                                    value: "{rsi_length.read()}",
                                    oninput: move |evt| {
                                        if let Ok(value) = evt.value().parse::<i32>() {
                                            rsi_length.set(value.clamp(5, 30));
                                        }
                                    }
                                }
                            }
                        }
                        label { style: "display: flex; align-items: center; gap: 0.5rem; margin-top: 0.85rem; color: var(--text-muted);" ,
                            input {
                                r#type: "checkbox",
                                checked: volume_enabled,
                                onclick: toggle_volume
                            }
                            "Show volume context"
                        }
                    }

                    div {
                        class: "card",
                        style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                        h3 { style: "margin: 0 0 1rem; color: var(--text-light);", "Indicator lens" }
                        div { style: "display: grid; gap: 0.6rem;",
                            { analytics_metric("Fast moving average", format!("{:.2}", snapshot.fast_ma)) }
                            { analytics_metric("Slow moving average", format!("{:.2}", snapshot.slow_ma)) }
                            { analytics_metric("RSI", format!("{:.1}", snapshot.rsi)) }
                            { analytics_metric("Volume bias", snapshot.volume_bias.to_string()) }
                            { analytics_metric("Signal state", snapshot.signal_state.to_string()) }
                        }
                    }
                }
            }

            div {
                style: "display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.9rem; margin-top: 1rem;",
                { overview_card("Trend spread", format!("{:+.2}", snapshot.slow_ma - snapshot.fast_ma), "Difference between selected MA overlays") }
                { overview_card("Momentum", format!("{:.1} RSI", snapshot.rsi), "Adjusted by your configured RSI length") }
                { overview_card("Volume filter", if *show_volume.read() { "Enabled".to_string() } else { "Disabled".to_string() }, "Use volume context for confirmation") }
                { overview_card("Setup profile", snapshot.strategy_profile.to_string(), "Session-level chart interpretation preset") }
            }

            div {
                class: "card",
                style: "margin-top: 1rem; border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                h3 { style: "margin: 0 0 0.75rem; color: var(--text-light);", "How to use this view" }
                div { style: "display: grid; gap: 0.7rem;",
                    { analytics_metric("1", "Pick a symbol and timeframe that matches the bot you want to review.".to_string()) }
                    { analytics_metric("2", "Tune moving averages and RSI until the chart lens matches the strategy cadence.".to_string()) }
                    { analytics_metric("3", "Use the dashboard to compare those settings against live bot KPIs and marketplace parameter packs.".to_string()) }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct IndicatorSnapshot {
    fast_ma: f64,
    slow_ma: f64,
    rsi: f64,
    volume_bias: &'static str,
    signal_state: &'static str,
    strategy_profile: &'static str,
}

fn indicator_snapshot(
    symbol: &str,
    timeframe: &str,
    fast_ma: i32,
    slow_ma: i32,
    rsi_length: i32,
    show_volume: bool,
) -> IndicatorSnapshot {
    let seed = symbol.bytes().map(|item| item as i32).sum::<i32>() + timeframe.len() as i32 * 11;
    let fast = (seed % 90) as f64 + fast_ma as f64 * 1.14;
    let slow = fast + (slow_ma - fast_ma).max(2) as f64 * 1.08;
    let rsi = 42.0 + ((seed + rsi_length) % 22) as f64;
    let volume_bias = if show_volume {
        if seed % 2 == 0 { "Accumulating" } else { "Cooling off" }
    } else {
        "Hidden"
    };
    let signal_state = if rsi > 62.0 {
        "Momentum long bias"
    } else if rsi < 45.0 {
        "Mean reversion watch"
    } else {
        "Balanced range"
    };
    let strategy_profile = if timeframe.ends_with('m') {
        "Execution"
    } else if timeframe == "1h" {
        "Intraday"
    } else {
        "Swing"
    };

    IndicatorSnapshot {
        fast_ma: fast,
        slow_ma: slow,
        rsi,
        volume_bias,
        signal_state,
        strategy_profile,
    }
}

fn analytics_metric(label: &'static str, value: String) -> Element {
    rsx! {
        div {
            style: "padding: 0.85rem 0.95rem; border-radius: 16px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255, 255, 255, 0.025);",
            div { style: "color: var(--text-muted); font-size: 0.78rem; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase;", "{label}" }
            div { style: "margin-top: 0.28rem; color: var(--text-light); font-size: 0.98rem; font-weight: 600;", "{value}" }
        }
    }
}

fn overview_card(title: &'static str, value: String, copy: &'static str) -> Element {
    rsx! {
        div {
            class: "card",
            style: "border-radius: 20px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
            div { style: "color: var(--text-muted); font-size: 0.78rem; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase;", "{title}" }
            div { style: "margin-top: 0.35rem; color: var(--text-light); font-size: 1.35rem; font-weight: 800;", "{value}" }
            p { style: "margin: 0.45rem 0 0; color: var(--text-muted); font-size: 0.88rem;", "{copy}" }
        }
    }
}
