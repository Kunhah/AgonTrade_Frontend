use epochalquant_frontend::app::App;

#[cfg(all(target_arch = "wasm32", feature = "web"))]
use wasm_bindgen::prelude::*;

// Ensure the hydration queue exists before any Dioxus hydration code runs.
// This provides a safety net in case HTML wrappers are missing the guard script.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[wasm_bindgen(inline_js = "export function ensure_hydrate_queue(){ if(!window.hydrate_queue){ window.hydrate_queue = []; } }")]
extern "C" {
    fn ensure_hydrate_queue();
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
use dioxus_web::{launch::launch_cfg, Config, WebHistory};
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use wasm_bindgen::JsValue;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use js_sys::Reflect;

#[cfg(all(not(target_arch = "wasm32"), feature = "desktop"))]
use dioxus_desktop::launch::launch;

#[cfg(all(not(target_arch = "wasm32"), feature = "mobile"))]
use dioxus_mobile::launch::launch;

// When compiling for non-wasm targets with only the `web` feature, provide a stub main to satisfy the linker.
#[cfg(all(not(target_arch = "wasm32"), feature = "web", not(feature = "desktop"), not(feature = "mobile")))]
fn main() {
    eprintln!("The web feature is intended for wasm32-unknown-unknown. Build with --target wasm32-unknown-unknown or enable the desktop/mobile features.");
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn main() {
    // Guard against undefined hydrate_queue seen in streaming hydration.
    ensure_hydrate_queue();

    let should_hydrate = web_sys::window()
        .and_then(|window| {
            Reflect::get(&window, &JsValue::from_str("initial_dioxus_hydration_data")).ok()
        })
        .and_then(|value| value.as_string())
        .map(|value| !value.is_empty())
        .unwrap_or(false);

    // Build the web target when compiling to wasm32. Mount to our root div (#main).
    // Explicitly provide WebHistory so routing works during hydration.
    let cfg = Config::new()
        .hydrate(should_hydrate)
        .history(std::rc::Rc::new(WebHistory::default()))
        .rootname("main");
    launch_cfg(App, cfg);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "desktop"))]
fn main() {
    // Use the desktop renderer for native builds. Bail out early if no display server is available
    // to avoid a runtime panic from the GTK/Wry stack.
    if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
        eprintln!(
            "EpochalQuant desktop UI requires a display server. Set DISPLAY or WAYLAND_DISPLAY, or build the web target instead (wasm32-unknown-unknown)."
        );
        std::process::exit(1);
    }

    launch(App, Vec::new(), Vec::new());
}

#[cfg(all(not(target_arch = "wasm32"), feature = "mobile"))]
fn main() {
    // Mobile renderer (use with cargo run --features mobile when targeting mobile platforms).
    launch(App, Vec::new(), Vec::new());
}
