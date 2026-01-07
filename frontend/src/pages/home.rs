use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use js_sys::Math;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Request, RequestInit, RequestMode, Response};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::{
    components::candle_graph::{Candle, CandleGraph},
    i18n::{t, Language},
    seo::{apply_seo, home_seo},
};

#[component]
pub fn HomePage(lang: Language) -> Element {
    let language = lang;
    let lang_path = language.as_path().to_string();

    let seo_content = home_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let candles = use_signal(|| sample_candles());
    let live_pair = use_signal(|| "BTC/USDT".to_string());

    // Live candle loop: wasm uses browser timers; desktop uses a worker thread + channel.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![candles];
            move || {
                use gloo_timers::callback::Interval;
                Interval::new(900, move || {
                    let mut data = candles.read().clone();
                    let next = next_candle(data.last().cloned().unwrap_or_else(default_candle));
                    data.push(next);
                    if data.len() > 32 {
                        data.remove(0);
                    }
                    candles.set(data);
                })
                .forget();
            }
        });

        // Fetch a real market price as the anchor for the hero chart
        use_effect({
            to_owned![candles, live_pair];
            move || {
                spawn_local(async move {
                    if let Some((pair, price)) = fetch_random_price_anchor().await {
                        live_pair.set(pair.clone());
                        candles.set(rescale_candles(sample_candles(), price));
                    }
                });
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use_future(move || {
            to_owned![candles];
            async move {
                use async_std::channel;
                use std::thread;
                use std::time::Duration;

                let (tx, rx) = channel::unbounded::<Vec<Candle>>();
                thread::spawn(move || {
                    let mut data = sample_candles();
                    loop {
                        let next = next_candle(data.last().cloned().unwrap_or_else(default_candle));
                        data.push(next);
                        if data.len() > 32 {
                            data.remove(0);
                        }
                        if tx.send_blocking(data.clone()).is_err() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(900));
                    }
                });

                while let Ok(updated) = rx.recv().await {
                    candles.set(updated);
                }
            }
        });
    }

    let change_pct = candle_change(&candles.read());
    let change_label = format!("{:+.2}% today", change_pct);

    let features = vec![
        ("fas fa-brain", t(language, "home.feature.ai_title"), t(language, "home.feature.ai_desc")),
        ("fas fa-shield-alt", t(language, "home.feature.security_title"), t(language, "home.feature.security_desc")),
        ("fas fa-bolt", t(language, "home.feature.speed_title"), t(language, "home.feature.speed_desc")),
        ("fas fa-chart-bar", t(language, "home.feature.analytics_title"), t(language, "home.feature.analytics_desc")),
        ("fas fa-exchange-alt", t(language, "home.feature.exchange_title"), t(language, "home.feature.exchange_desc")),
        ("fas fa-cog", t(language, "home.feature.strategy_title"), t(language, "home.feature.strategy_desc")),
    ];

    let mut billing_period = use_signal(|| BillingPeriod::Monthly);
    let mut selected_payment = use_signal(|| "card".to_string());
    let selected_plan = use_signal(|| None::<SelectedPlan>);
    let coupon_code = use_signal(String::new);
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
    ];

    let plans = vec![
        PricingPlan {
            id: "free",
            tier: t(language, "home.pricing.free.tier"),
            monthly_amount: "$0",
            monthly_value: Some(0.0),
            annual_amount: "$0",
            period: t(language, "home.pricing.free.period"),
            yearly_hint: None,
            features: vec![
                t(language, "home.pricing.features.bot1"),
                t(language, "home.pricing.features.sim2"),
                t(language, "home.pricing.features.backtest2"),
                t(language, "home.pricing.features.community"),
            ],
            cta: t(language, "home.cta.start"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "basic",
            tier: t(language, "home.pricing.basic.tier"),
            monthly_amount: "$29",
            monthly_value: Some(29.0),
            annual_amount: "$295.80",
            period: t(language, "home.pricing.basic.period"),
            yearly_hint: Some(t(language, "home.pricing.basic.yearly")),
            features: vec![
                t(language, "home.pricing.features.bot3"),
                t(language, "home.pricing.features.sim10"),
                t(language, "home.pricing.features.backtest10"),
                t(language, "home.pricing.features.email"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "pro",
            tier: t(language, "home.pricing.pro.tier"),
            monthly_amount: "$79",
            monthly_value: Some(79.0),
            annual_amount: "$805.80",
            period: t(language, "home.pricing.pro.period"),
            yearly_hint: Some(t(language, "home.pricing.pro.yearly")),
            features: vec![
                t(language, "home.pricing.features.bot10"),
                t(language, "home.pricing.features.sim50"),
                t(language, "home.pricing.features.backtest50"),
                t(language, "home.pricing.features.priority"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: true,
            featured: true,
            contact: false,
        },
        PricingPlan {
            id: "advanced",
            tier: t(language, "home.pricing.advanced.tier"),
            monthly_amount: "$149",
            monthly_value: Some(149.0),
            annual_amount: "$1,519.80",
            period: t(language, "home.pricing.advanced.period"),
            yearly_hint: Some(t(language, "home.pricing.advanced.yearly")),
            features: vec![
                t(language, "home.pricing.features.bot25"),
                t(language, "home.pricing.features.sim200"),
                t(language, "home.pricing.features.backtest200"),
                t(language, "home.pricing.features.support247"),
            ],
            cta: t(language, "home.pricing.cta.get_started"),
            primary: false,
            featured: false,
            contact: false,
        },
        PricingPlan {
            id: "vip",
            tier: t(language, "home.pricing.vip.tier"),
            monthly_amount: "$299",
            monthly_value: Some(299.0),
            annual_amount: "$3,052.20",
            period: t(language, "home.pricing.vip.period"),
            yearly_hint: Some(t(language, "home.pricing.vip.yearly")),
            features: vec![
                t(language, "home.pricing.features.bot50"),
                t(language, "home.pricing.features.sim1000"),
                t(language, "home.pricing.features.backtest1000"),
                t(language, "home.pricing.features.manager"),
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
                t(language, "home.pricing.features.unlimited"),
                t(language, "home.pricing.features.branding"),
                t(language, "home.pricing.features.api"),
                t(language, "home.pricing.features.custom"),
            ],
            cta: t(language, "home.pricing.cta.contact"),
            primary: false,
            featured: false,
            contact: true,
        },
    ];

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
                BillingPeriod::Annual => plan.yearly_hint.unwrap_or(plan.period),
                BillingPeriod::Monthly => plan.period,
            };
            (
                selection.clone(),
                amount,
                suffix,
                detail_text,
            )
        })
    });

    rsx! {
        div {
            class: "home-page",

            // Hero
            section { class: "hero-section gradient-bg",
                div { class: "container",
                    div { class: "row align-items-center",
                        div { class: "col-lg-6 fade-in-up",
                            p { class: "hero-subtitle", { t(language, "home.hero.eyebrow") } }
                            h1 { class: "hero-title",
                                "Trade on the right moment."
                            }
                            p { class: "hero-description",
                                { t(language, "home.hero.subtitle") }
                                " Build, test, and launch automated strategies with real-time guidance from Kairos."
                            }
                            div { class: "d-flex flex-wrap gap-3 mb-4",
                                a { class: "btn btn-primary-custom mr-3 mb-2", href: format!("/{}/dashboard", lang_path), { t(language, "home.cta.start") } }
                                a { class: "btn btn-outline-custom mb-2", href: "#features", { t(language, "home.cta.learn") } }
                            }
                            div { class: "trust-badges",
                                p { style: "color: rgba(255,255,255,0.5); font-size: 0.9rem; margin-bottom: 1rem;", { t(language, "home.trust.title") } }
                                div { class: "d-flex align-items-center flex-wrap",
                                    for icon in ["fas fa-shield-alt", "fas fa-lock", "fas fa-chart-line", "fas fa-robot"] {
                                        div { class: "trust-badge mr-4",
                                            i { class: icon, style: "font-size: 2rem;" }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "col-lg-6",
                            div { class: "glass-card p-4", style: "margin-top: 2rem; border-radius: 18px;",
                                div { class: "d-flex justify-content-between align-items-center mb-3",
                                    div {
                                        p { style: "margin: 0; color: rgba(255,255,255,0.6); font-size: 0.9rem;", "Live signal" }
                                        h4 { style: "margin: 0; color: var(--text-light);", { t(language, "home.hero.widget_title") } }
                                    }
                                    span { style: "color: var(--accent-green); font-weight: 700; background: rgba(0, 182, 133, 0.08); border: 1px solid rgba(0,182,133,0.25); padding: 0.35rem 0.75rem; border-radius: 10px;",
                                        i { class: "fas fa-bolt" }
                                        " ",
                                        {change_label.clone()}
                                    }
                                }
                                div { class: "mb-3",
                                    CandleGraph {
                                        pair: live_pair.read().clone(),
                                        timeframe: "1m".to_string(),
                                        data: candles.read().clone(),
                                        height: 260,
                                    }
                                }
                                div { class: "row text-center",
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

            // Stats
            section { class: "stats-section",
                div { class: "container", style: "padding-top: 2.5rem; padding-bottom: 2rem;",
                    div { class: "row", style: "row-gap: 1rem;",
                        { stat_card("$10M+", t(language, "home.stats.volume")) }
                        { stat_card("5,000+", t(language, "home.stats.traders")) }
                        { stat_card("73%", t(language, "home.stats.winrate")) }
                        { stat_card("500K+", t(language, "home.stats.trades")) }
                    }
                }
            }

            // Features
            section { class: "features-section", id: "features",
                div { class: "container", style: "padding-top: 1.5rem;",
                    h2 { class: "section-title", { t(language, "home.features.title") } }
                    p { class: "section-subtitle", style: "margin-bottom: 2rem;", { t(language, "home.features.subtitle") } }
                    div { class: "row", style: "row-gap: 1.25rem;",
                        for (icon, title, desc) in features {
                            div { class: "col-lg-4 col-md-6",
                                div { class: "glass-card feature-card", style: "height: 100%; display: flex; flex-direction: column; padding: 1.5rem;",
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
            section { class: "success-section", id: "testimonials",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.success.title") } }
                    p { class: "section-subtitle", { t(language, "home.success.subtitle") } }
                    div { class: "row mt-5",
                        { success_card("+247%", t(language, "home.success.roi"), "\"Started with $5,000, now managing over $17,000 in profitable trades.\"", "- Sarah M.") }
                        { success_card("82%", t(language, "home.success.winrate"), "\"Consistently profitable with Kairos. The best trading bot I've used.\"", "- Michael R.") }
                        { success_card("3.5x", t(language, "home.success.scale"), "\"Scaled my strategies effortlessly across exchanges.\"", "- Priya K.") }
                        { success_card("$50K", t(language, "home.success.volume"), "\"Scaled from beginner to pro trader in just 3 months with Kairos.\"", "- David L.") }
                    }
                }
            }

            // Pricing
            section { class: "pricing-section", id: "pricing",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.pricing.title") } }
                    p { class: "section-subtitle", { t(language, "home.pricing.subtitle") } }
                    div {
                        class: "d-flex flex-wrap align-items-start justify-content-between",
                        style: "gap: 1rem; margin-top: 1.5rem;",
                        div {
                            class: "glass-card",
                            style: "padding: 1rem 1.25rem; min-width: 260px; flex: 1;",
                            p { class: "mb-2 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Billing cycle" }
                            div { class: "d-flex", style: "gap: 0.5rem;",
                                button {
                                    class: format!("btn {}", if matches!(current_billing, BillingPeriod::Monthly) { "btn-primary-custom" } else { "btn-outline-custom" }),
                                    style: "flex: 1; padding: 0.65rem 0.75rem; border-radius: 12px;",
                                    onclick: move |_| billing_period.set(BillingPeriod::Monthly),
                                    "Monthly"
                                }
                                button {
                                    class: format!("btn {}", if matches!(current_billing, BillingPeriod::Annual) { "btn-primary-custom" } else { "btn-outline-custom" }),
                                    style: "flex: 1; padding: 0.65rem 0.75rem; border-radius: 12px;",
                                    onclick: move |_| billing_period.set(BillingPeriod::Annual),
                                    "Annual"
                                }
                            }
                            p { class: "mt-2", style: "color: rgba(255,255,255,0.65); font-size: 0.9rem;", "Annual subscriptions bill recurringly and include 15% savings." }
                        }
                    }
                    div { class: "mt-5",
                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 1.25rem;",
                        for plan in plans.iter().cloned() {
                            { pricing_card(plan, lang_path.clone(), current_billing, selected_plan) }
                        }
                    }
                    if let Some((selection, selected_amount, selected_suffix, detail_text)) = selected_summary {
                        div {
                            class: "glass-card mt-4",
                            style: "padding: 1.25rem; border-radius: 16px;",
                            p { class: "mb-1 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Selected plan" }
                            div { class: "d-flex flex-wrap align-items-baseline justify-content-between",
                                h4 { class: "mb-1", style: "color: var(--text-light);", "{selection.tier}" }
                                h4 { class: "mb-1", style: "color: var(--text-light);",
                                    "{selected_amount}"
                                    span { style: "font-size: 1rem; color: rgba(255,255,255,0.7); margin-left: 0.25rem;", "{selected_suffix}" }
                                }
                            }
                            p { class: "mb-3", style: "color: rgba(255,255,255,0.7);", "{detail_text}" }
                            p { class: "mb-2 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Coupon code" }
                            div { class: "d-flex", style: "gap: 0.5rem; align-items: center;",
                                input {
                                    class: "form-control",
                                    r#type: "text",
                                    placeholder: "KAIROS10",
                                    value: "{coupon_code.read()}",
                                    oninput: move |evt| coupon_code.set(evt.value()),
                                    style: "max-width: 260px;",
                                }
                                span { style: "color: rgba(255,255,255,0.6); font-size: 0.9rem;", "Optional" }
                            }
                            p { class: "mb-2 text-uppercase", style: "letter-spacing: 1px; font-size: 0.85rem; color: rgba(255,255,255,0.7);", "Payment method" }
                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.65rem;",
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
                            p { class: "mt-2", style: "color: rgba(255,255,255,0.65); font-size: 0.9rem;", "Cards, Link, wallets, and crypto are supported after you pick a plan." }
                            button {
                                class: "btn btn-primary-custom mt-3",
                                style: "width: 100%; padding: 0.75rem; border-radius: 12px;",
                                onclick: move |_| {
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let billing_value = match current_billing {
                                            BillingPeriod::Annual => "annual",
                                            BillingPeriod::Monthly => "monthly",
                                        };
                                        let payment_pref = current_payment.clone();
                                        let plan_id = selection.id.clone();
                                        let coupon_value = coupon_code.read().trim().to_string();
                                        let coupon = if coupon_value.is_empty() {
                                            None
                                        } else {
                                            Some(coupon_value)
                                        };
                                        wasm_bindgen_futures::spawn_local(async move {
                                            let result = if payment_pref == "crypto" {
                                                start_crypto_checkout(&plan_id, billing_value, coupon).await
                                            } else {
                                                start_checkout(&plan_id, billing_value, &payment_pref, coupon).await
                                            };
                                            if let Err(err) = result {
                                                web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&err));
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
            section { class: "testimonials-section", id: "testimonials",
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
            section { class: "cta-section",
                div { class: "container",
                    div { class: "glass-card cta-card",
                        h2 { class: "section-title", style: "margin-bottom: 1.5rem;", { t(language, "home.cta.title") } }
                        p { class: "section-subtitle", style: "margin-bottom: 2.5rem;", { t(language, "home.cta.subtitle") } }
                        div { class: "d-flex justify-content-center flex-wrap",
                            a { class: "btn btn-primary-custom btn-lg mr-3 mb-2", href: format!("/{}/dashboard", lang_path), { t(language, "home.cta.trial") } }
                            a { class: "btn btn-outline-custom btn-lg mb-2", href: "#pricing", { t(language, "home.cta.view_pricing") } }
                        }
                        p { class: "mt-4", style: "color: rgba(255,255,255,0.5); font-size: 0.9rem;", { t(language, "home.cta.note") } }
                    }
                }
            }

            // Footer
            footer { class: "footer",
                div { class: "container",
                    div { class: "row",
                        div { class: "col-lg-4 mb-4",
                            h4 { class: "mb-3", style: "color: var(--accent-green); font-weight: 700;",
                                i { class: "fas fa-chart-line" }
                                span { style: "margin-left: 0.5rem;", { t(language, "brand.name") } }
                            }
                            p { style: "color: rgba(255,255,255,0.6); line-height: 1.7;",
                                { t(language, "home.footer.description") }
                            }
                            div { class: "social-links mt-4",
                                a { href: "#", i { class: "fab fa-twitter" } }
                                a { href: "#", i { class: "fab fa-discord" } }
                                a { href: "#", i { class: "fab fa-telegram" } }
                                a { href: "#", i { class: "fab fa-github" } }
                            }
                        }
                        { footer_col(t(language, "home.footer.product"), vec![
                            ("#features", t(language, "home.nav.features")),
                            ("#pricing", t(language, "home.nav.pricing")),
                            (&format!("/{}/dashboard", lang_path), t(language, "dashboard.title")),
                            ("#", t(language, "home.footer.api_docs")),
                        ]) }
                        { footer_col(t(language, "home.footer.company"), vec![
                            ("#", t(language, "home.footer.about")),
                            ("#", t(language, "home.footer.blog")),
                            ("#", t(language, "home.footer.careers")),
                            ("#", t(language, "home.footer.contact")),
                        ]) }
                        { footer_col(t(language, "home.footer.resources"), vec![
                            ("#", t(language, "home.footer.help")),
                            ("#", t(language, "home.footer.community")),
                            ("#", t(language, "home.footer.guide")),
                            ("#", t(language, "home.footer.security")),
                        ]) }
                        { footer_col(t(language, "home.footer.legal"), vec![
                            ("#", t(language, "home.footer.privacy")),
                            ("#", t(language, "home.footer.terms")),
                            ("#", t(language, "home.footer.cookie")),
                            ("#", t(language, "home.footer.compliance")),
                        ]) }
                    }
                    hr { style: "border-color: rgba(255,255,255,0.1); margin: 3rem 0 2rem;" }
                    div { class: "row",
                        div { class: "col-md-6 text-center text-md-left",
                            p { style: "color: rgba(255,255,255,0.5); margin: 0;", "© 2024 Kairos Trading Platform. All rights reserved." }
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
            div { class: "stat-card",
                div { class: "stat-number", "{number}" }
                div { class: "stat-label", "{label}" }
            }
        }
    }
}

fn success_card(percentage: &'static str, label: &'static str, quote: &'static str, author: &'static str) -> Element {
    rsx! {
        div { class: "col-md-4 mb-4",
            div { class: "glass-card p-4 text-center",
                div { class: "success-percentage", "{percentage}" }
                div { class: "success-label", "{label}" }
                p { class: "mt-3", style: "color: rgba(255,255,255,0.6);", "{quote}" }
                p { class: "mb-0", style: "font-weight: 600;", "{author}" }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BillingPeriod {
    Monthly,
    Annual,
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

const ANNUAL_DISCOUNT: f64 = 0.15;

fn display_amount(plan: &PricingPlan, billing_period: BillingPeriod) -> (String, &'static str) {
    match billing_period {
        BillingPeriod::Monthly => (plan.monthly_amount.to_string(), "/mo"),
        BillingPeriod::Annual => {
            if let Some(base) = plan.monthly_value {
                let annual_total = base * 12.0 * (1.0 - ANNUAL_DISCOUNT);
                (format!("${:.2}", annual_total), "/yr")
            } else {
                (plan.annual_amount.to_string(), "/yr")
            }
        }
    }
}

fn pricing_card(plan: PricingPlan, lang_path: String, billing_period: BillingPeriod, mut selected_plan: Signal<Option<SelectedPlan>>) -> Element {
    let bg_class = if plan.featured { "glass-card pricing-card featured" } else { "glass-card pricing-card" };
    let button_class = if plan.primary { "btn btn-primary-custom w-100" } else { "btn btn-outline-custom w-100" };
    let plan_id = plan.id;
    let is_contact = plan.contact;
    let (display_amount, display_suffix) = display_amount(&plan, billing_period);
    let detail_text = match billing_period {
        BillingPeriod::Annual => plan.yearly_hint.unwrap_or(plan.period),
        BillingPeriod::Monthly => plan.period,
    };
    let is_selected = selected_plan
        .read()
        .as_ref()
        .map(|p| p.id == plan_id)
        .unwrap_or(false);

    rsx! {
        div { style: "width: 100%;",
            div { class: bg_class, style: format!("height: 100%; display: flex; flex-direction: column;{}", if is_selected { " box-shadow: 0 0 0 2px rgba(0,182,133,0.35);" } else { "" }),
                if plan.featured {
                    div { class: "pricing-badge", "POPULAR" }
                }
                p { class: "pricing-tier", "{plan.tier}" }
                h3 { class: "pricing-amount", "{display_amount}", span { style: "font-size: 1.5rem;", "{display_suffix}" } }
                p { class: "pricing-period", "{detail_text}" }
                ul { class: "pricing-features",
                    for feat in plan.features {
                        li { i { class: "fas fa-check" } " {feat}" }
                    }
                }
                div { style: "margin-top: auto;",
                    if is_contact {
                        a { class: "btn btn-outline-custom w-100", href: "mailto:sales@kairos.trading", { plan.cta } }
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
            div { class: "glass-card testimonial-card",
                div { class: "testimonial-rating",
                    for _ in 0..5 {
                        i { class: "fas fa-star" }
                    }
                }
                p { class: "testimonial-text", "{item.text}" }
                div { class: "testimonial-author",
                    div { class: "author-avatar", "{item.initials}" }
                    div { class: "author-info",
                        h5 { "{item.name}" }
                        p { "{item.role}" }
                    }
                }
            }
        }
    }
}

fn footer_col(title: &'static str, links: Vec<(&str, &'static str)>) -> Element {
    rsx! {
        div { class: "col-lg-2 col-md-6 mb-4",
            h5 { class: "mb-3", style: "font-weight: 600;", "{title}" }
            ul { class: "footer-links",
                for (href, label) in links {
                    li { a { href: href, "{label}" } }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn start_checkout(
    tier: &str,
    billing: &str,
    payment_method: &str,
    coupon_code: Option<String>,
) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = if let Some(code) = coupon_code {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
            "coupon_code": code,
        })
    } else {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": payment_method,
        })
    };
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/payment/create-checkout", &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: serde_json::Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    if let Some(url) = value.get("url").and_then(|v: &serde_json::Value| v.as_str()) {
        if let Some(win) = web_sys::window() {
            win.location().set_href(url).ok();
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn start_crypto_checkout(
    tier: &str,
    billing: &str,
    coupon_code: Option<String>,
) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = if let Some(code) = coupon_code {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": "crypto",
            "coupon_code": code,
        })
    } else {
        serde_json::json!({
            "tier": tier,
            "billing_period": billing,
            "payment_method": "crypto",
        })
    };
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/payment/create-crypto", &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: serde_json::Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    if let Some(url) = value.get("url").and_then(|v: &serde_json::Value| v.as_str()) {
        if let Some(win) = web_sys::window() {
            win.location().set_href(url).ok();
        }
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_random_price_anchor() -> Option<(String, f64)> {
    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/public/prices", &opts).ok()?;
    let window = web_sys::window()?;
    let resp_value = JsFuture::from(window.fetch_with_request(&request)).await.ok()?;
    let resp: Response = resp_value.dyn_into().ok()?;
    if !resp.ok() {
        return None;
    }

    let json: JsValue = JsFuture::from(resp.json().ok()?).await.ok()?;
    let value: Value = json.into_serde().ok()?;
    let arr = value.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let idx = ((Math::random() * arr.len() as f64).floor() as usize).min(arr.len() - 1);
    let entry = &arr[idx];
    let price = entry
        .get("price")
        .and_then(|v| v.as_f64())
        .or_else(|| entry.get("current_price").and_then(|v| v.as_f64()))?;
    let symbol = entry
        .get("symbol")
        .and_then(|v| v.as_str())
        .unwrap_or("LIVE")
        .to_string();
    Some((symbol, price))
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
