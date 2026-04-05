#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::i18n::Language;

const CONSENT_STORAGE_KEY: &str = "eq_cookie_consent_v1";

#[component]
pub fn CookieConsentBanner(lang: Language) -> Element {
    let mut consent = use_signal(|| Option::<bool>::None);
    let mut show_preferences = use_signal(|| false);
    let mut dismissed = use_signal(|| false);

    use_effect({
        to_owned![consent, dismissed];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                consent.set(load_cookie_consent());
                apply_analytics_consent(*consent.read());
            }
            dismissed.set(false);
        }
    });

    let mut accept_all = {
        to_owned![consent, show_preferences, dismissed];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(true));
                apply_analytics_consent(Some(true));
            }
            consent.set(Some(true));
            show_preferences.set(false);
            dismissed.set(false);
        }
    };

    let mut reject_optional = {
        to_owned![consent, show_preferences, dismissed];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                persist_cookie_consent(Some(false));
                apply_analytics_consent(Some(false));
            }
            consent.set(Some(false));
            show_preferences.set(false);
            dismissed.set(false);
        }
    };

    let dismiss_banner = {
        to_owned![dismissed, show_preferences];
        move |_| {
            dismissed.set(true);
            show_preferences.set(false);
        }
    };

    let reopen_preferences = {
        let mut show_preferences = show_preferences.clone();
        let mut dismissed = dismissed.clone();
        move |_| {
            dismissed.set(false);
            show_preferences.set(true);
        }
    };

    let state_label = match *consent.read() {
        Some(true) => "Analytics cookies enabled",
        Some(false) => "Only essential cookies enabled",
        None => "Cookie preferences not set",
    };

    rsx! {
        if (consent.read().is_none() && !*dismissed.read()) || *show_preferences.read() {
            div {
                style: "position: fixed; left: 1rem; right: 1rem; bottom: 1rem; z-index: 1200; display: flex; justify-content: center;",
                div {
                    style: "width: min(1080px, 100%); padding: 1.05rem 1.15rem; border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.16); background: linear-gradient(165deg, rgba(7, 14, 24, 0.98), rgba(8, 18, 24, 0.96)); box-shadow: 0 32px 80px rgba(0, 0, 0, 0.32); backdrop-filter: blur(18px);",
                    div {
                        style: "display: grid; grid-template-columns: minmax(0, 1.7fr) auto; gap: 1rem; align-items: center;",
                        div {
                            onclick: dismiss_banner,
                            style: "min-width: 0; padding: 0.95rem 1rem; border-radius: 18px; border: 1px solid rgba(255,255,255,0.06); background: linear-gradient(135deg, rgba(255,255,255,0.03), rgba(255,255,255,0.015)); cursor: pointer;",
                            div { style: "color: var(--text-light); font-weight: 700; font-size: 1rem;", "Cookie preferences" }
                            p {
                                style: "margin: 0.45rem 0 0; color: var(--text-muted); max-width: 56rem; line-height: 1.55;",
                                "Essential cookies stay enabled for authentication, security, and core trading workflows. Optional cookies are used only for analytics and product improvement."
                            }
                            a {
                                href: format!("/{}/privacy", lang.as_path()),
                                onclick: move |evt| evt.stop_propagation(),
                                style: "display: inline-block; margin-top: 0.55rem; color: var(--accent-green-light); font-size: 0.9rem; text-decoration: underline;",
                                "Review privacy policy"
                            }
                        }
                        div {
                            style: "display: flex; gap: 0.65rem; flex-wrap: wrap; align-items: center; justify-content: flex-end;",
                            button { class: "btn btn-outline-custom", onclick: move |evt| { evt.stop_propagation(); reject_optional(evt); }, "Reject optional" }
                            button { class: "btn btn-primary-custom", onclick: move |evt| { evt.stop_propagation(); accept_all(evt); }, "Accept all" }
                        }
                    }
                }
            }
        } else {
            button {
                class: "btn btn-outline-custom",
                style: "position: fixed; right: 1rem; bottom: 1rem; z-index: 1100; border-radius: 999px; background: rgba(8, 15, 26, 0.9);",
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
