use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::i18n::Language;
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
    let mut password = use_signal(String::new);
    let mut confirm_password = use_signal(String::new);
    let loading = use_signal(|| false);
    let error_message = use_signal(|| Option::<String>::None);
    let status_message = use_signal(|| Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![token];
            move || {
                if token.read().trim().is_empty() {
                    token.set(decoded_query_param("token").unwrap_or_default());
                }
            }
        });
    }

    let mut submit_reset = {
        to_owned![token, password, confirm_password, loading, error_message, status_message];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let token_value = token.read().trim().to_string();
                let password_value = password.read().clone();
                let confirm_password_value = confirm_password.read().clone();
                if token_value.is_empty() {
                    error_message.set(Some(
                        "This password reset link is invalid or incomplete.".to_string(),
                    ));
                    return;
                }
                if password_value.chars().count() < 8 {
                    error_message.set(Some(
                        "Password must have at least 8 characters.".to_string(),
                    ));
                    return;
                }
                if password_value != confirm_password_value {
                    error_message.set(Some("Passwords do not match.".to_string()));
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
                error_message.set(Some("Password reset is only available in the web app.".into()));
            }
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
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "auth-form auth-form-register", style: "max-width: 720px;",
                        h2 {
                            style: "color: var(--accent-green); margin-bottom: 0.75rem; text-align: center;",
                            "Reset your password"
                        }
                        p {
                            style: "text-align: center; color: var(--text-muted); margin-bottom: 1.5rem;",
                            "Choose a new password for your account. The secure link from your email fills the reset token automatically."
                        }
                        form { onsubmit: handle_submit, autocomplete: "off",
                            div { class: "form-group",
                                label { class: "form-label", r#for: "reset-token", "Reset token" }
                                input {
                                    r#type: "text",
                                    id: "reset-token",
                                    class: "form-input",
                                    autocomplete: "off",
                                    placeholder: "Token from your email link",
                                    value: "{token.read()}",
                                    oninput: move |e| token.set(e.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", r#for: "reset-password", "New password" }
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
                                label { class: "form-label", r#for: "reset-password-confirm", "Confirm new password" }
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
                                    { if loading() { "Updating password..." } else { "Update password" } }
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
                            a { href: "{login_href}", "Back to login" }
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
