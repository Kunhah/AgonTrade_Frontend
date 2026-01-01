use dioxus::prelude::*;

#[component]
pub fn LandingPage() -> Element {
    rsx! {
        Navbar {}
        HeroSection {}
        StatsSection {}
        FeaturesSection {}
        SuccessSection {}
        PricingSection {}
        TestimonialsSection {}
        CtaSection {}
        Footer {}
    }
}


#[component]
fn Navbar() -> Element {
    rsx! {
        nav { class: "navbar navbar-expand-lg fixed-top", id: "mainNav",
            div { class: "container",
                a { class: "navbar-brand", href: "/",
                    i { class: "fas fa-chart-line" }
                    " Kairos"
                }

                button {
                    class: "navbar-toggler",
                    r#type: "button",
                    "data-toggle": "collapse",
                    "data-target": "#navbarNav",
                    i { class: "fas fa-bars", style: "color: var(--accent-green);" }
                }

                div { class: "collapse navbar-collapse", id: "navbarNav",
                    ul { class: "navbar-nav ml-auto align-items-center",
                        li { class: "nav-item", a { class: "nav-link", href: "#features", "Features" } }
                        li { class: "nav-item", a { class: "nav-link", href: "#pricing", "Pricing" } }
                        li { class: "nav-item", a { class: "nav-link", href: "#testimonials", "Testimonials" } }
                        li { class: "nav-item", a { class: "nav-link", href: "/dashboard", "Dashboard" } }
                        li { class: "nav-item ml-3",
                            a { href: "/dashboard", class: "btn btn-primary-custom", "Get Started" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn HeroSection() -> Element {
    rsx! {
        section { class: "hero-section gradient-bg",
            div { class: "container",
                div { class: "row align-items-center",

                    div { class: "col-lg-6 fade-in-up",
                        p { class: "hero-subtitle", "Fortune's Right Moment" }
                        h1 { class: "hero-title", "Professional Crypto Trading, Automated" }
                        p { class: "hero-description",
                            "Advanced cryptocurrency trading bot with real-time market analysis, \
                             technical indicators, and automated strategies."
                        }

                        div { class: "d-flex flex-wrap gap-3 mb-4",
                            a { href: "/dashboard", class: "btn btn-primary-custom mr-3 mb-2", "Start Trading Now" }
                            a { href: "#features", class: "btn btn-outline-custom mb-2", "Learn More" }
                        }

                        TrustBadges {}
                    }

                    div { class: "col-lg-6",
                        MarketCard {}
                    }
                }
            }
        }
    }
}

#[component]
fn TrustBadges() -> Element {
    rsx! {
        div { class: "trust-badges",
            p {
                style: "color: rgba(255,255,255,0.5); font-size: 0.9rem;",
                "TRUSTED BY TRADERS WORLDWIDE"
            }
            div { class: "d-flex align-items-center flex-wrap",
                for icon in ["shield-alt", "lock", "chart-line", "robot"] {
                    div { class: "trust-badge mr-4",
                        i { class: "fas fa-{icon}", style: "font-size: 2rem;" }
                    }
                }
            }
        }
    }
}

fn open_checkout(plan: &'static str, billing: &'static str) {
    log::info!("Opening checkout: {plan} / {billing}");
    // call JS, redirect, or invoke backend
}

#[component]
fn PricingCard(
    tier: &'static str,
    price: &'static str,
    features: Vec<&'static str>,
    primary: bool,
    onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    let btn_class = if primary {
        "btn btn-primary-custom w-100"
    } else {
        "btn btn-outline-custom w-100"
    };

    rsx! {
        div { class: "glass-card pricing-card",
            p { class: "pricing-tier", "{tier}" }
            h3 { class: "pricing-amount", "{price}" }

            ul { class: "pricing-features",
                for f in features {
                    li {
                        i { class: "fas fa-check" }
                        " {f}"
                    }
                }
            }

            button {
                class: btn_class,
                onclick: move |e| {
                    if let Some(handler) = &onclick {
                        handler.call(e);
                    }
                },
                "Get Started"
            }
        }
    }
}

#[component]
fn PricingSection() -> Element {
    rsx! {
        section { class: "pricing-section", id: "pricing",
            div { class: "container",
                h2 { class: "section-title", "Simple, Transparent Pricing" }

                div { class: "row justify-content-center mt-5",
                    PricingCard {
                        tier: "BASIC",
                        price: "$29/mo",
                        features: vec![
                            "3 Trading Bots",
                            "10 Simulations",
                            "10 Backtests/Day",
                            "Email Support"
                        ],
                        primary: false,
                        onclick: Some(EventHandler::new(|_| {
                            open_checkout("basic", "monthly");
                        }))
                    }

                    PricingCard {
                        tier: "PRO",
                        price: "$79/mo",
                        features: vec![
                            "10 Trading Bots",
                            "50 Simulations",
                            "50 Backtests/Day",
                            "Priority Support"
                        ],
                        primary: true,
                        onclick: Some(EventHandler::new(|_| {
                            open_checkout("pro", "monthly");
                        }))
                    }
                }
            }
        }
    }
}

#[component]
fn Footer() -> Element {
    rsx! {
        footer { class: "footer",
            div { class: "container",
                p {
                    style: "color: rgba(255,255,255,0.5); text-align: center;",
                    "© 2024 Kairos Trading Platform. All rights reserved."
                }
            }
        }
    }
}
