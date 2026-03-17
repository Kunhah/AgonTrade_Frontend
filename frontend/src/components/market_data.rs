use dioxus::prelude::*;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MarketDataWidget() -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
    let market_data = use_signal(|| get_mock_market_data());
    let last_updated = use_signal(|| t(language, "market.updated_now").to_string());
    let mut _attempted_load = use_signal(|| false);
    
    use_effect(move || {
        #[cfg(target_arch = "wasm32")]
        {
            if *_attempted_load.read() {
                return;
            }
            _attempted_load.set(true);
            let mut market_data = market_data.clone();
            let mut last_updated = last_updated.clone();
            spawn_local(async move {
                if let Some(live_data) = fetch_market_data().await {
                    market_data.set(live_data);
                    last_updated.set("live".to_string());
                }
            });
        }
    });
    
    rsx! {
        div { class: "card",
            h3 { 
                style: "color: var(--accent-green); margin-bottom: 1.5rem; display: flex; justify-content: space-between; align-items: center;",
                span { { t(language, "market.overview") } }
                span { 
                    style: "font-size: 0.7rem; color: var(--text-muted); font-weight: normal;",
                    {format!("{} {}", t(language, "market.updated"), last_updated.read())} 
                }
            }
            
            div { 
                style: "display: flex; flex-direction: column; gap: 1rem;",
                for asset in market_data.read().iter() {
                    { let volume_str = format!("${:.0}M vol", asset.volume_24h);
                    let price_str = format!("${:.2}", asset.price);
                    let change_color = if asset.change_24h > 0.0 { "var(--accent-green)" } else { "#ff4757" };
                    let change_style = format!("font-size: 0.75rem; color: {};", change_color);
                    let change_str = if asset.change_24h > 0.0 { format!("+{:.2}%", asset.change_24h) } else { format!("{:.2}%", asset.change_24h) };

                    rsx! {
                        div { 
                            style: "display: flex; justify-content: space-between; align-items: center; padding: 0.75rem; background-color: var(--primary-dark); border-radius: 6px; border: 1px solid var(--border-color);",
                            div {
                                div { 
                                    style: "font-weight: 600; color: var(--text-light); font-size: 0.9rem;",
                                    "{asset.symbol}"
                                }
                                div { 
                                    style: "font-size: 0.75rem; color: var(--text-muted);",
                                    "{volume_str}"
                                }
                            }
                            div { 
                                style: "text-align: right;",
                                div { 
                                    style: "font-weight: 600; color: var(--text-light); font-size: 0.9rem;",
                                    "{price_str}"
                                }
                                div { 
                                    style: change_style,
                                    "{change_str}"
                                }
                            }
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
                    { t(language, "market.summary") }
                }
                div { 
                    style: "display: flex; flex-direction: column; gap: 0.5rem;",
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", { t(language, "market.total_cap") } }
                        span { style: "color: var(--text-light);", "$1.23T" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", { t(language, "market.volume_24h") } }
                        span { style: "color: var(--text-light);", "$67.8B" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", { t(language, "market.btc_dom") } }
                        span { style: "color: var(--accent-green);", "52.3%" }
                    }
                    div { 
                        style: "display: flex; justify-content: space-between; font-size: 0.8rem;",
                        span { style: "color: var(--text-muted);", { t(language, "market.fear_greed") } }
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
                    { t(language, "market.quick_trade") }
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

#[cfg(target_arch = "wasm32")]
async fn fetch_market_data() -> Option<Vec<MarketAsset>> {
    let value: Value = grpc_json("GET", "/api/public/prices", None).await.ok()?;
    let arr = value.as_array()?;
    let mut assets: Vec<MarketAsset> = arr
        .iter()
        .filter_map(|entry| Some(MarketAsset {
            symbol: format_market_symbol(entry.get("symbol")?.as_str()?),
            price: entry
                .get("price")
                .and_then(|v| v.as_f64())
                .or_else(|| entry.get("current_price").and_then(|v| v.as_f64()))?,
            change_24h: entry
                .get("change_24h_percent")
                .and_then(|v| v.as_f64())
                .or_else(|| entry.get("price_change_percent_24h").and_then(|v| v.as_f64()))
                .unwrap_or(0.0),
            volume_24h: entry
                .get("quote_volume_24h")
                .and_then(|v| v.as_f64())
                .map(|v| v / 1_000_000.0)
                .unwrap_or(0.0),
        }))
        .collect();

    if assets.is_empty() {
        return None;
    }

    assets.sort_by(|a, b| b.volume_24h.total_cmp(&a.volume_24h));
    assets.truncate(5);
    Some(assets)
}

#[cfg(target_arch = "wasm32")]
fn format_market_symbol(raw: &str) -> String {
    let symbol = raw.to_ascii_uppercase();
    for quote in ["USDT", "USDC", "BUSD", "BTC", "ETH"] {
        if let Some(base) = symbol.strip_suffix(quote) {
            return format!("{base}/{quote}");
        }
    }
    symbol
}
