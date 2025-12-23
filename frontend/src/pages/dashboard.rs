use dioxus::prelude::*;
use crate::components::trading_bot::TradingBotCard;
use crate::components::market_data::MarketDataWidget;

#[component]
pub fn DashboardPage() -> Element {
    let mut bots = use_signal(|| Vec::<TradingBotData>::new());
    let mut is_loading = use_signal(|| true);
    let mut selected_bot = use_signal(|| None::<String>);
    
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
                    "Trading Dashboard"
                }
                button { 
                    class: "btn-primary",
                    onclick: move |_| {
                        // TODO: Open create bot modal
                    },
                    "+ Create New Bot"
                }
            }
            
            // Quick Stats
            div { class: "stats-grid",
                style: "margin-bottom: 3rem;",
                div { class: "stat-card",
                    span { class: "stat-number", "2" }
                    span { class: "stat-label", "Active Bots" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "$102.40" }
                    span { class: "stat-label", "Total Profit" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "57" }
                    span { class: "stat-label", "Total Trades" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "68.4%" }
                    span { class: "stat-label", "Win Rate" }
                }
            }
            
            // Main Dashboard Content
            div { 
                style: "display: grid; grid-template-columns: 1fr 300px; gap: 2rem;",
                
                // Trading Bots Section
                div {
                    h2 { 
                        style: "color: var(--accent-green); margin-bottom: 1.5rem; font-size: 1.8rem;",
                        "Your Trading Bots"
                    }
                    
                    if is_loading.read().clone() {
                        div { 
                            style: "text-align: center; padding: 3rem; color: var(--text-muted);",
                            "Loading your trading bots..."
                        }
                    } else if bots.read().is_empty() {
                        div { class: "card",
                            style: "text-align: center; padding: 3rem;",
                            h3 { 
                                style: "color: var(--text-muted); margin-bottom: 1rem;",
                                "No Trading Bots Yet"
                            }
                            p { 
                                style: "color: var(--text-muted); margin-bottom: 2rem;",
                                "Create your first trading bot to start automated cryptocurrency trading."
                            }
                            button { 
                                class: "btn-primary",
                                "Create Your First Bot"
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
                            "Quick Actions"
                        }
                        div { 
                            style: "display: flex; flex-direction: column; gap: 0.5rem;",
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; justify-content: center;",
                                "View All Analytics"
                            }
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                "Download Reports"
                            }
                            button { 
                                class: "btn-primary",
                                style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                "API Documentation"
                            }
                        }
                    }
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