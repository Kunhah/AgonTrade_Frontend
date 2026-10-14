// In-workspace panel for managing SAML 2.0 SSO config under a given
// org. (Not to be confused with the platform-admin surface — this is
// the customer-facing self-serve UI for users holding the `Admin`
// role inside their own org.)
//
// Flow:
//   1. Customer's IT team starts at the prominent **SP metadata URL**
//      (read-only, computed server-side) which they download and
//      register on their IdP side.
//   2. IdP gives them an Entity ID, an SSO URL, optionally an SLO
//      URL, and an X.509 certificate. They paste those into the form.
//   3. They toggle `is_enabled` once both sides are in place; the
//      AuthnRequest + ACS handshake is now live.
//   4. They can edit, delete, or toggle off at any time.
//
// Upsert via PUT (full replace). The PATCH endpoint exists on the
// server but the UI benefit isn't worth the partial-payload
// complexity for a settings form that's already small.

use dioxus::prelude::*;
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::json;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct SamlConfig {
    #[allow(dead_code)]
    org_id: Option<String>,
    is_enabled: bool,
    idp_entity_id: String,
    idp_sso_url: String,
    idp_slo_url: Option<String>,
    idp_x509_certificate: String,
    name_id_format: String,
    attribute_mapping: Option<serde_json::Value>,
    sp_entity_id: String,
    sp_acs_url: String,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(Option<SamlConfig>),
    Error(String),
}

const DEFAULT_NAME_ID_FORMAT: &str =
    "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress";

