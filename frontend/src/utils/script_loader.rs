//! Loads a same-origin helper script the first time it is needed.
//!
//! The prerendered pages do not include the wallet bridge scripts, so the
//! wallet helpers call this before touching `window.<global>`.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

fn present(window: &web_sys::Window, global: &str) -> bool {
    js_sys::Reflect::get(window, &JsValue::from_str(global))
        .map(|v| !v.is_undefined() && !v.is_null())
        .unwrap_or(false)
}

/// Resolve once `window.<global>` exists, adding a `<script src>` for it if
/// the page did not already load one.
pub async fn ensure_script(global: &str, src: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
    if present(&window, global) {
        return Ok(());
    }
    let document = window.document().ok_or_else(|| "no document".to_string())?;
    let script = document
        .create_element("script")
        .map_err(|_| "could not create a script element".to_string())?;
    script
        .set_attribute("src", src)
        .map_err(|_| "could not set the script source".to_string())?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let on_load = Closure::once_into_js(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        let on_error = Closure::once_into_js(move || {
            let _ = reject.call0(&JsValue::NULL);
        });
        let _ = script.add_event_listener_with_callback("load", on_load.unchecked_ref());
        let _ = script.add_event_listener_with_callback("error", on_error.unchecked_ref());
    });
    let parent = document
        .document_element()
        .ok_or_else(|| "no document root".to_string())?;
    parent
        .append_child(&script)
        .map_err(|_| "could not add the script to the page".to_string())?;
    JsFuture::from(promise)
        .await
        .map_err(|_| format!("could not load {src}"))?;
    if present(&window, global) {
        Ok(())
    } else {
        Err(format!("{src} loaded but did not register window.{global}"))
    }
}
