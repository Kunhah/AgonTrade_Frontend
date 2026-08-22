//! The glossary, in the dashboard.
//!
//! Every term the platform can print, with four things rather than one. The
//! last three are what a definition on its own leaves out:
//!
//! * what it is;
//! * **how this platform measures it**, in the terms actually used in code;
//! * **what it is not** — the claim it is most often mistaken for;
//! * **how it usually fails** in practice.
//!
//! Served by `GET /api/chart-reader/education`, which is public: it is static
//! reference text with no market data in it, and gating a glossary would only
//! stop someone looking up what a shape is while they are looking at one.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct GlossaryEntryDto {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub what_it_is: String,
    #[serde(default)]
    pub how_measured: String,
    #[serde(default)]
    pub what_it_is_not: String,
    #[serde(default)]
    pub failure_mode: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct GlossaryResponse {
    #[serde(default)]
    entries: Vec<GlossaryEntryDto>,
}

const CATEGORIES: [(&str, &str); 6] = [
    ("all", "All"),
    ("chart_pattern", "Chart patterns"),
    ("candlestick", "Candlesticks"),
    ("metric", "Indicators"),
    ("level", "Levels"),
    ("plan", "Planning"),
];

/// Filter the glossary by category and a free-text needle.
///
/// Split out so the matching rules are testable without a browser: a search box
/// that quietly matches nothing is the kind of bug that survives a demo.
pub fn filter_entries<'a>(
    entries: &'a [GlossaryEntryDto],
    category: &str,
    needle: &str,
) -> Vec<&'a GlossaryEntryDto> {
    let needle = needle.trim().to_lowercase();
    entries
        .iter()
        .filter(|entry| category == "all" || entry.category == category)
        .filter(|entry| {
            needle.is_empty()
                || entry.title.to_lowercase().contains(&needle)
                || entry.key.to_lowercase().contains(&needle)
                || entry.what_it_is.to_lowercase().contains(&needle)
        })
        .collect()
}

#[component]
pub fn GlossaryPanel() -> Element {
    let mut entries = use_signal(Vec::<GlossaryEntryDto>::new);
    let mut status = use_signal(String::new);
    let mut loaded = use_signal(|| false);
    let mut search = use_signal(String::new);
    let mut category = use_signal(|| "all".to_string());

    #[cfg(target_arch = "wasm32")]
    {
        use_effect(move || {
            if *loaded.read() {
                return;
            }
            loaded.set(true);
            spawn(async move {
                match rest_json::<GlossaryResponse>("GET", "/api/chart-reader/education", None).await
                {
                    Ok(response) => entries.set(response.entries),
                    Err(error) => status.set(error),
                }
            });
        });
    }

    let all = entries.read().clone();
    let chosen = category.read().clone();
    let needle = search.read().clone();
    let filtered: Vec<GlossaryEntryDto> =
        filter_entries(&all, &chosen, &needle).into_iter().cloned().collect();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Glossary" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height:1.5; max-width:92ch;",
                "Every term the platform can print. Each entry says how this platform measures it, what it is not, and how it usually fails — the three things a definition on its own leaves out."
            }

            div { style: "display:flex; gap:0.5rem; flex-wrap:wrap; align-items:center; margin-bottom:0.8rem;",
                input {
                    class: "dex-trade-input",
                    style: "max-width:240px;",
                    value: "{search}",
                    placeholder: "Search…",
                    oninput: move |event| search.set(event.value()),
                }
                for (key, label) in CATEGORIES.iter() {
                    button {
                        r#type: "button",
                        class: if chosen == *key { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                        onclick: {
                            let key = key.to_string();
                            move |_| category.set(key.clone())
                        },
                        "{label}"
                    }
                }
            }

            if !status.read().is_empty() {
                p { style: "color:#fca5a5; font-size:0.82rem;", "{status}" }
            }
            p { style: "color:rgba(148,163,184,0.55); font-size:0.72rem;",
                "{filtered.len()} of {all.len()} entries"
            }

            for entry in filtered.iter() {
                div { style: "border-top:1px solid rgba(148,163,184,0.12); padding:0.7rem 0;",
                    div { style: "display:flex; justify-content:space-between; gap:0.5rem; align-items:baseline; flex-wrap:wrap;",
                        div { style: "color:#f8fafc; font-weight:700; font-size:0.88rem;", "{entry.title}" }
                        span { style: "font-size:0.66rem; padding:0.1rem 0.45rem; border-radius:999px; background:rgba(20,33,50,0.9); border:1px solid rgba(148,163,184,0.22); color:rgba(148,163,184,0.9);",
                            "{entry.category.replace('_', \" \")}"
                        }
                    }
                    p { style: "color:rgba(226,232,240,0.9); font-size:0.8rem; margin:0.3rem 0;", "{entry.what_it_is}" }
                    GlossaryFacet { heading: "How this platform measures it".to_string(), body: entry.how_measured.clone() }
                    GlossaryFacet { heading: "What it is not".to_string(), body: entry.what_it_is_not.clone() }
                    GlossaryFacet { heading: "How it usually fails".to_string(), body: entry.failure_mode.clone() }
                }
            }
        }
    }
}

