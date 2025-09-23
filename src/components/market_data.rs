use dioxus::prelude::*;

#[component]
pub fn MarketDataWidget() -> Element {
    let market_data = use_signal(|| get_mock_market_data());
    let last_updated = use_signal(|| "Just now".to_string());
    
    // Simulate real-time updates
    use_effect(move || {
        spawn(async move {
            loop {
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                last_updated.set("Just now".to_string());
                // TODO: Update with real market data
            }
        });
    });
    
    rsx! {
        div { class: "card",
            h3 { 
                style: "color: var(--accent-green); margin-bottom: 1.5rem; display: flex; justify-content: space-between; align-items: center;",
                span { "Market Overview" }
                span { 
                    style: "font-size: 0.7rem; color: var(--text-muted); font-weight: normal;",
                    "Updated {last_updated.read()}"
                }
            }
            
            div { 
                style: "display: flex; flex-direction: column; gap: 1rem;",
                for asset in market_data.read().iter() {
                    div { 
                        style: "display: flex; justify-content: space-between; align-items: center; padding: 0.75rem; background-color: var(--primary-dark); border-radius: 6px; border: 1px solid var(--border-color);",
                        div {
                            div { 
                                style: "font-weight: 600; color: var(--text-light); font-size: 0.9rem;",
                                "{asset.symbol}"
                            }
                            div { 
                                style: "font-size: 0.75rem; color: var(--text-muted);",
                                "${asset.volume_24h:.0}M vol"
                            }
                        }
                        div { 
                            style: "text-align: right;",
                            div { 
                                style: "font-weight: 600; color: var(--text-light); font-size: 0.9rem;",
                                "${asset.price:,.2}"
                            }
                            div { 
                                style: format!("font-size: 0.75rem; color: {};", 
                                    if asset.change_24h > 0.0 { "var(--accent-green)" } else { "#ff4757" }),
                                "{if asset.change_24h > 0.0 { \"+\" } else { \"\" }}{asset.change_24h:.2}%"
                            }
                        }
                    }
                }
            }
            
            // Market Summary
            div { 
                style: "margin-top: 1.5rem; padding-top: 1rem; border-top: 1px solid var(--border-color);",
                h4 { 
                    style: "color: var(--accent-green); margin-bottom: 1rem; font-size: 0.9rem;",
                    "Market Summary"
                }
                div { 
                    style: "display: flex; flex-direction: column; gap: 0.5rem;",
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", "Total Market Cap" }
                        span { style: "color: var(--text-light);", "$1.23T" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", "24h Volume" }
                        span { style: "color: var(--text-light);", "$67.8B" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", "BTC Dominance" }
                        span { style: "color: var(--accent-green);", "52.3%" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", "Fear & Greed" }
                        span { style: "color: var(--accent-green);", "Greed (72)" }
                    }
                }
            }
            
            // Quick Trade Button
            div { 
                style: "margin-top: 1rem;",
                button { 
                    class: "btn-primary",
                    style: "width: 100%; padding: 0.75rem; font-size: 0.9rem;",
                    "🚀 Quick Trade"
                }
            }
        }
    }
}

#[derive(Clone)]
struct MarketAsset {
    symbol: String,
    price: f64,
    change_24h: f64,
    volume_24h: f64,
}

fn get_mock_market_data() -> Vec<MarketAsset> {
    vec![
        MarketAsset {
            symbol: "BTC/USDT".to_string(),
            price: 43250.75,
            change_24h: 2.34,
            volume_24h: 1250.5,
        },
        MarketAsset {
            symbol: "ETH/USDT".to_string(),
            price: 2650.42,
            change_24h: -1.22,
            volume_24h: 890.2,
        },
        MarketAsset {
            symbol: "SOL/USDT".to_string(),
            price: 98.67,
            change_24h: 5.67,
            volume_24h: 456.8,
        },
        MarketAsset {
            symbol: "ADA/USDT".to_string(),
            price: 0.4523,
            change_24h: -0.89,
            volume_24h: 123.4,
        },
        MarketAsset {
            symbol: "DOGE/USDT".to_string(),
            price: 0.0834,
            change_24h: 3.45,
            volume_24h: 234.1,
        },
    ]
}