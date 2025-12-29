mod app;
mod pages;
mod components;
mod i18n;
mod seo;
use app::App;

#[cfg(all(target_arch = "wasm32", feature = "web"))]
use dioxus_web::launch::launch;

#[cfg(all(not(target_arch = "wasm32"), feature = "desktop"))]
use dioxus_desktop::launch::launch;

#[cfg(all(not(target_arch = "wasm32"), feature = "mobile"))]
use dioxus_mobile::launch::launch;

#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn main() {
    // Build the web target when compiling to wasm32.
    launch(App, Vec::new(), Vec::new());
}

#[cfg(all(not(target_arch = "wasm32"), feature = "desktop"))]
fn main() {
    // Use the desktop renderer for native builds. Bail out early if no display server is available
    // to avoid a runtime panic from the GTK/Wry stack.
    if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
        eprintln!(
            "Kairos desktop UI requires a display server. Set DISPLAY or WAYLAND_DISPLAY, or build the web target instead (wasm32-unknown-unknown)."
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
