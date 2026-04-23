pub mod app;
pub mod components;
pub mod grpc;
pub mod i18n;
pub mod pages;
pub mod seo;
pub mod utils;

pub use app::{
    App, BOOTSTRAP_CSS, CRITICAL_BOOT_CSS, FONT_AWESOME_CSS, LANDING_CSS, MOBILE_FIXES_CSS,
    RESPONSIVE_CSS, STYLE_CSS,
};

// wasm-pack builds the cdylib from this crate; the binary `main` in `main.rs` is
// not included in that output. Without an exported start function the browser
// instantiates the module but never launches the Dioxus app, so `#eq-client-root`
// stays empty and every button in the SSR tree appears dead. This function is
// the real web entry point.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn __eq_web_start() {
    console_error_panic_hook::set_once();
    let cfg = dioxus_web::Config::new()
        .history(std::rc::Rc::new(dioxus_web::WebHistory::default()))
        .rootname("eq-client-root");
    dioxus_web::launch::launch_cfg(App, cfg);
}