#[component]
fn GlossaryFacet(heading: String, body: String) -> Element {
    if body.trim().is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "margin:0.35rem 0;",
            div { style: "color:#34d399; font-size:0.66rem; font-weight:800; letter-spacing:0.04em; text-transform:uppercase;",
                "{heading}"
            }
            p { style: "color:rgba(148,163,184,0.85); font-size:0.77rem; line-height:1.5; margin:0.1rem 0;",
                "{body}"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, category: &str, title: &str, what: &str) -> GlossaryEntryDto {
        GlossaryEntryDto {
            key: key.into(),
            category: category.into(),
            title: title.into(),
            what_it_is: what.into(),
            ..GlossaryEntryDto::default()
        }
    }

    fn corpus() -> Vec<GlossaryEntryDto> {
        vec![
            entry("head_and_shoulders", "chart_pattern", "Head and Shoulders", "Three swings."),
            entry("hammer", "candlestick", "Hammer", "A long lower wick after a decline."),
            entry("rsi", "metric", "Relative Strength Index", "A 0-100 oscillator."),
        ]
    }

    #[test]
    fn the_category_filter_narrows_and_all_does_not() {
        assert_eq!(filter_entries(&corpus(), "all", "").len(), 3);
        assert_eq!(filter_entries(&corpus(), "candlestick", "").len(), 1);
        assert_eq!(filter_entries(&corpus(), "nothing_like_this", "").len(), 0);
    }

    #[test]
    fn search_matches_the_title_the_key_and_the_definition() {
        assert_eq!(filter_entries(&corpus(), "all", "hammer").len(), 1);
        assert_eq!(filter_entries(&corpus(), "all", "head_and").len(), 1);
        assert_eq!(filter_entries(&corpus(), "all", "oscillator").len(), 1);
        assert_eq!(filter_entries(&corpus(), "all", "zzz").len(), 0);
    }

    #[test]
    fn search_is_case_and_whitespace_insensitive() {
        assert_eq!(filter_entries(&corpus(), "all", "  HAMMER ").len(), 1);
    }

    #[test]
    fn the_category_and_the_needle_are_applied_together() {
        assert_eq!(filter_entries(&corpus(), "metric", "hammer").len(), 0);
        assert_eq!(filter_entries(&corpus(), "metric", "strength").len(), 1);
    }

    /// Every category the picker offers must be one the backend actually uses,
    /// or a tab silently shows nothing.
    #[test]
    fn the_offered_categories_match_the_backend_vocabulary() {
        const BACKEND: [&str; 5] = ["chart_pattern", "candlestick", "metric", "level", "plan"];
        for (key, _) in CATEGORIES.iter().filter(|(key, _)| *key != "all") {
            assert!(BACKEND.contains(key), "`{key}` is not a backend category");
        }
        assert_eq!(CATEGORIES.len(), BACKEND.len() + 1);
    }
}
