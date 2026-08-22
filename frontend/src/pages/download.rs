#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::{t, Language};
use crate::seo::{apply_seo, download_seo};

/// Two separate apps, two separate APKs, two separate package IDs — installing
/// one does not touch the other.
const PLATFORM_APK_URL: &str = "/static/downloads/epochalquant-android-arm64.apk";
const PLATFORM_APK_NAME: &str = "epochalquant-android-arm64.apk";
const VISION_APK_URL: &str = "/static/downloads/epochalquant-vision-android-arm64.apk";
const VISION_APK_NAME: &str = "epochalquant-vision-android-arm64.apk";

#[component]
pub fn DownloadPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = download_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        div { class: "dashboard-page",
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 760px;",

                    h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;",
                        { t(language, "download.title") }
                    }
                    p { style: "color: var(--text-muted); margin-bottom: 1.5rem;",
                        { t(language, "download.subtitle") }
                    }

                    // Vision leads: it is the free one, it needs no setup, and
                    // it is the reason most visitors are on this page.
                    AppCard {
                        badge: t(language, "download.vision.badge"),
                        badge_tone: "success",
                        name: t(language, "download.vision.name"),
                        tagline: t(language, "download.vision.tagline"),
                        body: t(language, "download.vision.body"),
                        bullets: vec![
                            t(language, "download.vision.point1"),
                            t(language, "download.vision.point2"),
                            t(language, "download.vision.point3"),
                        ],
                        url: VISION_APK_URL,
                        file_name: VISION_APK_NAME,
                        button_label: t(language, "download.vision.button"),
                    }

                    AppCard {
                        badge: t(language, "download.platform.badge"),
                        badge_tone: "secondary",
                        name: t(language, "download.platform.name"),
                        tagline: t(language, "download.platform.tagline"),
                        body: t(language, "download.platform.body"),
                        bullets: vec![
                            t(language, "download.platform.point1"),
                            t(language, "download.platform.point2"),
                            t(language, "download.platform.point3"),
                        ],
                        url: PLATFORM_APK_URL,
                        file_name: PLATFORM_APK_NAME,
                        button_label: t(language, "download.platform.button"),
                    }

                    div { class: "auth-form", style: "margin-top: 1.5rem;",
                        div { class: "alert alert-info", style: "margin-bottom: 1.25rem;",
                            strong { { t(language, "download.build_warning.label") } }
                            { t(language, "download.build_warning.body") }
                        }

                        h3 { style: "color: var(--text-light);",
                            { t(language, "download.install.title") }
                        }
                        ol { style: "color: var(--text-muted); line-height: 1.7;",
                            li {
                                { t(language, "download.install.step1_pre") }
                                code { ".apk" }
                                { t(language, "download.install.step1_post") }
                            }
                            li { { t(language, "download.install.step2") } }
                            li { { t(language, "download.install.step3") } }
                            li { { t(language, "download.install.step4") } }
                        }

                        h3 { style: "color: var(--text-light); margin-top: 1.5rem;",
                            { t(language, "download.requirements.title") }
                        }
                        ul { style: "color: var(--text-muted); line-height: 1.7;",
                            li { { t(language, "download.requirements.item1") } }
                            li { { t(language, "download.requirements.item2") } }
                            li { { t(language, "download.requirements.item3") } }
                        }

                        h3 { style: "color: var(--text-light); margin-top: 1.5rem;",
                            { t(language, "download.ios.title") }
                        }
                        p { style: "color: var(--text-muted); line-height: 1.7;",
                            { t(language, "download.ios.body") }
                        }

                        p { style: "color: var(--text-muted); margin-top: 1.25rem; font-size: 0.9rem;",
                            { t(language, "download.footer") }
                        }
                    }
                }
            }
        }
    }
}

/// One downloadable app.
#[component]
fn AppCard(
    badge: &'static str,
    badge_tone: &'static str,
    name: &'static str,
    tagline: &'static str,
    body: &'static str,
    bullets: Vec<&'static str>,
    url: &'static str,
    file_name: &'static str,
    button_label: &'static str,
) -> Element {
    rsx! {
        div { class: "auth-form", style: "margin-bottom: 1.25rem;",
            div { style: "display:flex; align-items:center; gap:0.6rem; flex-wrap:wrap; margin-bottom:0.4rem;",
                span { class: "badge bg-{badge_tone}", "{badge}" }
                h3 { style: "color: var(--text-light); font-weight: 700; margin: 0;", "{name}" }
            }
            p { style: "color: var(--text-light); margin-bottom: 0.5rem;", "{tagline}" }
            p { style: "color: var(--text-muted); margin-bottom: 0.75rem;", "{body}" }
            ul { style: "color: var(--text-muted); line-height: 1.7; margin-bottom: 1rem;",
                for bullet in bullets.iter() {
                    li { "{bullet}" }
                }
            }
            a {
                class: "btn btn-primary",
                href: "{url}",
                download: "{file_name}",
                style: "width: 100%;",
                "{button_label}"
            }
            p { style: "color: var(--text-muted); font-size: 0.8rem; margin-top: 0.5rem; margin-bottom: 0;",
                code { "{file_name}" }
            }
        }
    }
}
