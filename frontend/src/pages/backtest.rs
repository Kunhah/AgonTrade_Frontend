#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::beginner_explain::{BeginnerCallout, BeginnerExplain};
use crate::components::metrics_glossary::{GlossaryButton, MetricsGlossaryModal};
use crate::i18n::Language;
use crate::utils::beginner_mode::{set_beginner_mode, use_beginner_mode};

#[derive(Clone, Copy, PartialEq)]
struct BacktestPreset {
    id: &'static str,
    title: &'static str,
    summary: &'static str,
    risk: &'static str,
    timeframe: &'static str,
    horizon: &'static str,
    expected: &'static str,
}

const PRESETS: &[BacktestPreset] = &[
    BacktestPreset {
        id: "conservative-spot",
        title: "Conservative · BTC spot",
        summary: "Slow timeframe, tight risk per trade, small drawdown profile.",
        risk: "1% risk per trade, no leverage",
        timeframe: "1h candles",
        horizon: "Last 90 days",
        expected: "Low trade frequency, smoother equity curve.",
    },
    BacktestPreset {
        id: "balanced-swing",
        title: "Balanced · ETH swing",
        summary: "Mid-speed setup that aims for day-to-multi-day moves.",
        risk: "2% risk per trade, optional 2× leverage",
        timeframe: "15m candles",
        horizon: "Last 90 days",
        expected: "Moderate activity, balanced wins/losses.",
    },
    BacktestPreset {
        id: "aggressive-scalp",
        title: "Aggressive · SOL scalping",
        summary: "Fast reactions on short candles with tighter exits.",
        risk: "3% risk per trade, leverage allowed",
        timeframe: "5m candles",
        horizon: "Last 30 days",
        expected: "Many trades, larger drawdown swings.",
    },
];

