//! The dashboard's markets workspace: one tab hosting the whole analytics
//! surface.
//!
//! Seven sub-panels, each its own module so this file stays a router rather than
//! growing into another twelve-thousand-line page:
//!
//! | Sub-tab | Panel |
//! |---|---|
//! | Derivatives board | `market_intelligence_panel::MarketIntelligencePanel` — the default |
//! | Solana Perps | `solana_perps_markets::SolanaPerpsMarkets` — the venue's markets, with "Create bot" |
//! | Tools | `market_tools::MarketToolsPanel` — the catalogue-driven analytics surface |
//! | Chart reader | `chart_reader_panel::ChartReaderPanel` |
//! | Sentiment | `sentiment_panel::SentimentPanel` |
//! | News and tone | `news_tone_panel::NewsTonePanel` |
//! | AI brief | `ai_news_panel::AiNewsPanel` — only when the server has a model key |
//! | Sizing | `market_tools::PositionSizingPanel` |
//! | Glossary | `glossary_panel::GlossaryPanel` |
//!
//! The sub-tab is a signal rather than a route so that the dashboard's own
//! routing is untouched, and so a user who switches away and back does not lose
//! a loaded result.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

use crate::components::ai_news_panel::{ai_news_enabled, AiNewsPanel};
use crate::components::chart_reader_panel::ChartReaderPanel;
use crate::components::glossary_panel::GlossaryPanel;
use crate::components::market_intelligence_panel::MarketIntelligencePanel;
use crate::components::market_tools::{MarketToolsPanel, PositionSizingPanel};
use crate::components::news_tone_panel::NewsTonePanel;
use crate::components::sentiment_panel::SentimentPanel;
use crate::components::solana_perps_markets::SolanaPerpsMarkets;

const SUB_TABS: [(&str, &str, &str); 9] = [
    ("board", "mw.tab.board", "fa-th"),
    ("solana", "mw.tab.solana", "fa-bolt"),
    ("graveyard", "mw.tab.graveyard", "fa-shield-alt"),
    ("sentiment", "mw.tab.sentiment", "fa-tachometer-alt"),
    ("tools", "mw.tab.tools", "fa-chart-area"),
    ("reader", "mw.tab.reader", "fa-camera"),
    ("news", "mw.tab.news", "fa-newspaper"),
    ("sizing", "mw.tab.sizing", "fa-calculator"),
    ("glossary", "mw.tab.glossary", "fa-book"),
];

#[component]
pub fn MarketWorkspace(
    lang: Language,
    /// Whether the user has an active Solana Perps connection.
    #[props(default)] solana_connected: bool,
    /// The Solana Perps view asked to connect a wallet.
    #[props(default)] on_connect_solana: Option<EventHandler<()>>,
    /// The Solana Perps view asked for a bot on a market (bot-form symbol).
    #[props(default)] on_trade_solana: Option<EventHandler<String>>,
    /// The Solana Perps view asked for the funding scanner.
    #[props(default)] on_funding_solana: Option<EventHandler<()>>,
) -> Element {
    // `?view=solana-perps` opens straight on that sub-tab.
    let mut active = use_signal(|| {
        match crate::utils::navigation::decoded_query_param("view").as_deref() {
            Some("solana-perps") | Some("solana") => "solana".to_string(),
            _ => "board".to_string(),
        }
    });
    let current = active.read().clone();
    // The AI brief tab exists only when the server has a model key configured
    // (the same key the AI trader uses); otherwise it is not shown at all.
    let ai_enabled = ai_news_enabled();
    let ai_on = *ai_enabled.read() == Some(true);
    let mut tabs: Vec<(&str, &str, &str)> = SUB_TABS.to_vec();
    if ai_on {
        let at = tabs.iter().position(|(k, _, _)| *k == "news").map(|i| i + 1).unwrap_or(tabs.len());
        tabs.insert(at, ("ai_news", "mw.tab.ai_news", "fa-robot"));
    }

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", {t(lang, "mw.title")} }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.8rem; line-height:1.5; max-width:92ch;",
                {t(lang, "mw.subtitle")}
            }
            div { style: "display:flex; gap:0.4rem; flex-wrap:wrap;", role: "tablist",
                for (key, label, icon) in tabs.iter() {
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
                        {t(lang, label)}
                    }
                }
            }
        }

        match current.as_str() {
            "solana" => rsx! {
                SolanaPerpsMarkets {
                    lang,
                    connected: solana_connected,
                    on_connect: move |_| if let Some(handler) = on_connect_solana { handler.call(()) },
                    on_trade: move |symbol: String| if let Some(handler) = on_trade_solana { handler.call(symbol) },
                    on_funding: move |_| if let Some(handler) = on_funding_solana { handler.call(()) },
                }
            },
            "graveyard" => rsx! { crate::components::graveyard_panel::GraveyardPanel { lang } },
            "tools" => rsx! { MarketToolsPanel {} },
            "reader" => rsx! { ChartReaderPanel {} },
            "sentiment" => rsx! { SentimentPanel {} },
            "news" => rsx! { NewsTonePanel {} },
            "ai_news" if ai_on => rsx! { AiNewsPanel {} },
            "sizing" => rsx! { PositionSizingPanel {} },
            "glossary" => rsx! { GlossaryPanel {} },
            _ => rsx! { MarketIntelligencePanel { lang } },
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
