// Profile-page panel for personal product API keys (`eqapi_live_*`), the keys
// an AI agent or script uses against `/api/products/*`. Not the org keys in
// `org_api_keys_panel` — those belong to a workspace and a different backend.
//
// Three flows:
//   - **Create**: name the key; the plaintext is shown once, next to the
//     prompt that points an agent at `/SKILL.md`.
//   - **List**: active keys with created / last-used dates, so a key in use
//     when it shouldn't be stands out.
//   - **Revoke**: per row. Revoked keys drop out of the list.
//
// Keys are a paid-plan feature. Free accounts see an upgrade link instead of
// the create form, but keep the list and revoke so a downgraded account can
// still clean up keys it minted earlier (the server refuses their calls).

use dioxus::prelude::*;
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::json;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct ProductKeyView {
    key_id: String,
    key_name: String,
    created_at: String,
    last_used_at: Option<String>,
}

// Only built by the wasm fetch helpers.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone, Deserialize)]
struct KeyList {
    keys: Vec<ProductKeyView>,
}

// The create route answers 200 with `success: false` for validation errors
// (bad name, too many keys), so every field but `success` is optional.
// Only built by the wasm fetch helpers.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone, Deserialize)]
struct CreateKeyResponse {
    success: bool,
    api_key: Option<String>,
    key_name: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct CreatedKey {
    name: String,
    api_key: String,
}

// Only built by the wasm fetch helpers.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Loading,
    Loaded(Vec<ProductKeyView>),
    Error(String),
}

