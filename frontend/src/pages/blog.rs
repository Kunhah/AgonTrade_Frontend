use dioxus::prelude::*;

use crate::{
    i18n::{t, Language},
    seo::{apply_seo, blog_seo},
};

#[component]
pub fn BlogPage(lang: Language) -> Element {
    let language = lang;
    let blog_posts = use_signal(|| get_blog_posts());

    let seo_content = blog_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });
    
    rsx! {
        div { class: "gradient-bg",
            style: "position: relative; overflow: hidden; padding: 4rem 0 5rem;",
            div { class: "container",
                style: "position: relative; z-index: 1;",

                // Hero
                div {
                    style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 2rem; align-items: center; margin-bottom: 3rem;",
                    div {
                        span {
                            style: "display: inline-flex; align-items: center; gap: 0.4rem; color: var(--accent-green); background: rgba(0, 182, 133, 0.08); border: 1px solid rgba(0, 182, 133, 0.25); padding: 0.35rem 0.8rem; border-radius: 50px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; font-size: 0.75rem;",
                            i { class: "fa fa-line-chart", style: "font-size: 0.85rem;" }
                            "Kairos Insights"
                        }
                        h1 {
                            style: "color: var(--text-light); font-size: clamp(2.4rem, 3vw, 3.2rem); font-weight: 800; margin: 1rem 0 0.75rem; line-height: 1.1;",
                            { t(language, "blog.title") }
                        }
                        p {
                            style: "color: var(--text-muted); font-size: 1.05rem; max-width: 620px; line-height: 1.7; margin-bottom: 1.5rem;",
                            { t(language, "blog.subtitle") }
                        }
                        div { 
                            style: "display: flex; gap: 0.8rem; flex-wrap: wrap;",
                            span {
                                style: "color: var(--text-light); background: rgba(255, 255, 255, 0.05); border: 1px solid var(--glass-border); padding: 0.55rem 0.9rem; border-radius: 10px; font-size: 0.9rem; display: inline-flex; align-items: center; gap: 0.4rem;",
                                i { class: "fa fa-rocket", style: "color: var(--accent-green);" }
                                "Automation-first strategies"
                            }
                            span {
                                style: "color: var(--text-light); background: rgba(255, 255, 255, 0.05); border: 1px solid var(--glass-border); padding: 0.55rem 0.9rem; border-radius: 10px; font-size: 0.9rem; display: inline-flex; align-items: center; gap: 0.4rem;",
                                i { class: "fa fa-shield", style: "color: var(--accent-green);" }
                                "Risk-aware research"
                            }
                        }
                    }
                    div { class: "glass-card",
                        style: "padding: 1.75rem; border-radius: 16px; border: 1px solid var(--glass-border); background: rgba(255, 255, 255, 0.04);",
                        h3 { 
                            style: "color: var(--text-light); font-size: 1.1rem; margin-bottom: 0.75rem; letter-spacing: 0.02em; text-transform: uppercase;",
                            "Latest drop"
                        }
                        p {
                            style: "color: var(--text-muted); line-height: 1.6; margin-bottom: 1rem;",
                            "We publish weekly breakdowns of real trading experiments, infrastructure upgrades, and indicator mashups that are performing in the wild."
                        }
                        div { 
                            style: "display: flex; align-items: center; justify-content: space-between; gap: 1rem;",
                            div {
                                style: "display: flex; flex-direction: column; gap: 0.2rem;",
                                span { style: "color: var(--accent-green); font-weight: 700;", "Up next" }
                                span { style: "color: var(--text-light); font-size: 0.95rem;", "Composite momentum maps" }
                            }
                            a {
                                href: "/blog/advanced-trading-strategies",
                                class: "btn-primary",
                                style: "padding: 0.65rem 1.1rem; border-radius: 10px;",
                                { t(language, "blog.post.read_more") }
                            }
                        }
                    }
                }

                // Featured Post
                div { class: "glass-card",
                    style: "margin-bottom: 3rem; padding: 2.5rem; border-radius: 18px; border: 1px solid var(--glass-border); background: linear-gradient(135deg, rgba(0, 182, 133, 0.08), rgba(255, 255, 255, 0.03));",
                    div {
                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 1.75rem; align-items: center;",
                        div {
                            span {
                                style: "display: inline-flex; align-items: center; gap: 0.35rem; color: var(--primary-dark); background: var(--accent-green); padding: 0.35rem 0.85rem; border-radius: 999px; font-size: 0.85rem; font-weight: 700; letter-spacing: 0.03em;",
                                i { class: "fa fa-star", style: "font-size: 0.9rem;" }
                                { t(language, "blog.featured.badge") }
                            }
                            h2 {
                                style: "color: var(--text-light); font-size: clamp(1.6rem, 2vw, 2.2rem); margin: 1rem 0 0.7rem; line-height: 1.35;",
                                "Advanced Trading Strategies: Maximizing Profits with Technical Indicators"
                            }
                            p {
                                style: "color: var(--text-muted); margin-bottom: 1.4rem; line-height: 1.65;",
                                "Learn how to layer EMA, Bollinger Bands, and Ichimoku Cloud into a single playbook that adapts to regime shifts without overfitting."
                            }
                            div {
                                style: "display: flex; gap: 1rem; align-items: center; color: var(--text-muted); font-size: 0.95rem;",
                                span { "March 15, 2024" }
                                span { style: "color: var(--accent-green);", "• 8 min read" }
                            }
                            div {
                                style: "margin-top: 1.25rem; display: flex; gap: 0.75rem; flex-wrap: wrap;",
                                a {
                                    href: "/blog/advanced-trading-strategies",
                                    class: "btn-primary",
                                    style: "padding: 0.65rem 1.2rem; border-radius: 10px;",
                                    { t(language, "blog.featured.cta") }
                                }
                                a {
                                    href: "/blog/advanced-trading-strategies",
                                    style: "color: var(--accent-green); font-weight: 600; display: inline-flex; align-items: center; gap: 0.4rem; text-decoration: none;",
                                    "See strategy notes"
                                    i { class: "fa fa-arrow-right" }
                                }
                            }
                        }
                        div {
                            style: "position: relative;",
                            div {
                                style: "position: absolute; inset: 0; background: radial-gradient(circle at 30% 30%, rgba(0, 182, 133, 0.25), transparent 50%); filter: blur(30px); opacity: 0.6;",
                            }
                            img {
                                src: "/images/crypto.png",
                                alt: "Trading Strategies",
                                style: "width: 100%; height: 220px; object-fit: cover; border-radius: 14px; border: 1px solid var(--glass-border); position: relative; z-index: 1; box-shadow: 0 15px 40px rgba(0, 0, 0, 0.35);"
                            }
                        }
                    }
                }

                // Blog Posts Grid
                div { 
                    style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 1.75rem;",
                    for post in blog_posts.read().iter() {
                        article { class: "glass-card",
                            style: "display: flex; flex-direction: column; height: 100%; padding: 1.25rem; border-radius: 14px; border: 1px solid var(--glass-border); background: rgba(255, 255, 255, 0.02); transition: transform 0.2s ease;",
                            
                            img {
                                src: "/images/crypto.png",
                                alt: "{post.title}",
                                style: "width: 100%; height: 190px; object-fit: cover; border-radius: 12px; margin-bottom: 1.25rem; border: 1px solid var(--glass-border);"
                            }
                            
                            div { 
                                style: "flex: 1; display: flex; flex-direction: column;",
                                div { 
                                    style: "display: flex; gap: 0.5rem; margin-bottom: 0.85rem; flex-wrap: wrap;",
                                    for tag in post.tags.iter() {
                                        span { 
                                            style: "background-color: rgba(0, 182, 133, 0.1); color: var(--accent-green); padding: 0.25rem 0.65rem; border-radius: 8px; font-size: 0.8rem; border: 1px solid rgba(0, 182, 133, 0.4);",
                                            "{tag}"
                                        }
                                    }
                                }
                                
                                h3 { 
                                    style: "color: var(--text-light); font-size: 1.2rem; margin-bottom: 0.6rem; line-height: 1.35;",
                                    "{post.title}"
                                }
                                
                                p { 
                                    style: "color: var(--text-muted); line-height: 1.6; margin-bottom: 1rem; flex: 1;",
                                    "{post.excerpt}"
                                }
                                
                                div { 
                                    style: "display: flex; justify-content: space-between; align-items: center; margin-top: auto; gap: 1rem;",
                                    div {
                                        div { style: "color: var(--text-muted); font-size: 0.85rem;", "{post.date}" }
                                        div { style: "color: var(--accent-green); font-size: 0.85rem;", "{post.read_time} min read" }
                                    }
                                    a { 
                                        href: "/blog/{post.slug}",
                                        style: "display: inline-flex; align-items: center; gap: 0.4rem; color: var(--accent-green); font-weight: 600; text-decoration: none;",
                                        { t(language, "blog.post.read_more") }
                                        i { class: "fa fa-arrow-right" }
                                    }
                                }
                            }
                        }
                    }
                }

                // Newsletter Signup
                div { class: "glass-card",
                    style: "text-align: center; margin-top: 4rem; padding: 3rem; border-radius: 18px; border: 1px solid var(--glass-border); background: linear-gradient(135deg, rgba(0, 182, 133, 0.1), rgba(255, 255, 255, 0.03));",
                    h2 { 
                        style: "color: var(--text-light); margin-bottom: 0.6rem; font-size: 1.9rem; letter-spacing: -0.02em;",
                        { t(language, "blog.newsletter.title") }
                    }
                    p { 
                        style: "color: var(--text-muted); margin-bottom: 2rem; max-width: 540px; margin-left: auto; margin-right: auto; line-height: 1.65;",
                        { t(language, "blog.newsletter.copy") }
                    }
                    div { 
                        style: "display: flex; gap: 0.75rem; max-width: 500px; margin: 0 auto; flex-wrap: wrap; justify-content: center;",
                        input { 
                            r#type: "email",
                            placeholder: t(language, "blog.newsletter.placeholder"),
                            style: "flex: 1; min-width: 220px; padding: 0.85rem 1rem; border-radius: 10px; border: 1px solid var(--glass-border); background-color: rgba(255, 255, 255, 0.04); color: var(--text-light);"
                        }
                        button { 
                            class: "btn-primary",
                            style: "white-space: nowrap; padding: 0.85rem 1.2rem; border-radius: 10px;",
                            { t(language, "blog.newsletter.cta") }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
pub struct BlogPost {
    pub title: String,
    pub excerpt: String,
    pub slug: String,
    pub date: String,
    pub read_time: i32,
    pub tags: Vec<String>,
}

pub fn get_blog_posts() -> Vec<BlogPost> {
    vec![
        BlogPost {
            title: "Understanding Market Volatility: How Kairos Adapts to Rapid Price Changes".to_string(),
            excerpt: "Cryptocurrency markets are known for their volatility. Learn how Kairos trading bots automatically adjust strategies to capitalize on market movements while managing risk.".to_string(),
            slug: "understanding-market-volatility".to_string(),
            date: "March 12, 2024".to_string(),
            read_time: 6,
            tags: vec!["Market Analysis".to_string(), "Risk Management".to_string()],
        },
        BlogPost {
            title: "The Power of Monte Carlo Simulations in Trading Strategy Optimization".to_string(),
            excerpt: "Discover how Monte Carlo simulations help validate trading strategies and assess potential risks before deploying capital in live markets.".to_string(),
            slug: "monte-carlo-simulations".to_string(),
            date: "March 10, 2024".to_string(),
            read_time: 7,
            tags: vec!["Strategy".to_string(), "Analytics".to_string()],
        },
        BlogPost {
            title: "Multi-Exchange Trading: Maximizing Opportunities Across Platforms".to_string(),
            excerpt: "Learn how to leverage multiple cryptocurrency exchanges simultaneously to access better liquidity, pricing, and trading opportunities.".to_string(),
            slug: "multi-exchange-trading".to_string(),
            date: "March 8, 2024".to_string(),
            read_time: 5,
            tags: vec!["Trading".to_string(), "Exchanges".to_string()],
        },
        BlogPost {
            title: "Building Your First Automated Trading Strategy with Kairos".to_string(),
            excerpt: "A step-by-step guide to creating your first automated trading strategy, from setting up technical indicators to implementing risk management rules.".to_string(),
            slug: "first-automated-strategy".to_string(),
            date: "March 5, 2024".to_string(),
            read_time: 9,
            tags: vec!["Tutorial".to_string(), "Beginner".to_string()],
        },
        BlogPost {
            title: "Real-time Analytics: Making Data-Driven Trading Decisions".to_string(),
            excerpt: "Explore how real-time market data analysis and performance metrics can improve your trading decisions and overall portfolio performance.".to_string(),
            slug: "real-time-analytics".to_string(),
            date: "March 3, 2024".to_string(),
            read_time: 6,
            tags: vec!["Analytics".to_string(), "Data Science".to_string()],
        },
        BlogPost {
            title: "Security Best Practices for Cryptocurrency Trading Bots".to_string(),
            excerpt: "Learn essential security measures to protect your trading bots, API keys, and funds while maintaining optimal trading performance.".to_string(),
            slug: "security-best-practices".to_string(),
            date: "March 1, 2024".to_string(),
            read_time: 8,
            tags: vec!["Security".to_string(), "Best Practices".to_string()],
        },
    ]
}
