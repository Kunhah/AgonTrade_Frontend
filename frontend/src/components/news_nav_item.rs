// The signal writes all live in wasm-only blocks, so `mut` bindings read as unused elsewhere.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_mut))]

//! The navbar "News" link, with an unread dot.
//!
//! This is the one announcement surface signed-in users get, so it renders on every route
//! including the dashboard. It hits `/api/announcements/latest` (slug + title only) rather than
//! the feed, because this runs on every page load and shipping every announcement body just to
//! decide whether to draw a dot would be absurd.
//!
//! "Unread" = the newest live slug differs from the last one stored in localStorage. Storage is
//! per-browser for the same reason the banner's dismissal is: the marketing site has no user row
//! to hang this off, and a dot is not worth a server round-trip per user.

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

pub const NEWS_SEEN_STORAGE_KEY: &str = "agon_news_seen_v1";

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct LatestAnnouncement {
    pub slug: String,
    pub title: String,
}

#[component]
pub fn NewsNavItem(lang: Language) -> Element {
    let mut unread = use_signal(|| false);
    // Reading the route makes this effect re-run on navigation, so the dot clears as soon as the
    // user lands on /news and NewsPage records the slug as seen.
    let route: Route = dioxus_router::use_route();

    use_effect(move || {
        let _ = &route;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut unread;
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                // No announcements, or the request failed: no dot. A dot promising news that
                // isn't there is worse than no dot.
                if let Ok(Some(latest)) =
                    grpc_json::<Option<LatestAnnouncement>>("GET", "/api/announcements/latest", None)
                        .await
                {
                    unread.set(last_seen_slug().as_deref() != Some(latest.slug.as_str()));
                } else {
                    unread.set(false);
                }
            });
        }
    });

    let show_dot = *unread.read();

    rsx! {
        li {
            class: "nav-item",
            Link {
                class: "nav-link",
                to: Route::NewsRoute { lang },
                style: "position: relative;",
                { t(lang, "nav.news") }
                if show_dot {
                    span {
                        "aria-label": t(lang, "news.unread"),
                        style: "display: inline-block; width: 6px; height: 6px; margin-left: 0.3rem; vertical-align: super; border-radius: 50%; background: #7fe9c4;",
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn last_seen_slug() -> Option<String> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(NEWS_SEEN_STORAGE_KEY).ok().flatten())
        .filter(|s| !s.is_empty())
}

/// Called by the news page once it knows the newest slug it rendered.
#[cfg(target_arch = "wasm32")]
pub fn mark_news_seen(slug: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(NEWS_SEEN_STORAGE_KEY, slug);
    }
}
