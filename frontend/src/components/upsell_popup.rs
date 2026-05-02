use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[component]
pub fn UpsellPopup(
    lang: Language,
    show: bool,
    on_close: EventHandler<()>,
    on_cta: EventHandler<()>,
) -> Element {
    if !show {
        return VNode::empty();
    }

    rsx! {
        div { class: "upsell-overlay",
            div { class: "upsell-modal glass-card",
                button {
                    class: "upsell-close",
                    r#type: "button",
                    onclick: move |_| on_close.call(()),
                    { t(lang, "common.close") }
                }
                p { class: "upsell-eyebrow", { t(lang, "upsell.eyebrow") } }
                h3 { class: "upsell-title", { t(lang, "upsell.title") } }
                p { class: "upsell-copy",
                    { t(lang, "upsell.body") }
                }
                ul { class: "upsell-list",
                    li { { t(lang, "upsell.list1") } }
                    li { { t(lang, "upsell.list2") } }
                    li { { t(lang, "upsell.list3") } }
                }
                div { class: "upsell-actions",
                    button {
                        class: "btn btn-primary-custom",
                        r#type: "button",
                        onclick: move |_| on_cta.call(()),
                        { t(lang, "upsell.cta.primary") }
                    }
                    button {
                        class: "btn btn-outline-custom",
                        r#type: "button",
                        onclick: move |_| on_close.call(()),
                        { t(lang, "upsell.cta.secondary") }
                    }
                }
            }
        }
    }
}
