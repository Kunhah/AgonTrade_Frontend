#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{
    decoded_query_param, encode_query_value, navigate_to_checkout_url, navigate_to_internal_path,
};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use serde::Deserialize;

use crate::{
    components::billing_cycle_selector::{BillingCycle, BillingCycleSelector},
    components::candle_graph::Candle,
    components::live_candle_graph::{DataSource, LiveCandleGraph},
    i18n::{t, Language},
    seo::{apply_seo, home_seo},
};

const SUPPORTED_LIVE_DEMO_SYMBOLS: &[&str] = &[
    "BTCUSDT",
    "ETHUSDT",
    "SOLUSDT",
    "ADAUSDT",
    "DOGEUSDT",
    "XRPUSDT",
];
const HOME_MARKET_PULSE_COUNT: usize = 18;

#[component]
pub fn HomePage(lang: Language) -> Element {
    let language = lang;
    let lang_path = language.as_path().to_string();

    let seo_content = home_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let live_symbol = use_signal(|| "btcusdt".to_string());
    let _live_pair_display = use_signal(|| "BTC/USDT".to_string());
    let change_label = use_signal(|| "+3.2% today".to_string());
    let market_movers = use_signal(fallback_market_movers);
    #[cfg(target_arch = "wasm32")]
    let market_movers_loaded = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![live_symbol, _live_pair_display, change_label];
            move || {
                spawn_local(async move {
                    if let Some((pair, _price)) = fetch_random_price_anchor().await {
                        let symbol = pair.replace("/", "").to_lowercase();
                        live_symbol.set(symbol);
                        _live_pair_display.set(pair);
                        let random_change = (Math::random() * 10.0 - 3.0) as f64;
                        change_label.set(format!("{:+.1}% today", random_change));
                    }
                });
            }
        });

        use_effect({
            to_owned![market_movers, market_movers_loaded];
            move || {
                if *market_movers_loaded.read() {
                    return;
                }
                market_movers_loaded.set(true);
                spawn_local(async move {
                    if let Some(movers) = fetch_market_movers().await {
                        if !movers.is_empty() {
                            market_movers.set(movers);
                        }
                    }
                });
            }
        });
    }

    let current_symbol = live_symbol.read().clone();
    let binance_source = DataSource::Binance {
        symbol: current_symbol,
        interval: "1m".to_string(),
    };

    let features = vec![
        ("fas fa-brain", t(language, "home.feature.ai_title"), t(language, "home.feature.ai_desc")),
        ("fas fa-shield-alt", t(language, "home.feature.security_title"), t(language, "home.feature.security_desc")),
        ("fas fa-bolt", t(language, "home.feature.speed_title"), t(language, "home.feature.speed_desc")),
        ("fas fa-chart-bar", t(language, "home.feature.analytics_title"), t(language, "home.feature.analytics_desc")),
        ("fas fa-exchange-alt", t(language, "home.feature.exchange_title"), t(language, "home.feature.exchange_desc")),
        ("fas fa-cog", t(language, "home.feature.strategy_title"), t(language, "home.feature.strategy_desc")),
    ];

    let mut billing_period = use_signal(|| BillingCycle::Monthly);
    let mut selected_payment = use_signal(|| "card".to_string());
    let selected_plan = use_signal(|| None::<SelectedPlan>);
    let mut coupon_code = use_signal(String::new);
    let reseller_token = use_signal(reseller_token_from_query);
    let reseller_offer = use_signal(|| Option::<ResellerOffer>::None);
    let reseller_error = use_signal(|| Option::<String>::None);
    let payment_methods = vec![
        PaymentMethod {
            id: "card",
            label: "Card / Apple Pay / Google Pay",
            detail: "Secure checkout with cards and wallets",
        },
        PaymentMethod {
            id: "link",
            label: "Link",
            detail: "Use saved details with Stripe Link",
        },
        PaymentMethod {
            id: "wallet",
            label: "Digital wallets",
            detail: "Supports Link and network wallets when available",
        },
        PaymentMethod {
            id: "paypal",
            label: "PayPal",
            detail: "Checkout with your PayPal balance or linked bank",
        },
        PaymentMethod {
            id: "crypto",
            label: "Pay with crypto",
            detail: "Send stablecoins from your wallet via our crypto gateway",
        },
        PaymentMethod {
            id: "performance",
            label: "Pay tied to performance",
            detail: "Only pay when your strategy generates profit.",
        },
    ];

    let plans: Vec<PricingPlan> = vec![
        PricingPlan {
            id: "free",
            tier: "Free",
            monthly_amount: "$0",
            monthly_value: Some(0.0),
            annual_amount: "$0",
            period: t(language, "home.pricing.free.period"),
            yearly_hint: None,
            features: vec![
                t(language, "home.pricing.features.bot1"),
                t(language, "home.pricing.features.sim2"),
                t(language, "home.pricing.features.backtest2"),
                t(language, "home.pricing.features.volume1000"),
            ],
            cta: t(language, "home.cta.start"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "basic",
            tier: t(language, "home.pricing.basic.tier"),
            monthly_amount: "$27.70",
            monthly_value: Some(27.7),
            annual_amount: "$282.54",
            period: t(language, "home.pricing.basic.period"),
            yearly_hint: Some("$23.08/mo billed annually"),
            features: vec![
                t(language, "home.pricing.features.bot3"),
                t(language, "home.pricing.features.sim10"),
                t(language, "home.pricing.features.backtest10"),
                t(language, "home.pricing.features.volume10000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "pro",
            tier: t(language, "home.pricing.pro.tier"),
            monthly_amount: "$77.70",
            monthly_value: Some(77.7),
            annual_amount: "$792.54",
            period: t(language, "home.pricing.pro.period"),
            yearly_hint: Some("$64.75/mo billed annually"),
            features: vec![
                t(language, "home.pricing.features.bot10"),
                t(language, "home.pricing.features.sim50"),
                t(language, "home.pricing.features.backtest50"),
                t(language, "home.pricing.features.volume35000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: true,
            featured: true,
            contact: false,
        },
        PricingPlan {
            id: "advanced",
            tier: t(language, "home.pricing.advanced.tier"),
            monthly_amount: "$147.70",
            monthly_value: Some(147.7),
            annual_amount: "$1,506.54",
            period: t(language, "home.pricing.advanced.period"),
            yearly_hint: Some("$123.08/mo billed annually"),
            features: vec![
                t(language, "home.pricing.features.bot25"),
                t(language, "home.pricing.features.sim200"),
                t(language, "home.pricing.features.backtest200"),
                t(language, "home.pricing.features.volume100000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "vip",
            tier: t(language, "home.pricing.vip.tier"),
            monthly_amount: "$277.70",
            monthly_value: Some(277.7),
            annual_amount: "$2,832.54",
            period: t(language, "home.pricing.vip.period"),
            yearly_hint: Some("$231.42/mo billed annually"),
            features: vec![
                t(language, "home.pricing.features.bot50"),
                t(language, "home.pricing.features.sim1000"),
                t(language, "home.pricing.features.backtest1000"),
                t(language, "home.pricing.features.volume350000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "fund",
            tier: t(language, "home.pricing.fund.tier"),
            monthly_amount: "$477.70",
            monthly_value: Some(477.7),
            annual_amount: "$4,872.54",
            period: t(language, "home.pricing.fund.period"),
            yearly_hint: Some("$398.08/mo billed annually"),
            features: vec![
                t(language, "home.pricing.features.unlimited"),
                t(language, "home.pricing.features.sim1000"),
                t(language, "home.pricing.features.backtest1000"),
                t(language, "home.pricing.features.volume800000"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "enterprise",
            tier: t(language, "home.pricing.enterprise.tier"),
            monthly_amount: t(language, "home.pricing.enterprise.amount"),
            monthly_value: None,
            annual_amount: t(language, "home.pricing.enterprise.amount"),
            period: t(language, "home.pricing.enterprise.period"),
            yearly_hint: None,
            features: vec![
                "Fund management tools",
                "Custom infrastructure deployment",
                "Dedicated support team",
                "White-label & API solutions",
                t(language, "home.pricing.features.volume_unlimited"),
            ],
            cta: t(language, "home.pricing.cta.contact"),
            primary: false,
            featured: false,
            contact: true,
        },
    ]
    .into_iter()
    .filter(|plan| {
        plan.id != "api_license" && !plan.tier.to_ascii_lowercase().contains("api license")
    })
    .collect();

    let testimonials = vec![
        Testimonial {
            initials: "JD",
            name: "James Davidson",
            role: t(language, "home.testimonials.role_trader"),
            text: t(language, "home.testimonials.text1"),
        },
        Testimonial {
            initials: "EC",
            name: "Emily Chen",
            role: t(language, "home.testimonials.role_investor"),
            text: t(language, "home.testimonials.text2"),
        },
        Testimonial {
            initials: "MR",
            name: "Marcus Rodriguez",
            role: t(language, "home.testimonials.role_engineer"),
            text: t(language, "home.testimonials.text3"),
        },
    ];

    let current_billing = *billing_period.read();
    let current_payment = selected_payment.read().clone();
    let chosen_plan = selected_plan.read().clone();
    let selected_summary = chosen_plan.as_ref().and_then(|selection| {
        plans.iter().find(|p| p.id == selection.id).map(|plan| {
            let (amount, suffix) = display_amount(plan, current_billing);
            let detail_text = match current_billing {
                BillingCycle::Annual => plan.yearly_hint.unwrap_or(plan.period),
                BillingCycle::Monthly => plan.period,
            };
            (
                selection.clone(),
                amount,
                suffix,
                detail_text,
            )
        })
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![reseller_token, reseller_offer, reseller_error, billing_period, selected_plan];
            let plans = plans.clone();
            move || {
                if let Some(token) = reseller_token.read().clone() {
                    let plans = plans.clone();
                    spawn_local(async move {
                        match fetch_reseller_offer(&token).await {
                            Ok(offer) => {
                                if offer.billing_period == "annual" {
                                    billing_period.set(BillingCycle::Annual);
                                } else {
                                    billing_period.set(BillingCycle::Monthly);
                                }
                                if let Some(plan) = plans.iter().find(|p| p.id == offer.tier.as_str()) {
                                    selected_plan.set(Some(SelectedPlan {
                                        id: plan.id.to_string(),
                                        tier: plan.tier.to_string(),
                                    }));
                                }
                                reseller_offer.set(Some(offer));
                                reseller_error.set(None);
                            }
                            Err(err) => {
                                reseller_error.set(Some(err));
                            }
                        }
                    });
                }
            }
        });
    }

    rsx! {
        main {
            class: "home-page",

            // Hero
            section { class: "hero-section gradient-bg reveal-on-scroll",
                div { class: "container",
                    div { class: "row align-items-center",
                        div { class: "col-lg-6 fade-in-up reveal-item",
                            p { class: "hero-subtitle", { t(language, "home.hero.eyebrow") } }
                            h1 { class: "hero-title",
                                { t(language, "home.hero.title") }
                            }
                            p { class: "hero-description",
                                { t(language, "home.hero.subtitle") }
                            }
                            div { class: "d-flex flex-wrap gap-3 mb-4 hero-actions",
                                a { class: "btn btn-primary-custom mr-3 mb-2", href: format!("/{}/dashboard", lang_path), { t(language, "home.cta.start") } }
                                a { class: "btn btn-outline-custom mb-2", href: "#features", { t(language, "home.cta.learn") } }
                            }
                            div { class: "trust-badges",
                                p { style: "color: rgba(255,255,255,0.5); font-size: 0.9rem; margin-bottom: 1rem;", { t(language, "home.trust.title") } }
                                div { class: "d-flex align-items-center flex-wrap trust-badge-row",
                                    for icon in ["fas fa-shield-alt", "fas fa-lock", "fas fa-chart-line", "fas fa-robot"] {
                                        div { class: "trust-badge mr-4",
                                            i { class: icon, style: "font-size: 2rem;" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "col-lg-6 reveal-item",
                            div { class: "glass-card p-4 lift-hover hero-signal-card", style: "margin-top: 2rem; border-radius: 18px;",
                                div { class: "d-flex justify-content-between align-items-center mb-3 hero-signal-header",
                                    div { class: "hero-signal-copy",
                                        p { class: "hero-signal-kicker", style: "margin: 0; color: rgba(255,255,255,0.6); font-size: 0.9rem;", "Live signal" }
                                        h2 { class: "hero-signal-heading", style: "margin: 0; color: var(--text-light);", { t(language, "home.hero.widget_title") } }
                                    }
                                    span { class: "hero-signal-change", style: "color: var(--accent-green); font-weight: 700; background: rgba(0, 182, 133, 0.08); border: 1px solid rgba(0,182,133,0.25); padding: 0.35rem 0.75rem; border-radius: 10px;",
                                        i { class: "fas fa-bolt" }
                                        " ",
                                        {change_label.read().clone()}
                                    }
                                }
                                div { class: "mb-3 hero-signal-chart",
                                    LiveCandleGraph {
                                        source: binance_source.clone(),
                                        height: 260,
                                    }
                                }
                                div { class: "row text-center hero-signal-stats",
                                    { stat_block("98%", t(language, "home.stat.uptime")) }
                                    { stat_block("24/7", t(language, "home.stat.trading")) }
                                    { stat_block("5+", t(language, "home.stat.exchanges")) }
                                    { stat_block("∞", t(language, "home.stat.strategies")) }
                                }
                            }
                        }
                    }
                }
            }

            // Market pulse
            section { class: "features-section reveal-on-scroll",
                div { class: "container market-pulse-section", style: "padding-top: 2.5rem; padding-bottom: 0.5rem;",
                    p { class: "market-pulse-kicker",
                        { t(language, "home.marketpulse.badge") }
                    }
                    h2 { class: "section-title market-pulse-title", { t(language, "home.marketpulse.title") } }
                    p { class: "section-subtitle market-pulse-subtitle", { t(language, "home.marketpulse.subtitle") } }
                    div {
                        class: "market-pulse-intro-card glass-card reveal-item lift-hover",
                        div { class: "market-pulse-intro-row",
                            p { class: "market-pulse-caption", { t(language, "home.marketpulse.caption") } }
                            span { class: "market-pulse-live-pill",
                                { t(language, "home.marketpulse.live") }
                            }
                        }
                    }
                    div { class: "market-pulse-grid",
                        for mover in market_movers.read().iter().take(HOME_MARKET_PULSE_COUNT) {
                            {
                                let positive = mover.change_pct >= 0.0;
                                let change_color = if positive { "#28e4a4" } else { "#ff7a7a" };
                                let bg_color = if positive { "linear-gradient(145deg, rgba(12, 37, 32, 0.84), rgba(9, 30, 27, 0.84))" } else { "linear-gradient(145deg, rgba(37, 16, 22, 0.86), rgba(31, 11, 17, 0.86))" };
                                let border_color = if positive { "rgba(40, 228, 164, 0.3)" } else { "rgba(255, 122, 122, 0.32)" };
                                let sign = if positive { "+" } else { "" };
                                let change_text = format!("{sign}{:.2}%", mover.change_pct);
                                rsx! {
                                    div {
                                        class: "market-mover-card reveal-item",
                                        style: format!("--mover-accent:{change_color}; --mover-bg:{bg_color}; --mover-border:{border_color};"),
                                        div { class: "market-mover-top",
                                            p { class: "market-mover-symbol", "{mover.symbol}" }
                                            span { class: "market-mover-window", "24h" }
                                        }
                                        p { class: "market-mover-change", "{change_text}" }
                                        if let Some(price) = mover.price {
                                            {
                                                let price_text = format!("${:.2}", price);
                                                rsx! {
                                                    p { class: "market-mover-price", "{price_text}" }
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

            // Stats
            section { class: "stats-section reveal-on-scroll",
                div { class: "container", style: "padding-top: 1.5rem; padding-bottom: 2rem;",
                    div { class: "row", style: "row-gap: 1rem;",
                        { stat_card("$10M+", t(language, "home.stats.volume")) }
                        { stat_card("5,000+", t(language, "home.stats.traders")) }
                        { stat_card("73%", t(language, "home.stats.winrate")) }
                        { stat_card("500K+", t(language, "home.stats.trades")) }
                    }
                }
            }

            // Features
            section { class: "features-section reveal-on-scroll", id: "features",
                div { class: "container", style: "padding-top: 1.5rem;",
                    h2 { class: "section-title", { t(language, "home.features.title") } }
                    p { class: "section-subtitle", style: "margin-bottom: 2rem;", { t(language, "home.features.subtitle") } }
                    div { class: "row", style: "row-gap: 1.25rem;",
                        for (idx, (icon, title, desc)) in features.into_iter().enumerate() {
                            div { class: "col-lg-4 col-md-6",
                                div { class: "glass-card feature-card reveal-item lift-hover", style: format!("height: 100%; display: flex; flex-direction: column; padding: 1.5rem; --reveal-delay: {}ms;", idx * 70),
                                    div { class: "feature-icon", i { class: icon } }
                                    h3 { class: "feature-title", "{title}" }
                                    p { class: "feature-description", style: "margin-bottom: 0;", "{desc}" }
                                }
                            }
                        }
                    }
                }
            }

            // Live candle preview
            // section { class: "features-section", id: "live-candles",
            //     div { class: "container",
            //         h2 { class: "section-title", { t(language, "home.live.title") } }
            //         p { class: "section-subtitle", { t(language, "home.live.subtitle") } }
            //         div { class: "glass-card feature-card", style: "padding: 1.5rem;",
            //             CandleGraph {
            //                 pair: "BTC/USDT".to_string(),
            //                 timeframe: "1m".to_string(),
            //                 data: candles.read().clone(),
            //                 height: 320,
            //             }
            //             p { class: "mt-3", style: "color: rgba(255,255,255,0.6); font-size: 0.95rem;", { t(language, "home.live.caption") } }
            //         }
            //     }
            // }

            // Success stories
            section { class: "success-section reveal-on-scroll", id: "testimonials",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.success.title") } }
                    p { class: "section-subtitle", { t(language, "home.success.subtitle") } }
                    div { class: "row mt-5",
                        { success_card("+247%", t(language, "home.success.roi"), "\"Started with $5,000, now managing over $17,000 in profitable trades.\"", "- Sarah M.") }
                        { success_card("82%", t(language, "home.success.winrate"), "\"Consistently profitable with EpochalQuant. The best trading bot I've used.\"", "- Michael R.") }
                        { success_card("3.5x", t(language, "home.success.scale"), "\"Scaled my strategies effortlessly across exchanges.\"", "- Priya K.") }
                        { success_card("$50K", t(language, "home.success.volume"), "\"Scaled from beginner to pro trader in just 3 months with EpochalQuant.\"", "- David L.") }
                    }
                }
            }

            // Pricing
            section { class: "pricing-section reveal-on-scroll", id: "pricing",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.pricing.title") } }
                    p { class: "section-subtitle", { t(language, "home.pricing.subtitle") } }
                    if let Some(offer) = reseller_offer.read().clone() {
                        div { class: "glass-card reveal-item lift-hover",
                            style: "padding: 1rem 1.25rem; border-radius: 14px; margin-top: 1rem; border: 1px solid rgba(0, 182, 133, 0.35); background: rgba(0, 182, 133, 0.08);",
                            h4 { style: "margin: 0 0 0.35rem; color: var(--text-light);", "Reseller offer detected" }
                            p { style: "margin: 0; color: rgba(255,255,255,0.7);",
                                "Tier: "
                                strong { "{offer.tier.to_uppercase()}" }
                                " • Billing: "
                                strong { "{offer.billing_period}" }
                                " • Price: "
                                strong { {format!("${:.2}", offer.price_cents as f64 / 100.0)} }
                            }
                        }
                    }
                    if let Some(err) = reseller_error.read().clone() {
                        div { class: "alert alert-warning", style: "margin-top: 1rem;", "{err}" }
                    }
                    div {
                        class: "d-flex justify-content-center",
                        style: "margin-top: 1.5rem;",
                        div {
                            class: "glass-card reveal-item lift-hover pricing-cycle-shell",
                            style: "padding: 1rem 1.25rem; width: 100%; max-width: 520px;",
                            BillingCycleSelector {
                                selected: current_billing,
                                on_change: move |value| billing_period.set(value),
                                title: "Billing cycle",
                                monthly_label: "Monthly",
                                annual_label: "Annual",
                                helper_text: Some("Annual billing charges 10 months for 12 months of service (about 16.7% savings)."),
                            }
                        }
                    }
                    div { class: "mt-5 pricing-grid",
                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 1.25rem;",
                        for plan in plans.iter().cloned() {
                            { pricing_card(plan, lang_path.clone(), current_billing, selected_plan) }
                        }
                    }
                    if let Some((selection, selected_amount, selected_suffix, detail_text)) = selected_summary {
                        div {
                            class: "glass-card mt-4 reveal-item lift-hover pricing-selection-shell",
                            style: "padding: 1.25rem; border-radius: 16px;",
                            p { class: "mb-1 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Selected plan" }
                            div { class: "d-flex flex-wrap align-items-baseline justify-content-between pricing-selection-header",
                                h3 { class: "mb-1", style: "color: var(--text-light);", "{selection.tier}" }
                                h3 { class: "mb-1", style: "color: var(--text-light);",
                                    "{selected_amount}"
                                    span { style: "font-size: 1rem; color: rgba(255,255,255,0.7); margin-left: 0.25rem;", "{selected_suffix}" }
                                }
                            }
                            p { class: "mb-3", style: "color: rgba(255,255,255,0.7);", "{detail_text}" }
                            if let Some(offer) = reseller_offer.read().clone() {
                                p { class: "mb-2", style: "color: rgba(0,182,133,0.9); font-weight: 600;",
                                    "Reseller price: "
                                    {format!("${:.2}", offer.price_cents as f64 / 100.0)}
                                }
                            }
                            p { class: "mb-2 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Coupon code" }
                            div { class: "d-flex pricing-coupon-row", style: "gap: 0.5rem; align-items: center;",
                                input {
                                    class: "form-control pricing-coupon-input",
                                    r#type: "text",
                                    placeholder: "EPOCHALQUANT10",
                                    value: "{coupon_code.read()}",
                                    oninput: move |evt| coupon_code.set(evt.value()),
                                    style: "max-width: 260px;",
                                }
                                span { style: "color: rgba(255,255,255,0.6); font-size: 0.9rem;", "Optional" }
                            }
                            p { class: "mb-2 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Payment method" }
                            div { class: "payment-method-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.65rem;",
                                for method in payment_methods.clone() {
                                    button {
                                        class: if current_payment == method.id { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                        style: "width: 100%; text-align: left; border-radius: 12px; padding: 0.65rem 0.8rem;",
                                        onclick: move |_| selected_payment.set(method.id.to_string()),
                                        div { style: "font-weight: 700;", "{method.label}" }
                                        p { style: "margin: 0; color: rgba(255,255,255,0.7); font-size: 0.9rem;", "{method.detail}" }
                                    }
                                }
                            }
                            p { class: "mt-2", style: "color: rgba(255,255,255,0.65); font-size: 0.9rem;", "Cards, Link, wallets, PayPal, and crypto are supported after you pick a plan." }
                            button {
                                class: "btn btn-primary-custom mt-3",
                                style: "width: 100%; padding: 0.75rem; border-radius: 12px;",
                                onclick: move |_| {
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let billing_value = match current_billing {
                                            BillingCycle::Annual => "annual",
                                            BillingCycle::Monthly => "monthly",
                                        };
                                        let payment_pref = current_payment.clone();
                                        let plan_id = selection.id.clone();
                                        let coupon_value = coupon_code.read().trim().to_string();
                                        let coupon = if coupon_value.is_empty() {
                                            None
                                        } else {
                                            Some(coupon_value)
                                        };
                                        let reseller_token = reseller_token.read().clone();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            let result = start_checkout(
                                                &plan_id,
                                                billing_value,
                                                &payment_pref,
                                                coupon,
                                                reseller_token,
                                                language.as_path(),
                                            )
                                            .await;
                                            if let Err(err) = result {
                                                web_sys::console::error_1(&JsValue::from_str(&err));
                                            }
                                        });
                                    }
                                },
                                "Proceed to checkout"
                            }
                        }
                    }
                }
            }

            // Testimonials
            section { class: "testimonials-section reveal-on-scroll", id: "testimonials",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.testimonials.title") } }
                    p { class: "section-subtitle", { t(language, "home.testimonials.subtitle") } }
                    div { class: "row mt-5",
                        for t_item in testimonials {
                            { testimonial_card(t_item) }
                        }
                    }
                }
            }

            // CTA
            section { class: "cta-section reveal-on-scroll",
                div { class: "container",
                    div { class: "glass-card cta-card reveal-item lift-hover",
                        h2 { class: "section-title", style: "margin-bottom: 1.5rem;", { t(language, "home.cta.title") } }
                        p { class: "section-subtitle", style: "margin-bottom: 2.5rem;", { t(language, "home.cta.subtitle") } }
                        div { class: "d-flex justify-content-center flex-wrap cta-actions",
                            a { class: "btn btn-primary-custom btn-lg mr-3 mb-2", href: format!("/{}/dashboard", lang_path), { t(language, "home.cta.trial") } }
                            a { class: "btn btn-outline-custom btn-lg mb-2", href: "#pricing", { t(language, "home.cta.view_pricing") } }
                        }
                        p { class: "mt-4", style: "color: rgba(255,255,255,0.5); font-size: 0.9rem;", { t(language, "home.cta.note") } }
                    }
                }
            }

            // Footer
            footer { class: "footer reveal-on-scroll",
                div { class: "container",
                    div { class: "row",
                        div { class: "col-lg-4 mb-4",
                            h3 { class: "mb-3", style: "color: var(--accent-green); font-weight: 700;",
                                i { class: "fas fa-chart-line" }
                                span { style: "margin-left: 0.5rem;", { t(language, "brand.name") } }
                            }
                            p { style: "color: rgba(255,255,255,0.6); line-height: 1.7;",
                                { t(language, "home.footer.description") }
                            }
                            div { class: "social-links mt-4",
                                a { href: format!("/{}/business-request", lang_path), aria_label: "Contact sales", title: "Contact sales", i { class: "fas fa-envelope" } }
                                a { href: format!("/{}/affiliate", lang_path), aria_label: "Affiliate program", title: "Affiliate program", i { class: "fas fa-users" } }
                                a { href: format!("/{}/blog", lang_path), aria_label: "Blog", title: "Blog", i { class: "fas fa-newspaper" } }
                                a { href: format!("/{}/privacy", lang_path), aria_label: "Security and privacy", title: "Security and privacy", i { class: "fas fa-shield-alt" } }
                            }
                        }
                        { footer_col(t(language, "home.footer.product"), vec![
                            ("#features".to_string(), t(language, "home.nav.features")),
                            ("#pricing".to_string(), t(language, "home.nav.pricing")),
                            (format!("/{}/dashboard", lang_path), t(language, "dashboard.title")),
                            (format!("/{}/analytics", lang_path), t(language, "home.footer.api_docs")),
                        ]) }
                        { footer_col(t(language, "home.footer.company"), vec![
                            ("#features".to_string(), t(language, "home.footer.about")),
                            (format!("/{}/blog", lang_path), t(language, "home.footer.blog")),
                            (format!("/{}/register", lang_path), t(language, "home.footer.careers")),
                            (format!("/{}/business-request", lang_path), t(language, "home.footer.contact")),
                        ]) }
                        { footer_col(t(language, "home.footer.resources"), vec![
                            (format!("/{}/freebies", lang_path), t(language, "home.footer.help")),
                            (format!("/{}/affiliate", lang_path), t(language, "home.footer.community")),
                            ("#pricing".to_string(), t(language, "home.footer.guide")),
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.security")),
                        ]) }
                        { footer_col(t(language, "home.footer.legal"), vec![
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.privacy")),
                            (format!("/{}/terms", lang_path), t(language, "home.footer.terms")),
                            (format!("/{}/privacy", lang_path), t(language, "home.footer.cookie")),
                            (format!("/{}/terms", lang_path), t(language, "home.footer.compliance")),
                        ]) }
                    }
                    hr { style: "border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;" }
                    div { class: "row",
                        div { class: "col-md-6 text-center text-md-left",
                            p { style: "color: rgba(255,255,255,0.5); margin: 0;", "© 2024 EpochalQuant Trading Platform. All rights reserved." }
                        }
                        div { class: "col-md-6 text-center text-md-right",
                            p { style: "color: rgba(255,255,255,0.5); margin: 0;",
                                "Made with "
                                i { class: "fas fa-heart", style: "color: var(--accent-green);" }
                                " for traders"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn stat_block(value: &'static str, label: &'static str) -> Element {
    rsx! {
        div { class: "col-6 mb-3",
            div { class: "stat-number", style: "font-size: 2.5rem;", "{value}" }
            div { class: "stat-label", "{label}" }
        }
    }
}

fn stat_card(number: &'static str, label: &'static str) -> Element {
    rsx! {
        div { class: "col-md-3 col-6 mb-3",
            div { class: "stat-card reveal-item",
                div { class: "stat-number", "{number}" }
                div { class: "stat-label", "{label}" }
            }
        }
    }
}

fn success_card(percentage: &'static str, label: &'static str, quote: &'static str, author: &'static str) -> Element {
    rsx! {
        div { class: "col-md-4 mb-4",
            div { class: "glass-card p-4 text-center reveal-item lift-hover",
                div { class: "success-percentage", "{percentage}" }
                div { class: "success-label", "{label}" }
                p { class: "mt-3", style: "color: rgba(255,255,255,0.6);", "{quote}" }
                p { class: "mb-0", style: "font-weight: 600;", "{author}" }
            }
        }
    }
}

#[derive(Clone)]
struct PricingPlan {
    id: &'static str,
    tier: &'static str,
    monthly_amount: &'static str,
    monthly_value: Option<f64>,
    annual_amount: &'static str,
    period: &'static str,
    yearly_hint: Option<&'static str>,
    features: Vec<&'static str>,
    cta: &'static str,
    primary: bool,
    featured: bool,
    contact: bool,
}

#[derive(Clone)]
struct Testimonial {
    initials: &'static str,
    name: &'static str,
    role: &'static str,
    text: &'static str,
}

#[derive(Clone, Copy)]
struct PaymentMethod {
    id: &'static str,
    label: &'static str,
    detail: &'static str,
}

#[derive(Clone)]
struct SelectedPlan {
    id: String,
    tier: String,
}

const ANNUAL_MONTHS_CHARGED: f64 = 10.0;

fn display_amount(plan: &PricingPlan, billing_period: BillingCycle) -> (String, &'static str) {
    match billing_period {
        BillingCycle::Monthly => (plan.monthly_amount.to_string(), "/mo"),
        BillingCycle::Annual => {
            if let Some(base) = plan.monthly_value {
                let annual_total = base * ANNUAL_MONTHS_CHARGED;
                let effective_monthly = annual_total / 12.0;
                (format!("${:.2}", effective_monthly), "/mo")
            } else {
                (plan.monthly_amount.to_string(), "/mo")
            }
        }
    }
}

fn annual_savings(plan: &PricingPlan) -> Option<(f64, f64, f64)> {
    plan.monthly_value.map(|monthly| {
        let regular_total = monthly * 12.0;
        let annual_total = monthly * ANNUAL_MONTHS_CHARGED;
        let savings = regular_total - annual_total;
        let savings_pct = if regular_total > 0.0 {
            (savings / regular_total) * 100.0
        } else {
            0.0
        };
        (regular_total, savings, savings_pct)
    })
}

fn pricing_card(plan: PricingPlan, lang_path: String, billing_period: BillingCycle, mut selected_plan: Signal<Option<SelectedPlan>>) -> Element {
    let bg_class = if plan.featured { "glass-card pricing-card featured" } else { "glass-card pricing-card" };
    let button_class = if plan.primary { "btn btn-primary-custom w-100" } else { "btn btn-outline-custom w-100" };
    let plan_id = plan.id;
    let is_contact = plan.contact;
    let (display_amount, display_suffix) = display_amount(&plan, billing_period);
    let detail_text = match billing_period {
        BillingCycle::Annual => {
            plan.yearly_hint
                .or(Some("Billed annually (effective monthly price)"))
                .unwrap_or(plan.period)
        }
        BillingCycle::Monthly => plan.period,
    };
    let is_selected = selected_plan
        .read()
        .as_ref()
        .map(|p| p.id == plan_id)
        .unwrap_or(false);

    rsx! {
        div { style: "width: 100%;",
            div { class: format!("{bg_class} reveal-item lift-hover"), style: format!("height: 100%; display: flex; flex-direction: column;{}", if is_selected { " box-shadow: 0 0 0 2px rgba(0,182,133,0.35);" } else { "" }),
                if plan.featured {
                    div { class: "pricing-badge", "POPULAR" }
                }
                p { class: "pricing-tier", "{plan.tier}" }
                h3 { class: "pricing-amount", "{display_amount}", span { style: "font-size: 1.5rem;", "{display_suffix}" } }
                p { class: "pricing-period", "{detail_text}" }
                if matches!(billing_period, BillingCycle::Annual) {
                    if let Some((regular_total, savings, savings_pct)) = annual_savings(&plan) {
                        p { style: "margin-top: -0.3rem; margin-bottom: 0.7rem; color: rgba(0,182,133,0.95); font-size: 0.88rem; font-weight: 600;",
                            "Save "
                            {format!("${savings:.2}")}
                            " ("
                            {format!("{savings_pct:.1}%")}
                            ") vs "
                            span { style: "text-decoration: line-through; opacity: 0.85;", {format!("${regular_total:.2}/yr")} }
                        }
                    }
                    p { style: "margin-top: 0.2rem; margin-bottom: 0.7rem; color: rgba(148,163,184,0.9); font-size: 0.88rem;",
                        "Annual billing: 12 months for the price of 10."
                    }
                }
                ul { class: "pricing-features",
                    for feat in plan.features {
                        li { i { class: "fas fa-check" } " {feat}" }
                    }
                }
                div { style: "margin-top: auto;",
                    if is_contact {
                        a { class: "btn btn-outline-custom w-100", href: format!("/{}/business/request", lang_path), { plan.cta } }
                    } else if plan_id == "free" {
                        a { class: button_class, href: format!("/{}/dashboard", lang_path), { plan.cta } }
                    } else {
                        button {
                            class: button_class,
                            onclick: move |_| {
                                selected_plan.set(Some(SelectedPlan {
                                    id: plan_id.to_string(),
                                    tier: plan.tier.to_string(),
                                }));
                            },
                            { plan.cta }
                        }
                    }
                }
            }
        }
    }
}

fn testimonial_card(item: Testimonial) -> Element {
    rsx! {
        div { class: "col-lg-4 col-md-6 mb-4",
            div { class: "glass-card testimonial-card reveal-item lift-hover",
                div { class: "testimonial-rating",
                    for _ in 0..5 {
                        i { class: "fas fa-star" }
                    }
                }
                p { class: "testimonial-text", "{item.text}" }
                div { class: "testimonial-author",
                    div { class: "author-avatar", "{item.initials}" }
                    div { class: "author-info",
                        p { class: "author-name", style: "margin: 0; font-weight: 600;", "{item.name}" }
                        p { "{item.role}" }
                    }
                }
            }
        }
    }
}

fn footer_col(title: &'static str, links: Vec<(String, &'static str)>) -> Element {
    rsx! {
        div { class: "col-lg-2 col-md-6 mb-4",
            h3 { class: "mb-3", style: "font-weight: 600;", "{title}" }
            ul { class: "footer-links",
                for (href, label) in links {
                    li { a { href: "{href}", "{label}" } }
                }
            }
        }
    }
}

#[derive(Clone)]
struct MarketMover {
    symbol: String,
    change_pct: f64,
    price: Option<f64>,
}

fn fallback_market_movers() -> Vec<MarketMover> {
    vec![
        MarketMover { symbol: "BTC/USDT".to_string(), change_pct: 2.34, price: Some(64200.0) },
        MarketMover { symbol: "ETH/USDT".to_string(), change_pct: 1.62, price: Some(3420.0) },
        MarketMover { symbol: "SOL/USDT".to_string(), change_pct: -0.84, price: Some(142.0) },
        MarketMover { symbol: "BNB/USDT".to_string(), change_pct: 0.93, price: Some(590.0) },
        MarketMover { symbol: "XRP/USDT".to_string(), change_pct: -1.44, price: Some(0.62) },
        MarketMover { symbol: "ADA/USDT".to_string(), change_pct: 1.05, price: Some(0.59) },
        MarketMover { symbol: "DOGE/USDT".to_string(), change_pct: 2.91, price: Some(0.16) },
        MarketMover { symbol: "AVAX/USDT".to_string(), change_pct: -2.18, price: Some(36.0) },
        MarketMover { symbol: "DOT/USDT".to_string(), change_pct: 0.71, price: Some(7.3) },
        MarketMover { symbol: "MATIC/USDT".to_string(), change_pct: -0.56, price: Some(0.93) },
        MarketMover { symbol: "LINK/USDT".to_string(), change_pct: 1.41, price: Some(18.4) },
        MarketMover { symbol: "TRX/USDT".to_string(), change_pct: 0.48, price: Some(0.13) },
        MarketMover { symbol: "LTC/USDT".to_string(), change_pct: -0.91, price: Some(82.6) },
        MarketMover { symbol: "BCH/USDT".to_string(), change_pct: 1.18, price: Some(474.0) },
        MarketMover { symbol: "UNI/USDT".to_string(), change_pct: -1.09, price: Some(11.2) },
        MarketMover { symbol: "ATOM/USDT".to_string(), change_pct: 0.77, price: Some(9.4) },
        MarketMover { symbol: "NEAR/USDT".to_string(), change_pct: 2.06, price: Some(6.8) },
        MarketMover { symbol: "APT/USDT".to_string(), change_pct: -0.64, price: Some(10.7) },
    ]
}

#[cfg(target_arch = "wasm32")]
async fn fetch_market_movers() -> Option<Vec<MarketMover>> {
    let value: Value = grpc_json("GET", "/api/public/prices", None).await.ok()?;
    let arr = value.as_array()?;
    if arr.is_empty() {
        return None;
    }

    let mut movers: Vec<MarketMover> = arr
        .iter()
        .filter_map(|entry| {
            let raw_symbol = entry
                .get("symbol")
                .and_then(|v| v.as_str())
                .unwrap_or("BTCUSDT");
            let symbol = format_market_symbol(raw_symbol);
            let change_pct = extract_change_pct(entry).unwrap_or(0.0);
            let price = extract_price(entry);
            Some(MarketMover {
                symbol,
                change_pct,
                price,
            })
        })
        .collect();

    movers.sort_by(|a, b| b.change_pct.abs().total_cmp(&a.change_pct.abs()));
    movers = merge_market_movers_with_fallback(movers);
    Some(movers)
}

fn merge_market_movers_with_fallback(mut live: Vec<MarketMover>) -> Vec<MarketMover> {
    let mut merged: Vec<MarketMover> = Vec::with_capacity(HOME_MARKET_PULSE_COUNT);

    for mover in live.drain(..) {
        if merged.iter().any(|existing| existing.symbol == mover.symbol) {
            continue;
        }
        merged.push(mover);
        if merged.len() == HOME_MARKET_PULSE_COUNT {
            return merged;
        }
    }

    for mover in fallback_market_movers() {
        if merged.iter().any(|existing| existing.symbol == mover.symbol) {
            continue;
        }
        merged.push(mover);
        if merged.len() == HOME_MARKET_PULSE_COUNT {
            break;
        }
    }

    merged
}

#[cfg(target_arch = "wasm32")]
fn extract_change_pct(entry: &Value) -> Option<f64> {
    // Accept multiple backend field conventions.
    for key in [
        "change_24h_pct",
        "change_24h_percent",
        "change_percent_24h",
        "price_change_percent_24h",
        "price_change_percentage_24h",
        "percent_change_24h",
        "change_24h",
    ] {
        if let Some(value) = entry.get(key).and_then(parse_json_number) {
            return Some(value);
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn extract_price(entry: &Value) -> Option<f64> {
    entry
        .get("price")
        .and_then(parse_json_number)
        .or_else(|| entry.get("current_price").and_then(parse_json_number))
}

#[cfg(target_arch = "wasm32")]
fn parse_json_number(value: &Value) -> Option<f64> {
    if let Some(v) = value.as_f64() {
        return Some(v);
    }
    value.as_str()?.parse::<f64>().ok()
}

fn format_market_symbol(raw: &str) -> String {
    let symbol = raw.to_ascii_uppercase().replace('-', "").replace('_', "").replace('/', "");
    for quote in ["USDT", "USDC", "USD", "BTC", "ETH"] {
        if symbol.ends_with(quote) && symbol.len() > quote.len() {
            let base = &symbol[..symbol.len() - quote.len()];
            return format!("{}/{}", base, quote);
        }
    }
    symbol
}

#[cfg(target_arch = "wasm32")]
async fn start_checkout(
    tier: &str,
    billing: &str,
    payment_method: &str,
    coupon_code: Option<String>,
    reseller_token: Option<String>,
    lang_path: &str,
) -> Result<(), String> {
    let body = if let Some(code) = coupon_code.clone() {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
            "coupon_code": code,
            "reseller_token": reseller_token,
            "user_username": "",
        })
    } else {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
            "reseller_token": reseller_token,
            "user_username": "",
        })
    };
    let value: serde_json::Value = match grpc_json("POST", "/api/payment/create", Some(body.to_string())).await {
        Ok(val) => val,
        Err(err) => {
            let lower = err.to_lowercase();
            if lower.contains("authentication required")
                || lower.contains("http 401")
                || lower.contains("unauthorized")
            {
                let mut target = format!(
                    "/{}/register?tier={}&billing={}&payment_method={}",
                    lang_path.trim_start_matches('/'),
                    encode_query_value(tier),
                    encode_query_value(billing),
                    encode_query_value(payment_method)
                );
                if let Some(code) = coupon_code.clone().filter(|value| !value.trim().is_empty()) {
                    target.push_str("&coupon=");
                    target.push_str(&encode_query_value(&code));
                }
                if let Some(token) = reseller_token.clone().filter(|value| !value.trim().is_empty()) {
                    target.push_str("&reseller=");
                    target.push_str(&encode_query_value(&token));
                }
                if navigate_to_internal_path(&target).is_ok() {
                    return Ok(());
                }
            }
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&err) {
                if let Some(msg) = parsed.get("error").and_then(|v| v.as_str()) {
                    return Err(msg.to_string());
                }
            }
            return Err(err);
        }
    };
    if let Some(gateway) = value.get("gateway").and_then(|v| v.as_str()) {
        if gateway == "crypto" {
            if let Some(invoice) = value.get("crypto_invoice") {
                if let Some(invoice_id) = invoice.get("invoice_id").and_then(|v| v.as_str()) {
                    store_crypto_invoice(invoice_id, invoice)?;
                    let target = format!("/{}/payment/crypto/{}", lang_path.trim_start_matches('/'), invoice_id);
                    navigate_to_internal_path(&target)?;
                    return Ok(());
                }
            }
        }
    }
    if let Some(url) = value.get("url").and_then(|v: &serde_json::Value| v.as_str()) {
        navigate_to_checkout_url(url)?;
    }
    Ok(())
}

 

#[cfg(target_arch = "wasm32")]
fn store_crypto_invoice(invoice_id: &str, invoice: &serde_json::Value) -> Result<(), String> {
    let window = web_sys::window().ok_or("No window")?;
    let storage = window.local_storage().ok().flatten().ok_or("No storage")?;
    let key = format!("crypto_invoice_{invoice_id}");
    let raw = serde_json::to_string(invoice).map_err(|e| format!("{e:?}"))?;
    storage.set_item(&key, &raw).map_err(|_| "Failed to store invoice".to_string())?;
    Ok(())
}

#[derive(Clone)]
struct ResellerOffer {
    price_cents: i64,
    tier: String,
    billing_period: String,
}

#[cfg(target_arch = "wasm32")]
#[derive(Deserialize)]
struct ResellerDecodeResponse {
    price_cents: i64,
    tier: String,
    billing_period: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_offer(token: &str) -> Result<ResellerOffer, String> {
    let url = format!("/api/reseller/decode?token={}", encode_query_value(token));
    let value: ResellerDecodeResponse = grpc_json("GET", &url, None).await?;
    Ok(ResellerOffer {
        price_cents: value.price_cents,
        tier: value.tier,
        billing_period: value.billing_period,
    })
}

fn reseller_token_from_query() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        decoded_query_param("r").filter(|value| !value.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_random_price_anchor() -> Option<(String, f64)> {
    let value: Value = grpc_json("GET", "/api/public/prices", None).await.ok()?;
    let arr = value.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let supported_entries: Vec<(String, f64)> = arr
        .iter()
        .filter_map(|entry| {
            let raw_symbol = entry
                .get("symbol")
                .and_then(|v| v.as_str())
                .unwrap_or("BTCUSDT");
            let symbol = normalize_binance_symbol(raw_symbol);
            if !SUPPORTED_LIVE_DEMO_SYMBOLS.contains(&symbol.as_str()) {
                return None;
            }
            let price = entry
                .get("price")
                .and_then(parse_json_number)
                .or_else(|| entry.get("current_price").and_then(parse_json_number))?;
            Some((symbol, price))
        })
        .collect();

    if !supported_entries.is_empty() {
        let idx = ((Math::random() * supported_entries.len() as f64).floor() as usize)
            .min(supported_entries.len() - 1);
        return supported_entries.get(idx).cloned();
    }

    Some(("BTCUSDT".to_string(), 0.0))
}

#[cfg(target_arch = "wasm32")]
fn normalize_binance_symbol(raw: &str) -> String {
    let compact = raw
        .to_ascii_uppercase()
        .replace('/', "")
        .replace('-', "")
        .replace('_', "");

    if compact.ends_with("USDT")
        || compact.ends_with("USDC")
        || compact.ends_with("BTC")
        || compact.ends_with("ETH")
    {
        return compact;
    }

    if compact.ends_with("USD") && compact.len() > 3 {
        return format!("{}USDT", compact.trim_end_matches("USD"));
    }

    "BTCUSDT".to_string()
}

fn rescale_candles(mut candles: Vec<Candle>, anchor_price: f64) -> Vec<Candle> {
    if candles.is_empty() || anchor_price <= 0.0 {
        return candles;
    }
    let current = candles.last().map(|c| c.close).unwrap_or(1.0).max(0.0001);
    let factor = anchor_price / current;
    for c in candles.iter_mut() {
        c.open *= factor;
        c.high *= factor;
        c.low *= factor;
        c.close *= factor;
    }
    candles
}

fn candle_change(candles: &[Candle]) -> f64 {
    if candles.len() < 2 {
        return 0.0;
    }
    let first = candles.first().map(|c| c.close).unwrap_or(0.0);
    let last = candles.last().map(|c| c.close).unwrap_or(first);
    if first.abs() < f64::EPSILON {
        return 0.0;
    }
    (last - first) / first * 100.0
}

fn sample_candles() -> Vec<Candle> {
    vec![
        Candle { time: "0".into(), open: 42100.0, high: 42250.0, low: 42020.0, close: 42180.0, volume: 1200.0 },
        Candle { time: "1".into(), open: 42180.0, high: 42320.0, low: 42110.0, close: 42290.0, volume: 980.0 },
        Candle { time: "2".into(), open: 42290.0, high: 42450.0, low: 42270.0, close: 42380.0, volume: 1100.0 },
        Candle { time: "3".into(), open: 42380.0, high: 42400.0, low: 42230.0, close: 42260.0, volume: 900.0 },
        Candle { time: "4".into(), open: 42260.0, high: 42300.0, low: 42180.0, close: 42210.0, volume: 860.0 },
        Candle { time: "5".into(), open: 42210.0, high: 42370.0, low: 42190.0, close: 42340.0, volume: 1200.0 },
    ]
}

fn default_candle() -> Candle {
    Candle { time: "0".into(), open: 42000.0, high: 42100.0, low: 41950.0, close: 42050.0, volume: 1000.0 }
}

#[cfg(target_arch = "wasm32")]
fn next_candle(prev: Candle) -> Candle {
    let drift = (Math::random() - 0.5) * 120.0;
    let close = (prev.close + drift).max(10.0);
    let high = close + (Math::random() * 80.0);
    let low = close - (Math::random() * 80.0);
    let open = prev.close;
    let volume = 800.0 + Math::random() * 600.0;
    Candle {
        time: (prev.time.parse::<u32>().unwrap_or(0) + 1).to_string(),
        open,
        high,
        low,
        close,
        volume,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn next_candle(prev: Candle) -> Candle {
    let close = (prev.close + 25.0).max(10.0);
    let high = close + 40.0;
    let low = close - 40.0;
    let open = prev.close;
    let volume = prev.volume * 0.98;
    Candle {
        time: (prev.time.parse::<u32>().unwrap_or(0) + 1).to_string(),
        open,
        high,
        low,
        close,
        volume,
    }
}