#[component]
pub fn BacktestPage(lang: Language) -> Element {
    let language = lang;
    let _ = language;
    let mut beginner = use_beginner_mode();
    let mut glossary_open = use_signal(|| false);
    let beginner_on = *beginner.read();

    rsx! {
        main { style: "max-width: 1100px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            MetricsGlossaryModal { open: glossary_open }

            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                        "Backtest"
                    }
                    h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", "Test a strategy on past data" }
                    p { style: "margin: 0; color: var(--text-muted); max-width: 60ch;",
                        "A backtest replays a strategy across historical market data so you can see how it would have performed — without risking real money."
                    }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.5rem; align-items: flex-end;",
                    GlossaryButton { open: glossary_open }
                    label { style: "display: flex; align-items: center; gap: 0.5rem; font-size: 0.85rem; color: var(--text-muted);",
                        input {
                            r#type: "checkbox",
                            checked: beginner_on,
                            onchange: move |_| {
                                let cur = *beginner.read();
                                set_beginner_mode(&mut beginner, !cur);
                            },
                        }
                        "Beginner mode"
                    }
                }
            }

            if beginner_on {
                BeginnerCallout {
                    title: "New to backtesting?".to_string(),
                    body: "Pick a preset below, hit \"Send to bot creator\", and on the dashboard click \"Run Backtest\" — that's the existing one-click flow we already had. The Monte Carlo button next to it stress-tests the same parameters by reshuffling trades.".to_string(),
                }
            }

            section { style: "margin-top: 1.5rem; display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));",
                for preset in PRESETS.iter() {
                    PresetCard { preset: *preset, beginner_on }
                }
            }

            section { style: "margin-top: 2rem; padding: 1.25rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
                h2 { style: "margin: 0 0 0.75rem; font-size: 1.15rem;", "What you'll see in the results" }
                if beginner_on {
                    BeginnerExplain {
                        label: "Equity curve".to_string(),
                        body: "A line chart of your account value over time. Smooth and rising = good. Jagged with deep dips = risky.".to_string(),
                        start_open: true,
                    }
                    BeginnerExplain {
                        label: "Max drawdown".to_string(),
                        body: "The worst peak-to-trough drop. If max drawdown is 30%, your account would have temporarily lost 30% of its value at the worst point.".to_string(),
                    }
                    BeginnerExplain {
                        label: "Sharpe ratio".to_string(),
                        body: "Return divided by how much it bounces around. Above 1 is decent, above 2 is good. Negative means risk wasn't rewarded.".to_string(),
                    }
                    BeginnerExplain {
                        label: "Win rate vs. profit factor".to_string(),
                        body: "Win rate = % of trades that profited. Profit factor = total wins ÷ total losses. A 40% win rate with profit factor of 2.0 is better than 80% win rate with profit factor of 1.05.".to_string(),
                    }
                } else {
                    p { style: "margin: 0 0 0.75rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.6;",
                        "Standard report fields: equity curve, daily returns, Sharpe / Sortino / Calmar, max drawdown, profit factor, average trade, win rate, trade count, fees paid, slippage applied."
                    }
                    button {
                        r#type: "button",
                        style: "appearance: none; border: none; background: none; color: #9ef8c7; cursor: pointer; padding: 0; font-size: 0.85rem; text-decoration: underline;",
                        onclick: move |_| glossary_open.set(true),
                        "See definitions in the glossary →"
                    }
                }
            }

            section { style: "margin-top: 2rem; padding: 1.25rem; border: 1px solid rgba(0,182,133,0.30); border-radius: 12px; background: rgba(0,182,133,0.06);",
                h2 { style: "margin: 0 0 0.5rem; font-size: 1.1rem; color: #9ef8c7;", "Already have a bot? Backtest from the form" }
                p { style: "margin: 0 0 0.85rem; color: var(--text-secondary); font-size: 0.92rem; line-height: 1.55;",
                    "On the dashboard the create-bot form already has \"Run Backtest\" and \"Run Monte Carlo\" buttons — they run the parameters you've entered against the bot you've selected on the sidebar. Use this page when you want to start from a preset; use the dashboard when you've already built the bot."
                }
                a {
                    href: "/dashboard",
                    style: "display: inline-block; padding: 0.6rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none;",
                    "Open dashboard"
                }
            }

            section { style: "margin-top: 2rem;",
                h2 { style: "font-size: 1.15rem; margin: 0 0 0.5rem;", "Advanced: full config schema" }
                p { style: "margin: 0 0 0.5rem; color: var(--text-muted); font-size: 0.85rem;",
                    "Power users can paste a full historical_test JSON into the bot form's advanced editor. Schema mirrors the backend backtest engine."
                }
                details { style: "border: 1px solid rgba(148,163,184,0.18); border-radius: 8px; padding: 0.6rem 0.85rem; background: rgba(15,23,42,0.55);",
                    summary { style: "cursor: pointer; color: var(--text-primary); font-size: 0.9rem;",
                        "Show schema reference"
                    }
                    pre { style: "margin: 0.6rem 0 0; padding: 0.75rem; background: #02080f; border-radius: 6px; font-size: 0.78rem; line-height: 1.5; overflow-x: auto; color: #cde6dd;",
                        {SCHEMA_REFERENCE}
                    }
                }
            }
        }
    }
}

#[component]
fn PresetCard(preset: BacktestPreset, beginner_on: bool) -> Element {
    let dashboard_link = format!("/dashboard?preset={}", preset.id);
    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.6rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            h3 { style: "margin: 0; font-size: 1.05rem; color: var(--text-primary);", "{preset.title}" }
            p { style: "margin: 0; font-size: 0.88rem; color: var(--text-secondary); line-height: 1.5;",
                "{preset.summary}"
            }
            div { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.82rem; color: var(--text-muted); padding: 0.5rem 0; border-top: 1px solid rgba(148,163,184,0.12); border-bottom: 1px solid rgba(148,163,184,0.12);",
                div { strong { "Risk: " } "{preset.risk}" }
                div { strong { "Timeframe: " } "{preset.timeframe}" }
                div { strong { "Horizon: " } "{preset.horizon}" }
            }
            if beginner_on {
                p { style: "margin: 0; font-size: 0.82rem; color: var(--text-muted); font-style: italic;",
                    "Expected: {preset.expected}"
                }
            }
            a {
                href: "{dashboard_link}",
                style: "display: inline-block; text-align: center; margin-top: auto; padding: 0.55rem 0.85rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.88rem;",
                "Send to bot creator →"
            }
        }
    }
}

const SCHEMA_REFERENCE: &str = r#"{
  "data_dir": "/tmp/past_data",
  "symbol": "BTCUSDT",
  "timeframe": "5m",
  "max_candles": 1500,
  "bot": { /* full BotFormState payload (see bot creator form) */ },
  "backtest": {
    "initial_balance": 10000.0,
    "fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "iterations": 100,
    "horizon_steps": 288,
    "trades_per_step": 0.15
  }
}"#;
