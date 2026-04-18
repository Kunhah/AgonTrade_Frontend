#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const CONSENT_STORAGE_KEY: &str = "eq_cookie_consent_v1";

#[component]
pub fn CookieConsentBanner(lang: Language) -> Element {
    let mut consent = use_signal(|| Option::<bool>::None);
    let mut show_preferences = use_signal(|| false);

    use_effect({
        to_owned![consent];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                consent.set(load_cookie_consent());
                apply_analytics_consent(*consent.read());
            }
        }
    });

    let mut accept_all = {
        to_owned![consent, show_preferences];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(true));
                apply_analytics_consent(Some(true));
            }
            consent.set(Some(true));
            show_preferences.set(false);
        }
    };

    let mut reject_optional = {
        to_owned![consent, show_preferences];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(false));
                apply_analytics_consent(Some(false));
            }
            consent.set(Some(false));
            show_preferences.set(false);
        }
    };

    let reopen_preferences = {
        let mut show_preferences = show_preferences.clone();
        move |_| {
            show_preferences.set(true);
        }
    };

    let state_label = match *consent.read() {
        Some(true) => t(lang, "cookie.state.analytics_enabled"),
        Some(false) => t(lang, "cookie.state.essential_only"),
        None => t(lang, "cookie.state.unset"),
    };

    rsx! {
        if consent.read().is_none() || *show_preferences.read() {
            div {
                id: "eq-cookie-banner",
                style: "position: fixed; left: max(0.75rem, env(safe-area-inset-left)); right: max(0.75rem, env(safe-area-inset-right)); bottom: max(0.75rem, env(safe-area-inset-bottom)); z-index: 1200; display: flex; justify-content: center; align-items: flex-end; pointer-events: none;",
                div {
                    style: "pointer-events: auto; width: min(1120px, 100%); max-height: min(100vh - 1.5rem, 42rem); overflow: auto; padding: 1.1rem; border-radius: 28px; border: 1px solid rgba(148, 163, 184, 0.16); background: radial-gradient(circle at top left, rgba(45, 212, 191, 0.12), transparent 30%), radial-gradient(circle at bottom right, rgba(96, 165, 250, 0.14), transparent 28%), linear-gradient(165deg, rgba(6, 14, 24, 0.98), rgba(10, 20, 28, 0.96)); box-shadow: 0 24px 64px rgba(0, 0, 0, 0.32); backdrop-filter: blur(18px);",
                    div {
                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 1rem; align-items: stretch;",
                        div {
                            style: "min-width: 0; padding: 1rem 1.05rem; border-radius: 22px; border: 1px solid rgba(255,255,255,0.06); background: linear-gradient(135deg, rgba(255,255,255,0.05), rgba(255,255,255,0.015));",
                            div { style: "display: flex; align-items: center; gap: 0.55rem; flex-wrap: wrap; margin-bottom: 0.7rem;",
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.26rem 0.58rem; border-radius: 999px; background: rgba(45, 212, 191, 0.14); border: 1px solid rgba(45, 212, 191, 0.2); color: #d9fff5; font-size: 0.72rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase;",
                                    { t(lang, "cookie.badge.privacy_controls") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.26rem 0.58rem; border-radius: 999px; background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.08); color: var(--text-muted); font-size: 0.72rem; font-weight: 600;",
                                    { t(lang, "cookie.badge.essential_on") }
                                }
                            }
                            div { style: "color: var(--text-light); font-weight: 800; font-size: 1.08rem; letter-spacing: -0.02em;", { t(lang, "cookie.title") } }
                            p {
                                style: "margin: 0.55rem 0 0; color: var(--text-muted); max-width: 56rem; line-height: 1.6;",
                                { t(lang, "cookie.body") }
                            }
                            div { style: "display: flex; gap: 0.55rem; flex-wrap: wrap; margin-top: 0.8rem;",
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(15, 118, 110, 0.16); border: 1px solid rgba(45, 212, 191, 0.18); color: #defef6; font-size: 0.76rem;",
                                    { t(lang, "cookie.category.security") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(30, 41, 59, 0.45); border: 1px solid rgba(148, 163, 184, 0.14); color: #dbe7f3; font-size: 0.76rem;",
                                    { t(lang, "cookie.category.preferences") }
                                }
                                span {
                                    style: "display: inline-flex; align-items: center; padding: 0.34rem 0.6rem; border-radius: 999px; background: rgba(30, 41, 59, 0.45); border: 1px solid rgba(148, 163, 184, 0.14); color: #dbe7f3; font-size: 0.76rem;",
                                    { t(lang, "cookie.category.analytics") }
                                }
                            }
                            a {
                                href: format!("/{}/privacy", lang.as_path()),
                                style: "display: inline-block; margin-top: 0.8rem; color: var(--accent-green-light); font-size: 0.92rem; text-decoration: underline;",
                                { t(lang, "cookie.link.privacy_policy") }
                            }
                        }
                        div {
                            style: "display: grid; gap: 0.7rem; align-content: center; padding: 0.95rem; border-radius: 22px; border: 1px solid rgba(255,255,255,0.07); background: linear-gradient(180deg, rgba(8, 16, 28, 0.84), rgba(12, 18, 26, 0.92));",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 0.98rem;", { t(lang, "cookie.choice.title") } }
                            p { style: "margin: 0; color: var(--text-muted); font-size: 0.9rem; line-height: 1.55;", { t(lang, "cookie.choice.body") } }
                            button {
                                id: "eq-cookie-accept",
                                class: "btn btn-primary-custom",
                                r#type: "button",
                                onclick: accept_all,
                                { t(lang, "cookie.action.accept") }
                            }
                            button {
                                id: "eq-cookie-reject",
                                class: "btn btn-outline-custom",
                                r#type: "button",
                                onclick: reject_optional,
                                { t(lang, "cookie.action.reject") }
                            }
                        }
                    }
                }
            }
        } else {
            button {
                id: "eq-cookie-reopen",
                class: "btn btn-outline-custom",
                style: "position: fixed; right: max(0.75rem, env(safe-area-inset-right)); bottom: max(0.75rem, env(safe-area-inset-bottom)); z-index: 1100; border-radius: 999px; background: rgba(8, 15, 26, 0.9); max-width: min(100vw - 1.5rem, 22rem);",
                onclick: reopen_preferences,
                "{state_label}"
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
