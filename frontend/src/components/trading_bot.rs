use dioxus::prelude::*;
use crate::{i18n::{t, Language}, pages::dashboard::TradingBotData};

#[component]
pub fn TradingBotCard(
    bot: TradingBotData,
    on_select: EventHandler<String>
) -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
    let mut is_expanded = use_signal(|| false);
    let status_label = if bot.is_active {
        t(language, "bot.status.active")
    } else {
        t(language, "bot.status.inactive")
    };
    let toggle_label = if bot.is_active {
        t(language, "bot.stop")
    } else {
        t(language, "bot.start")
    };
    
    rsx! {
        div { class: "card",
            style: "margin-bottom: 1rem; cursor: pointer; transition: transform 0.2s ease;",
            onmouseenter: move |_| {
                // Could add hover effects here
            },
            onclick: move |_| {
                let current = *is_expanded.read();
                is_expanded.set(!current);
                on_select.call(bot.id.clone());
            },
            
            // Bot Header
            div { 
                style: "display: flex; justify-content: between; align-items: center; margin-bottom: 1rem;",
                div { 
                    style: "flex: 1;",
                    h3 { 
                        style: "color: var(--text-light); margin-bottom: 0.5rem; font-size: 1.3rem;",
                        "{bot.name}"
                    }
                    div { 
                        style: "display: flex; align-items: center; gap: 1rem;",
                        span { 
                            style: "color: var(--text-muted); font-size: 0.9rem;",
                            "{bot.symbol}"
                        }
                        span { 
                            style: if bot.is_active { 
                                "background-color: var(--accent-green); color: var(--primary-dark); padding: 0.25rem 0.5rem; border-radius: 4px; font-size: 0.75rem; font-weight: 600;"
                            } else {
                                "background-color: #ff4757; color: white; padding: 0.25rem 0.5rem; border-radius: 4px; font-size: 0.75rem; font-weight: 600;"
                            },
                            "{status_label}"
                        }
                    }
                }
                
                // Bot Actions
                div { 
                    style: "display: flex; gap: 0.5rem;",
                    button { 
                        r#type: "button",
                        style: if bot.is_active {
                            "background-color: #ff4757; color: white; border: none; padding: 0.6rem 1.15rem; border-radius: 12px; font-size: 0.8rem;"
                        } else {
                            "background-color: var(--accent-green); color: var(--primary-dark); border: none; padding: 0.6rem 1.15rem; border-radius: 12px; font-size: 0.8rem;"
                        },
                        onclick: move |e| {
                            e.stop_propagation();
                            // TODO: Implement start/stop bot functionality
                        },
                        "{toggle_label}"
                    }
                    button { 
                        r#type: "button",
                        style: "background-color: transparent; color: var(--text-muted); border: 1px solid var(--border-color); padding: 0.6rem 1rem; border-radius: 12px; font-size: 0.8rem;",
                        onclick: move |e| {
                            e.stop_propagation();
                            // TODO: Implement edit functionality
                        },
                        { t(language, "bot.actions.edit") }
                    }
                }
            }
            
            // Bot Performance Stats
            div { 
                style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 1rem; margin-bottom: 1rem;",
                {
                    let profit_color = if bot.profit > 0.0 { "var(--accent-green)" } else { "#ff4757" };
                    let profit_style = format!("font-size: 1.5rem; font-weight: 700; color: {};", profit_color);
                    let profit_str = if bot.profit > 0.0 { format!("+${:.2}", bot.profit) } else { format!("${:.2}", bot.profit) };

                    rsx! {
                        div { style: "text-align: center;",
                            div { 
                                style: profit_style,
                                "{profit_str}"
                            }
                            div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "bot.metrics.profit") } }
                        }
                    }
                }
                div { 
                    style: "text-align: center;",
                    div { 
                        style: "font-size: 1.5rem; font-weight: 700; color: var(--text-light);",
                        "{bot.total_trades}"
                    }
                    div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "bot.metrics.trades") } }
                }
                div { 
                    style: "text-align: center;",
                    div { 
                        style: "font-size: 1.5rem; font-weight: 700; color: var(--accent-green);",
                        "{bot.win_rate:.1}%"
                    }
                    div { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "bot.metrics.win_rate") } }
                }
            }
            
            // Expanded Details
            if *is_expanded.read() {
                div { 
                    style: "border-top: 1px solid var(--border-color); padding-top: 1rem; margin-top: 1rem;",
                    
                    // Recent Activity
                    h4 { 
                        style: "color: var(--accent-green); margin-bottom: 1rem; font-size: 1rem;",
                        { t(language, "bot.recent_activity") }
                    }
                    
                    div { 
                        style: "display: flex; flex-direction: column; gap: 0.5rem; margin-bottom: 1rem;",
                        div { 
                            style: "display: flex; justify-content: space-between; align-items: center; padding: 0.5rem; background-color: var(--primary-dark); border-radius: 4px; font-size: 0.85rem;",
                            span { style: "color: var(--text-muted);", { t(language, "bot.activity.last_trade") } }
                            span { style: "color: var(--accent-green);", "2 min ago" }
                        }
                        div { 
                            style: "display: flex; justify-content: space-between; align-items: center; padding: 0.5rem; background-color: var(--primary-dark); border-radius: 4px; font-size: 0.85rem;",
                            span { style: "color: var(--text-muted);", { t(language, "bot.activity.strategy_update") } }
                            span { style: "color: var(--text-muted);", "5 min ago" }
                        }
                    }
                    
                    // Quick Actions
                    div { 
                        style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                        button { 
                            class: "btn-primary",
                            r#type: "button",
                            style: "font-size: 0.8rem; padding: 0.5rem 1rem;",
                            { t(language, "bot.actions.view_details") }
                        }
                        button { 
                            class: "btn-primary",
                            r#type: "button",
                            style: "font-size: 0.8rem; padding: 0.5rem 1rem; background-color: transparent; border: 1px solid var(--accent-green);",
                            { t(language, "bot.actions.edit") }
                        }
                        button { 
                            class: "btn-primary",
                            r#type: "button",
                            style: "font-size: 0.8rem; padding: 0.5rem 1rem; background-color: transparent; border: 1px solid var(--accent-green);",
                            { t(language, "bot.actions.download") }
                        }
                    }
                }
            }
        }
    }
}
