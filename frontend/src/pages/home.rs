use dioxus::prelude::*;

#[component]
pub fn HomePage() -> Element {
    rsx! {
        div { class: "homepage hero_area",
            
            // Hero Section
            section { class: "hero-section slider_section",
                div { class: "container",
                    div { class: "row",
                        div { class: "col-md-6 col-lg-6 detail-box hero-content motion-left",
                            h1 { "Kairos Trading Platform" }
                            h2 { "Fortune’s Right Moment" }
                            p {
                                "Advanced cryptocurrency trading bot with real-time market analysis, technical indicators, and automated trading strategies. Trade with confidence on our enterprise-grade platform."
                            }
                            div { class: "hero-buttons btn-box",
                                a { href: "/dashboard", class: "btn-1 btn btn-primary", "Start Trading" }
                                a { href: "/analytics", class: "btn-2 btn btn-outline", "View Analytics" }
                            }
                        }
                        div { class: "col-md-6 col-lg-6 hero-graphic motion-right img-box",
                            img {
                                src: "/images/KairosLogoV2(nobg).svg",
                                alt: "Kairos Trading Bot Logo",
                                class: "hero-logo"
                            }
                        }
                    }
                }
            }

            // Stats Section (Horizontal)
            section { class: "stats-row slide-in service_section",
                for (num, label) in [
                    ("50+", "Trading Pairs"),
                    ("24/7", "Monitoring"),
                    ("99.9%", "Uptime"),
                    ("5+", "Exchanges"),
                ] {
                    div { class: "stat-pill box",
                        span { class: "stat-number", "{num}" }
                        span { class: "stat-label", "{label}" }
                    }
                }
            }

            // Features Section (Horizontal Scroll + Animated Cards)
            section { class: "features-modern service_section",
                h2 { class: "section-title", "Key Features" }
                div { class: "feature-row price_container",
                    for (img, title, desc, scale) in [
                        ("/images/crypto.png", "Multi-Asset Trading", "Trade multiple pairs simultaneously with advanced portfolio management.", "1.0"),
                        ("/images/crypto.png", "Technical Analysis", "Powerful indicators like EMA, MACD, RSI, and Ichimoku Cloud.", "0.95"),
                        ("/images/crypto.png", "Risk Management", "Protect your portfolio with automated stop-loss and profit targets.", "1.05"),
                        ("/images/crypto.png", "Analytics", "Live dashboards and detailed visualizations for your trading data.", "1.0"),
                        ("/images/crypto.png", "Multi-Exchange", "Connect seamlessly to Binance, Coinbase, and Kraken.", "0.9"),
                        ("/images/crypto.png", "Automation", "Deploy and backtest your own trading algorithms.", "1.1"),
                    ] {
                        div { class: "feature-card tilt-card box",
                            style: "transform: scale({scale});",
                            img { src: "{img}", alt: "{title}", class: "feature-icon" }
                            h3 { "{title}" }
                            p { "{desc}" }
                        }
                    }
                }
            }

            // Tiers Section (Wrapped Boxes)
            section { class: "tiers fade-slide-up price_section",
                h2 { class: "section-title", "Choose Your Plan" }
                div { class: "tier-container price_container",
                    for (tier, price, features, color) in [
                        ("Starter", "$0/mo", "Basic analytics, manual strategies, 1 exchange", "#3ee28a"),
                        ("Pro", "$29/mo", "Automation tools, 3 exchanges, advanced analytics", "#56e0f7"),
                        ("Enterprise", "$99/mo", "Unlimited exchanges, AI strategies, priority support", "#e08aff"),
                        ("Elite", "$199/mo", "Custom AI bots, dedicated account manager, API priority", "#ffaa44"),
                        ("Lifetime", "$499", "One-time access to all features, forever", "#ff5555"),
                    ] {
                        div { class: "tier-card motion-card box",
                            style: "border-top: 4px solid {color};",
                            h3 { "{tier}" }
                            p { class: "tier-price", "{price}" }
                            p { class: "tier-features", "{features}" }
                            a { href: "/signup", class: "btn btn-primary", "Get Started" }
                        }
                    }
                }
            }

            // About Section
            section { class: "about fade-slide-up about_section",
                div { class: "container",
                    div { class: "row",
                        div { class: "col-md-12 about-card detail-box",
                            h2 { "About Kairos" }
                            p {
                                "Kairos combines algorithmic trading and comprehensive risk management with enterprise-grade security. Our real-time engine allows traders to act decisively in volatile markets."
                            }
                            a { href: "/blog", class: "btn btn-outline", "Learn More" }
                        }
                    }
                }
            }
        }
    }
}
