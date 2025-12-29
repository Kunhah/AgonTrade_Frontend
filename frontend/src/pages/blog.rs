use dioxus::prelude::*;

use crate::i18n::{language_from_path, t};

#[component]
pub fn BlogPage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let blog_posts = use_signal(|| get_blog_posts());
    
    rsx! {
        div { class: "container",
            style: "padding: 2rem 0;",
            
            // Blog Header
            div { 
                style: "text-align: center; margin-bottom: 3rem;",
                h1 { 
                    style: "color: var(--text-light); font-size: 3rem; font-weight: 700; margin-bottom: 1rem;",
                    { t(language, "blog.title") }
                }
                p { 
                    style: "color: var(--text-muted); font-size: 1.2rem; max-width: 600px; margin: 0 auto;",
                    { t(language, "blog.subtitle") }
                }
            }
            
            // Featured Post
            div { class: "card",
                style: "margin-bottom: 3rem; padding: 2rem;",
                div { 
                    style: "display: grid; grid-template-columns: 2fr 1fr; gap: 2rem; align-items: center;",
                    div {
                        span { 
                            style: "background-color: var(--accent-green); color: var(--primary-dark); padding: 0.25rem 0.75rem; border-radius: 4px; font-size: 0.8rem; font-weight: 600;",
                            { t(language, "blog.featured.badge") }
                        }
                        h2 { 
                            style: "color: var(--text-light); font-size: 2rem; margin: 1rem 0; line-height: 1.3;",
                            "Advanced Trading Strategies: Maximizing Profits with Technical Indicators"
                        }
                        p { 
                            style: "color: var(--text-muted); margin-bottom: 1.5rem; line-height: 1.6;",
                            "Learn how to leverage multiple technical indicators including EMA, Bollinger Bands, and Ichimoku Cloud to create sophisticated trading strategies that adapt to market conditions."
                        }
                        div { 
                            style: "display: flex; gap: 1rem; align-items: center;",
                            span { style: "color: var(--text-muted); font-size: 0.9rem;", "Published: March 15, 2024" }
                            span { style: "color: var(--accent-green); font-size: 0.9rem;", "• 8 min read" }
                        }
                        div { 
                            style: "margin-top: 1rem;",
                            a { 
                                href: "/blog/advanced-trading-strategies",
                                class: "btn-primary",
                                { t(language, "blog.featured.cta") }
                            }
                        }
                    }
                    div {
                        img {
                            src: "/images/crypto.png",
                            alt: "Trading Strategies",
                            style: "width: 100%; height: 200px; object-fit: cover; border-radius: 8px;"
                        }
                    }
                }
            }
            
            // Blog Posts Grid
            div { 
                style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(350px, 1fr)); gap: 2rem;",
                for post in blog_posts.read().iter() {
                    article { class: "card",
                        style: "display: flex; flex-direction: column; height: 100%;",
                        
                        img {
                            src: "/images/crypto.png",
                            alt: "{post.title}",
                            style: "width: 100%; height: 200px; object-fit: cover; border-radius: 8px; margin-bottom: 1.5rem;"
                        }
                        
                        div { 
                            style: "flex: 1; display: flex; flex-direction: column;",
                            div { 
                                style: "display: flex; gap: 0.5rem; margin-bottom: 1rem;",
                                for tag in post.tags.iter() {
                                    span { 
                                        style: "background-color: var(--primary-dark); color: var(--accent-green); padding: 0.25rem 0.5rem; border-radius: 4px; font-size: 0.75rem; border: 1px solid var(--accent-green);",
                                        "{tag}"
                                    }
                                }
                            }
                            
                            h3 { 
                                style: "color: var(--text-light); font-size: 1.3rem; margin-bottom: 1rem; line-height: 1.4;",
                                "{post.title}"
                            }
                            
                            p { 
                                style: "color: var(--text-muted); line-height: 1.6; margin-bottom: 1.5rem; flex: 1;",
                                "{post.excerpt}"
                            }
                            
                            div { 
                                style: "display: flex; justify-content: space-between; align-items: center; margin-top: auto;",
                                div {
                                    div { style: "color: var(--text-muted); font-size: 0.85rem;", "{post.date}" }
                                    div { style: "color: var(--accent-green); font-size: 0.85rem;", "{post.read_time} min read" }
                                }
                                a { 
                                    href: "/blog/{post.slug}",
                                    class: "btn-primary",
                                    style: "padding: 0.5rem 1rem; font-size: 0.9rem;",
                                    { t(language, "blog.post.read_more") }
                                }
                            }
                        }
                    }
                }
            }
            
            // Newsletter Signup
            div { class: "card",
                style: "text-align: center; margin-top: 4rem; padding: 3rem;",
                h2 { 
                    style: "color: var(--accent-green); margin-bottom: 1rem; font-size: 2rem;",
                    { t(language, "blog.newsletter.title") }
                }
                p { 
                    style: "color: var(--text-muted); margin-bottom: 2rem; max-width: 500px; margin-left: auto; margin-right: auto;",
                    { t(language, "blog.newsletter.copy") }
                }
                div { 
                    style: "display: flex; gap: 1rem; max-width: 400px; margin: 0 auto; flex-wrap: wrap;",
                    input { 
                        r#type: "email",
                        placeholder: t(language, "blog.newsletter.placeholder"),
                        style: "flex: 1; min-width: 200px; padding: 0.75rem; border-radius: 6px; border: 1px solid var(--border-color); background-color: var(--primary-dark); color: var(--text-light);"
                    }
                    button { 
                        class: "btn-primary",
                        style: "white-space: nowrap;",
                        { t(language, "blog.newsletter.cta") }
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct BlogPost {
    title: String,
    excerpt: String,
    slug: String,
    date: String,
    read_time: i32,
    tags: Vec<String>,
}

fn get_blog_posts() -> Vec<BlogPost> {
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
