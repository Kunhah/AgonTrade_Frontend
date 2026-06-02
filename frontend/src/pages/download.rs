#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::Language;

const APK_URL: &str = "/static/downloads/epochalquant-android-arm64.apk";

#[component]
pub fn DownloadPage(lang: Language) -> Element {
    let _ = lang;
    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 720px;",
                    div { class: "auth-form",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;",
                            "Download EpochalQuant for Android"
                        }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;",
                            "Early test build (arm64). Includes the same trading UI as the web app, packaged as a native Android app."
                        }

                        div { class: "alert alert-info", style: "margin-bottom: 1rem;",
                            strong { "Heads up — debug build." }
                            " This APK is not from the Play Store and not signed for release. Sideloading is at your own risk."
                        }

                        a {
                            class: "btn btn-primary",
                            href: "{APK_URL}",
                            download: "epochalquant-android-arm64.apk",
                            style: "width: 100%; margin-bottom: 1rem;",
                            "Download APK (arm64 / aarch64)"
                        }

                        h3 { style: "color: var(--text-light); margin-top: 1.5rem;",
                            "Install instructions"
                        }
                        ol { style: "color: var(--text-muted); line-height: 1.7;",
                            li { "Open the downloaded ", code { "epochalquant-android-arm64.apk" }, " on your phone." }
                            li {
                                "Android will block installs from unknown sources by default. When prompted, tap "
                                strong { "Settings" }
                                " and enable "
                                strong { "Allow from this source" }
                                " for your browser (or file manager)."
                            }
                            li { "Tap the APK again and confirm install. Approve any Play Protect dialog." }
                            li { "Launch ", strong { "EpochalQuant" }, " from the app drawer." }
                        }

                        h3 { style: "color: var(--text-light); margin-top: 1.5rem;",
                            "Device requirements"
                        }
                        ul { style: "color: var(--text-muted); line-height: 1.7;",
                            li { "Android 7.0 (API 24) or newer." }
                            li { "64-bit ARM CPU (any phone from the last several years). 32-bit / x86 builds are not available." }
                            li { "A working WebView (System WebView or Chrome) — the UI renders inside it." }
                        }

                        p { style: "color: var(--text-muted); margin-top: 1.25rem; font-size: 0.9rem;",
                            "Found a bug? Send a screenshot + the steps to reproduce to support, or open an issue on our repo."
                        }
                    }
                }
            }
        }
    }
}
