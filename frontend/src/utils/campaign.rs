//! Campaign landing beacon.
//!
//! A tracked marketing link (`/l/{code}`) counts a *click* server-side when it
//! serves the 302, then forwards the visitor to the campaign target carrying
//! `?eqref={code}`. A click is only a redirect we handed out: bots, link
//! previewers and loads the visitor abandons mid-flight all produce one and
//! never render anything. This module posts the other half of the pair — a
//! *landing* — once the SPA has actually mounted on the target page, so the
//! admin dashboard can report how many real people reached the page and
//! measure conversion against that instead of against raw clicks.
//!
//! The beacon is fire-and-forget: it never blocks a render, never surfaces an
//! error to the visitor, and is deduplicated per browsing session so a reload
//! does not inflate a campaign's arrivals.

/// `localStorage` key holding this browser's opaque visitor id.
#[cfg(target_arch = "wasm32")]
const VISITOR_KEY: &str = "agon_vid";
/// `sessionStorage` key prefix marking a landing already reported this session.
#[cfg(target_arch = "wasm32")]
const REPORTED_PREFIX: &str = "agon_landed:";

/// Report a campaign landing for the current page, if this page view belongs to
/// a tracked link. Safe to call on every mount: it resolves the code, drops out
/// when there is none, and suppresses duplicates for the rest of the session.
#[cfg(target_arch = "wasm32")]
pub fn report_landing() {
    use wasm_bindgen_futures::spawn_local;

    let Some(code) = campaign_code() else {
        return;
    };
    let path = current_path();
    // One arrival per (code, path) per session. A landing answers "did a person
    // reach this page", so re-counting the same person re-reading the same page
    // would overstate reach and depress the conversion rate computed from it.
    let dedupe_key = format!("{REPORTED_PREFIX}{code}:{path}");
    if session_flag_is_set(&dedupe_key) {
        return;
    }
    set_session_flag(&dedupe_key);

    let visitor = visitor_id();
    spawn_local(async move {
        let body = serde_json::json!({
            "code": code,
            "path": path,
            "visitor": visitor,
        })
        .to_string();
        // Telemetry: a failure here must be invisible to the visitor.
        let _ = crate::utils::http::rest_text(
            "POST",
            "/api/public/marketing-links/landing",
            Some(body),
        )
        .await;
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn report_landing() {}

/// The tracked-link code for this page view. The `eqref` query parameter is the
/// authority — it is attached by the redirect itself, so it identifies *this*
/// arrival. The `agon_ref` cookie is the fallback for in-app navigation after the
/// first hop, where the parameter has been dropped from the URL but the visitor
/// is still on the campaign we attributed them to.
#[cfg(target_arch = "wasm32")]
fn campaign_code() -> Option<String> {
    let raw = query_param("eqref").or_else(|| crate::utils::http::get_cookie("agon_ref"))?;
    let code: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(40)
        .collect();
    (3..=40).contains(&code.len()).then_some(code)
}

#[cfg(target_arch = "wasm32")]
fn query_param(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(key).filter(|value| !value.trim().is_empty())
}

#[cfg(target_arch = "wasm32")]
fn current_path() -> String {
    web_sys::window()
        .and_then(|window| window.location().pathname().ok())
        .unwrap_or_else(|| "/".to_string())
}

/// A stable, opaque per-browser id. Counting unique arrivals by browser rather
/// than by IP keeps carrier NAT and shared office networks from collapsing many
/// real visitors into one. It carries no personal data and is never used for
/// anything but deduplicating arrival counts.
#[cfg(target_arch = "wasm32")]
fn visitor_id() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    if let Ok(Some(existing)) = storage.get_item(VISITOR_KEY) {
        if !existing.trim().is_empty() {
            return Some(existing);
        }
    }
    let minted = mint_visitor_id();
    // A blocked or full storage is not an error worth reporting: the backend
    // falls back to counting unique arrivals by IP.
    let _ = storage.set_item(VISITOR_KEY, &minted);
    Some(minted)
}

#[cfg(target_arch = "wasm32")]
fn session_flag_is_set(key: &str) -> bool {
    web_sys::window()
        .and_then(|window| window.session_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key).ok().flatten())
        .is_some()
}

#[cfg(target_arch = "wasm32")]
fn set_session_flag(key: &str) {
    if let Some(storage) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) {
        let _ = storage.set_item(key, "1");
    }
}

/// Mint an opaque arrival-dedup token. This is not a security value and is
/// never treated as one — it only has to be unlikely to collide across the
/// browsers hitting one campaign, so a timestamp plus two random draws is
/// enough and avoids pulling in the `Crypto` web-sys feature.
#[cfg(target_arch = "wasm32")]
fn mint_visitor_id() -> String {
    let now = js_sys::Date::now() as u64;
    let a = (js_sys::Math::random() * u32::MAX as f64) as u32;
    let b = (js_sys::Math::random() * u32::MAX as f64) as u32;
    format!("{now:x}{a:08x}{b:08x}")
}
