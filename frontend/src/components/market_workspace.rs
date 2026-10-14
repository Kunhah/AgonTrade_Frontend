//! The dashboard's markets workspace: one tab hosting the whole analytics
//! surface.
//!
//! Seven sub-panels, each its own module so this file stays a router rather than
//! growing into another twelve-thousand-line page:
//!
//! | Sub-tab | Panel |
//! |---|---|
//! | Derivatives board | `market_intelligence_panel::MarketIntelligencePanel` — the default |
//! | Tools | `market_tools::MarketToolsPanel` — the catalogue-driven analytics surface |
//! | Chart reader | `chart_reader_panel::ChartReaderPanel` |
//! | Sentiment | `sentiment_panel::SentimentPanel` |
//! | News and tone | `news_tone_panel::NewsTonePanel` |
//! | Sizing | `market_tools::PositionSizingPanel` |
//! | Glossary | `glossary_panel::GlossaryPanel` |
//!
//! The sub-tab is a signal rather than a route so that the dashboard's own
//! routing is untouched, and so a user who switches away and back does not lose
//! a loaded result.

use dioxus::prelude::*;

use crate::components::chart_reader_panel::ChartReaderPanel;
use crate::components::glossary_panel::GlossaryPanel;
use crate::components::market_intelligence_panel::MarketIntelligencePanel;
use crate::components::market_tools::{MarketToolsPanel, PositionSizingPanel};
use crate::components::news_tone_panel::NewsTonePanel;
use crate::components::sentiment_panel::SentimentPanel;

const SUB_TABS: [(&str, &str, &str); 7] = [
    ("board", "Derivatives board", "fa-th"),
    ("sentiment", "Sentiment", "fa-tachometer-alt"),
    ("tools", "Market tools", "fa-chart-area"),
    ("reader", "Chart reader", "fa-camera"),
    ("news", "News and tone", "fa-newspaper"),
    ("sizing", "Position sizing", "fa-calculator"),
    ("glossary", "Glossary", "fa-book"),
];

#[component]
pub fn MarketWorkspace() -> Element {
    let mut active = use_signal(|| "board".to_string());
    let current = active.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Markets" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.8rem; line-height:1.5; max-width:92ch;",
                "Everything the platform can measure about a market that is not a bot: a board of recorded positioning and forced flow, live derivatives and order flow, a reader for chart screenshots, headlines with a tone score whose error rate is published beside it, position sizing, and the glossary behind every label."
            }
            div { style: "display:flex; gap:0.4rem; flex-wrap:wrap;", role: "tablist",
                for (key, label, icon) in SUB_TABS.iter() {
                    button {
                        r#type: "button",
                        role: "tab",
                        "aria-selected": current == *key,
                        class: if current == *key { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                        onclick: {
                            let key = key.to_string();
                            move |_| active.set(key.clone())
                        },
                        i { class: "fas {icon}", style: "margin-right: 0.4rem; opacity: 0.85;" }
                        "{label}"
                    }
                }
            }
        }

        match current.as_str() {
            "tools" => rsx! { MarketToolsPanel {} },
            "reader" => rsx! { ChartReaderPanel {} },
            "sentiment" => rsx! { SentimentPanel {} },
            "news" => rsx! { NewsTonePanel {} },
            "sizing" => rsx! { PositionSizingPanel {} },
            "glossary" => rsx! { GlossaryPanel {} },
            _ => rsx! { MarketIntelligencePanel {} },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_tab_keys_are_unique_and_the_default_exists() {
        let mut keys: Vec<&str> = SUB_TABS.iter().map(|(key, _, _)| *key).collect();
        assert!(keys.contains(&"board"), "the default sub-tab must be in the list");
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len(), "duplicate sub-tab key");
    }

    #[test]
    fn every_sub_tab_has_a_label_and_an_icon() {
        for (key, label, icon) in SUB_TABS.iter() {
            assert!(!key.is_empty());
            assert!(!label.is_empty());
            assert!(icon.starts_with("fa-"), "`{icon}` is not a Font Awesome 4/5 glyph name");
        }
    }
}
