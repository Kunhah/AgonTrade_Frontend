use dioxus::prelude::*;

#[component]
pub fn UpsellPopup(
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
                    "X"
                }
                p { class: "upsell-eyebrow", "E-book sent" }
                h3 { class: "upsell-title", "Your vault is on the way." }
                p { class: "upsell-copy",
                    "Before you go, activate your free month and try the full EpochalQuant bot."
                }
                ul { class: "upsell-list",
                    li { "30-day full access" }
                    li { "No credit card required" }
                    li { "Founder discount before trial ends" }
                }
                div { class: "upsell-actions",
                    button {
                        class: "btn btn-primary-custom",
                        r#type: "button",
                        onclick: move |_| on_cta.call(()),
                        "Start my free month"
                    }
                    button {
                        class: "btn btn-outline-custom",
                        r#type: "button",
                        onclick: move |_| on_close.call(()),
                        "Maybe later"
                    }
                }
            }
        }
    }
}
