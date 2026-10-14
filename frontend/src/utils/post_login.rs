//! Where to land after the next sign-in.
//!
//! Sign-up goes register → confirmation email → login, and a query parameter
//! does not survive the email, so the destination waits in local storage until
//! login consumes it. Only names from [`ALLOWED`] are stored or honored: the
//! value is a route name, never a URL, so it cannot be turned into an open
//! redirect.

/// The landing hero's "Open the free terminal".
pub const ARBITRAGE: &str = "arbitrage";
const ALLOWED: [&str; 1] = [ARBITRAGE];
const KEY: &str = "eq_post_login_next";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Remember `next` for the next successful login. Ignores unknown names.
pub fn remember(next: &str) {
    if !ALLOWED.contains(&next) {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, next);
    }
}

/// Take the remembered destination, clearing it so it applies once.
pub fn take() -> Option<&'static str> {
    #[cfg(target_arch = "wasm32")]
    {
        let s = storage()?;
        let v = s.get_item(KEY).ok().flatten();
        let _ = s.remove_item(KEY);
        return v.and_then(|v| ALLOWED.iter().copied().find(|a| *a == v));
    }
    #[allow(unreachable_code)]
    None
}
