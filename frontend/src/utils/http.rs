#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::{HtmlDocument, RequestCredentials, RequestInit};

#[cfg(target_arch = "wasm32")]
pub fn set_credentials(opts: &mut RequestInit) {
    opts.set_credentials(RequestCredentials::Include);
}

#[cfg(target_arch = "wasm32")]
pub fn set_csrf_header(headers: &web_sys::Headers) {
    if let Some(token) = get_cookie("csrf_token") {
        let _ = headers.set("X-CSRF-Token", &token);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn get_cookie(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let document: HtmlDocument = window.document()?.dyn_into().ok()?;
    let cookies = document.cookie().ok()?;
    for part in cookies.split(';') {
        let trimmed = part.trim();
        if let Some(value) = trimmed.strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_credentials<T>(_opts: &mut T) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_csrf_header<T>(_headers: &T) {}
