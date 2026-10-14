// In-workspace panel for managing white-label branding under a given
// org. (Not to be confused with the platform-admin surface — this is
// the customer-facing self-serve UI for users holding the `Admin`
// role inside their own org.)
//
// Loads /api/orgs/{org}/branding on mount, lets the org Admin edit
// brand name, accent + secondary colors, logo + favicon URLs, and
// theme mode, then PUTs the merged patch back. JSON `null` vs missing
// semantics are surfaced via per-field "Clear" buttons — empty inputs
// without an explicit clear are treated as "leave alone."

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
struct Branding {
    org_id: Option<String>,
    brand_name: Option<String>,
    accent_color: Option<String>,
    secondary_color: Option<String>,
    logo_url: Option<String>,
    favicon_url: Option<String>,
    theme_mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(Branding),
    Error(String),
}

#[component]
pub fn OrgBrandingPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut state = use_signal(|| LoadState::Idle);

    // Edit-form signals — populated from the loaded record. An empty
    // string means "leave alone" on submit. A field is explicitly
    // cleared (sent as JSON null) via its "Clear" toggle.
    let mut brand_name = use_signal(String::new);
    let mut accent_color = use_signal(String::new);
    let mut secondary_color = use_signal(String::new);
    let mut logo_url = use_signal(String::new);
    let mut favicon_url = use_signal(String::new);
    let mut theme_mode = use_signal(String::new);
    let mut clear_brand_name = use_signal(|| false);
    let mut clear_accent_color = use_signal(|| false);
    let mut clear_secondary_color = use_signal(|| false);
    let mut clear_logo_url = use_signal(|| false);
    let mut clear_favicon_url = use_signal(|| false);
    let mut clear_theme_mode = use_signal(|| false);

    let mut saving = use_signal(|| false);
    let mut save_message = use_signal(|| Option::<String>::None);
    let mut save_error = use_signal(|| Option::<String>::None);

    let prefill = move |b: Branding| {
        brand_name.set(b.brand_name.clone().unwrap_or_default());
        accent_color.set(b.accent_color.clone().unwrap_or_default());
        secondary_color.set(b.secondary_color.clone().unwrap_or_default());
        logo_url.set(b.logo_url.clone().unwrap_or_default());
        favicon_url.set(b.favicon_url.clone().unwrap_or_default());
        theme_mode.set(b.theme_mode.clone().unwrap_or_default());
        clear_brand_name.set(false);
        clear_accent_color.set(false);
        clear_secondary_color.set(false);
        clear_logo_url.set(false);
        clear_favicon_url.set(false);
        clear_theme_mode.set(false);
    };

    {
        let org_id = org_id.clone();
        use_effect(move || {
            let org_id = org_id.clone();
            let mut state = state;
            let mut prefill = prefill;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_branding(&org_id).await {
                        Ok(b) => {
                            prefill(b.clone());
                            state.set(LoadState::Loaded(b));
                        }
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, &mut state, &mut prefill);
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
                    match fetch_branding(&org_id).await {
                        Ok(b) => {
                            prefill(b.clone());
                            state.set(LoadState::Loaded(b));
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

            // Build the patch payload. Three states per field:
            // - clear toggle on → send JSON null
            // - clear toggle off and input non-empty → send value
            // - both off → omit field (leave alone server-side)
            let body = build_patch(
                &brand_name.read(),
                *clear_brand_name.read(),
                &accent_color.read(),
                *clear_accent_color.read(),
                &secondary_color.read(),
                *clear_secondary_color.read(),
                &logo_url.read(),
                *clear_logo_url.read(),
                &favicon_url.read(),
                *clear_favicon_url.read(),
                &theme_mode.read(),
                *clear_theme_mode.read(),
            );

            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    saving.set(true);
                    save_message.set(None);
                    save_error.set(None);
                    match save_branding(&org_id, body).await {
                        Ok(b) => {
                            prefill(b.clone());
                            state.set(LoadState::Loaded(b));
                            save_message.set(Some(
                                "Branding saved. Refresh any open tabs to see new colors.".to_string(),
                            ));
                        }
                        Err(e) => save_error.set(Some(e)),
                    }
                    saving.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, body, &mut state, &mut saving, &mut save_message, &mut save_error, &mut prefill);
            }
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 1rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "branding.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "branding.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "branding.help") }
            }

            match state.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "branding.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(_current) => rsx! {
                    form {
                        style: "display: grid; gap: 0.85rem;",
                        onsubmit: move |evt| {
                            evt.prevent_default();
                            save(());
                        },

                        // Brand name
                        BrandingTextField {
                            label_key: "branding.brand_name",
                            placeholder_key: "branding.brand_name_placeholder",
                            value: brand_name,
                            clear: clear_brand_name,
                            lang: language,
                        }

                        // Accent color
                        BrandingColorField {
                            label_key: "branding.accent_color",
                            value: accent_color,
                            clear: clear_accent_color,
                            lang: language,
                        }

                        // Secondary color
                        BrandingColorField {
                            label_key: "branding.secondary_color",
                            value: secondary_color,
                            clear: clear_secondary_color,
                            lang: language,
                        }

                        // Logo URL
                        BrandingTextField {
                            label_key: "branding.logo_url",
                            placeholder_key: "branding.logo_url_placeholder",
                            value: logo_url,
                            clear: clear_logo_url,
                            lang: language,
                        }

                        // Favicon URL
                        BrandingTextField {
                            label_key: "branding.favicon_url",
                            placeholder_key: "branding.favicon_url_placeholder",
                            value: favicon_url,
                            clear: clear_favicon_url,
                            lang: language,
                        }

                        // Theme mode
                        label {
                            style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                            span { { t(language, "branding.theme_mode") } }
                            select {
                                class: "form-control",
                                value: "{theme_mode}",
                                oninput: move |evt| theme_mode.set(evt.value()),
                                option { value: "", { t(language, "branding.theme_mode_unset") } }
                                option { value: "dark", "dark" }
                                option { value: "light", "light" }
                                option { value: "auto", "auto" }
                            }
                            label { style: "font-size: 0.8rem; display: flex; gap: 0.4rem; align-items: center;",
                                input {
                                    r#type: "checkbox",
                                    checked: *clear_theme_mode.read(),
                                    oninput: move |evt| clear_theme_mode.set(evt.value() == "true"),
                                }
                                span { { t(language, "branding.clear_field") } }
                            }
                        }

                        div { style: "display: flex; align-items: center; gap: 0.75rem;",
                            button {
                                class: "btn btn-primary-custom",
                                r#type: "submit",
                                style: "padding: 0.55rem 1rem;",
                                disabled: *saving.read(),
                                if *saving.read() {
                                    { t(language, "branding.saving") }
                                } else {
                                    { t(language, "branding.save") }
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

#[component]
fn BrandingTextField(
    label_key: &'static str,
    placeholder_key: &'static str,
    value: Signal<String>,
    clear: Signal<bool>,
    lang: Language,
) -> Element {
    let mut value = value;
    let mut clear = clear;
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
                disabled: *clear.read(),
            }
            label { style: "font-size: 0.78rem; display: flex; gap: 0.4rem; align-items: center;",
                input {
                    r#type: "checkbox",
                    checked: *clear.read(),
                    oninput: move |evt| clear.set(evt.value() == "true"),
                }
                span { { t(language, "branding.clear_field") } }
            }
        }
    }
}

#[component]
fn BrandingColorField(
    label_key: &'static str,
    value: Signal<String>,
    clear: Signal<bool>,
    lang: Language,
) -> Element {
    let mut value = value;
    let mut clear = clear;
    let language = lang;
    let preview = value.read().clone();
    rsx! {
        label {
            style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
            span { { t(language, label_key) } }
            div { style: "display: flex; gap: 0.4rem; align-items: center;",
                input {
                    r#type: "color",
                    style: "width: 2.5rem; height: 2.2rem; padding: 0; border: 1px solid var(--agon-line, rgba(255,255,255,0.08)); background: transparent;",
                    value: if is_hex_color(&preview) { preview.clone() } else { "#3fcf9b".to_string() },
                    oninput: move |evt| value.set(evt.value()),
                    disabled: *clear.read(),
                }
                input {
                    r#type: "text",
                    class: "form-control",
                    style: "flex: 1; font-family: monospace;",
                    placeholder: "#rrggbb",
                    value: "{value}",
                    oninput: move |evt| value.set(evt.value()),
                    disabled: *clear.read(),
                }
            }
            label { style: "font-size: 0.78rem; display: flex; gap: 0.4rem; align-items: center;",
                input {
                    r#type: "checkbox",
                    checked: *clear.read(),
                    oninput: move |evt| clear.set(evt.value() == "true"),
                }
                span { { t(language, "branding.clear_field") } }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_branding(org_id: &str) -> Result<Branding, String> {
    rest_json("GET", &format!("/api/orgs/{}/branding", org_id), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_branding(_org_id: &str) -> Result<Branding, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn save_branding(org_id: &str, body: serde_json::Value) -> Result<Branding, String> {
    rest_json(
        "PUT",
        &format!("/api/orgs/{}/branding", org_id),
        Some(body.to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_branding(_org_id: &str, _body: serde_json::Value) -> Result<Branding, String> {
    Err("only available in web build".into())
}

/// Translate the (input, clear-toggle) pairs for every field into the
/// JSON shape `BrandingPatch` expects on the server side: missing
/// fields are left alone, `null` clears, and a value sets.
fn build_patch(
    brand_name: &str,
    clear_brand_name: bool,
    accent_color: &str,
    clear_accent_color: bool,
    secondary_color: &str,
    clear_secondary_color: bool,
    logo_url: &str,
    clear_logo_url: bool,
    favicon_url: &str,
    clear_favicon_url: bool,
    theme_mode: &str,
    clear_theme_mode: bool,
) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    add_field(&mut map, "brand_name", brand_name, clear_brand_name);
    add_field(&mut map, "accent_color", accent_color, clear_accent_color);
    add_field(
        &mut map,
        "secondary_color",
        secondary_color,
        clear_secondary_color,
    );
    add_field(&mut map, "logo_url", logo_url, clear_logo_url);
    add_field(&mut map, "favicon_url", favicon_url, clear_favicon_url);
    add_field(&mut map, "theme_mode", theme_mode, clear_theme_mode);
    serde_json::Value::Object(map)
}

fn add_field(
    map: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    value: &str,
    clear: bool,
) {
    if clear {
        map.insert(key.to_string(), serde_json::Value::Null);
    } else {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            map.insert(key.to_string(), serde_json::Value::String(trimmed.to_string()));
        }
    }
}

fn is_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_patch_omits_untouched_fields() {
        let v = build_patch("", false, "", false, "", false, "", false, "", false, "", false);
        let obj = v.as_object().unwrap();
        assert!(obj.is_empty(), "expected empty patch, got {obj:?}");
    }

    #[test]
    fn build_patch_serializes_clear_as_null() {
        let v = build_patch(
            "", true, "", false, "", false, "", false, "", false, "", false,
        );
        assert_eq!(v.get("brand_name"), Some(&serde_json::Value::Null));
        assert!(v.get("accent_color").is_none(), "untouched field should be omitted");
    }

    #[test]
    fn build_patch_sets_values_and_trims() {
        let v = build_patch(
            "  Acme Markets  ",
            false,
            "#3fcf9b",
            false,
            "",
            false,
            "https://cdn/example/logo.svg",
            false,
            "",
            false,
            "dark",
            false,
        );
        assert_eq!(v["brand_name"], serde_json::json!("Acme Markets"));
        assert_eq!(v["accent_color"], serde_json::json!("#3fcf9b"));
        assert_eq!(v["logo_url"], serde_json::json!("https://cdn/example/logo.svg"));
        assert_eq!(v["theme_mode"], serde_json::json!("dark"));
        assert!(v.get("secondary_color").is_none());
        assert!(v.get("favicon_url").is_none());
    }

    #[test]
    fn build_patch_clear_takes_priority_over_value() {
        // If the user typed a value AND toggled clear, we honor clear.
        let v = build_patch(
            "Acme", true, "", false, "", false, "", false, "", false, "", false,
        );
        assert_eq!(v["brand_name"], serde_json::Value::Null);
    }

    #[test]
    fn is_hex_color_accepts_well_formed_hex() {
        assert!(is_hex_color("#000000"));
        assert!(is_hex_color("#ffffff"));
        assert!(is_hex_color("#3FCF9B"));
        assert!(is_hex_color("#3fcf9b"));
    }

    #[test]
    fn is_hex_color_rejects_malformed() {
        assert!(!is_hex_color(""));
        assert!(!is_hex_color("3fcf9b"));
        assert!(!is_hex_color("#3fcf9"));
        assert!(!is_hex_color("#3fcf9bb"));
        assert!(!is_hex_color("#zzzzzz"));
    }
}
