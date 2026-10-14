// In-workspace panel for managing API keys under a given org. (Not
// to be confused with the platform-admin surface — this is the
// customer-facing self-serve UI for users holding the `Admin` role
// inside their own org.)
//
// Three flows in one panel:
//   - **List**: paginated table of (label, prefix, created, last_used,
//     status). Revoke action per row for non-revoked keys.
//   - **Create**: simple form (label + optional ISO expiry). On
//     success we *one-time* display the plaintext key with a copy-to-
//     clipboard helper and a clear warning that the value never
//     appears again.
//   - **Refresh**: explicit "Reload" button + soft auto-refresh on
//     create/revoke success so the list stays current without
//     polling.

use dioxus::prelude::*;
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::json;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

// We deserialize IDs + timestamps as plain strings — the frontend
// only needs to display them, and avoiding `uuid` + `chrono` in the
// WASM bundle keeps the page weight down. ISO-8601 strings slice
// cleanly: the first 10 chars are "YYYY-MM-DD".

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct ApiKeyView {
    key_id: String,
    prefix: String,
    label: Option<String>,
    created_at: String,
    last_used_at: Option<String>,
    expires_at: Option<String>,
    revoked_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CreatedApiKey {
    #[allow(dead_code)]
    key_id: String,
    prefix: String,
    label: Option<String>,
    api_key: String,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(Vec<ApiKeyView>),
    Error(String),
}

#[component]
pub fn OrgApiKeysPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut keys = use_signal(|| LoadState::Idle);
    let mut new_label = use_signal(String::new);
    let mut new_expiry = use_signal(String::new);
    let mut creating = use_signal(|| false);
    let mut created_plaintext = use_signal(|| Option::<CreatedApiKey>::None);
    let mut create_error = use_signal(|| Option::<String>::None);
    let mut revoke_error = use_signal(|| Option::<String>::None);

    // Trigger an initial load on mount.
    {
        let org_id = org_id.clone();
        let keys_signal = keys;
        use_effect(move || {
            let org_id = org_id.clone();
            let mut keys = keys_signal;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    keys.set(LoadState::Loading);
                    match fetch_keys(&org_id).await {
                        Ok(list) => keys.set(LoadState::Loaded(list)),
                        Err(e) => keys.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = org_id;
                let _ = &mut keys;
            }
        });
    }

    let reload = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut keys = keys;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    keys.set(LoadState::Loading);
                    match fetch_keys(&org_id).await {
                        Ok(list) => keys.set(LoadState::Loaded(list)),
                        Err(e) => keys.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = org_id;
                let _ = &mut keys;
            }
        }
    };

    let submit_create = {
        let org_id = org_id.clone();
        move |_| {
            let label = new_label.read().trim().to_string();
            let expiry_raw = new_expiry.read().trim().to_string();
            let org_id = org_id.clone();
            let mut keys = keys;
            let mut creating = creating;
            let mut created_plaintext = created_plaintext;
            let mut create_error = create_error;
            let mut new_label = new_label;
            let mut new_expiry = new_expiry;
            if *creating.read() {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    creating.set(true);
                    create_error.set(None);
                    match issue_key(&org_id, label, expiry_raw).await {
                        Ok(new_key) => {
                            created_plaintext.set(Some(new_key));
                            new_label.set(String::new());
                            new_expiry.set(String::new());
                            // Soft refresh — show the new key immediately.
                            if let Ok(list) = fetch_keys(&org_id).await {
                                keys.set(LoadState::Loaded(list));
                            }
                        }
                        Err(e) => create_error.set(Some(e)),
                    }
                    creating.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (label, expiry_raw, org_id, &mut keys, &mut creating, &mut created_plaintext, &mut create_error, &mut new_label, &mut new_expiry);
            }
        }
    };

    let dismiss_plaintext = move |_| {
        created_plaintext.set(None);
    };

    let revoke = {
        let org_id = org_id.clone();
        move |key_id: String| {
            let org_id = org_id.clone();
            let mut keys = keys;
            let mut revoke_error = revoke_error;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    revoke_error.set(None);
                    if let Err(e) = revoke_key(&org_id, &key_id).await {
                        revoke_error.set(Some(e));
                        return;
                    }
                    if let Ok(list) = fetch_keys(&org_id).await {
                        keys.set(LoadState::Loaded(list));
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, key_id, &mut keys, &mut revoke_error);
            }
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 1rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "api_keys.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "api_keys.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "api_keys.help") }
            }

            // -- Create form
            form {
                style: "display: grid; grid-template-columns: 2fr 1fr auto; gap: 0.6rem; align-items: end;",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    submit_create(());
                },
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "api_keys.label_field") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: t(language, "api_keys.label_placeholder"),
                        value: "{new_label}",
                        oninput: move |evt| new_label.set(evt.value()),
                    }
                }
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "api_keys.expiry_field") } }
                    input {
                        r#type: "datetime-local",
                        class: "form-control",
                        value: "{new_expiry}",
                        oninput: move |evt| new_expiry.set(evt.value()),
                    }
                }
                button {
                    class: "btn btn-primary-custom",
                    r#type: "submit",
                    style: "padding: 0.55rem 1rem;",
                    disabled: *creating.read(),
                    if *creating.read() {
                        { t(language, "api_keys.creating") }
                    } else {
                        { t(language, "api_keys.create") }
                    }
                }
            }
            if let Some(err) = create_error.read().clone() {
                div { class: "agon-form-error", style: "font-size: 0.85rem;", "{err}" }
            }

            // -- One-time plaintext disclosure
            if let Some(created) = created_plaintext.read().clone() {
                div { class: "agon-panel agon-panel--accent agon-panel--tight",
                    style: "padding: 0.85rem 1rem;",
                    div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: baseline;",
                        strong { { t(language, "api_keys.created_title") } }
                        button {
                            class: "btn btn-outline-custom",
                            style: "padding: 0.25rem 0.7rem; font-size: 0.78rem;",
                            onclick: dismiss_plaintext,
                            { t(language, "api_keys.created_dismiss") }
                        }
                    }
                    p { style: "margin: 0.4rem 0; font-size: 0.85rem;",
                        { t(language, "api_keys.created_warning") }
                    }
                    pre {
                        style: "margin: 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; overflow-x: auto; font-size: 0.85rem;",
                        "{created.api_key}"
                    }
                    p { style: "margin: 0.4rem 0 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { format!("{}: {} · {}: {}",
                            t(language, "api_keys.label_field"),
                            created.label.unwrap_or_else(|| "—".into()),
                            t(language, "api_keys.prefix"),
                            created.prefix,
                        ) }
                    }
                }
            }

            if let Some(err) = revoke_error.read().clone() {
                div { class: "agon-form-error", style: "font-size: 0.85rem;", "{err}" }
            }

            // -- Listing
            match keys.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "api_keys.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(list) if list.is_empty() => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "api_keys.empty") }
                    }
                },
                LoadState::Loaded(list) => {
                    rsx! {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; font-size: 0.88rem;",
                                thead {
                                    tr {
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "api_keys.col.label") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "api_keys.col.prefix") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "api_keys.col.created") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "api_keys.col.last_used") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "api_keys.col.status") } }
                                        th { style: "text-align: right; padding: 0.4rem 0.5rem;" }
                                    }
                                }
                                tbody {
                                    for key in list.into_iter() {
                                        {
                                            let key_id = key.key_id.clone();
                                            let key_id_for_button = key.key_id.clone();
                                            let is_revoked = key.revoked_at.is_some();
                                            let is_expired = key
                                                .expires_at
                                                .as_deref()
                                                .map(is_past_iso)
                                                .unwrap_or(false);
                                            let status_label = if is_revoked {
                                                t(language, "api_keys.status.revoked").to_string()
                                            } else if is_expired {
                                                t(language, "api_keys.status.expired").to_string()
                                            } else {
                                                t(language, "api_keys.status.active").to_string()
                                            };
                                            let label_cell = key.label.clone().unwrap_or_else(|| "—".into());
                                            let prefix_cell = format!("eq_live_{}…", key.prefix);
                                            let created_cell = short_date(&key.created_at);
                                            let last_used_cell = key
                                                .last_used_at
                                                .as_deref()
                                                .map(short_datetime)
                                                .unwrap_or_else(|| "—".into());
                                            let revoke = revoke.clone();
                                            rsx! {
                                                tr { key: "{key_id}", style: "border-top: 1px solid var(--agon-line, rgba(255,255,255,0.08));",
                                                    td { style: "padding: 0.45rem 0.5rem;", "{label_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem; font-family: monospace;", "{prefix_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem;", "{created_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem;", "{last_used_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem;", "{status_label}" }
                                                    td { style: "padding: 0.45rem 0.5rem; text-align: right;",
                                                        if !is_revoked {
                                                            button {
                                                                class: "btn btn-outline-custom",
                                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                                onclick: move |_| revoke.clone()(key_id_for_button.clone()),
                                                                { t(language, "api_keys.revoke") }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_keys(org_id: &str) -> Result<Vec<ApiKeyView>, String> {
    rest_json("GET", &format!("/api/orgs/{}/api-keys", org_id), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_keys(_org_id: &str) -> Result<Vec<ApiKeyView>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn issue_key(
    org_id: &str,
    label: String,
    expiry_local: String,
) -> Result<CreatedApiKey, String> {
    // datetime-local gives us "2027-01-01T00:00" without a zone. We
    // append Z so the server reads it as UTC, which matches the
    // `DateTime<Utc>` column on the server side.
    let expires_at = if expiry_local.is_empty() {
        None
    } else {
        Some(format!("{}:00Z", expiry_local))
    };
    let body = json!({
        "label": if label.is_empty() { None } else { Some(label) },
        "expires_at": expires_at,
    });
    rest_json(
        "POST",
        &format!("/api/orgs/{}/api-keys", org_id),
        Some(body.to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn issue_key(
    _org_id: &str,
    _label: String,
    _expiry_local: String,
) -> Result<CreatedApiKey, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_key(org_id: &str, key_id: &str) -> Result<(), String> {
    let _ = rest_text(
        "DELETE",
        &format!("/api/orgs/{}/api-keys/{}", org_id, key_id),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_key(_org_id: &str, _key_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

/// First 10 chars of an ISO-8601 timestamp ("2026-05-15"); falls back
/// to the raw input if it's shorter / not a recognizable ISO date.
fn short_date(iso: &str) -> String {
    if iso.len() >= 10 && iso.as_bytes().get(4) == Some(&b'-') {
        iso[..10].to_string()
    } else {
        iso.to_string()
    }
}

/// First 16 chars + space replacement: "2026-05-15T12:30" → "2026-05-15 12:30".
fn short_datetime(iso: &str) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &iso[..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

/// Naive "is this ISO timestamp in the past?" — pure string compare
/// works for any pair of well-formed ISO-8601 strings since they sort
/// chronologically. We get a current-time string via `web_sys::Date`
/// on wasm; on non-wasm the answer is always `false` (the page won't
/// render outside the browser anyway, so the value doesn't matter).
fn is_past_iso(iso: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let now_ms = js_sys::Date::now();
        let now_iso = iso_from_unix_ms(now_ms as i64);
        return iso.cmp(&now_iso) == std::cmp::Ordering::Less;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = iso;
        false
    }
}

#[cfg(target_arch = "wasm32")]
fn iso_from_unix_ms(_ms: i64) -> String {
    // js_sys::Date::new_0().to_iso_string() gives us a JsString in
    // ISO-8601 UTC ("YYYY-MM-DDTHH:MM:SS.sssZ").
    js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_date_slices_iso() {
        assert_eq!(short_date("2026-05-15T12:34:56Z"), "2026-05-15");
        assert_eq!(short_date("2026-05-15"), "2026-05-15");
    }

    #[test]
    fn short_date_passes_through_unknown_shapes() {
        assert_eq!(short_date(""), "");
        assert_eq!(short_date("garbage"), "garbage");
    }

    #[test]
    fn short_datetime_format() {
        assert_eq!(
            short_datetime("2026-05-15T12:34:56Z"),
            "2026-05-15 12:34"
        );
        assert_eq!(short_datetime("nope"), "nope");
    }
}
