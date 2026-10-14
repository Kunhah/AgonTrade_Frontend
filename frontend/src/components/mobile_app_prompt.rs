#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const MOBILE_APP_PROMPT_STORAGE_KEY: &str = "agon_mobile_app_prompt_dismissed_v1";

#[component]
pub fn MobileAppPrompt(lang: Language) -> Element {
    let mut should_show = use_signal(|| false);

    use_effect({
        to_owned![should_show];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let next_value = should_show_mobile_prompt();
                should_show.set(next_value);
            }
        }
    });

    let dismiss = {
        to_owned![should_show];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_prompt_dismissal();
            }
            should_show.set(false);
        }
    };

    rsx! {
        if *should_show.read() {
            div {
                style: "position: fixed; right: max(1rem, env(safe-area-inset-right)); bottom: calc(max(1rem, env(safe-area-inset-bottom)) + 4.5rem); z-index: 1090; width: min(calc(100vw - 2rem), 28rem);",
                div {
                    style: "width: 100%; padding: 1rem 1rem 0.95rem; border-radius: 22px; border: 1px solid rgba(0, 200, 150, 0.18); background: radial-gradient(circle at top left, rgba(45, 212, 191, 0.14), transparent 34%), linear-gradient(180deg, rgba(8, 14, 24, 0.99), rgba(7, 18, 26, 0.97)); box-shadow: 0 24px 56px rgba(0, 0, 0, 0.34);",
                    div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 0.8rem;",
                        div { style: "min-width: 0;",
                            div { style: "display: inline-flex; align-items: center; padding: 0.25rem 0.55rem; border-radius: 999px; background: rgba(45, 212, 191, 0.14); border: 1px solid rgba(45, 212, 191, 0.18); color: #d9fff5; font-size: 0.72rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", { t(lang, "mobile_app.badge") } }
                            p { style: "margin: 0.5rem 0 0; color: var(--text-light); line-height: 1.55;", { t(lang, "mobile_app.body") } }
                        }
                        button {
                            r#type: "button",
                            class: "btn btn-link",
                            style: "padding: 0; color: var(--text-muted); text-decoration: none; font-size: 0.95rem;",
                            onclick: dismiss,
                            { t(lang, "common.close") }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn should_show_mobile_prompt() -> bool {
    if is_prompt_dismissed() {
        return false;
    }

    let Some(window) = web_sys::window() else {
        return false;
    };
    let navigator = window.navigator();
    let user_agent = navigator
        .user_agent()
        .unwrap_or_default()
        .to_ascii_lowercase();

    let is_mobile = user_agent.contains("android")
        || user_agent.contains("iphone")
        || user_agent.contains("ipad")
        || user_agent.contains("ipod")
        || user_agent.contains("mobile");

    if !is_mobile {
        return false;
    }

    !window
        .match_media("(display-mode: standalone)")
        .ok()
        .flatten()
        .map(|media| media.matches())
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn is_prompt_dismissed() -> bool {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(MOBILE_APP_PROMPT_STORAGE_KEY).ok().flatten())
        .is_some()
}

#[cfg(target_arch = "wasm32")]
fn persist_prompt_dismissal() {
    let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten()) else {
        return;
    };
    let _ = storage.set_item(MOBILE_APP_PROMPT_STORAGE_KEY, "1");
}
