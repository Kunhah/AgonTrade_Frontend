use crate::components::trading_bot::TradingBotCard;
use crate::components::market_data::MarketDataWidget;
use crate::components::bot_form::BotForm;
use crate::components::strategy_forms::{LimitOrderFormCard, DCAFormCard};
use crate::i18n::{language_from_path, t};
use dioxus::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct IndicatorDescriptor {
    name: &'static str,
    category: &'static str,
    description: &'static str,
}

#[component]
pub fn DashboardPage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let mut bots = use_signal(|| Vec::<TradingBotData>::new());
    let mut is_loading = use_signal(|| true);
    let mut selected_bot = use_signal(|| None::<String>);
    let indicators: Vec<IndicatorDescriptor> = available_indicators();
    
    // Load bots on component mount
    use_effect(move || {
        spawn(async move {
            // TODO: Replace with actual API call
            // let api_bots = crate::api::trading_bots::get_user_bots().await;
            let mock_bots = vec![
                TradingBotData {
                    id: "bot-1".to_string(),
                    name: "BTC/USDT Bot".to_string(),
                    symbol: "BTCUSDT".to_string(),
                    is_active: true,
                    profit: 125.50,
                    total_trades: 45,
                    win_rate: 78.2,
                },
                TradingBotData {
                    id: "bot-2".to_string(),
                    name: "ETH/USDT Bot".to_string(),
                    symbol: "ETHUSDT".to_string(),
                    is_active: false,
                    profit: -23.10,
                    total_trades: 12,
                    win_rate: 41.7,
                },
            ];
            bots.set(mock_bots);
            is_loading.set(false);
        });
    });

    rsx! {
        div { class: "container",
            style: "padding: 2rem 0;",
            
            // Dashboard Header
            div { 
                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 2rem;",
                h1 { 
                    style: "color: var(--text-light); font-size: 2.5rem; font-weight: 700;",
                    { t(language, "dashboard.title") }
                }
                button { 
                    class: "btn-primary",
                    onclick: move |_| {
                        // TODO: Open create bot modal
                    },
                    { t(language, "dashboard.create_new_bot") }
                }
            }
            
            // Quick Stats
            div { class: "stats-grid",
                style: "margin-bottom: 3rem;",
                div { class: "stat-card",
                    span { class: "stat-number", "2" }
                    span { class: "stat-label", { t(language, "dashboard.stat.active_bots") } }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "$102.40" }
                    span { class: "stat-label", { t(language, "dashboard.stat.total_profit") } }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "57" }
                    span { class: "stat-label", { t(language, "dashboard.stat.total_trades") } }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "68.4%" }
                    span { class: "stat-label", { t(language, "dashboard.stat.win_rate") } }
                }
            }
            
            // Main Dashboard Content
            div { 
                style: "display: grid; grid-template-columns: 1fr 300px; gap: 2rem;",
                
                // Trading Bots Section
                div {
                    h2 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem; font-size: 1.8rem;",
                        { t(language, "dashboard.your_bots") }
                    }
                    
                    if is_loading.read().clone() {
                        div { 
                            style: "text-align: center; padding: 3rem; color: var(--text-muted);",
                            { t(language, "dashboard.loading") }
                        }
                    } else if bots.read().is_empty() {
                        div { class: "card",
                            style: "text-align: center; padding: 3rem;",
                            h3 { 
                                style: "color: var(--text-muted); margin-bottom: 1rem;",
                                { t(language, "dashboard.no_bots") }
                            }
                            p { 
                                style: "color: var(--text-muted); margin-bottom: 2rem;",
                                { t(language, "dashboard.no_bots_helper") }
                            }
                            button { 
                                class: "btn-primary",
                                { t(language, "dashboard.create_first_bot") }
                            }
                        }
                    } else {
                        div {
                            for bot in bots.read().iter() {
                                TradingBotCard { 
                                    bot: bot.clone(),
                                    on_select: move |bot_id: String| {
                                        selected_bot.set(Some(bot_id));
                                    }
                                }
                            }
                        }
                    }
                }
                
                // Sidebar with Market Data
                div {
                    MarketDataWidget {}
                    
                    // Quick Actions
                    div { class: "card",
                        style: "margin-top: 1rem;",
                        h3 { 
                            style: "color: var(--accent-green); margin-bottom: 1rem;",
                            { t(language, "dashboard.quick_actions") }
                        }
                        div { 
                            style: "display: flex; flex-direction: column; gap: 0.5rem;",
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; justify-content: center;",
                                { t(language, "dashboard.quick.view_analytics") }
                            }
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                { t(language, "dashboard.quick.download_reports") }
                            }
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                { t(language, "dashboard.quick.api_docs") }
                            }
                        }
                    }

                    // Indicators
                    div { class: "card",
                        style: "margin-top: 1rem;",
                        h3 { 
                            style: "color: var(--accent-green); margin-bottom: 1rem;",
                            { t(language, "dashboard.supported_indicators") }
                        }
                        for ind in indicators.iter() {
                            div { class: "indicator-row",
                                style: "margin-bottom: 0.75rem;",
                                div { style: "font-weight: 600; color: var(--text-light);", "{ind.name}" }
                                div { style: "color: var(--text-muted); font-size: 0.9rem;", "{ind.category} · {ind.description}" }
                            }
                        }
                    }

                    // Bot builder
                    div { class: "card", style: "margin-top: 1rem;",
                        BotForm {}
                    }

                    // Limit orders
                    LimitOrderFormCard {}

                    // DCA strategies
                    DCAFormCard {}
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TradingBotData {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub is_active: bool,
    pub profit: f64,
    pub total_trades: i32,
    pub win_rate: f64,
}

