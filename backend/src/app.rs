use dioxus::prelude::*;

use crate::pages::{
    home::HomePage,
    dashboard::DashboardPage,
    analytics::AnalyticsPage,
    blog::BlogPage,
};

#[component]
pub fn App() -> Element {
    // For SSG, we'll render based on the path
    // In a full implementation, you'd use proper routing
    let current_path = use_signal(|| "/".to_string());
    
    rsx! {
        Layout {
            // Simple path-based routing for SSG
            {match current_path.read().as_str() {
                "/dashboard" => rsx! { DashboardPage {} },
                "/analytics" => rsx! { AnalyticsPage {} },
                "/blog" => rsx! { BlogPage {} },
                _ => rsx! { HomePage {} },
            }}
        }
    }
}

#[component]
fn Layout(children: Element) -> Element {
    rsx! {
        header { class: "header",
            nav { class: "nav container",
                div { class: "nav-brand",
                    img {
                        src: "/images/EpochalQuantLogoV2(nobg).svg",
                        alt: "EpochalQuant Trading Bot",
                        class: "logo",
                        style: "height: 40px; width: auto;"
                    }
                    span { 
                        style: "margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);",
                        "EpochalQuant"
                    }
                }
                ul { class: "nav-links",
                    li { Link { to: Route::Home {}, "Home" } }
                    li { Link { to: Route::Dashboard {}, "Dashboard" } }
                    li { Link { to: Route::Analytics {}, "Analytics" } }
                    li { Link { to: Route::Blog {}, "Blog" } }
                    li { 
                        a { 
                            href: "#",
                            class: "btn-primary",
                            style: "padding: 8px 16px; font-size: 0.9rem;",
                            "Get Started"
                        }
                    }
                }
            }
        }
        
        main {
            {children}
        }
        
        footer {
            style: "background-color: var(--secondary-dark); padding: 40px 0; margin-top: 60px; border-top: 1px solid var(--border-color);",
            div { class: "container",
                div { 
                    style: "text-align: center;",
                    p { 
                        style: "color: var(--text-muted); margin-bottom: 1rem;",
                        "© 2024 EpochalQuant Trading Platform. Trading bots for a new era."
                    }
                    div {
                        style: "display: flex; justify-content: center; gap: 2rem; flex-wrap: wrap;",
                        a { href: "#", style: "color: var(--text-muted); text-decoration: none;", "Privacy Policy" }
                        a { href: "#", style: "color: var(--text-muted); text-decoration: none;", "Terms of Service" }
                        a { href: "#", style: "color: var(--text-muted); text-decoration: none;", "Documentation" }
                        a { href: "#", style: "color: var(--text-muted); text-decoration: none;", "Support" }
                    }
                }
            }
        }
    }
}