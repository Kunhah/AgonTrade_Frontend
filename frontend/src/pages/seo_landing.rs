#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::{
    i18n::Language,
    seo::{apply_seo, comparison_seo, trade_seo},
};

/// The landing-page matrix is deliberately kept here so the same inventory drives both
/// the router's prerender list and the visible internal links on every page.
pub const SEO_ASSETS: &[&str] = &[
    "bitcoin",
    "ethereum",
    "solana",
    "xrp",
    "cardano",
    "dogecoin",
    "bnb",
    "avalanche",
    "chainlink",
    "polkadot",
    "litecoin",
    "stellar",
];
pub const SEO_EXCHANGES: &[&str] = &[
    "binance",
    "binance-futures",
    "coinbase",
    "kraken",
    "kraken-futures",
    "bybit",
    "okx",
    "bitget",
    "kucoin",
    "mexc",
    "coinex",
    "blofin",
];
pub const COMPARISONS: &[&str] = &[
    "cryptohopper",
    "3commas",
    "bitsgap",
    "coinrule",
    "pionex",
    "wundertrading",
];

fn title_case(value: &str) -> String {
    value
        .split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn exchange_name(slug: &str) -> String {
    match slug {
        "okx" => "OKX".into(),
        "mexc" => "MEXC".into(),
        "gmx" => "GMX".into(),
        "gate-io" => "Gate.io".into(),
        "crypto-com" => "Crypto.com".into(),
        "bnb" => "BNB".into(),
        _ => title_case(slug),
    }
}

fn asset_name(slug: &str) -> String {
    title_case(slug)
}

#[component]
pub fn TradeSeoPage(lang: Language, asset: String, exchange: String) -> Element {
    let seo_content = trade_seo(lang, &asset, &exchange);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });
    let asset_label = asset_name(&asset);
    let exchange_label = exchange_name(&exchange);
    let is_onchain = matches!(exchange.as_str(), "pancakeswap" | "sushiswap" | "gmx");
    let access_setup = if is_onchain {
        format!("Connect a compatible wallet and review the network and gas requirements for {exchange_label}.")
    } else {
        format!("Connect a {exchange_label} API key with withdrawals disabled.")
    };
    let custody_copy = if is_onchain {
        "Keep wallet custody and review every transaction before signing."
    } else {
        "Funds stay in your exchange account; use trade-only API keys."
    };
    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 980px;",
                    div { class: "auth-form", style: "padding: clamp(1.5rem, 4vw, 3.5rem);",
                        p { style: "color: var(--primary-color); text-transform: uppercase; letter-spacing: .12em; font-size: .78rem; font-weight: 700;", "Automated crypto trading" }
                        h1 { style: "color: var(--text-light); font-weight: 800; font-size: clamp(2rem, 5vw, 3.8rem); line-height: 1.05;", "Trade {asset_label} on {exchange_label} with EpochalQuant" }
                        p { style: "color: var(--text-muted); font-size: 1.15rem; line-height: 1.7; max-width: 760px;", "Build, backtest, paper trade, and automate a {asset_label} strategy on your {exchange_label} account from one risk-aware workspace." }
                        div { style: "display: flex; gap: .8rem; flex-wrap: wrap; margin: 1.5rem 0 2rem;",
                            Link { class: "btn btn-primary", to: crate::app::Route::RegisterRoute { lang }, "Start building a strategy" }
                            Link { class: "btn btn-outline-custom", to: crate::app::Route::BrokerApiGuideRoute { lang }, "Connect {exchange_label} safely" }
                        }
                        div { class: "row", style: "margin-top: 1rem;",
                            div { class: "col-md-4", h3 { style: "color: var(--text-light);", "Test first" }, p { style: "color: var(--text-muted);", "Use backtests and paper mode before real orders." } }
                            div { class: "col-md-4", h3 { style: "color: var(--text-light);", "Keep custody" }, p { style: "color: var(--text-muted);", "{custody_copy}" } }
                            div { class: "col-md-4", h3 { style: "color: var(--text-light);", "Control risk" }, p { style: "color: var(--text-muted);", "Set allocation, position, and strategy controls before going live." } }
                        }
                        h2 { style: "color: var(--text-light); margin-top: 2.5rem;", "How to automate {asset_label} on {exchange_label}" }
                        ol { style: "color: var(--text-muted); line-height: 1.8;",
                            li { "{access_setup}" }
                            li { "Choose the {asset_label} market supported by your account and configure your strategy." }
                            li { "Run a backtest, then paper trade to inspect behavior before risking capital." }
                            li { "If you choose live mode, start small and monitor execution, fees, and drawdown." }
                        }
                        h2 { style: "color: var(--text-light); margin-top: 2.5rem;", "{asset_label} on {exchange_label}: common questions" }
                        details { style: "color: var(--text-muted); margin: .8rem 0;",
                            summary { style: "color: var(--text-light); font-weight: 700; cursor: pointer;", "Can I automate {asset_label} on {exchange_label}?" }
                            p { style: "line-height: 1.7; margin-top: .6rem;", "EpochalQuant can connect to supported exchange accounts for strategy research, paper trading, and automation. Confirm that your account, market, region, and required order types are supported before enabling live execution." }
                        }
                        details { style: "color: var(--text-muted); margin: .8rem 0;",
                            summary { style: "color: var(--text-light); font-weight: 700; cursor: pointer;", "Is it safe to connect my {exchange_label} account?" }
                            p { style: "line-height: 1.7; margin-top: .6rem;", "Use trade-only credentials, disable withdrawals, apply the smallest permissions required, and test in paper mode first. Never share a wallet seed phrase or private key." }
                        }
                        details { style: "color: var(--text-muted); margin: .8rem 0;",
                            summary { style: "color: var(--text-light); font-weight: 700; cursor: pointer;", "What should I check before trading {asset_label}?" }
                            p { style: "line-height: 1.7; margin-top: .6rem;", "Check liquidity, spread, fees, market availability, network costs where relevant, and the strategy's historical drawdown. Backtests are hypothetical and do not predict future results." }
                        }
                        h2 { style: "color: var(--text-light); margin-top: 2.5rem;", "Explore more {asset_label} and {exchange_label} trading pages" }
                        p { style: "color: var(--text-muted); line-height: 1.7;", "Compare the same asset across venues or explore other markets available on {exchange_label}. Each page includes setup considerations and risk checks for that search intent." }
                        div { style: "display: flex; gap: .55rem; flex-wrap: wrap; margin-top: 1rem;",
                            for related_exchange in SEO_EXCHANGES.iter().filter(|value| **value != exchange).take(6) {
                                Link { class: "btn btn-outline-custom btn-sm", to: crate::app::Route::TradeSeoRoute { lang, asset: asset.clone(), exchange: (*related_exchange).to_string() }, "Trade {asset_label} on {exchange_name(*related_exchange)}" }
                            }
                            for related_asset in SEO_ASSETS.iter().filter(|value| **value != asset).take(6) {
                                Link { class: "btn btn-outline-custom btn-sm", to: crate::app::Route::TradeSeoRoute { lang, asset: (*related_asset).to_string(), exchange: exchange.clone() }, "Trade {asset_name(*related_asset)} on {exchange_label}" }
                            }
                        }
                        p { style: "color: var(--text-muted); font-size: .88rem; margin-top: 2rem;", "EpochalQuant is software, not financial advice. Availability of markets, order types, and API permissions depends on your exchange and jurisdiction. Past performance does not guarantee future results." }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ComparisonSeoPage(lang: Language, competitor: String) -> Element {
    let seo_content = comparison_seo(lang, &competitor);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });
    let competitor_label = if competitor == "3commas" {
        "3Commas".to_string()
    } else {
        title_case(&competitor)
    };
    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 980px;",
                    div { class: "auth-form", style: "padding: clamp(1.5rem, 4vw, 3.5rem);",
                        p { style: "color: var(--primary-color); text-transform: uppercase; letter-spacing: .12em; font-size: .78rem; font-weight: 700;", "Crypto trading software comparison" }
                        h1 { style: "color: var(--text-light); font-weight: 800; font-size: clamp(2rem, 5vw, 3.8rem); line-height: 1.05;", "EpochalQuant vs {competitor_label}" }
                        p { style: "color: var(--text-muted); font-size: 1.15rem; line-height: 1.7;", "A practical comparison for traders choosing an automated crypto trading platform. Compare the workflow, risk controls, custody model, and execution approach that matter to your account." }
                        div { class: "table-responsive", style: "margin: 2rem 0;",
                            table { class: "table", style: "color: var(--text-muted);",
                                thead { tr { th { "Decision area" } th { "EpochalQuant" } th { "{competitor_label}" } } }
                                tbody {
                                    tr { td { "Primary workflow" } td { "Backtest → paper trade → live automation" } td { "Platform-specific workflow; verify current plan details" } }
                                    tr { td { "Custody" } td { "Your funds remain on your exchange" } td { "Review the provider's current custody and permissions documentation" } }
                                    tr { td { "Risk posture" } td { "Allocation controls, simulation mode, and strategy research" } td { "Features and limits vary by plan and integration" } }
                                    tr { td { "Best fit" } td { "Traders who want research and execution in one workspace" } td { "Traders who prefer that platform's established workflow" } }
                                }
                            }
                        }
                        h2 { style: "color: var(--text-light);", "When EpochalQuant may be a better fit" }
                        p { style: "color: var(--text-muted); line-height: 1.7;", "Choose EpochalQuant when you want a transparent strategy workflow, explicit paper trading, exchange-connected execution, and a focus on understanding drawdown before turning on live orders. Choose the platform that best matches your exchange coverage, strategy style, budget, and regional availability." }
                        h2 { style: "color: var(--text-light); margin-top: 2.5rem;", "Questions to ask before choosing a crypto trading platform" }
                        details { style: "color: var(--text-muted); margin: .8rem 0;",
                            summary { style: "color: var(--text-light); font-weight: 700; cursor: pointer;", "Which platform is better for testing strategies?" }
                            p { style: "line-height: 1.7; margin-top: .6rem;", "Look for reproducible backtests, paper trading, clear assumptions, and controls that let you understand drawdown before live orders. Verify each provider's current implementation and supported markets." }
                        }
                        details { style: "color: var(--text-muted); margin: .8rem 0;",
                            summary { style: "color: var(--text-light); font-weight: 700; cursor: pointer;", "How should I compare exchange connections?" }
                            p { style: "line-height: 1.7; margin-top: .6rem;", "Compare the exchanges, regions, order types, API permissions, fees, latency expectations, and failure handling that matter to your strategy—not just the number of integrations advertised." }
                        }
                        h2 { style: "color: var(--text-light); margin-top: 2.5rem;", "Continue researching automated crypto trading" }
                        p { style: "color: var(--text-muted); line-height: 1.7;", "Read the {competitor_label} comparison alongside EpochalQuant's beginner guide, broker API guide, and pricing information before making a decision." }
                        div { style: "display: flex; gap: .8rem; flex-wrap: wrap; margin-top: 1.5rem;",
                            Link { class: "btn btn-primary", to: crate::app::Route::RegisterRoute { lang }, "Try EpochalQuant" }
                            Link { class: "btn btn-outline-custom", to: crate::app::Route::BeginnerGuideRoute { lang }, "Read the beginner guide" }
                            Link { class: "btn btn-outline-custom", to: crate::app::Route::BrokerApiGuideRoute { lang }, "Review API safety" }
                            Link { class: "btn btn-outline-custom", to: crate::app::Route::PricingRoute { lang }, "See pricing" }
                        }
                        p { style: "color: var(--text-muted); font-size: .88rem; margin-top: 2rem;", "This page is an independent product comparison, not an endorsement or claim about the other provider. Product features, pricing, exchange support, and availability change; confirm current details with each provider before deciding." }
                    }
                }
            }
        }
    }
}
