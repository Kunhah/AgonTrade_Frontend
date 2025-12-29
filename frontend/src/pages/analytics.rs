use dioxus::prelude::*;
use std::fmt;

use crate::i18n::{language_from_path, t};

#[component]
pub fn AnalyticsPage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let mut selected_timeframe = use_signal(|| "24h".to_string());
    let trading_data = use_signal(|| get_mock_trading_data());

    let data = trading_data.read();

    // Derived values memoized to avoid recomputing on each render
    let total_profit = use_memo(move || {
        trading_data.read().top_assets.iter().map(|a| a.profit).sum::<f64>()
    });
    let total_trades = use_memo(move || {
        trading_data.read().top_assets.iter().map(|a| a.trades).sum::<i32>()
    });
    let avg_win_rate = use_memo(move || {
        let assets = &trading_data.read().top_assets;
        if assets.is_empty() {
            0.0
        } else {
            assets.iter().map(|a| a.win_rate).sum::<f64>() / assets.len() as f64
        }
    });

    rsx! {
        div { class: "container",
            style: "padding: 2rem 0;",
            
            // Analytics Header
            div { 
                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 2rem;",
                h1 { 
                    style: "color: var(--text-light); font-size: 2.5rem; font-weight: 700;",
                    { t(language, "analytics.title") }
                }
                
                // Timeframe Selector
                div { 
                    style: "display: flex; gap: 0.5rem;",
                    for timeframe in ["1h", "24h", "7d", "30d", "90d"] {
                        button { 
                            class: if *selected_timeframe.read() == timeframe { "btn-primary" } else { "btn-primary" },
                            style: if *selected_timeframe.read() == timeframe { 
                                "background-color: var(--accent-green);" 
                            } else { 
                                "background-color: transparent; border: 1px solid var(--accent-green);" 
                            },
                            onclick: move |_| selected_timeframe.set(timeframe.to_string()),
                            "{timeframe}"
                        }
                    }
                }
            }
            
            // Performance Overview
            div { class: "stats-grid",
                style: "margin-bottom: 3rem;",
                div { class: "stat-card",
                    span { class: "stat-number", style: "color: var(--accent-green);", { format!("+${:.2}", *total_profit.read()) } }
                    span { class: "stat-label", { t(language, "analytics.stat.total_profit") } }
                    small { style: "color: var(--accent-green); font-size: 0.8rem;", "+12.4% ↗" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", { format!("{}", *total_trades.read()) } }
                    span { class: "stat-label", { t(language, "analytics.stat.total_trades") } }
                    small { style: "color: var(--accent-green); font-size: 0.8rem;", "+15 this week" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", { format!("{:.1}%", *avg_win_rate.read()) } }
                    span { class: "stat-label", { t(language, "analytics.stat.win_rate") } }
                    small { style: "color: var(--text-muted); font-size: 0.8rem;", "-2.1% from last month" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "1.34" }
                    span { class: "stat-label", { t(language, "analytics.stat.sharpe") } }
                    small { style: "color: var(--accent-green); font-size: 0.8rem;", "Excellent ✓" }
                }
            }
            
            // Charts and Analytics Grid
            div { 
                style: "display: grid; grid-template-columns: 2fr 1fr; gap: 2rem; margin-bottom: 3rem;",
                
                // Main Chart Area
                div { class: "card",
                    h3 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem;",
                        { t(language, "analytics.chart_title") }
                    }
                    div { 
                        style: "height: 400px; background-color: var(--primary-dark); border-radius: 8px; padding: 1rem; display: flex; align-items: center; justify-content: center; border: 1px solid var(--border-color);",
                        p { 
                            style: "color: var(--text-muted);",
                            "📈 Interactive chart would be rendered here with real trading data"
                        }
                    }
                }
                
                // Top Performing Assets
                div { class: "card",
                    h3 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem;",
                        { t(language, "analytics.top_assets") }
                    }
                    div { 
                        style: "display: flex; flex-direction: column; gap: 1rem;",
                        for asset in data.top_assets.iter() {
                            div {
                                style: "display: flex; justify-content: space-between; align-items: center; padding: 0.75rem; background-color: var(--primary-dark); border-radius: 6px; border: 1px solid var(--border-color);",

                                div {
                                    div {
                                        style: "font-weight: 600; color: var(--text-light);",
                                        "{asset.symbol}"
                                    }
                                    div {
                                        style: "font-size: 0.85rem; color: var(--text-muted);",
                                        { format!("{} {}", asset.trades, t(language, "analytics.trades_label")) }
                                    }
                                }

                                div {
                                    style: "text-align: right;",
                                    div {
                                        style: if asset.profit > 0.0 {
                                            "color: var(--accent-green);"
                                        } else {
                                            "color: #ff4757;"
                                        },
                                        {
                                            if asset.profit > 0.0 {
                                                format!("+${:.2}", asset.profit)
                                            } else {
                                                format!("${:.2}", asset.profit)
                                            }
                                        }
                                    }
                                    div {
                                        style: "font-size: 0.85rem; color: var(--text-muted);",
                                        {format!("{:.1}% {}", asset.win_rate, t(language, "analytics.win_rate"))}

                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            // Detailed Analytics Tables
            div { 
                style: "display: grid; grid-template-columns: 1fr 1fr; gap: 2rem;",
                
                // Recent Trades
                div { class: "card",
                    h3 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem;",
                        { t(language, "analytics.recent_trades") }
                    }
                    div { 
                        style: "overflow-x: auto;",
                        table { 
                            style: "width: 100%; border-collapse: collapse;",
                            thead {
                                tr {
                                    th { style: "text-align: left; padding: 0.75rem; color: var(--text-muted); font-size: 0.85rem; border-bottom: 1px solid var(--border-color);", { t(language, "analytics.table.symbol") } }
                                    th { style: "text-align: left; padding: 0.75rem; color: var(--text-muted); font-size: 0.85rem; border-bottom: 1px solid var(--border-color);", { t(language, "analytics.table.type") } }
                                    th { style: "text-align: right; padding: 0.75rem; color: var(--text-muted); font-size: 0.85rem; border-bottom: 1px solid var(--border-color);", { t(language, "analytics.table.pnl") } }
                                    th { style: "text-align: right; padding: 0.75rem; color: var(--text-muted); font-size: 0.85rem; border-bottom: 1px solid var(--border-color);", { t(language, "analytics.table.time") } }
                                }
                            }
                            tbody {
                                for trade in data.recent_trades.iter() {
                                    tr {
                                        td {
                                            style: "padding: 0.75rem; color: var(--text-light); border-bottom: 1px solid var(--border-color);",
                                            "{trade.symbol}"
                                        }

                                        td {
                                            style: "padding: 0.75rem; border-bottom: 1px solid var(--border-color);",
                                            span {
                                                style: if trade.trade_type == TradeType::Buy {
                                                    "color: var(--accent-green);"
                                                } else {
                                                    "color: #ff4757;"
                                                },
                                                { format!("{}", trade.trade_type) }
                                            }
                                        }

                                        td {
                                            style: {
                                                let color = if trade.pnl > 0.0 {
                                                    "var(--accent-green)"
                                                } else {
                                                    "#ff4757"
                                                };
                                                format!("padding: 0.75rem; text-align: right; border-bottom: 1px solid var(--border-color); color: {}", color)
                                            },
                                            {
                                                if trade.pnl > 0.0 {
                                                    format!("+${:.2}", trade.pnl)
                                                } else {
                                                    format!("${:.2}", trade.pnl)
                                                }
                                            }
                                        }

                                        td {
                                            style: "padding: 0.75rem; text-align: right; color: var(--text-muted); font-size: 0.85rem; border-bottom: 1px solid var(--border-color);",
                                            "{trade.time}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                
                // Risk Metrics
                div { class: "card",
                    h3 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem;",
                        { t(language, "analytics.risk_metrics") }
                    }
                    div { 
                        style: "display: flex; flex-direction: column; gap: 1rem;",
                        for metric in data.risk_metrics.iter() {
                            div {
                                style: "display: flex; justify-content: space-between; align-items: center; padding: 0.75rem 0; border-bottom: 1px solid var(--border-color);",

                                span {
                                    style: "color: var(--text-muted);",
                                    "{metric.name}"
                                }

                                span {
                                    style: format!("color: {};", get_metric_color(&metric.value, &metric.name)),
                                    "{metric.value}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct TradingData {
    top_assets: Vec<AssetPerformance>,
    recent_trades: Vec<TradeRecord>,
    risk_metrics: Vec<RiskMetric>,
}

#[derive(Clone)]
struct AssetPerformance {
    symbol: String,
    profit: f64,
    trades: i32,
    win_rate: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum TradeType {
    Buy,
    Sell,
}

impl fmt::Display for TradeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TradeType::Buy => write!(f, "BUY"),
            TradeType::Sell => write!(f, "SELL"),
        }
    }
}

#[derive(Clone)]
struct TradeRecord {
    symbol: String,
    trade_type: TradeType,
    pnl: f64,
    time: String,
}

#[derive(Clone)]
struct RiskMetric {
    name: String,
    value: String,
}

fn get_mock_trading_data() -> TradingData {
    TradingData {
        top_assets: vec![
            AssetPerformance { symbol: "BTC/USDT".to_string(), profit: 847.32, trades: 45, win_rate: 82.2 },
            AssetPerformance { symbol: "ETH/USDT".to_string(), profit: 423.18, trades: 38, win_rate: 71.1 },
            AssetPerformance { symbol: "SOL/USDT".to_string(), profit: 156.90, trades: 22, win_rate: 68.2 },
            AssetPerformance { symbol: "ADA/USDT".to_string(), profit: -43.12, trades: 15, win_rate: 46.7 },
        ],
        recent_trades: vec![
            TradeRecord { symbol: "BTC/USDT".to_string(), trade_type: TradeType::Sell, pnl: 23.45, time: "2 min ago".to_string() },
            TradeRecord { symbol: "ETH/USDT".to_string(), trade_type: TradeType::Buy, pnl: -5.67, time: "8 min ago".to_string() },
            TradeRecord { symbol: "SOL/USDT".to_string(), trade_type: TradeType::Sell, pnl: 12.34, time: "15 min ago".to_string() },
            TradeRecord { symbol: "BTC/USDT".to_string(), trade_type: TradeType::Buy, pnl: 45.23, time: "23 min ago".to_string() },
            TradeRecord { symbol: "ADA/USDT".to_string(), trade_type: TradeType::Sell, pnl: -8.91, time: "31 min ago".to_string() },
        ],
        risk_metrics: vec![
            RiskMetric { name: "Maximum Drawdown".to_string(), value: "-3.45%".to_string() },
            RiskMetric { name: "Value at Risk (95%)".to_string(), value: "$127.34".to_string() },
            RiskMetric { name: "Beta".to_string(), value: "1.12".to_string() },
            RiskMetric { name: "Volatility (30d)".to_string(), value: "18.7%".to_string() },
            RiskMetric { name: "Calmar Ratio".to_string(), value: "2.34".to_string() },
        ],
    }
}

fn get_metric_color(_value: &str, name: &str) -> &'static str {
    match name {
        "Maximum Drawdown" => "#ff4757", // Red for drawdown
        "Calmar Ratio" | "Beta" => "var(--accent-green)", // Green for good ratios
        _ => "var(--text-light)"
    }
}
