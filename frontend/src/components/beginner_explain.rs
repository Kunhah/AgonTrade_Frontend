use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[component]
pub fn BeginnerExplain(
    lang: Language,
    label: String,
    body: String,
    #[props(default = false)] start_open: bool,
) -> Element {
    let mut open = use_signal(|| start_open);
    let is_open = *open.read();
    let toggle_label = if is_open {
        t(lang, "beginner_explain.toggle_close")
    } else {
        t(lang, "beginner_explain.toggle_open")
    };
    let icon = if is_open { "−" } else { "?" };
    rsx! {
        div { class: "eq-explain",
            style: "display: flex; flex-direction: column; gap: 0.35rem; margin: 0.35rem 0 0.5rem;",
            div { style: "display: flex; align-items: center; gap: 0.5rem;",
                strong { style: "font-size: 0.92rem; color: var(--text-primary);", "{label}" }
                button {
                    r#type: "button",
                    style: "appearance: none; border: 1px solid rgba(0, 178, 252, 0.315); background: rgba(0, 178, 252, 0.07); color: #a6e1ff; width: 1.4rem; height: 1.4rem; border-radius: 999px; font-weight: 700; cursor: pointer; line-height: 1; padding: 0;",
                    title: "{toggle_label}",
                    onclick: move |_| {
                        let cur = *open.read();
                        open.set(!cur);
                    },
                    "{icon}"
                }
                span { style: "font-size: 0.78rem; color: var(--text-muted);", "{toggle_label}" }
            }
            if is_open {
                p { style: "margin: 0; padding: 0.55rem 0.75rem; background: rgba(15,23,42,0.55); border: 1px solid rgba(148,163,184,0.18); border-radius: 8px; font-size: 0.86rem; line-height: 1.55; color: var(--text-secondary);",
                    "{body}"
                }
            }
        }
    }
}

#[component]
pub fn BeginnerCallout(title: String, body: String) -> Element {
    rsx! {
        div { style: "border: 1px solid rgba(0, 178, 252, 0.245); background: rgba(0, 178, 252, 0.056); padding: 0.85rem 1rem; border-radius: 10px; margin: 0.75rem 0;",
            div { style: "display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.35rem;",
                span { style: "font-size: 1rem;", "💡" }
                strong { style: "color: #a6e1ff; font-size: 0.95rem;", "{title}" }
            }
            p { style: "margin: 0; font-size: 0.88rem; line-height: 1.55; color: var(--text-secondary);",
                "{body}"
            }
        }
    }
}
