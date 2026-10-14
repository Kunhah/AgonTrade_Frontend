#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const CONSENT_STORAGE_KEY: &str = "agon_cookie_consent_v1";
const CONSENT_PROMPT_DELAY_MS: u32 = 2400;

#[component]
pub fn CookieConsentBanner(lang: Language) -> Element {
    let consent = use_signal(|| Option::<bool>::None);
    let show_banner = use_signal(|| false);
    let show_preferences = use_signal(|| false);

    use_effect({
        to_owned![consent, show_banner];
        move || {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = consent;
                let _ = show_banner;
            }
            #[cfg(target_arch = "wasm32")]
            {
                let stored_consent = load_cookie_consent();
                consent.set(stored_consent);
                apply_analytics_consent(stored_consent);
                if stored_consent.is_none() {
                    wasm_bindgen_futures::spawn_local(async move {
                        gloo_timers::future::TimeoutFuture::new(CONSENT_PROMPT_DELAY_MS).await;
                        if consent.read().is_none() {
                            show_banner.set(true);
                        }
                    });
                }
            }
        }
    });

    let accept_all = {
        to_owned![consent, show_banner, show_preferences];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(true));
                apply_analytics_consent(Some(true));
            }
            consent.set(Some(true));
            show_banner.set(false);
            show_preferences.set(false);
        }
    };

    let reject_optional = {
        to_owned![consent, show_banner, show_preferences];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(false));
                apply_analytics_consent(Some(false));
            }
            consent.set(Some(false));
            show_banner.set(false);
            show_preferences.set(false);
        }
    };

    let _ = &show_preferences;
    let _ = t(lang, "cookie.state.analytics_enabled");

    rsx! {
        if (consent.read().is_none() && *show_banner.read()) || *show_preferences.read() {
            div {
                id: "agon-cookie-banner",
                class: "agon-cookie-ready",
                style: "position: fixed; left: max(0.85rem, env(safe-area-inset-left)); right: max(0.85rem, env(safe-area-inset-right)); bottom: max(0.85rem, env(safe-area-inset-bottom)); z-index: 1200; display: flex; justify-content: center; align-items: flex-end; pointer-events: none;",
                div {
                    style: "pointer-events: auto; width: min(760px, 100%); max-height: min(calc(100vh - 1.7rem), 34rem); overflow: auto; padding: clamp(0.7rem, 2.6vw, 0.9rem); border-radius: clamp(18px, 5vw, 24px); border: 1px solid rgba(148, 163, 184, 0.18); background: radial-gradient(circle at top left, rgba(45, 212, 191, 0.12), transparent 32%), radial-gradient(circle at bottom right, rgba(96, 165, 250, 0.12), transparent 28%), linear-gradient(165deg, rgba(6, 14, 24, 0.98), rgba(10, 20, 28, 0.96)); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.36); backdrop-filter: blur(18px);",
                    div {
                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr)); gap: clamp(0.7rem, 2.4vw, 0.85rem); align-items: stretch;",
                        div {
                            style: "min-width: 0; padding: clamp(0.8rem, 2.8vw, 0.95rem) clamp(0.85rem, 3vw, 1rem); border-radius: clamp(16px, 4.5vw, 20px); border: 1px solid rgba(255,255,255,0.06); background: linear-gradient(135deg, rgba(255,255,255,0.05), rgba(255,255,255,0.015));",
                            div { style: "display: flex; align-items: center; gap: 0.55rem; flex-wrap: wrap; margin-bottom: clamp(0.55rem, 2.4vw, 0.7rem);",
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.26rem 0.58rem; border-radius: 999px; background: rgba(45, 212, 191, 0.14); border: 1px solid rgba(45, 212, 191, 0.2); color: #d9fff5; font-size: clamp(0.66rem, 2.2vw, 0.72rem); font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase;",
                                    { t(lang, "cookie.badge.privacy_controls") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.26rem 0.58rem; border-radius: 999px; background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.08); color: var(--text-muted); font-size: clamp(0.66rem, 2.2vw, 0.72rem); font-weight: 600;",
                                    { t(lang, "cookie.badge.essential_on") }
                                }
                            }
                            div { style: "color: var(--text-light); font-weight: 800; font-size: clamp(0.94rem, 3vw, 1rem); letter-spacing: -0.02em;", { t(lang, "cookie.title") } }
                            p {
                                style: "margin: 0.5rem 0 0; color: var(--text-muted); max-width: 56rem; line-height: 1.58; font-size: clamp(0.86rem, 2.8vw, 0.94rem);",
                                { t(lang, "cookie.body") }
                            }
                            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: clamp(0.6rem, 2.5vw, 0.75rem);",
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(15, 118, 110, 0.16); border: 1px solid rgba(45, 212, 191, 0.18); color: #defef6; font-size: clamp(0.7rem, 2.3vw, 0.76rem);",
                                    { t(lang, "cookie.category.security") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(30, 41, 59, 0.45); border: 1px solid rgba(148, 163, 184, 0.14); color: #dbe7f3; font-size: clamp(0.7rem, 2.3vw, 0.76rem);",
                                    { t(lang, "cookie.category.preferences") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(30, 41, 59, 0.45); border: 1px solid rgba(148, 163, 184, 0.14); color: #dbe7f3; font-size: clamp(0.7rem, 2.3vw, 0.76rem);",
                                    { t(lang, "cookie.category.analytics") }
                                }
                            }
                            a {
                                href: format!("/{}/privacy", lang.as_path()),
                                style: "display: inline-block; margin-top: clamp(0.6rem, 2.5vw, 0.75rem); color: rgba(170, 219, 204, 0.96); font-size: clamp(0.82rem, 2.5vw, 0.88rem); text-decoration: underline;",
                                { t(lang, "cookie.link.privacy_policy") }
                            }
                        }
                        div {
                            style: "display: grid; gap: 0.65rem; align-content: center; padding: clamp(0.8rem, 2.8vw, 0.9rem); border-radius: clamp(16px, 4.5vw, 20px); border: 1px solid rgba(255,255,255,0.07); background: linear-gradient(180deg, rgba(8, 16, 28, 0.84), rgba(12, 18, 26, 0.92));",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: clamp(0.92rem, 2.8vw, 0.98rem);", { t(lang, "cookie.choice.title") } }
                            p { style: "margin: 0; color: var(--text-muted); font-size: clamp(0.82rem, 2.5vw, 0.88rem); line-height: 1.52;", { t(lang, "cookie.choice.body") } }
                            button {
                                id: "agon-cookie-accept",
                                class: "btn btn-primary-custom",
                                r#type: "button",
                                onclick: accept_all,
                                { t(lang, "cookie.action.accept") }
                            }
                            button {
                                id: "agon-cookie-reject",
                                class: "btn btn-outline-custom",
                                r#type: "button",
                                onclick: reject_optional,
                                { t(lang, "cookie.action.reject") }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn load_cookie_consent() -> Option<bool> {
    let storage = web_sys::window()?.local_storage().ok().flatten()?;
    match storage.get_item(CONSENT_STORAGE_KEY).ok().flatten()?.as_str() {
        "accepted" => Some(true),
        "rejected" => Some(false),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn persist_cookie_consent(consent: Option<bool>) {
    let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten()) else {
        return;
    };
    match consent {
        Some(true) => {
            let _ = storage.set_item(CONSENT_STORAGE_KEY, "accepted");
        }
        Some(false) => {
            let _ = storage.set_item(CONSENT_STORAGE_KEY, "rejected");
        }
        None => {
            let _ = storage.remove_item(CONSENT_STORAGE_KEY);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_analytics_consent(consent: Option<bool>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let enabled = consent.unwrap_or(false);
    let _ = js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__eqAnalyticsConsent"),
        &wasm_bindgen::JsValue::from_bool(enabled),
    );
}
