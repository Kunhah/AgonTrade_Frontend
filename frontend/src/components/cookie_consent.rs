#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;

use crate::i18n::{t, Language};

const CONSENT_STORAGE_KEY: &str = "eq_cookie_consent_v1";
const CONSENT_PROMPT_DELAY_MS: u32 = 2400;

#[component]
pub fn CookieConsentBanner(lang: Language) -> Element {
    let consent = use_signal(|| Option::<bool>::None);
    let show_banner = use_signal(|| false);
    let show_preferences = use_signal(|| false);

    use_effect({
        to_owned![consent, show_banner, show_preferences];
        move || {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = consent;
                let _ = show_banner;
                let _ = show_preferences;
            }
            #[cfg(target_arch = "wasm32")]
            {
                let stored_consent = load_cookie_consent();
                consent.set(stored_consent);
                apply_analytics_consent(stored_consent);
                // The footer's "Cookie preferences" link is `#cookie-preferences`:
                // reopen the banner so the visitor can change or withdraw consent.
                if let Some(window) = web_sys::window() {
                    let mut reopen = move || {
                        let Some(location) = web_sys::window().map(|w| w.location()) else {
                            return;
                        };
                        if location.hash().unwrap_or_default() == "#cookie-preferences" {
                            show_preferences.set(true);
                            // Clear it so the same link works a second time.
                            let _ = location.set_hash("");
                        }
                    };
                    reopen();
                    let listener = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(reopen);
                    let _ = window.add_event_listener_with_callback(
                        "hashchange",
                        wasm_bindgen::JsCast::unchecked_ref(listener.as_ref()),
                    );
                    listener.forget();
                }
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
            // A bottom bar, not a card: it used to be a 480px two-panel card
            // that covered the hero headline on phones. Same ids and the same
            // two handlers; accept and refuse are deliberately equal weight.
            div {
                id: "eq-cookie-banner",
                class: "eq-cookie-ready eq-cookiebar",
                role: "region",
                aria_label: t(lang, "cookie.title"),
                div { class: "eq-cookiebar__inner",
                    p { class: "eq-cookiebar__text",
                        strong { { t(lang, "cookie.title") } }
                        ". "
                        { t(lang, "cookie.body") }
                        " "
                        a { href: format!("/{}/privacy", lang.as_path()), { t(lang, "cookie.link.privacy_policy") } }
                    }
                    div { class: "eq-cookiebar__actions",
                        button {
                            id: "eq-cookie-reject",
                            class: "eq-cookiebar__btn",
                            r#type: "button",
                            onclick: reject_optional,
                            { t(lang, "cookie.action.reject") }
                        }
                        button {
                            id: "eq-cookie-accept",
                            class: "eq-cookiebar__btn",
                            r#type: "button",
                            onclick: accept_all,
                            { t(lang, "cookie.action.accept") }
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
    // /static/gtm.js loads Google Tag Manager only on this event (and unloads
    // it on a later refusal), so nothing reaches Google before the choice.
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&wasm_bindgen::JsValue::from_bool(enabled));
    if let Ok(event) =
        web_sys::CustomEvent::new_with_event_init_dict("eq:analytics-consent", &init)
    {
        let _ = window.dispatch_event(&event);
    }
}
