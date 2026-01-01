use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use js_sys::Math;

use crate::{
    components::candle_graph::{Candle, CandleGraph},
    i18n::{language_from_path, t},
};

#[component]
pub fn HomePage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let lang_path = language.as_path().to_string();

    let mut nav_open = use_signal(|| false);
    let candles = use_signal(|| sample_candles());

    // Live candle loop (web only).
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![candles];
            move || {
                use gloo_timers::callback::Interval;
                Interval::new(1800, move || {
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
    }

    let features = vec![
        ("fas fa-brain", t(language, "home.feature.ai_title"), t(language, "home.feature.ai_desc")),
        ("fas fa-shield-alt", t(language, "home.feature.security_title"), t(language, "home.feature.security_desc")),
        ("fas fa-bolt", t(language, "home.feature.speed_title"), t(language, "home.feature.speed_desc")),
        ("fas fa-chart-bar", t(language, "home.feature.analytics_title"), t(language, "home.feature.analytics_desc")),
        ("fas fa-exchange-alt", t(language, "home.feature.exchange_title"), t(language, "home.feature.exchange_desc")),
        ("fas fa-cog", t(language, "home.feature.strategy_title"), t(language, "home.feature.strategy_desc")),
    ];

    let plans = vec![
        PricingPlan {
            id: "free",
            tier: t(language, "home.pricing.free.tier"),
            amount: "$0",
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
            amount: "$29",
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
            amount: "$79",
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
            amount: "$149",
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
            amount: "$299",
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
            amount: t(language, "home.pricing.enterprise.amount"),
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

    rsx! {
        div {
            class: "home-page",

            // Navigation
            nav { class: "navbar navbar-expand-lg fixed-top", id: "mainNav",
                div { class: "container",
                    a { class: "navbar-brand", href: format!("/{}", lang_path),
                        i { class: "fas fa-chart-line" }
                        span { style: "margin-left: 0.5rem;", { t(language, "brand.name") } }
                    }
                    button {
                        class: "navbar-toggler",
                        onclick: move |_| {
                            let open = *nav_open.read();
                            nav_open.set(!open);
                        },
                        i { class: "fas fa-bars", style: "color: var(--accent-green);" }
                    }
                    div { class: format!("collapse navbar-collapse {}", if *nav_open.read() { "show" } else { "" }), id: "navbarNav",
                        ul { class: "navbar-nav ml-auto align-items-center",
                            li { class: "nav-item", a { class: "nav-link", href: "#features", { t(language, "home.nav.features") } } }
                            li { class: "nav-item", a { class: "nav-link", href: "#pricing", { t(language, "home.nav.pricing") } } }
                            li { class: "nav-item", a { class: "nav-link", href: "#testimonials", { t(language, "home.nav.testimonials") } } }
                            li { class: "nav-item", a { class: "nav-link", href: format!("/{}/dashboard", lang_path), { t(language, "dashboard.title") } } }
                            li { class: "nav-item ml-3",
                                a { class: "btn btn-primary-custom", href: format!("/{}/dashboard", lang_path), { t(language, "home.cta.start") } }
                            }
                        }
                    }
                }
            }

            // Hero
            section { class: "hero-section gradient-bg",
                div { class: "container",
                    div { class: "row align-items-center",
                        div { class: "col-lg-6 fade-in-up",
                            p { class: "hero-subtitle", { t(language, "home.hero.eyebrow") } }
                            h1 { class: "hero-title", { t(language, "home.hero.title") } }
                            p { class: "hero-description", { t(language, "home.hero.subtitle") } }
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
                            div { class: "glass-card p-4", style: "margin-top: 2rem;",
                                div { class: "text-center mb-3",
                                    i { class: "fas fa-chart-line", style: "font-size: 4rem; color: var(--accent-green);" }
                                }
                                h4 { class: "text-center mb-4", { t(language, "home.hero.widget_title") } }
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
                div { class: "container",
                    div { class: "row",
                        { stat_card("$10M+", t(language, "home.stats.volume")) }
                        { stat_card("5,000+", t(language, "home.stats.traders")) }
                        { stat_card("73%", t(language, "home.stats.winrate")) }
                        { stat_card("500K+", t(language, "home.stats.trades")) }
                    }
                }
            }

            // Features
            section { class: "features-section", id: "features",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.features.title") } }
                    p { class: "section-subtitle", { t(language, "home.features.subtitle") } }
                    div { class: "row",
                        for (icon, title, desc) in features {
                            div { class: "col-lg-4 col-md-6 mb-4",
                                div { class: "glass-card feature-card",
                                    div { class: "feature-icon", i { class: icon } }
                                    h3 { class: "feature-title", "{title}" }
                                    p { class: "feature-description", "{desc}" }
                                }
                            }
                        }
                    }
                }
            }

            // Live candle preview
            section { class: "features-section", id: "live-candles",
                div { class: "container",
                    h2 { class: "section-title", { t(language, "home.live.title") } }
                    p { class: "section-subtitle", { t(language, "home.live.subtitle") } }
                    div { class: "glass-card feature-card", style: "padding: 1.5rem;",
                        CandleGraph {
                            pair: "BTC/USDT".to_string(),
                            timeframe: "1m".to_string(),
                            data: candles.read().clone(),
                            height: 320,
                        }
                        p { class: "mt-3", style: "color: rgba(255,255,255,0.6); font-size: 0.95rem;", { t(language, "home.live.caption") } }
                    }
                }
            }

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
                    div { class: "row justify-content-center mt-5",
                        for plan in plans {
                            { pricing_card(plan, lang_path.clone()) }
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

#[derive(Clone)]
struct PricingPlan {
    id: &'static str,
    tier: &'static str,
    amount: &'static str,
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

fn pricing_card(plan: PricingPlan, lang_path: String) -> Element {
    let bg_class = if plan.featured { "glass-card pricing-card featured" } else { "glass-card pricing-card" };
    let button_class = if plan.primary { "btn btn-primary-custom w-100" } else { "btn btn-outline-custom w-100" };
    let plan_id = plan.id;
    let is_contact = plan.contact;

    rsx! {
        div { class: "col-xl-2 col-lg-4 col-md-6 mb-4",
            div { class: bg_class,
                if plan.featured {
                    div { class: "pricing-badge", "POPULAR" }
                }
                p { class: "pricing-tier", "{plan.tier}" }
                h3 { class: "pricing-amount", "{plan.amount}", span { style: "font-size: 1.5rem;", "/mo" } }
                p { class: "pricing-period", "{plan.period}" }
                if let Some(hint) = plan.yearly_hint {
                    p { class: "pricing-period", style: "color: rgba(255,255,255,0.6); font-size: 0.9rem;", "{hint}" }
                }
                ul { class: "pricing-features",
                    for feat in plan.features {
                        li { i { class: "fas fa-check" } " {feat}" }
                    }
                }
                if is_contact {
                    a { class: "btn btn-outline-custom w-100", href: "mailto:sales@kairos.trading", { plan.cta } }
                } else if plan_id == "free" {
                    a { class: button_class, href: format!("/{}/dashboard", lang_path), { plan.cta } }
                } else {
                    button {
                        class: button_class,
                        onclick: move |_| {
                            #[cfg(target_arch = "wasm32")]
                            {
                                wasm_bindgen_futures::spawn_local(async move {
                                    let _ = start_checkout(plan_id, "monthly").await;
                                });
                            }
                        },
                        { plan.cta }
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
async fn start_checkout(tier: &'static str, billing: &'static str) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = serde_json::json!({ "tier": tier, "billing_period": billing });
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
