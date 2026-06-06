#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::{t, Language};
use crate::seo::{apply_seo, download_seo};

const APK_URL: &str = "/static/downloads/epochalquant-android-arm64.apk";

#[component]
pub fn DownloadPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = download_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 720px;",
                    div { class: "auth-form",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;",
                            { t(language, "download.title") }
                        }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;",
                            { t(language, "download.subtitle") }
                        }

                        div { class: "alert alert-info", style: "margin-bottom: 1rem;",
                            strong { { t(language, "download.build_warning.label") } }
                            { t(language, "download.build_warning.body") }
                        }

                        a {
                            class: "btn btn-primary",
                            href: "{APK_URL}",
                            download: "epochalquant-android-arm64.apk",
                            style: "width: 100%; margin-bottom: 1rem;",
                            { t(language, "download.button") }
                        }

                        h3 { style: "color: var(--text-light); margin-top: 1.5rem;",
                            { t(language, "download.install.title") }
                        }
                        ol { style: "color: var(--text-muted); line-height: 1.7;",
                            li {
                                { t(language, "download.install.step1_pre") }
                                code { "epochalquant-android-arm64.apk" }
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

                        p { style: "color: var(--text-muted); margin-top: 1.25rem; font-size: 0.9rem;",
                            { t(language, "download.footer") }
                        }
                    }
                }
            }
        }
    }
}
