use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::components::captcha::Captcha;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, reset_password_seo};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::decoded_query_param;

#[component]
pub fn ResetPasswordPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = reset_password_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut token = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm_password = use_signal(String::new);
    let loading = use_signal(|| false);
    let error_message = use_signal(|| Option::<String>::None);
    let status_message = use_signal(|| Option::<String>::None);
    let mut captcha_token = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![token];
            move || {
                if token.peek().trim().is_empty() {
                    if let Some(value) = decoded_query_param("token")
                        .filter(|v| !v.trim().is_empty())
                    {
                        token.set(value);
                    }
                }
                scrub_reset_token_query_param();
            }
        });
    }

    let has_token = !token.read().trim().is_empty();

    let mut submit_request = {
        to_owned![email, loading, error_message, status_message, captcha_token];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let email_value = email.read().trim().to_string();
                if email_value.is_empty() {
                    error_message.set(Some(t(language, "reset.error.email_required").to_string()));
                    return;
                }
                let captcha_value = captcha_token.read().clone();
                if crate::components::captcha::captcha_configured()
                    && captcha_value
                        .as_ref()
                        .map(|v| v.trim().is_empty())
                        .unwrap_or(true)
                {
                    error_message.set(Some(t(language, "captcha.required").to_string()));
                    return;
                }

                loading.set(true);
                error_message.set(None);
                status_message.set(None);

                spawn_local(async move {
                    match request_password_reset(&email_value, captcha_value.clone()).await {
                        Ok(message) => status_message.set(Some(message)),
                        Err(message) => error_message.set(Some(message)),
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(t(language, "reset.error.web_only").to_string()));
            }
        }
    };

    let mut submit_reset = {
        to_owned![token, password, confirm_password, loading, error_message, status_message];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let token_value = token.read().trim().to_string();
                let password_value = password.read().clone();
                let confirm_password_value = confirm_password.read().clone();
                if token_value.is_empty() {
                    error_message.set(Some(t(language, "reset.error.invalid_link").to_string()));
                    return;
                }
                if password_value.chars().count() < 8 {
                    error_message.set(Some(t(language, "reset.error.password_short").to_string()));
                    return;
                }
                if password_value != confirm_password_value {
                    error_message.set(Some(t(language, "reset.error.password_mismatch").to_string()));
                    return;
                }

                loading.set(true);
                error_message.set(None);
                status_message.set(None);

                spawn_local(async move {
                    match perform_password_reset(&token_value, &password_value).await {
                        Ok(message) => {
                            status_message.set(Some(message));
                            password.set(String::new());
                            confirm_password.set(String::new());
                        }
                        Err(message) => {
                            error_message.set(Some(message));
                        }
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(t(language, "reset.error.web_only").to_string()));
            }
        }
    };

    let handle_request_submit = {
        let mut submit_request = submit_request.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            submit_request();
        }
    };

    let handle_submit = {
        let mut submit_reset = submit_reset.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            submit_reset();
        }
    };

    let login_href = format!("/{}/login", language.as_path());

    rsx! {
        div { class: "dashboard-page",
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "auth-form auth-form-register", style: "max-width: 720px;",
                        h2 {
                            style: "color: var(--accent-brand); margin-bottom: 0.75rem; text-align: center;",
                            { t(language, "reset.title") }
                        }
                        p {
                            style: "text-align: center; color: var(--text-muted); margin-bottom: 1.5rem;",
                            if has_token {
                                { t(language, "reset.subtitle.confirm") }
                            } else {
                                { t(language, "reset.subtitle.request") }
                            }
                        }
                        if has_token {
                            form { onsubmit: handle_submit, autocomplete: "off",
                                div {
                                    class: "form-group",
                                    style: "padding: 0.85rem 1rem; border-radius: 14px; border: 1px solid rgba(0, 178, 252, 0.098); background: rgba(0, 178, 252, 0.042); color: var(--text-muted);",
                                    strong { style: "color: var(--accent-brand);", { t(language, "reset.secure_link.title") } }
                                    " "
                                    { t(language, "reset.secure_link.body") }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "reset-password", { t(language, "reset.new_password") } }
                                    input {
                                        r#type: "password",
                                        id: "reset-password",
                                        class: "form-input",
                                        autocomplete: "new-password",
                                        value: "{password.read()}",
                                        oninput: move |e| password.set(e.value()),
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "reset-password-confirm", { t(language, "reset.confirm_password") } }
                                    input {
                                        r#type: "password",
                                        id: "reset-password-confirm",
                                        class: "form-input",
                                        autocomplete: "new-password",
                                        value: "{confirm_password.read()}",
                                        oninput: move |e| confirm_password.set(e.value()),
                                    }
                                }
                                div { class: "form-group",
                                    button {
                                        r#type: "submit",
                                        class: "btn btn-primary",
                                        style: "width: 100%;",
                                        disabled: loading(),
                                        { if loading() { t(language, "reset.action.updating") } else { t(language, "reset.action.update") } }
                                    }
                                }
                            }
                        } else {
                            form { onsubmit: handle_request_submit, autocomplete: "off",
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "reset-email", { t(language, "auth.reset.email_label") } }
                                    input {
                                        r#type: "email",
                                        id: "reset-email",
                                        class: "form-input",
                                        autocomplete: "email",
                                        placeholder: t(language, "auth.reset.email_placeholder"),
                                        value: "{email.read()}",
                                        oninput: move |e| email.set(e.value()),
                                    }
                                }
                                p {
                                    style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.94rem;",
                                    { t(language, "reset.request_help") }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "captcha.label") } }
                                    Captcha {
                                        lang: language,
                                        theme: "dark".to_string(),
                                        on_token: {
                                            let mut t = captcha_token;
                                            move |token: Option<String>| t.set(token)
                                        },
                                    }
                                }
                                div { class: "form-group",
                                    button {
                                        r#type: "submit",
                                        class: "btn btn-primary",
                                        style: "width: 100%;",
                                        disabled: loading(),
                                        { if loading() { t(language, "auth.reset.inline.sending") } else { t(language, "auth.reset.inline.send") } }
                                    }
                                }
                            }
                        }
                        if let Some(msg) = status_message.read().clone() {
                            div { class: "alert alert-success", style: "margin-bottom: 1rem;", "{msg}" }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "error-message", "{err}" }
                        }
                        p { style: "text-align: center; margin-top: 1rem;",
                            a { href: "{login_href}", { t(language, "reset.back_to_login") } }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn perform_password_reset(token: &str, password: &str) -> Result<String, String> {
    let body = serde_json::json!({
        "token": token,
        "password": password,
    });
    let response = grpc_text("POST", "/api/auth/password-reset/confirm", Some(body.to_string())).await?;
    if response.trim().is_empty() {
        return Ok("Password updated successfully. You can now log in.".to_string());
    }
    if let Ok(value) = serde_json::from_str::<Value>(&response) {
        if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
            return Ok(message.to_string());
        }
    }
    Ok("Password updated successfully. You can now log in.".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn request_password_reset(
    email: &str,
    captcha_token: Option<String>,
) -> Result<String, String> {
    let body = serde_json::json!({
        "email": email,
        "cf_turnstile_token": captcha_token,
    });
    let response = grpc_text("POST", "/api/auth/password-reset/request", Some(body.to_string()))
        .await?;
    if response.trim().is_empty() {
        return Ok("If the email exists, a reset link has been sent.".to_string());
    }
    if let Ok(value) = serde_json::from_str::<Value>(&response) {
        if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
            return Ok(message.to_string());
        }
    }
    Ok("If the email exists, a reset link has been sent.".to_string())
}

#[cfg(target_arch = "wasm32")]
fn scrub_reset_token_query_param() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let search = location.search().unwrap_or_default();
    if !search.to_lowercase().contains("token=") {
        return;
    }
    let pathname = location.pathname().unwrap_or_else(|_| "/reset-password".to_string());
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&pathname));
    }
}
