#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

//! The public site banner: a single strip above the navbar on the marketing site.
//!
//! Backed by `GET /api/announcements/banner`, which returns at most one row (see
//! `backend/src/announcements.rs` for the scheduling rules). Dismissal is stored in
//! localStorage rather than the database because this banner is shown to logged-out marketing
//! visitors, who have no user row to hang a per-user dismissal off.
//!
//! Layout: the navbar is `fixed-top`, so a strip in normal flow would render underneath it.
//! Instead the strip is fixed at `top: 0` and both the navbar and `.app-root` are pushed down by
//! `--eq-banner-h`. Shifting both by the same amount preserves every page's existing navbar
//! clearance. The height is a per-breakpoint constant instead of a measured value, so the text
//! clamps to the strip — banners are meant to be one line, and the full text lives on the news
//! item this links to.

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

const DISMISSED_STORAGE_KEY: &str = "eq_dismissed_banners_v1";
/// Cap the dismissal list so a long-lived visitor's localStorage entry can't grow forever.
const DISMISSED_KEEP: usize = 20;

/// Injected only while a banner is on screen, so the navbar sits flush at `top: 0` otherwise.
///
/// The navbar rule is written against `#mainNav` as well as `.navbar.fixed-top`: the critical
/// boot CSS (`app::CRITICAL_BOOT_CSS`, mirrored inline in `frontend/index.html`) positions the
/// navbar through the `#mainNav` id, which outranks any class selector. Setting only the class
/// rule left the navbar pinned at `top: 0`, covering the strip — the banner was being rendered
/// and then hidden underneath the navbar. Both selectors now resolve to the same variable, and
/// `#mainNav` itself falls back to `var(--eq-banner-h, 0px)` when no banner is mounted.
const BANNER_LAYOUT_CSS: &str = r#"
:root { --eq-banner-h: 44px; }
@media (max-width: 720px) { :root { --eq-banner-h: 64px; } }
.navbar.fixed-top,
#mainNav { top: var(--eq-banner-h); }
.app-root { padding-top: var(--eq-banner-h); }
"#;

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct ActiveBanner {
    pub slug: String,
    pub text: String,
    /// Optional sponsor/logo image shown at the left of the strip. Server-side
    /// this is guaranteed to be an `https://` URL (the CSP blocks anything else).
    #[serde(default)]
    pub image_url: Option<String>,
}

#[component]
pub fn SiteBanner(lang: Language) -> Element {
    let mut banner = use_signal(|| Option::<ActiveBanner>::None);

    use_effect(move || {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut banner;
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                // A missing/failed banner is not an error worth surfacing: the marketing page is
                // perfectly usable without it, so stay silent and render nothing.
                if let Ok(Some(active)) =
                    grpc_json::<Option<ActiveBanner>>("GET", "/api/announcements/banner", None).await
                {
                    if !is_dismissed(&active.slug) {
                        banner.set(Some(active));
                    }
                }
            });
        }
    });

    let dismiss = move |_| {
        let slug = banner.read().as_ref().map(|b| b.slug.clone());
        #[cfg(target_arch = "wasm32")]
        if let Some(slug) = slug.as_deref() {
            remember_dismissal(slug);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = slug;
        banner.set(None);
    };

    let active = banner.read().clone();
    let Some(active) = active else {
        return rsx! {};
    };

    rsx! {
        style { dangerous_inner_html: "{BANNER_LAYOUT_CSS}" }
        div {
            id: "eq-site-banner",
            role: "region",
            "aria-label": t(lang, "banner.aria_label"),
            style: "position: fixed; top: 0; left: 0; right: 0; z-index: 1035; height: var(--eq-banner-h); display: flex; align-items: center; gap: 0.75rem; padding: 0 clamp(0.75rem, 3vw, 1.5rem); background: linear-gradient(90deg, rgba(45, 212, 191, 0.16), rgba(96, 165, 250, 0.16)), rgba(6, 14, 24, 0.98); border-bottom: 1px solid rgba(148, 163, 184, 0.18); backdrop-filter: blur(12px);",
            if let Some(image_url) = active.image_url.as_deref() {
                img {
                    src: "{image_url}",
                    alt: "",
                    // Height-capped to fit inside the strip; the URL is validated
                    // https server-side, so a broken src just collapses to nothing.
                    style: "flex: none; height: 24px; width: auto; max-width: 96px; object-fit: contain; border-radius: 4px;",
                }
            }
            Link {
                class: "eq-site-banner-link",
                to: Route::NewsRoute { lang },
                style: "flex: 1; min-width: 0; display: block; color: #e2e8f0; text-decoration: none; font-size: 0.9rem; line-height: 1.3; overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 1;",
                span {
                    style: "color: #7fe9c4; font-weight: 600; margin-right: 0.5rem;",
                    { t(lang, "banner.tag") }
                }
                { active.text.clone() }
            }
            button {
                r#type: "button",
                "aria-label": t(lang, "banner.dismiss"),
                onclick: dismiss,
                style: "flex: none; background: transparent; border: 0; color: #94a3b8; font-size: 1.1rem; line-height: 1; cursor: pointer; padding: 0.35rem 0.5rem; border-radius: 6px;",
                "\u{00d7}"
            }
        }
    }
}

// --- Dismissal storage ---------------------------------------------------------------------
//
// Slugs are validated server-side to `[a-z0-9_-]`, so a comma-separated list is unambiguous.

#[cfg(target_arch = "wasm32")]
fn dismissed_slugs() -> Vec<String> {
    let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
        return Vec::new();
    };
    storage
        .get_item(DISMISSED_STORAGE_KEY)
        .ok()
        .flatten()
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn is_dismissed(slug: &str) -> bool {
    dismissed_slugs().iter().any(|s| s == slug)
}

#[cfg(target_arch = "wasm32")]
fn remember_dismissal(slug: &str) {
    let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) else {
        return;
    };
    let mut slugs = dismissed_slugs();
    if slugs.iter().any(|s| s == slug) {
        return;
    }
    slugs.push(slug.to_string());
    if slugs.len() > DISMISSED_KEEP {
        let drop = slugs.len() - DISMISSED_KEEP;
        slugs.drain(0..drop);
    }
    let _ = storage.set_item(DISMISSED_STORAGE_KEY, &slugs.join(","));
}
