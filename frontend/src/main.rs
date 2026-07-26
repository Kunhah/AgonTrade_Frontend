// The web entry launches via `epochalquant_frontend::boot_web_app()`, so `App` is only referenced
// directly by the native (desktop/mobile) mains below.
#[cfg(any(
    all(not(target_arch = "wasm32"), feature = "desktop"),
    all(
        not(target_arch = "wasm32"),
        feature = "mobile",
        any(target_os = "android", target_os = "ios")
    )
))]
use epochalquant_frontend::app::App;

// dx enables both `desktop` (workspace default) and `mobile` simultaneously on
// Android builds, so the desktop path must explicitly bow out on mobile OSes.
// Without this guard we end up with two `fn main` and two `use launch`.
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "desktop",
    not(any(target_os = "android", target_os = "ios"))
))]
use dioxus_desktop::launch::launch;

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "mobile",
    any(target_os = "android", target_os = "ios")
))]
use dioxus_desktop::launch::launch;

#[cfg(all(not(target_arch = "wasm32"), feature = "web", not(feature = "desktop"), not(feature = "mobile")))]
fn main() {
    eprintln!("The web feature is intended for wasm32-unknown-unknown. Build with --target wasm32-unknown-unknown or enable the desktop/mobile features.");
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "ssg",
    not(feature = "desktop"),
    not(feature = "mobile"),
    not(feature = "web")
))]
fn main() {
    eprintln!(
        "The SSG feature exposes the `ssg` binary. Run `cargo run --bin ssg --features ssg` for static site generation."
    );
}

// Web entry for the dx `--wasm-split` build (dx compiles this binary, not the cdylib). Routes
// through the shared `boot_web_app()` so the active language JSON is loaded before launch —
// launching directly here (as this did) skips that and flashes English on pt-br/es pages. In the
// wasm-pack build this bin is not compiled; the lib's `#[wasm_bindgen(start)]` boots the app.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn main() {
    wasm_bindgen_futures::spawn_local(epochalquant_frontend::boot_web_app());
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "desktop",
    not(any(target_os = "android", target_os = "ios"))
))]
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
#[cfg(any(target_os = "android", target_os = "ios"))]
fn main() {
    // Mobile renderer (use with cargo run --features mobile when targeting mobile platforms).
    launch(App, Vec::new(), Vec::new());
}

#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "mobile",
    not(any(target_os = "android", target_os = "ios"))
))]
fn main() {
    eprintln!(
        "The mobile feature only launches on Android or iOS targets. For local validation on this host, use the web build or the default desktop build."
    );
}
