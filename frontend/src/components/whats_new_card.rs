// The signal writes all live in wasm-only blocks, so `mut` bindings read as unused elsewhere.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_mut))]

//! Dashboard "What's new" card — the announcement surface for signed-in users.
//!
//! The site banner is marketing-only, so without this a logged-in user working in the dashboard
//! would never see an announcement; their only cue would be the navbar dot. This reads the same
//! `/api/announcements` feed and shows the latest few headlines.
//!
//! Bodies are deliberately not rendered here: this is a pointer to /news, not a second feed.
//! Renders nothing at all when there are no announcements — an empty card is pure clutter on a
//! dashboard that is already dense.

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

const SHOW_MAX: usize = 3;

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Announcement {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
}

impl Announcement {
    fn day(&self) -> Option<String> {
        self.starts_at
            .as_deref()
            .or(self.created_at.as_deref())
            .map(|raw| raw.split('T').next().unwrap_or(raw).to_string())
    }
}

#[component]
pub fn WhatsNewCard(lang: Language) -> Element {
    let mut items = use_signal(Vec::<Announcement>::new);

    use_effect(move || {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut items;
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                // Failure is silent: the dashboard has real work to show and a broken news fetch
                // is not worth an error box on it.
                if let Ok(list) = grpc_json::<Vec<Announcement>>("GET", "/api/announcements", None).await
                {
                    items.set(list.into_iter().take(SHOW_MAX).collect());
                }
            });
        }
    });

    let list = items.read().clone();
    if list.is_empty() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "card",
            style: "background: var(--primary-dark); border: 1px solid var(--border-color); padding: 1rem; margin-bottom: 1rem;",
            div {
                style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 0.6rem;",
                span {
                    style: "color: var(--text-muted); font-size: 0.9rem;",
                    { t(lang, "whats_new.title") }
                }
                Link {
                    class: "nav-link",
                    to: Route::NewsRoute { lang },
                    style: "padding: 0; font-size: 0.8rem; color: var(--accent-green);",
                    { t(lang, "whats_new.view_all") }
                }
            }
            for item in list {
                Link {
                    key: "{item.slug}",
                    to: Route::NewsRoute { lang },
                    style: "display: block; padding: 0.45rem 0; border-top: 1px solid rgba(148, 163, 184, 0.12); color: #e2e8f0; text-decoration: none; font-size: 0.88rem;",
                    if let Some(day) = item.day() {
                        span {
                            style: "color: var(--text-muted); font-size: 0.75rem; margin-right: 0.5rem;",
                            "{day}"
                        }
                    }
                    "{item.title}"
                }
            }
        }
    }
}
