//! `/tools` — the index of the free online tools.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::components::free_tool_gate::{fetch_all_quotas, QuotaBadge, ToolQuota};
use crate::i18n::Language;
use crate::pages::tools::{route_for, tools_text, TOOL_CARDS};
use crate::seo::{apply_seo, tools_seo};

#[component]
pub fn ToolsHubPage(lang: Language) -> Element {
    let seo_content = tools_seo(lang);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    // One call for all four badges. The hub is the page most likely to be a
    // visitor's first, so it also happens to be where the anonymous cookie
    // gets issued — before any tool has spent a run.
    let quotas = use_resource(move || async move { fetch_all_quotas().await });
    let quotas = quotas.read().clone().unwrap_or_default();
    let quota_for = |id: &str| -> ToolQuota {
        quotas
            .iter()
            .find(|quota| quota.tool == id)
            .cloned()
            .unwrap_or_else(|| ToolQuota::unmetered(id))
    };

    rsx! {
        div { class: "tools-page gradient-bg",
            section { class: "tools-hero",
                div { class: "container",
                    p { class: "agon-kicker", { tools_text(lang, "hub.eyebrow") } }
                    h1 { class: "tools-title", { tools_text(lang, "hub.title") } }
                    p { class: "tools-subtitle", { tools_text(lang, "hub.subtitle") } }
                }
            }
            section { class: "container tools-grid",
                for card in TOOL_CARDS.iter() {
                    Link { class: "tool-card agon-panel", to: route_for(card.id, lang),
                        div { class: "tool-card-head",
                            i { class: "fas {card.icon} tool-card-icon" }
                            QuotaBadge { lang, quota: quota_for(card.id) }
                        }
                        h2 { class: "tool-card-name",
                            { tools_text(lang, super::leak_key(card.key, "name")) }
                        }
                        p { class: "tool-card-blurb",
                            { tools_text(lang, super::leak_key(card.key, "blurb")) }
                        }
                        span { class: "tool-card-cta", { tools_text(lang, "hub.open") } }
                    }
                }
            }
            section { class: "container tools-offline",
                p { { tools_text(lang, "hub.offline") } }
                Link { class: "btn btn-outline-custom", to: Route::FreebiesRoute { lang },
                    { tools_text(lang, "hub.offline_cta") }
                }
            }
        }
    }
}