#[component]
pub fn DeveloperApiKeysPanel(lang: Language, paid: bool) -> Element {
    let language = lang;
    let keys = use_signal(|| LoadState::Loading);
    let mut new_name = use_signal(String::new);
    let creating = use_signal(|| false);
    let mut created = use_signal(|| Option::<CreatedKey>::None);
    let create_error = use_signal(|| Option::<String>::None);
    let revoke_error = use_signal(|| Option::<String>::None);

    use_effect(move || {
        let mut keys = keys;
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                keys.set(load_keys().await);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut keys;
        }
    });

    let submit_create = move |_| {
        let name = new_name.read().trim().to_string();
        let mut keys = keys;
        let mut creating = creating;
        let mut created = created;
        let mut create_error = create_error;
        let mut new_name = new_name;
        if *creating.read() {
            return;
        }
        if name.is_empty() {
            create_error.set(Some(t(language, "dev_api_keys.error.name_required").to_string()));
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                creating.set(true);
                create_error.set(None);
                match create_key(&name).await {
                    Ok(key) => {
                        created.set(Some(key));
                        new_name.set(String::new());
                        keys.set(load_keys().await);
                    }
                    Err(e) => create_error.set(Some(e)),
                }
                creating.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (name, &mut keys, &mut creating, &mut created, &mut create_error, &mut new_name);
        }
    };

    let revoke = move |key_id: String| {
        let mut keys = keys;
        let mut revoke_error = revoke_error;
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                revoke_error.set(None);
                if let Err(e) = revoke_key(&key_id).await {
                    revoke_error.set(Some(e));
                    return;
                }
                keys.set(load_keys().await);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (key_id, &mut keys, &mut revoke_error);
        }
    };

    let origin = site_origin();
    let agent_prompt = format!(
        "{} {}/SKILL.md",
        t(language, "dev_api_keys.agent_prompt_prefix"),
        origin
    );
    let mcp_command = format!(
        "claude mcp add --transport http {} {}/mcp --header \"x-api-key: YOUR_KEY\"",
        mcp_server_name(),
        origin
    );

    rsx! {
        div { class: "card profile-section",
            h4 { class: "profile-section-title", { t(language, "dev_api_keys.title") } }
            p { class: "profile-section-body", { t(language, "dev_api_keys.body") } }

            if !paid {
                div { class: "eq-panel eq-panel--accent eq-panel--tight",
                    style: "padding: 0.85rem 1rem; margin: 0.6rem 0 0.4rem; display: flex; flex-wrap: wrap; gap: 0.8rem; align-items: center; justify-content: space-between;",
                    span { style: "font-size: 0.9rem;", { t(language, "dev_api_keys.paid_only") } }
                    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                    // Link {
                        // class: "btn btn-primary-custom",
                        // to: crate::app::Route::PricingRoute { lang: language },
                        // { t(language, "dev_api_keys.upgrade") }
                    // }
                }
            }

            if paid {
                div { style: "margin: 0.6rem 0 1rem; display: flex; flex-direction: column; gap: 0.8rem;",
                    div {
                        div { style: "font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.3rem;",
                            { t(language, "dev_api_keys.agent_prompt_label") }
                        }
                        pre {
                            style: "margin: 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; white-space: pre-wrap; word-break: break-all; font-size: 0.85rem; user-select: all;",
                            "{agent_prompt}"
                        }
                    }
                    div {
                        div { style: "font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.3rem;",
                            { t(language, "dev_api_keys.mcp_label") }
                        }
                        pre {
                            style: "margin: 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; white-space: pre-wrap; word-break: break-all; font-size: 0.85rem; user-select: all;",
                            "{mcp_command}"
                        }
                    }
                }

                form {
                    style: "display: flex; flex-wrap: wrap; gap: 0.6rem; align-items: end;",
                    onsubmit: move |evt| {
                        evt.prevent_default();
                        submit_create(());
                    },
                    label {
                        style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem; flex: 1 1 14rem;",
                        span { { t(language, "dev_api_keys.name_field") } }
                        input {
                            r#type: "text",
                            class: "form-control",
                            maxlength: "64",
                            placeholder: t(language, "dev_api_keys.name_placeholder"),
                            value: "{new_name}",
                            oninput: move |evt| new_name.set(evt.value()),
                        }
                    }
                    button {
                        class: "btn btn-primary-custom",
                        r#type: "submit",
                        disabled: *creating.read(),
                        if *creating.read() {
                            { t(language, "dev_api_keys.creating") }
                        } else {
                            { t(language, "dev_api_keys.create") }
                        }
                    }
                }
                if let Some(err) = create_error.read().clone() {
                    div { class: "eq-form-error", style: "font-size: 0.85rem; margin-top: 0.4rem;", "{err}" }
                }
            }

            if let Some(key) = created.read().clone() {
                div { class: "eq-panel eq-panel--accent eq-panel--tight",
                    style: "padding: 0.85rem 1rem; margin-top: 0.8rem;",
                    div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: baseline;",
                        strong { { format!("{} · {}", t(language, "dev_api_keys.created_title"), key.name) } }
                        button {
                            class: "btn btn-outline-custom",
                            style: "padding: 0.25rem 0.7rem; font-size: 0.78rem;",
                            onclick: move |_| created.set(None),
                            { t(language, "dev_api_keys.created_dismiss") }
                        }
                    }
                    p { style: "margin: 0.4rem 0; font-size: 0.85rem;",
                        { t(language, "dev_api_keys.created_warning") }
                    }
                    pre {
                        style: "margin: 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; overflow-x: auto; font-size: 0.85rem; user-select: all;",
                        "{key.api_key}"
                    }
                }
            }

            if let Some(err) = revoke_error.read().clone() {
                div { class: "eq-form-error", style: "font-size: 0.85rem; margin-top: 0.4rem;", "{err}" }
            }

            div { style: "margin-top: 1rem;",
                match keys.read().clone() {
                    LoadState::Loading => rsx! {
                        p { style: "margin: 0; color: var(--text-muted);", { t(language, "dev_api_keys.loading") } }
                    },
                    LoadState::Error(message) => rsx! {
                        div { class: "eq-form-error", "{message}" }
                    },
                    LoadState::Loaded(list) if list.is_empty() => rsx! {
                        p { style: "margin: 0; color: var(--text-muted);", { t(language, "dev_api_keys.empty") } }
                    },
                    LoadState::Loaded(list) => rsx! {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; font-size: 0.88rem;",
                                thead {
                                    tr {
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "dev_api_keys.col.name") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "dev_api_keys.col.created") } }
                                        th { style: "text-align: left; padding: 0.4rem 0.5rem;", { t(language, "dev_api_keys.col.last_used") } }
                                        th { style: "text-align: right; padding: 0.4rem 0.5rem;" }
                                    }
                                }
                                tbody {
                                    for key in list.into_iter() {
                                        {
                                            let row_key = key.key_id.clone();
                                            let key_id = key.key_id.clone();
                                            let created_cell = short_date(&key.created_at);
                                            let last_used_cell = key
                                                .last_used_at
                                                .as_deref()
                                                .map(short_datetime)
                                                .unwrap_or_else(|| t(language, "dev_api_keys.never_used").to_string());
                                            rsx! {
                                                tr { key: "{row_key}", style: "border-top: 1px solid var(--eq-line, rgba(255,255,255,0.08));",
                                                    td { style: "padding: 0.45rem 0.5rem;", "{key.key_name}" }
                                                    td { style: "padding: 0.45rem 0.5rem;", "{created_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem;", "{last_used_cell}" }
                                                    td { style: "padding: 0.45rem 0.5rem; text-align: right;",
                                                        button {
                                                            class: "btn btn-outline-custom",
                                                            style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                            onclick: move |_| revoke(key_id.clone()),
                                                            { t(language, "dev_api_keys.revoke") }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn load_keys() -> LoadState {
    match rest_json::<KeyList>("GET", "/api/products/keys", None).await {
        Ok(list) => LoadState::Loaded(list.keys),
        Err(e) => LoadState::Error(e),
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_key(name: &str) -> Result<CreatedKey, String> {
    let body = json!({ "key_name": name }).to_string();
    let resp: CreateKeyResponse = rest_json("POST", "/api/products/keys", Some(body)).await?;
    match (resp.success, resp.api_key) {
        (true, Some(api_key)) => Ok(CreatedKey {
            name: resp.key_name.unwrap_or_else(|| name.to_string()),
            api_key,
        }),
        _ => Err(resp.error.unwrap_or_else(|| "Could not create the key.".to_string())),
    }
}

#[cfg(target_arch = "wasm32")]
async fn revoke_key(key_id: &str) -> Result<(), String> {
    rest_text("DELETE", &format!("/api/products/keys/{}", key_id), None).await?;
    Ok(())
}

/// MCP server name for the connect command: the brand, lowercased and dashed
/// ("epochalquant", "agon-trade"). Matches the backend's `mcp::server_slug`;
/// the brand is written as the exact word so the rebrand script renames it.
fn mcp_server_name() -> String {
    "EpochalQuant".to_lowercase().replace(' ', "-")
}

/// The origin the page was served from, so the agent prompt names the site
/// the person is on (each brand has its own host).
fn site_origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(origin) = web_sys::window().and_then(|w| w.location().origin().ok()) {
            return origin;
        }
    }
    String::new()
}

/// "2026-05-15T12:34:56Z" → "2026-05-15".
fn short_date(iso: &str) -> String {
    if iso.len() >= 10 && iso.as_bytes().get(4) == Some(&b'-') {
        iso[..10].to_string()
    } else {
        iso.to_string()
    }
}

/// "2026-05-15T12:34:56Z" → "2026-05-15 12:34".
fn short_datetime(iso: &str) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &iso[..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_dates_slice_iso() {
        assert_eq!(short_date("2026-05-15T12:34:56Z"), "2026-05-15");
        assert_eq!(short_datetime("2026-05-15T12:34:56.123Z"), "2026-05-15 12:34");
        assert_eq!(short_datetime("garbage"), "garbage");
    }
}
