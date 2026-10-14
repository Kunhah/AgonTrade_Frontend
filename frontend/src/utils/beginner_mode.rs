use dioxus::prelude::*;

const STORAGE_KEY: &str = "agon_beginner_mode_v1";

#[cfg(target_arch = "wasm32")]
fn read_persisted() -> bool {
    let Some(window) = web_sys::window() else { return true };
    let Some(storage) = window.local_storage().ok().flatten() else { return true };
    match storage.get_item(STORAGE_KEY).ok().flatten().as_deref() {
        Some("0") => false,
        Some("1") => true,
        _ => true,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_persisted() -> bool {
    true
}

#[cfg(target_arch = "wasm32")]
fn write_persisted(enabled: bool) {
    let Some(window) = web_sys::window() else { return };
    let Some(storage) = window.local_storage().ok().flatten() else { return };
    let _ = storage.set_item(STORAGE_KEY, if enabled { "1" } else { "0" });
}

#[cfg(not(target_arch = "wasm32"))]
fn write_persisted(_: bool) {}

pub fn use_beginner_mode() -> Signal<bool> {
    use_signal(read_persisted)
}

pub fn set_beginner_mode(signal: &mut Signal<bool>, value: bool) {
    signal.set(value);
    write_persisted(value);
}