fn available_indicators() -> Vec<IndicatorDescriptor> {
    vec![
        IndicatorDescriptor { name: "SMA", category: "Trend", description: "Simple Moving Average" },
        IndicatorDescriptor { name: "EMA", category: "Trend", description: "Exponential Moving Average" },
        IndicatorDescriptor { name: "WMA", category: "Trend", description: "Weighted Moving Average" },
        IndicatorDescriptor { name: "HMA", category: "Trend", description: "Hull Moving Average" },
        IndicatorDescriptor { name: "VWMA", category: "Trend", description: "Volume Weighted Moving Average" },
        IndicatorDescriptor { name: "MACD", category: "Trend", description: "Moving Average Convergence Divergence" },
        IndicatorDescriptor { name: "ADX/DMI", category: "Trend", description: "Average Directional Index / Directional Movement" },
        IndicatorDescriptor { name: "Parabolic SAR", category: "Trend", description: "Stop and Reverse" },
        IndicatorDescriptor { name: "Ichimoku Cloud", category: "Trend", description: "Multi-line cloud indicator" },
        IndicatorDescriptor { name: "Supertrend", category: "Trend", description: "ATR-based trailing bands" },
        IndicatorDescriptor { name: "RSI", category: "Momentum", description: "Relative Strength Index" },
        IndicatorDescriptor { name: "Stochastic RSI", category: "Momentum", description: "Stochastically scaled RSI" },
        IndicatorDescriptor { name: "MFI", category: "Momentum", description: "Money Flow Index" },
        IndicatorDescriptor { name: "CCI", category: "Momentum", description: "Commodity Channel Index" },
        IndicatorDescriptor { name: "MOM", category: "Momentum", description: "Momentum change" },
        IndicatorDescriptor { name: "ROC", category: "Momentum", description: "Rate of Change" },
        IndicatorDescriptor { name: "Bollinger Bands", category: "Volatility", description: "SMA ± StdDev bands" },
        IndicatorDescriptor { name: "ATR", category: "Volatility", description: "Average True Range" },
        IndicatorDescriptor { name: "Keltner Channels", category: "Volatility", description: "EMA ± ATR bands" },
        IndicatorDescriptor { name: "Donchian Channels", category: "Volatility", description: "High/Low channel" },
        IndicatorDescriptor { name: "OBV", category: "Volume", description: "On-Balance Volume" },
        IndicatorDescriptor { name: "VWAP", category: "Volume", description: "Volume Weighted Average Price" },
        IndicatorDescriptor { name: "Volume Oscillator", category: "Volume", description: "Short vs long volume" },
        IndicatorDescriptor { name: "Chaikin Money Flow", category: "Volume", description: "Accumulation/distribution flow" },
        IndicatorDescriptor { name: "Support/Resistance", category: "Market Structure", description: "Auto-detected levels" },
        IndicatorDescriptor { name: "Pivot Points", category: "Market Structure", description: "Classic floor pivots" },
        IndicatorDescriptor { name: "Fibonacci Retracements", category: "Market Structure", description: "Fib retracement levels" },
        IndicatorDescriptor { name: "Candle Patterns", category: "Market Structure", description: "Engulfing, hammer-like patterns" },
    ]
}
