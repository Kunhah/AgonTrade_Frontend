use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
const TURNSTILE_SCRIPT_ID: &str = "agon-turnstile-script";
#[cfg(target_arch = "wasm32")]
const TURNSTILE_SCRIPT_SRC: &str = "https://challenges.cloudflare.com/turnstile/v0/api.js";

#[derive(Props, PartialEq, Clone)]
pub struct CaptchaProps {
    pub lang: Language,
    pub on_token: EventHandler<Option<String>>,
    #[props(default = String::from("auto"))]
    pub theme: String,
}

#[component]
pub fn Captcha(props: CaptchaProps) -> Element {
    let language = props.lang;
    let on_token = props.on_token;
    let theme = props.theme.clone();

    rsx! {
        div { class: "agon-captcha", style: "margin: 0.75rem 0; min-height: 65px;",
            // We render Turnstile into the real DOM node handed to us by
            // `onmounted` rather than looking it up by id. The SSG pass and the
            // hydrated client used to allocate *different* element ids
            // (`agon-captcha-ssr` vs `agon-captcha-0`), so the client could never
            // find its own container and the widget silently never rendered —
            // an invisible captcha that blocked registration. Using the mounted
            // element directly sidesteps the id entirely.
            div {
                class: "agon-captcha__widget",
                "data-agon-captcha": "true",
                onmounted: move |_event| {
                    #[cfg(target_arch = "wasm32")]
                    {
                        use dioxus_web::WebEventExt;
                        if let Some(element) = _event.try_as_web_event() {
                            mount_turnstile(element, theme.clone(), on_token);
                        }
                    }
                },
            }
            noscript {
                p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0.4rem 0 0;",
                    { t(language, "captcha.noscript") }
                }
            }
        }
    }
}

/// Whether a non-empty Turnstile site key is configured on the page
/// (`<meta name="agon-turnstile-site-key">`). When this is `false` the widget
/// cannot render, so callers MUST NOT block form submission on a captcha token —
/// otherwise a missing/empty build-time key silently locks users out of
/// registration, login, and password reset.
#[cfg(target_arch = "wasm32")]
pub fn captcha_configured() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| read_site_key(&document))
        .is_some()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn captcha_configured() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
fn mount_turnstile(
    container: web_sys::Element,
    theme: String,
    on_token: EventHandler<Option<String>>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };

    let site_key = match read_site_key(&document) {
        Some(value) => value,
        None => {
            web_sys::console::warn_1(
                &"[captcha] missing meta name=\"agon-turnstile-site-key\" — captcha will not render"
                    .into(),
            );
            return;
        }
    };

    inject_script_once(&document);

    spawn_local(async move {
        let mut attempts: u32 = 0;
        loop {
            if attempts > 100 {
                web_sys::console::warn_1(
                    &"[captcha] turnstile script failed to initialize within 10s".into(),
                );
                return;
            }
            // Already rendered into this node (e.g. onmounted re-fired).
            if container.get_attribute("data-agon-captcha-rendered").is_some() {
                return;
            }
            let Some(window) = web_sys::window() else {
                return;
            };
            if let Some(turnstile) = window_turnstile(&window) {
                let _ = container.set_attribute("data-agon-captcha-rendered", "1");
                render_widget(&turnstile, &container, &site_key, &theme, on_token);
                return;
            }
            gloo_timers::future::TimeoutFuture::new(100).await;
            attempts += 1;
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn read_site_key(document: &web_sys::Document) -> Option<String> {
    let meta = document
        .query_selector("meta[name=\"agon-turnstile-site-key\"]")
        .ok()
        .flatten()?;
    meta.get_attribute("content")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(target_arch = "wasm32")]
fn inject_script_once(document: &web_sys::Document) {
    if document.get_element_by_id(TURNSTILE_SCRIPT_ID).is_some() {
        return;
    }
    let Ok(script) = document.create_element("script") else {
        return;
    };
    let _ = script.set_attribute("id", TURNSTILE_SCRIPT_ID);
    let _ = script.set_attribute("src", TURNSTILE_SCRIPT_SRC);
    let _ = script.set_attribute("async", "");
    let _ = script.set_attribute("defer", "");
    if let Some(head) = document.head() {
        let _ = head.append_child(&script);
    }
}

#[cfg(target_arch = "wasm32")]
fn window_turnstile(window: &web_sys::Window) -> Option<JsValue> {
    let value = js_sys::Reflect::get(window, &JsValue::from_str("turnstile")).ok()?;
    if value.is_undefined() || value.is_null() {
        None
    } else {
        Some(value)
    }
}

#[cfg(target_arch = "wasm32")]
fn render_widget(
    turnstile: &JsValue,
    container: &web_sys::Element,
    site_key: &str,
    theme: &str,
    on_token: EventHandler<Option<String>>,
) {
    let render_fn = match js_sys::Reflect::get(turnstile, &JsValue::from_str("render")) {
        Ok(value) => value,
        Err(_) => return,
    };
    let Ok(render_fn) = render_fn.dyn_into::<js_sys::Function>() else {
        return;
    };

    let success_cb = Closure::wrap(Box::new(move |token: JsValue| {
        on_token.call(token.as_string());
    }) as Box<dyn FnMut(JsValue)>);

    let expired_cb = Closure::wrap(Box::new(move || {
        on_token.call(None);
    }) as Box<dyn FnMut()>);

    let error_cb = Closure::wrap(Box::new(move || {
        on_token.call(None);
    }) as Box<dyn FnMut()>);

    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("sitekey"),
        &JsValue::from_str(site_key),
    );
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("theme"),
        &JsValue::from_str(theme),
    );
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("callback"),
        success_cb.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("expired-callback"),
        expired_cb.as_ref().unchecked_ref(),
    );
    let _ = js_sys::Reflect::set(
        &options,
        &JsValue::from_str("error-callback"),
        error_cb.as_ref().unchecked_ref(),
    );

    let _ = render_fn.call2(turnstile, container.as_ref(), options.as_ref());

    success_cb.forget();
    expired_cb.forget();
    error_cb.forget();
}
