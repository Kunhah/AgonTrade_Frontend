use dioxus::prelude::*;

use crate::i18n::{t, Language};

// Each entry holds the static i18n keys (term, short, body) for a glossary term.
// `t` requires &'static str keys, so they are enumerated rather than built at runtime.
const ITEM_KEYS: &[(&str, &str, &str)] = &[
    ("metrics_glossary.return.term", "metrics_glossary.return.short", "metrics_glossary.return.body"),
    ("metrics_glossary.win_rate.term", "metrics_glossary.win_rate.short", "metrics_glossary.win_rate.body"),
    ("metrics_glossary.average_trade.term", "metrics_glossary.average_trade.short", "metrics_glossary.average_trade.body"),
    ("metrics_glossary.max_drawdown.term", "metrics_glossary.max_drawdown.short", "metrics_glossary.max_drawdown.body"),
    ("metrics_glossary.sharpe.term", "metrics_glossary.sharpe.short", "metrics_glossary.sharpe.body"),
    ("metrics_glossary.sortino.term", "metrics_glossary.sortino.short", "metrics_glossary.sortino.body"),
    ("metrics_glossary.calmar.term", "metrics_glossary.calmar.short", "metrics_glossary.calmar.body"),
    ("metrics_glossary.profit_factor.term", "metrics_glossary.profit_factor.short", "metrics_glossary.profit_factor.body"),
    ("metrics_glossary.equity_curve.term", "metrics_glossary.equity_curve.short", "metrics_glossary.equity_curve.body"),
    ("metrics_glossary.monte_carlo.term", "metrics_glossary.monte_carlo.short", "metrics_glossary.monte_carlo.body"),
    ("metrics_glossary.slippage.term", "metrics_glossary.slippage.short", "metrics_glossary.slippage.body"),
    ("metrics_glossary.leverage.term", "metrics_glossary.leverage.short", "metrics_glossary.leverage.body"),
    ("metrics_glossary.stop_loss.term", "metrics_glossary.stop_loss.short", "metrics_glossary.stop_loss.body"),
    ("metrics_glossary.take_profit.term", "metrics_glossary.take_profit.short", "metrics_glossary.take_profit.body"),
];

#[component]
pub fn MetricsGlossaryModal(lang: Language, open: Signal<bool>) -> Element {
    let visible = *open.read();
    if !visible {
        return rsx! { div {} };
    }
    rsx! {
        div {
            style: "position: fixed; inset: 0; background: rgba(2,6,14,0.78); z-index: 9000; display: flex; align-items: center; justify-content: center; padding: 1.5rem;",
            onclick: move |_| open.set(false),
            div {
                style: "max-width: 720px; width: 100%; max-height: 86vh; overflow-y: auto; background: #0b1220; border: 1px solid rgba(0, 178, 252, 0.245); border-radius: 12px; padding: 1.5rem;",
                onclick: move |evt| { evt.stop_propagation(); },
                div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 1rem;",
                    h2 { style: "margin: 0; color: #a6e1ff; font-size: 1.25rem;", { t(lang, "metrics_glossary.title") } }
                    button {
                        r#type: "button",
                        style: "appearance: none; border: 1px solid rgba(148,163,184,0.4); background: transparent; color: var(--text-primary); padding: 0.35rem 0.75rem; border-radius: 8px; cursor: pointer;",
                        onclick: move |_| open.set(false),
                        { t(lang, "metrics_glossary.close") }
                    }
                }
                p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.9rem;",
                    { t(lang, "metrics_glossary.intro") }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.6rem;",
                    for (term_key , short_key , body_key) in ITEM_KEYS.iter().copied() {
                        details {
                            style: "border: 1px solid rgba(148,163,184,0.18); border-radius: 8px; padding: 0.6rem 0.85rem; background: rgba(15,23,42,0.55);",
                            summary { style: "cursor: pointer; font-weight: 600; color: var(--text-primary);",
                                { format!("{} ", t(lang, term_key)) }
                                span { style: "font-weight: 400; color: var(--text-muted); font-size: 0.85rem;",
                                    { format!(" — {}", t(lang, short_key)) }
                                }
                            }
                            p { style: "margin: 0.5rem 0 0; font-size: 0.88rem; line-height: 1.55; color: var(--text-secondary);",
                                { t(lang, body_key) }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn GlossaryButton(lang: Language, open: Signal<bool>) -> Element {
    rsx! {
        button {
            r#type: "button",
            style: "appearance: none; border: 1px solid rgba(0, 178, 252, 0.315); background: rgba(0, 178, 252, 0.07); color: #a6e1ff; padding: 0.45rem 0.85rem; border-radius: 8px; cursor: pointer; font-weight: 600; font-size: 0.85rem;",
            onclick: move |_| {
                let cur = *open.read();
                open.set(!cur);
            },
            { format!("📖 {}", t(lang, "metrics_glossary.button")) }
        }
    }
}
