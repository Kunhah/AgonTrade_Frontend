#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

//! The news feed — the archive behind the site banner.
//!
//! Unlike the blog (long-form marketing content, SSG-prerendered from a hardcoded Rust mirror),
//! news is short product updates and is fetched at runtime only. There is deliberately no
//! hardcoded fallback list: an empty feed is a truthful "nothing announced yet", whereas seeded
//! placeholder news would be a lie about what shipped.

use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Announcement {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
}

impl Announcement {
    /// `starts_at` is when it actually went out; `created_at` is only when it was drafted.
    fn published_on(&self) -> Option<&str> {
        self.starts_at
            .as_deref()
            .or(self.created_at.as_deref())
            .map(format_day)
    }
}

/// Timestamps arrive as RFC3339. Show the date only — the time of day is noise here.
fn format_day(raw: &str) -> &str {
    raw.split('T').next().unwrap_or(raw)
}

#[component]
pub fn NewsPage(lang: Language) -> Element {
    let mut items = use_signal(Vec::<Announcement>::new);
    let mut loading = use_signal(|| true);
    let mut error = use_signal(|| Option::<String>::None);

    use_effect(move || {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&mut items, &mut error);
            loading.set(false);
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                match grpc_json::<Vec<Announcement>>("GET", "/api/announcements", None).await {
                    Ok(list) => {
                        // Reaching the feed is what "read" means, so clear the navbar dot against
                        // the newest slug shown. The list is newest-first (see list_live).
                        if let Some(newest) = list.first() {
                            crate::components::news_nav_item::mark_news_seen(&newest.slug);
                        }
                        items.set(list);
                    }
                    Err(e) => error.set(Some(e)),
                }
                loading.set(false);
            });
        }
    });

    let list = items.read().clone();
    let is_loading = *loading.read();
    let err = error.read().clone();

    rsx! {
        section {
            class: "layout_padding-top layout_padding-bottom",
            div {
                class: "container",
                style: "max-width: 780px;",

                div {
                    style: "margin-bottom: 2rem;",
                    h1 {
                        style: "font-size: clamp(1.8rem, 5vw, 2.4rem); margin-bottom: 0.5rem;",
                        { t(lang, "news.title") }
                    }
                    p {
                        style: "color: #94a3b8; margin: 0;",
                        { t(lang, "news.subtitle") }
                    }
                }

                if is_loading {
                    p { style: "color: #7fe9c4;", { t(lang, "news.loading") } }
                } else if let Some(e) = err {
                    div {
                        class: "alert alert-warning",
                        style: "background: rgba(251, 191, 36, 0.08); border: 1px solid rgba(251, 191, 36, 0.25); color: #fbbf24; border-radius: 12px; padding: 0.9rem;",
                        { t(lang, "news.error") }
                        span { style: "opacity: 0.75; margin-left: 0.4rem;", "{e}" }
                    }
                } else if list.is_empty() {
                    p { style: "color: #94a3b8;", { t(lang, "news.empty") } }
                } else {
                    for item in list {
                        article {
                            id: "{item.slug}",
                            style: "padding: 1.25rem 0; border-bottom: 1px solid rgba(148, 163, 184, 0.14);",
                            if let Some(day) = item.published_on() {
                                div {
                                    style: "color: #7fe9c4; font-size: 0.78rem; letter-spacing: 0.06em; text-transform: uppercase; margin-bottom: 0.35rem;",
                                    "{day}"
                                }
                            }
                            h2 {
                                style: "font-size: 1.15rem; margin-bottom: 0.5rem;",
                                "{item.title}"
                            }
                            if !item.body.trim().is_empty() {
                                // Server-sanitized with ammonia on write (announcements.rs).
                                div {
                                    class: "agon-news-body",
                                    style: "color: #cbd5e1; font-size: 0.95rem; line-height: 1.65;",
                                    dangerous_inner_html: "{item.body}",
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
