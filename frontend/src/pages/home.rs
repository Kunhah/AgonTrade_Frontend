use dioxus::prelude::*;

use crate::i18n::{language_from_path, t};

#[component]
pub fn HomePage(lang: String) -> Element {
    let language = language_from_path(&lang);

    rsx! {
        div { class: "homepage new-landing",
            section { class: "hero-banner",
                div { class: "hero-left",
                    p { class: "eyebrow", { t(language, "home.eyebrow") } }
                    h1 { class: "hero-title",
                        { t(language, "home.title.line1") }
                        br {}
                        { t(language, "home.title.line2") }
                    }
                    p { class: "hero-copy",
                        { t(language, "home.subtitle") }
                    }
                }
                div { class: "hero-right",
                    div { class: "chart-card",
                        img {
                            src: "/images/TradingUpscaled.jpeg",
                            alt: "Candlestick trading chart",
                            class: "chart-image"
                        }
                    }
                }
            }
        }
    }
}
