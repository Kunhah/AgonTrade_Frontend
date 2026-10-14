#[cfg(target_arch = "wasm32")]
use std::cell::{Cell, RefCell};
#[cfg(target_arch = "wasm32")]
use std::future::Future;
#[cfg(target_arch = "wasm32")]
use std::pin::Pin;

#[cfg(target_arch = "wasm32")]
use futures::future::{FutureExt, Shared};

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_text;

#[cfg(target_arch = "wasm32")]
type RefreshFuture = Pin<Box<dyn Future<Output = Result<(), String>>>>;
#[cfg(target_arch = "wasm32")]
type SharedRefresh = Shared<RefreshFuture>;

#[cfg(target_arch = "wasm32")]
const FRESH_WINDOW_MS: f64 = 3000.0;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static REFRESH_SHARED: RefCell<Option<SharedRefresh>> = const { RefCell::new(None) };
    static LAST_REFRESH_OK_MS: Cell<f64> = const { Cell::new(0.0) };
}

#[cfg(target_arch = "wasm32")]
pub async fn refresh_session() -> Result<(), String> {
    // Block refresh attempts while a logout is in flight. Without this guard
    // the agon-auth-changed listener (and any concurrent 401 retry) can race
    // the logout POST and re-issue tokens, leaving the user logged back in
    // immediately after clicking "log out". Cleared on successful login.
    if crate::components::auth_panel::logout_in_progress() {
        return Err("logout in progress".to_string());
    }
    let now = js_sys::Date::now();
    let last_ok = LAST_REFRESH_OK_MS.with(|c| c.get());
    if now - last_ok < FRESH_WINDOW_MS {
        return Ok(());
    }
    let future = REFRESH_SHARED.with(|cell| {
        let mut state = cell.borrow_mut();
        if let Some(existing) = state.as_ref() {
            return existing.clone();
        }
        let boxed: RefreshFuture = Box::pin(do_refresh());
        let shared = boxed.shared();
        *state = Some(shared.clone());
        shared
    });
    let result = future.await;
    REFRESH_SHARED.with(|cell| {
        *cell.borrow_mut() = None;
    });
    if result.is_ok() {
        LAST_REFRESH_OK_MS.with(|c| c.set(js_sys::Date::now()));
    }
    result
}

#[cfg(target_arch = "wasm32")]
async fn do_refresh() -> Result<(), String> {
    rest_text("POST", "/api/auth/refresh", None).await.map(|_| ())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_session() -> Result<(), String> {
    Ok(())
}