#[component]
pub fn OrgSamlPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut state = use_signal(|| LoadState::Idle);

    let mut idp_entity_id = use_signal(String::new);
    let mut idp_sso_url = use_signal(String::new);
    let mut idp_slo_url = use_signal(String::new);
    let mut idp_x509_certificate = use_signal(String::new);
    let mut name_id_format =
        use_signal(|| DEFAULT_NAME_ID_FORMAT.to_string());
    let mut attribute_mapping = use_signal(|| "{}".to_string());
    let mut is_enabled = use_signal(|| false);

    let mut saving = use_signal(|| false);
    let mut save_message = use_signal(|| Option::<String>::None);
    let mut save_error = use_signal(|| Option::<String>::None);
    let mut sp_metadata_url = use_signal(String::new);

    let prefill = move |maybe_cfg: Option<SamlConfig>| {
        match maybe_cfg {
            Some(c) => {
                idp_entity_id.set(c.idp_entity_id);
                idp_sso_url.set(c.idp_sso_url);
                idp_slo_url.set(c.idp_slo_url.unwrap_or_default());
                idp_x509_certificate.set(c.idp_x509_certificate);
                name_id_format.set(c.name_id_format);
                attribute_mapping.set(
                    c.attribute_mapping
                        .as_ref()
                        .and_then(|v| serde_json::to_string_pretty(v).ok())
                        .unwrap_or_else(|| "{}".to_string()),
                );
                is_enabled.set(c.is_enabled);
                sp_metadata_url.set(format!(
                    "/api/orgs/{}/sso/saml/metadata.xml",
                    c.org_id.unwrap_or_default()
                ));
            }
            None => {
                // No config yet — leave form fields blank but seed
                // sensible defaults so the user has a quick start.
                idp_entity_id.set(String::new());
                idp_sso_url.set(String::new());
                idp_slo_url.set(String::new());
                idp_x509_certificate.set(String::new());
                name_id_format.set(DEFAULT_NAME_ID_FORMAT.to_string());
                attribute_mapping.set("{}".to_string());
                is_enabled.set(false);
                // sp_metadata_url stays from the load step where we
                // captured it from the URL path itself.
            }
        }
    };

    {
        let org_id = org_id.clone();
        use_effect(move || {
            let org_id = org_id.clone();
            let mut state = state;
            let mut prefill = prefill;
            let mut sp_metadata_url = sp_metadata_url;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    sp_metadata_url
                        .set(format!("/api/orgs/{}/sso/saml/metadata.xml", org_id));
                    match fetch_saml(&org_id).await {
                        Ok(Some(cfg)) => {
                            prefill(Some(cfg.clone()));
                            state.set(LoadState::Loaded(Some(cfg)));
                        }
                        Ok(None) => {
                            prefill(None);
                            state.set(LoadState::Loaded(None));
                        }
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, &mut state, &mut prefill, &mut sp_metadata_url);
            }
        });
    }

    let reload = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut state = state;
            let mut prefill = prefill;
            let mut save_message = save_message;
            let mut save_error = save_error;
            save_message.set(None);
            save_error.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_saml(&org_id).await {
                        Ok(Some(cfg)) => {
                            prefill(Some(cfg.clone()));
                            state.set(LoadState::Loaded(Some(cfg)));
                        }
                        Ok(None) => {
                            prefill(None);
                            state.set(LoadState::Loaded(None));
                        }
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, &mut state, &mut prefill);
            }
        }
    };

    let save = {
        let org_id = org_id.clone();
        move |_| {
            if *saving.read() {
                return;
            }
            let org_id = org_id.clone();
            let mut state = state;
            let mut saving = saving;
            let mut save_message = save_message;
            let mut save_error = save_error;
            let mut prefill = prefill;

            let body = match build_upsert_body(
                idp_entity_id.read().trim(),
                idp_sso_url.read().trim(),
                idp_slo_url.read().trim(),
                idp_x509_certificate.read().trim(),
                name_id_format.read().trim(),
                attribute_mapping.read().trim(),
                *is_enabled.read(),
            ) {
                Ok(body) => body,
                Err(err) => {
                    save_error.set(Some(err));
                    return;
                }
            };

            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    saving.set(true);
                    save_message.set(None);
                    save_error.set(None);
                    match save_saml(&org_id, body).await {
                        Ok(cfg) => {
                            prefill(Some(cfg.clone()));
                            state.set(LoadState::Loaded(Some(cfg)));
                            save_message.set(Some(
                                "SAML config saved. Use the SP metadata URL above on your IdP side, then toggle 'Enabled' once your side is registered."
                                    .to_string(),
                            ));
                        }
                        Err(e) => save_error.set(Some(e)),
                    }
                    saving.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    body,
                    &mut state,
                    &mut saving,
                    &mut save_message,
                    &mut save_error,
                    &mut prefill,
                );
            }
        }
    };

    let delete_config = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut state = state;
            let mut prefill = prefill;
            let mut save_message = save_message;
            let mut save_error = save_error;
            save_message.set(None);
            save_error.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    if let Err(e) = delete_saml(&org_id).await {
                        save_error.set(Some(e));
                        return;
                    }
                    prefill(None);
                    state.set(LoadState::Loaded(None));
                    save_message.set(Some(
                        "SAML config deleted. SSO login is disabled until a new config is saved.".to_string(),
                    ));
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    &mut state,
                    &mut prefill,
                    &mut save_message,
                    &mut save_error,
                );
            }
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 1rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "saml.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "saml.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "saml.help") }
            }

            // -- Step 1: SP metadata link
            div { class: "agon-panel agon-panel--tight",
                style: "padding: 0.7rem 0.9rem;",
                strong { style: "font-size: 0.9rem;", { t(language, "saml.sp_metadata_title") } }
                p { style: "margin: 0.3rem 0; font-size: 0.82rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                    { t(language, "saml.sp_metadata_help") }
                }
                a {
                    href: "{sp_metadata_url}",
                    target: "_blank",
                    rel: "noopener noreferrer",
                    style: "font-family: monospace; font-size: 0.85rem; word-break: break-all;",
                    "{sp_metadata_url}"
                }
            }

            // -- SP-initiated Single Logout. Visible only when an IdP
            //    config exists; the link hits /sso/saml/logout which
            //    returns the auto-submit form that POSTs a
            //    LogoutRequest to the IdP. After the IdP honors it the
            //    /sls endpoint clears our cookies and redirects to `/`.
            if let LoadState::Loaded(Some(_)) = state.read().clone() {
                div { class: "agon-panel agon-panel--tight",
                    style: "padding: 0.7rem 0.9rem;",
                    strong { style: "font-size: 0.9rem;", { t(language, "saml.slo_title") } }
                    p { style: "margin: 0.3rem 0; font-size: 0.82rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                        { t(language, "saml.slo_help") }
                    }
                    a {
                        class: "btn btn-outline-custom",
                        style: "display: inline-block; padding: 0.35rem 0.8rem; font-size: 0.85rem; margin-top: 0.3rem;",
                        href: "/api/orgs/{org_id}/sso/saml/logout?relay_state=/",
                        { t(language, "saml.slo_button") }
                    }
                }
            }

            match state.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "saml.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(maybe_cfg) => {
                    let has_config = maybe_cfg.is_some();
                    let sp_entity_id = maybe_cfg
                        .as_ref()
                        .map(|c| c.sp_entity_id.clone())
                        .unwrap_or_default();
                    let sp_acs_url = maybe_cfg
                        .as_ref()
                        .map(|c| c.sp_acs_url.clone())
                        .unwrap_or_default();
                    rsx! {
                        // -- Read-only SP identifiers (computed server-side
                        //    from SAML_ISSUER_BASE_URL + org_id)
                        if has_config {
                            div { style: "display: grid; grid-template-columns: max-content 1fr; gap: 0.3rem 0.7rem; font-size: 0.82rem;",
                                span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                    { t(language, "saml.sp_entity_id") }
                                }
                                code { style: "word-break: break-all;", "{sp_entity_id}" }
                                span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                    { t(language, "saml.sp_acs_url") }
                                }
                                code { style: "word-break: break-all;", "{sp_acs_url}" }
                            }
                        }

                        form {
                            style: "display: grid; gap: 0.85rem;",
                            onsubmit: move |evt| {
                                evt.prevent_default();
                                save(());
                            },

                            SamlTextField {
                                label_key: "saml.idp_entity_id",
                                placeholder_key: "saml.idp_entity_id_placeholder",
                                value: idp_entity_id,
                                lang: language,
                            }
                            SamlTextField {
                                label_key: "saml.idp_sso_url",
                                placeholder_key: "saml.idp_sso_url_placeholder",
                                value: idp_sso_url,
                                lang: language,
                            }
                            SamlTextField {
                                label_key: "saml.idp_slo_url",
                                placeholder_key: "saml.idp_slo_url_placeholder",
                                value: idp_slo_url,
                                lang: language,
                            }

                            label {
                                style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                                span { { t(language, "saml.idp_x509_certificate") } }
                                textarea {
                                    class: "form-control",
                                    style: "font-family: monospace; font-size: 0.78rem; min-height: 120px;",
                                    placeholder: "-----BEGIN CERTIFICATE-----\nMIID...\n-----END CERTIFICATE-----",
                                    value: "{idp_x509_certificate}",
                                    oninput: move |evt| idp_x509_certificate.set(evt.value()),
                                }
                            }

                            SamlTextField {
                                label_key: "saml.name_id_format",
                                placeholder_key: "saml.name_id_format_placeholder",
                                value: name_id_format,
                                lang: language,
                            }

                            label {
                                style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                                span { { t(language, "saml.attribute_mapping") } }
                                textarea {
                                    class: "form-control",
                                    style: "font-family: monospace; font-size: 0.8rem; min-height: 90px;",
                                    placeholder: "{{\n  \"email\": \"http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress\"\n}}",
                                    value: "{attribute_mapping}",
                                    oninput: move |evt| attribute_mapping.set(evt.value()),
                                }
                                span { style: "font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                    { t(language, "saml.attribute_mapping_help") }
                                }
                            }

                            label {
                                style: "display: flex; gap: 0.5rem; align-items: center; font-size: 0.9rem;",
                                input {
                                    r#type: "checkbox",
                                    checked: *is_enabled.read(),
                                    oninput: move |evt| is_enabled.set(evt.value() == "true"),
                                }
                                span { { t(language, "saml.is_enabled") } }
                            }

                            div { style: "display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap;",
                                button {
                                    class: "btn btn-primary-custom",
                                    r#type: "submit",
                                    style: "padding: 0.55rem 1rem;",
                                    disabled: *saving.read(),
                                    if *saving.read() {
                                        { t(language, "saml.saving") }
                                    } else if has_config {
                                        { t(language, "saml.save") }
                                    } else {
                                        { t(language, "saml.create") }
                                    }
                                }
                                if has_config {
                                    button {
                                        class: "btn btn-outline-custom",
                                        r#type: "button",
                                        style: "padding: 0.55rem 1rem;",
                                        onclick: delete_config,
                                        { t(language, "saml.delete") }
                                    }
                                }
                                if let Some(msg) = save_message.read().clone() {
                                    span { style: "font-size: 0.85rem; color: var(--agon-mint, #9ef8c7);", "{msg}" }
                                }
                            }
                            if let Some(err) = save_error.read().clone() {
                                div { class: "agon-form-error", "{err}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SamlTextField(
    label_key: &'static str,
    placeholder_key: &'static str,
    value: Signal<String>,
    lang: Language,
) -> Element {
    let mut value = value;
    let language = lang;
    rsx! {
        label {
            style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
            span { { t(language, label_key) } }
            input {
                r#type: "text",
                class: "form-control",
                placeholder: t(language, placeholder_key),
                value: "{value}",
                oninput: move |evt| value.set(evt.value()),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_saml(org_id: &str) -> Result<Option<SamlConfig>, String> {
    // The server returns 404 when no config exists; map that to None
    // so the form renders in "create" mode rather than throwing.
    match rest_json::<SamlConfig>(
        "GET",
        &format!("/api/orgs/{}/sso/saml", org_id),
        None,
    )
    .await
    {
        Ok(cfg) => Ok(Some(cfg)),
        Err(msg) if msg.contains("404") || msg.to_lowercase().contains("not found") => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_saml(_org_id: &str) -> Result<Option<SamlConfig>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn save_saml(org_id: &str, body: serde_json::Value) -> Result<SamlConfig, String> {
    rest_json(
        "PUT",
        &format!("/api/orgs/{}/sso/saml", org_id),
        Some(body.to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_saml(_org_id: &str, _body: serde_json::Value) -> Result<SamlConfig, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_saml(org_id: &str) -> Result<(), String> {
    let _ = rest_text(
        "DELETE",
        &format!("/api/orgs/{}/sso/saml", org_id),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_saml(_org_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

/// Build the JSON body for `PUT /api/orgs/{org}/sso/saml`. Returns a
/// localized-ish error message when something the server is *certain*
/// to reject is wrong on the client side — empty cert, blank entity
/// id, mapping isn't valid JSON. The server still does the strict
/// validation; this just shortens the round-trip for common typos.
pub(crate) fn build_upsert_body(
    idp_entity_id: &str,
    idp_sso_url: &str,
    idp_slo_url: &str,
    idp_x509_certificate: &str,
    name_id_format: &str,
    attribute_mapping_raw: &str,
    is_enabled: bool,
) -> Result<serde_json::Value, String> {
    if idp_entity_id.is_empty() {
        return Err("IdP entity ID is required.".into());
    }
    if idp_sso_url.is_empty() {
        return Err("IdP SSO URL is required.".into());
    }
    if !idp_sso_url.starts_with("https://") {
        return Err("IdP SSO URL must use https://.".into());
    }
    if !idp_slo_url.is_empty() && !idp_slo_url.starts_with("https://") {
        return Err("IdP SLO URL must use https:// (or leave blank).".into());
    }
    if idp_x509_certificate.is_empty() {
        return Err("IdP X.509 certificate is required.".into());
    }
    if !idp_x509_certificate.contains("BEGIN CERTIFICATE") {
        return Err(
            "Certificate must be PEM-encoded (paste the entire -----BEGIN CERTIFICATE----- block)."
                .into(),
        );
    }

    let mapping: serde_json::Value = if attribute_mapping_raw.trim().is_empty() {
        serde_json::json!({})
    } else {
        match serde_json::from_str::<serde_json::Value>(attribute_mapping_raw) {
            Ok(v @ serde_json::Value::Object(_)) => v,
            Ok(_) => return Err("Attribute mapping must be a JSON object.".into()),
            Err(e) => return Err(format!("Attribute mapping isn't valid JSON: {e}")),
        }
    };

    let name_id = if name_id_format.is_empty() {
        DEFAULT_NAME_ID_FORMAT.to_string()
    } else {
        name_id_format.to_string()
    };

    let mut body = serde_json::Map::new();
    body.insert(
        "idp_entity_id".into(),
        serde_json::Value::String(idp_entity_id.to_string()),
    );
    body.insert(
        "idp_sso_url".into(),
        serde_json::Value::String(idp_sso_url.to_string()),
    );
    if !idp_slo_url.is_empty() {
        body.insert(
            "idp_slo_url".into(),
            serde_json::Value::String(idp_slo_url.to_string()),
        );
    }
    body.insert(
        "idp_x509_certificate".into(),
        serde_json::Value::String(idp_x509_certificate.to_string()),
    );
    body.insert("name_id_format".into(), serde_json::Value::String(name_id));
    body.insert("attribute_mapping".into(), mapping);
    body.insert("is_enabled".into(), serde_json::Value::Bool(is_enabled));
    Ok(serde_json::Value::Object(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PEM: &str =
        "-----BEGIN CERTIFICATE-----\nMIIBAJ...\n-----END CERTIFICATE-----";

    #[test]
    fn build_upsert_body_rejects_blank_entity_id() {
        let err = build_upsert_body("", "https://idp/sso", "", VALID_PEM, "", "{}", false).unwrap_err();
        assert!(err.to_lowercase().contains("entity id"));
    }

    #[test]
    fn build_upsert_body_rejects_blank_sso_url() {
        let err = build_upsert_body("urn:idp", "", "", VALID_PEM, "", "{}", false).unwrap_err();
        assert!(err.to_lowercase().contains("sso url"));
    }

    #[test]
    fn build_upsert_body_rejects_non_https_sso_url() {
        let err =
            build_upsert_body("urn:idp", "http://idp/sso", "", VALID_PEM, "", "{}", false)
                .unwrap_err();
        assert!(err.contains("https"));
    }

    #[test]
    fn build_upsert_body_rejects_non_https_slo_url_when_set() {
        let err = build_upsert_body(
            "urn:idp",
            "https://idp/sso",
            "http://idp/slo",
            VALID_PEM,
            "",
            "{}",
            false,
        )
        .unwrap_err();
        assert!(err.contains("https"));
    }

    #[test]
    fn build_upsert_body_allows_blank_slo_url() {
        let v = build_upsert_body("urn:idp", "https://idp/sso", "", VALID_PEM, "", "{}", false)
            .unwrap();
        assert!(v.get("idp_slo_url").is_none(), "blank SLO should be omitted from body");
    }

    #[test]
    fn build_upsert_body_rejects_missing_cert() {
        let err = build_upsert_body("urn:idp", "https://idp/sso", "", "", "", "{}", false).unwrap_err();
        assert!(err.to_lowercase().contains("certificate"));
    }

    #[test]
    fn build_upsert_body_rejects_cert_without_pem_markers() {
        let err = build_upsert_body(
            "urn:idp",
            "https://idp/sso",
            "",
            "MIIBAJ...not pem",
            "",
            "{}",
            false,
        )
        .unwrap_err();
        assert!(err.to_lowercase().contains("pem"));
    }

    #[test]
    fn build_upsert_body_rejects_invalid_mapping_json() {
        let err = build_upsert_body(
            "urn:idp",
            "https://idp/sso",
            "",
            VALID_PEM,
            "",
            "not json at all",
            false,
        )
        .unwrap_err();
        assert!(err.to_lowercase().contains("json"));
    }

    #[test]
    fn build_upsert_body_rejects_non_object_mapping() {
        let err = build_upsert_body(
            "urn:idp",
            "https://idp/sso",
            "",
            VALID_PEM,
            "",
            "[\"not\", \"an object\"]",
            false,
        )
        .unwrap_err();
        assert!(err.to_lowercase().contains("object"));
    }

    #[test]
    fn build_upsert_body_supplies_default_name_id_format_when_blank() {
        let v =
            build_upsert_body("urn:idp", "https://idp/sso", "", VALID_PEM, "", "{}", false).unwrap();
        assert_eq!(
            v.get("name_id_format").and_then(|v| v.as_str()),
            Some(DEFAULT_NAME_ID_FORMAT)
        );
    }

    #[test]
    fn build_upsert_body_serializes_full_record() {
        let v = build_upsert_body(
            "urn:idp",
            "https://idp/sso",
            "https://idp/slo",
            VALID_PEM,
            "urn:custom:nameid",
            r#"{"email": "claims.email"}"#,
            true,
        )
        .unwrap();
        assert_eq!(v["idp_entity_id"], "urn:idp");
        assert_eq!(v["idp_sso_url"], "https://idp/sso");
        assert_eq!(v["idp_slo_url"], "https://idp/slo");
        assert!(v["idp_x509_certificate"].as_str().unwrap().contains("BEGIN CERTIFICATE"));
        assert_eq!(v["name_id_format"], "urn:custom:nameid");
        assert_eq!(v["attribute_mapping"]["email"], "claims.email");
        assert_eq!(v["is_enabled"], true);
    }

    #[test]
    fn build_upsert_body_blank_mapping_becomes_empty_object() {
        let v =
            build_upsert_body("urn:idp", "https://idp/sso", "", VALID_PEM, "", "   ", false).unwrap();
        assert_eq!(v["attribute_mapping"], serde_json::json!({}));
    }
}
