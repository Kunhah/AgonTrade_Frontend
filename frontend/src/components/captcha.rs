use dioxus::prelude::*;

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
const TURNSTILE_SCRIPT_ID: &str = "eq-turnstile-script";
#[cfg(target_arch = "wasm32")]
const TURNSTILE_SCRIPT_SRC: &str = "https://challenges.cloudflare.com/turnstile/v0/api.js";
#[cfg(target_arch = "wasm32")]
static WIDGET_SEQ: AtomicUsize = AtomicUsize::new(0);

#[derive(Props, PartialEq, Clone)]
pub struct CaptchaProps {
    pub lang: Language,
    pub on_token: EventHandler<Option<String>>,
    #[props(default = String::from("auto"))]
    pub theme: String,
}

#[component]
pub fn Captcha(props: CaptchaProps) -> Element {
    let widget_id = use_hook(allocate_widget_id);
    let language = props.lang;

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            let widget_id = widget_id.clone();
            let on_token = props.on_token.clone();
            let theme = props.theme.clone();
            move || {
                mount_turnstile(widget_id.clone(), theme.clone(), on_token.clone());
            }
        });
    }

    rsx! {
        div { class: "eq-captcha", style: "margin: 0.75rem 0; min-height: 65px;",
            div { id: "{widget_id}", class: "eq-captcha__widget", "data-eq-captcha": "true" }
            noscript {
                p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0.4rem 0 0;",
                    { t(language, "captcha.noscript") }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn allocate_widget_id() -> String {
    let n = WIDGET_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("eq-captcha-{n}")
}

#[cfg(not(target_arch = "wasm32"))]
fn allocate_widget_id() -> String {
    "eq-captcha-ssr".to_string()
}

#[cfg(target_arch = "wasm32")]
fn mount_turnstile(
    widget_id: String,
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
                &"[captcha] missing meta name=\"eq-turnstile-site-key\" — captcha will not render"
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
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Some(container) = document.get_element_by_id(&widget_id) else {
                return;
            };
            if container
                .get_attribute("data-eq-captcha-rendered")
                .is_some()
            {
                return;
            }
            if let Some(turnstile) = window_turnstile(&window) {
                let _ = container.set_attribute("data-eq-captcha-rendered", "1");
                render_widget(&turnstile, &widget_id, &site_key, &theme, on_token.clone());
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
        .query_selector("meta[name=\"eq-turnstile-site-key\"]")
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
    widget_id: &str,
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

    let on_success = on_token.clone();
    let success_cb = Closure::wrap(Box::new(move |token: JsValue| {
        let value = token.as_string();
        on_success.call(value);
    }) as Box<dyn FnMut(JsValue)>);

    let on_expired = on_token.clone();
    let expired_cb = Closure::wrap(Box::new(move || {
        on_expired.call(None);
    }) as Box<dyn FnMut()>);

    let on_error = on_token.clone();
    let error_cb = Closure::wrap(Box::new(move || {
        on_error.call(None);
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

    let target = JsValue::from_str(&format!("#{widget_id}"));
    let _ = render_fn.call2(turnstile, &target, &options.into());

    success_cb.forget();
    expired_cb.forget();
    error_cb.forget();
}
