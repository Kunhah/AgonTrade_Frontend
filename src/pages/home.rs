use dioxus::prelude::*;

#[component]
pub fn HomePage() -> Element {
    rsx! {
        div { class: "container",
            // Hero Section
            section { class: "hero",
                img {
                    src: "/images/KairosLogoV2(nobg).svg",
                    alt: "Kairos Trading Bot Logo",
                    class: "crypto-logo",
                    style: "width: 120px; height: 120px; margin-bottom: 2rem;"
                }
                h1 { "Kairos Trading Platform" }
                h2 { "Fortune's Right Moment" }
                p { 
                    "Advanced cryptocurrency trading bot with real-time market analysis, technical indicators, and automated trading strategies. Trade with confidence using our enterprise-grade platform."
                }
                div { 
                    style: "display: flex; gap: 1rem; justify-content: center; flex-wrap: wrap;",
                    a { 
                        href: "/dashboard",
                        class: "btn-primary",
                        style: "font-size: 1.1rem; padding: 16px 32px;",
                        "Start Trading"
                    }
                    a { 
                        href: "/analytics",
                        class: "btn-primary",
                        style: "background-color: transparent; border: 2px solid var(--accent-green); font-size: 1.1rem; padding: 14px 30px;",
                        "View Analytics"
                    }
                }
            }
            
            // Stats Section
            section { class: "stats-grid",
                div { class: "stat-card",
                    span { class: "stat-number", "50+" }
                    span { class: "stat-label", "Trading Pairs Supported" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "24/7" }
                    span { class: "stat-label", "Real-time Monitoring" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "99.9%" }
                    span { class: "stat-label", "Uptime Guarantee" }
                }
                div { class: "stat-card",
                    span { class: "stat-number", "5+" }
                    span { class: "stat-label", "Exchange Integrations" }
                }
            }
            
            // Features Section
            section { class: "features",
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Multi-Asset Trading",
                        class: "crypto-logo"
                    }
                    h3 { "Multi-Asset Trading" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Trade multiple cryptocurrency pairs simultaneously with advanced portfolio management and risk distribution across different assets."
                    }
                }
                
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Technical Analysis",
                        class: "crypto-logo"
                    }
                    h3 { "Advanced Technical Analysis" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Leverage powerful technical indicators including EMA, Bollinger Bands, MACD, RSI, VWAP, and Ichimoku Cloud for informed trading decisions."
                    }
                }
                
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Risk Management",
                        class: "crypto-logo"
                    }
                    h3 { "Comprehensive Risk Management" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Protect your investments with sophisticated stop-loss strategies, take-profit automation, and Monte Carlo simulation for risk assessment."
                    }
                }
                
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Real-time Analytics",
                        class: "crypto-logo"
                    }
                    h3 { "Real-time Analytics" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Monitor your trading performance with live dashboards, detailed analytics, and comprehensive reporting for data-driven decisions."
                    }
                }
                
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Multi-Exchange Support",
                        class: "crypto-logo"
                    }
                    h3 { "Multi-Exchange Support" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Connect to major cryptocurrency exchanges including Binance, Coinbase Pro, and Kraken for maximum market access and liquidity."
                    }
                }
                
                div { class: "feature-card card",
                    img {
                        src: "/images/crypto.png",
                        alt: "Automated Strategies",
                        class: "crypto-logo"
                    }
                    h3 { "Automated Trading Strategies" }
                    p { 
                        style: "color: var(--text-muted);",
                        "Deploy sophisticated trading algorithms with customizable parameters, backtesting capabilities, and performance optimization."
                    }
                }
            }
            
            // About Section
            section { 
                style: "text-align: center; padding: 60px 0;",
                div { class: "card",
                    h2 { 
                        style: "color: var(--accent-green); margin-bottom: 2rem; font-size: 2.5rem;",
                        "About Kairos"
                    }
                    p { 
                        style: "font-size: 1.2rem; line-height: 1.8; color: var(--text-muted); max-width: 800px; margin: 0 auto;",
                        "Kairos is a sophisticated cryptocurrency trading platform that combines advanced algorithmic trading strategies with comprehensive risk management. Our platform supports multiple exchanges, real-time market data analysis, and automated trading execution. Built with enterprise-grade security and scalability, Kairos empowers traders to seize the right moment in volatile cryptocurrency markets."
                    }
                    div { 
                        style: "margin-top: 2rem;",
                        a { 
                            href: "/blog",
                            class: "btn-primary",
                            "Learn More in Our Blog"
                        }
                    }
                }
            }
        }
    }
}