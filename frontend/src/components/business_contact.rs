//! The "contact sales" call to action, in a form that survives the mobile build.
//!
//! `Route::BusinessRequestRoute` is web/desktop-only — the mobile app ships no
//! marketing routes — so any `Link` pointing at it fails to compile for Android
//! and iOS. Pricing and Support both did exactly that, which is what had the
//! platform APK broken.
//!
//! Rather than drop the button on mobile (enterprise contact is a revenue path,
//! and a plan card whose only CTA vanishes looks broken), the mobile build sends
//! the user to the same page on the web, opened in their browser.
//!
//! Same rule as `news_nav_item` and friends above: a component that names a
//! gated route must carry the gate too.

use dioxus::prelude::*;

use crate::i18n::Language;

/// Public site origin, used only by the mobile variant to build an absolute URL
/// out to a route the app itself does not contain.
const SITE_ORIGIN: &str = "https://epochalquant.trading";

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[component]
pub fn BusinessContactLink(lang: Language, class: String, style: Option<String>, label: String) -> Element {
    use crate::app::Route;
    rsx! {
        Link {
            class: "{class}",
            style: style.unwrap_or_default(),
            to: Route::BusinessRequestRoute { lang },
            "{label}"
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
#[component]
pub fn BusinessContactLink(lang: Language, class: String, style: Option<String>, label: String) -> Element {
    let href = format!("{SITE_ORIGIN}/{}/business/request/", lang.as_path());
    rsx! {
        a {
            class: "{class}",
            style: style.unwrap_or_default(),
            href: "{href}",
            target: "_blank",
            rel: "noopener",
            "{label}"
        }
    }
}
