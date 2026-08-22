//! The markets page: the analytics surface on its own route.
//!
//! Exactly the same component the dashboard hosts in its Markets workspace —
//! not a second implementation. The route exists so the surface is linkable,
//! bookmarkable and reachable from the navbar without three clicks through the
//! dashboard, which for a user who came to look at funding rather than to
//! manage a bot is the whole journey.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::market_workspace::MarketWorkspace;
use crate::i18n::Language;

#[component]
pub fn MarketsPage(lang: Language) -> Element {
    // The panels below are language-agnostic today: they render server-supplied
    // English measurement text, and translating a sentence assembled from
    // numbers is a different job from translating a label. The parameter is
    // kept so the route matches every other one and so the page can be
    // localised without a signature change.
    let _ = lang;

    rsx! {
        // The `main` landmark belongs to AppShell, which renders it once around
        // the router Outlet and uses it as the skip-link target. A second one
        // here would nest the element and give the document two `main`
        // landmarks — same note as the scanner page.
        div { style: "max-width: 1100px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            div { style: "margin-bottom: 1.25rem;",
                span { style: "display:inline-block; padding:0.25rem 0.65rem; border:1px solid rgba(52,211,153,0.45); color:#a7f3d0; border-radius:999px; font-size:0.75rem; text-transform:uppercase; letter-spacing:0.04em;",
                    "Market analytics"
                }
                h1 { style: "margin:0.5rem 0 0.25rem; font-size:1.85rem;",
                    "What the market is actually doing"
                }
                p { style: "margin:0; color:var(--text-muted); max-width:70ch;",
                    "Live derivatives and order flow across five venues, a reader for chart screenshots, headlines with a tone score whose error rate is published beside it, position sizing, and the glossary behind every label. Every figure says whether it was observed, derived or modelled — and which venues actually answered."
                }
            }
            MarketWorkspace {}
        }
    }
}
