//! Shared "Built-in strategy presets" surface — the curated, validated strategy
//! catalog (`/api/strategy-library`) rendered as ready-to-use preset cards.
//!
//! Used in two places so the logic lives once:
//!   * the public Trading Presets page, and
//!   * the dashboard "Strategies" workspace.
//!
//! Each card states plainly how the strategy profits, the market it's built for,
//! and the honest caveat — then a "Use this strategy" action. When an `on_use`
//! handler is supplied (dashboard) the card calls it (one-click apply into the
//! bot builder); otherwise it deep-links to `/dashboard?strategy=<id>`.

use dioxus::prelude::*;

use crate::components::bot_form::{fetch_strategy_library, StrategyTemplateDto};
use crate::i18n::Language;

/// The catalog section: heading + intro + the preset grid, with proper
/// loading / couldn't-load / loaded states (use_resource: None = loading,
/// Some(empty) = loaded-but-empty, Some(list) = data).
#[component]
pub fn BuiltInStrategiesSection(
    lang: Language,
    #[props(default)] on_use: Option<EventHandler<String>>,
) -> Element {
    let _ = lang;
    let strategies = use_resource(|| async move { fetch_strategy_library().await });
    rsx! {
        section { style: "margin-top: 1rem;",
            div { style: "margin-bottom: 0.75rem;",
                h2 { style: "margin: 0; font-size: 1.25rem;", "Built-in strategy presets" }
                p { style: "margin: 0.35rem 0 0; color: var(--text-muted); max-width: 70ch; font-size: 0.92rem;",
                    "Ready-to-run strategies that survived honest walk-forward validation on 1h data — "
                    "free to use on your own account. Each one says plainly how it makes money and the "
                    "market it's built for. We don't promise returns: these are risk-managed profiles, "
                    "and none beats simply holding through a sustained bull market."
                }
            }
            match strategies.read().as_ref() {
                None => rsx! {
                    p { style: "color: var(--text-muted); padding: 1rem 0; font-size: 0.9rem;",
                        "Loading built-in strategies…" }
                },
                Some(list) if list.is_empty() => rsx! {
                    p { style: "color: var(--text-muted); padding: 1rem 0; font-size: 0.9rem;",
                        "Couldn't load the built-in strategies right now. Refresh to retry — if it persists, "
                        "the strategy service may be updating." }
                },
                Some(list) => {
                    let items = list.clone();
                    rsx! {
                        div { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));",
                            for tpl in items.into_iter() {
                                StrategyPresetCard { lang: lang, tpl: tpl, on_use: on_use }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One built-in validated strategy preset card. Shows, plainly: the market it's
/// for (category), how it makes money (summary), the honest downside (caveat),
/// its validation status, and a "Use this strategy" action.
#[component]
fn StrategyPresetCard(
    lang: Language,
    tpl: StrategyTemplateDto,
    #[props(default)] on_use: Option<EventHandler<String>>,
) -> Element {
    let _ = lang;
    let use_href = format!("/dashboard?strategy={}", tpl.id);
    let card_btn_style = "margin-top: auto; align-self: flex-start; padding: 0.55rem 1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.9rem; border: none; cursor: pointer;";
    rsx! {
        div {
            style: "display: flex; flex-direction: column; gap: 0.6rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
            span { style: "align-self: flex-start; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; background: rgba(0,182,133,0.12); border: 1px solid rgba(0,182,133,0.4); color: #9ef8c7;",
                "Best for: {tpl.category}" }
            h3 { style: "margin: 0; font-size: 1.08rem; color: var(--text-primary);", "{tpl.name}" }
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", "How it profits" }
                p { style: "margin: 0; font-size: 0.9rem; color: var(--text-secondary); line-height: 1.55;", "{tpl.summary}" }
            }
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", "When it lags / heads-up" }
                p { style: "margin: 0; font-size: 0.86rem; color: var(--text-muted); font-style: italic; line-height: 1.5;", "{tpl.honest_caveat}" }
            }
            // How it performed in the walk-forward tests.
            if !tpl.metrics.is_empty() {
                div { style: "border-top: 1px solid rgba(148,163,184,0.15); padding-top: 0.5rem; display: flex; flex-direction: column; gap: 0.25rem;",
                    span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.1rem;", "Test results" }
                    for stat in tpl.metrics.iter() {
                        div { style: "display: flex; justify-content: space-between; gap: 0.6rem; font-size: 0.82rem;",
                            span { style: "color: var(--text-muted);", "{stat.label}" }
                            span { style: "color: var(--text-secondary); text-align: right; font-weight: 600;", "{stat.value}" }
                        }
                    }
                }
            }
            span { style: "font-size: 0.72rem; color: var(--text-muted);", "Validation: {tpl.validation}" }
            match on_use {
                Some(handler) => {
                    let id = tpl.id.clone();
                    rsx! {
                        button {
                            r#type: "button",
                            style: "{card_btn_style}",
                            onclick: move |_| handler.call(id.clone()),
                            "Use this strategy →"
                        }
                    }
                }
                None => rsx! {
                    a { href: "{use_href}", style: "{card_btn_style}", "Use this strategy →" }
                }
            }
        }
    }
}
