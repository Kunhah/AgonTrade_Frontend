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

// The single canonical web boot: load the active language's translations, then launch the
// Dioxus app into `#eq-client-root`. Shared by BOTH build shapes so neither can skip the
// language load:
//   - wasm-pack monolith: driven by the `#[wasm_bindgen(start)]` shim below (the cdylib has no
//     `fn main`).
//   - dx `--wasm-split`: driven by the binary `main()` in main.rs (dx builds the bin, not the
//     cdylib). In that build the start shim below is compiled out (see the `not(wasm-split)`
//     gate) so the app launches exactly once.
//
// pt-br / es translations are lazy-loaded out of the wasm (only en-us is compiled in). For a
// localized page we must load the active language's JSON BEFORE launching, or the client would
// render the SSR'd pt-br/es markup as en-us (a flash of English + a patch). en-us pages load
// nothing extra and launch on the next microtask.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub async fn boot_web_app() {
    console_error_panic_hook::set_once();
    capture_boot_hash();
    load_active_language_from_path().await;
    let cfg = dioxus_web::Config::new()
        .history(std::rc::Rc::new(dioxus_web::WebHistory::default()))
        .rootname("eq-client-root");
    mark_wasm_booted();
    dioxus_web::launch::launch_cfg(App, cfg);
}

// The router canonicalizes the URL on launch and drops its `#fragment`, so pages that deep-link
// to a view by fragment (e.g. `/arbitrage#history`) read the one captured here instead.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
thread_local! {
    static BOOT_HASH: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn capture_boot_hash() {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .map(|h| h.trim_start_matches('#').to_string())
        .filter(|h| !h.is_empty());
    BOOT_HASH.with(|b| *b.borrow_mut() = hash);
}

/// The URL fragment (without `#`) the page was loaded with, taken once: the first caller gets
/// it, later callers get `None`, so an in-app navigation never re-applies a stale deep link.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub fn take_boot_hash() -> Option<String> {
    BOOT_HASH.with(|b| b.borrow_mut().take())
}

// Tell bootstrap.js that the wasm actually ran. Set immediately BEFORE the launch call, so
// its meaning is precisely "the module instantiated and execution reached the launch point".
//
// That is the distinction bootstrap.js needs to report a useful failure instead of a bare
// timeout: no flag means the wasm never ran at all (module 404, MIME failure, a failed
// static ESM import aborting evaluation, an instantiate error — the 2026-07-23 outage), while
// flag-but-no-client-tree means the app launched and then failed to render (a panic in a root
// component, a router mismatch). Those need completely different fixes.
//
// Deliberately placed in `boot_web_app`, which BOTH build shapes funnel through (the
// wasm-pack start shim and the dx binary `main()`), so neither can ship without the signal.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn mark_wasm_booted() {
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &window,
            &wasm_bindgen::JsValue::from_str("__eqWasmBooted"),
            &wasm_bindgen::JsValue::TRUE,
        );
    }
}

// wasm-pack builds the cdylib from this crate; the binary `main` in `main.rs` is not included in
// that output. Without an exported start function the browser instantiates the module but never
// launches the Dioxus app, so `#eq-client-root` stays empty and every button in the SSR tree
// appears dead. This start shim is the real web entry point for the monolith build.
//
// Gated `not(feature = "wasm-split")`: the dx split build compiles the binary `main()` (which
// calls `boot_web_app()` itself). If this start shim ALSO fired there, the app would launch
// twice into the same root — so it must be absent whenever `main()` owns the launch.
#[cfg(all(target_arch = "wasm32", feature = "web", not(feature = "wasm-split")))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn __eq_web_start() {
    wasm_bindgen_futures::spawn_local(boot_web_app());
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
