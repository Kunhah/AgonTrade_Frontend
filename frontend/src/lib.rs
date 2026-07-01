pub mod app;
pub mod branding;
pub mod components;
pub mod data;
pub mod grpc;
pub mod i18n;
pub mod pages;
pub mod seo;
pub mod utils;

pub use app::{App, CRITICAL_BOOT_CSS, MOBILE_FIXES_CSS};

// wasm-pack builds the cdylib from this crate; the binary `main` in `main.rs` is
// not included in that output. Without an exported start function the browser
// instantiates the module but never launches the Dioxus app, so `#eq-client-root`
// stays empty and every button in the SSR tree appears dead. This function is
// the real web entry point.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn __eq_web_start() {
    console_error_panic_hook::set_once();
    // pt-br / es translations are lazy-loaded out of the wasm (only en-us is compiled in). For a
    // localized page we must load the active language's JSON BEFORE launching, or the client
    // would hydrate the SSR'd pt-br/es markup as en-us (a flash of English + a hydration patch).
    // en-us pages load nothing extra and launch on the next microtask.
    wasm_bindgen_futures::spawn_local(async {
        load_active_language_from_path().await;
        let cfg = dioxus_web::Config::new()
            .history(std::rc::Rc::new(dioxus_web::WebHistory::default()))
            .rootname("eq-client-root");
        dioxus_web::launch::launch_cfg(App, cfg);
    });
}

/// Load the translation table for whatever language the current URL path selects (no-op for
/// en-us or an already-loaded language). Used at startup.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
async fn load_active_language_from_path() {
    let path = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .unwrap_or_default();
    let segment = path.trim_start_matches('/').split('/').next().unwrap_or("");
    let lang = i18n::language_from_path(segment);
    load_language_if_needed(lang).await;
}

/// Shared loader: fetches `/i18n/{lang}.json` and registers it, unless already loaded / en-us.
/// The asset is immutable + browser-cached, so in-app language switches reuse it for free.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub async fn load_language_if_needed(lang: i18n::Language) {
    if lang == i18n::Language::EnUs || i18n::is_language_loaded(lang) {
        return;
    }
    // Cache-bust with the deploy's asset version (same `?v=` scheme as the wasm/js/css). The
    // `/i18n/*.json` files are served from the generic fallback with only heuristic caching, so
    // without this a stale cached table could mismatch a freshly-SSR'd page after a deploy.
    let url = match asset_version() {
        Some(ver) => format!("/i18n/{}.json?v={}", lang.as_path(), ver),
        None => format!("/i18n/{}.json", lang.as_path()),
    };
    if let Ok(text) = crate::utils::http::rest_text("GET", &url, None).await {
        i18n::load_language_json(lang, &text);
    }
}

/// Reads the `eq-asset-version` meta tag the SSG bakes into every page (it changes each deploy).
#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn asset_version() -> Option<String> {
    let doc = web_sys::window()?.document()?;
    let el = doc.query_selector("meta[name=\"eq-asset-version\"]").ok()??;
    el.get_attribute("content").filter(|s| !s.is_empty())
}

// dioxus-desktop 0.7.3 already provides `start_app` + JNI trampoline for
// Android in its `mobile` module (src/mobile.rs), so we don't need an inline
// shim here. Linking against both would produce duplicate `Java_dev_dioxus_*`
// symbols.
