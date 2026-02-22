#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;
#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::{
    app::Route,
    i18n::{t, Language},
    seo::{apply_seo, register_seo},
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

#[component]
pub fn RegisterPage(lang: Language) -> Element {
    let language = lang;
    #[cfg(target_arch = "wasm32")]
    let navigator = use_navigator();
    let seo_content = register_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut username = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm_password = use_signal(String::new);
    let mut accept_legal = use_signal(|| false);
    let affiliate = use_signal(affiliate_from_query);
    let status_message = use_signal(|| Option::<String>::None);
    let trial_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);

    let on_submit = {
        to_owned![
            username,
            email,
            password,
            confirm_password,
            affiliate,
            status_message,
            trial_message,
            error_message,
            loading,
            accept_legal,
            language
        ];
        move |evt: FormEvent| {
            evt.prevent_default();
            #[cfg(target_arch = "wasm32")]
            {
                let navigator = navigator.clone();
                let username_val = username.read().clone();
                let email_val = email.read().clone();
                let password_val = password.read().clone();
                let confirm_password_val = confirm_password.read().clone();
                if !*accept_legal.read() {
                    error_message.set(Some(t(language, "register.legal.error").to_string()));
                    return;
                }
                let affiliate_val = affiliate.read().clone();
                if username_val.trim().is_empty()
                    || email_val.trim().is_empty()
                    || password_val.trim().is_empty()
                    || confirm_password_val.trim().is_empty()
                {
                    error_message.set(Some("All fields are required.".into()));
                    return;
                }
                if password_val != confirm_password_val {
                    error_message.set(Some("Passwords do not match.".to_string()));
                    return;
                }
                loading.set(true);
                error_message.set(None);
                status_message.set(None);

                spawn_local(async move {
                    log_register("register:start");
                    send_frontend_log("register", "info", "start", None).await;
                    match perform_register_with_affiliate(
                        &username_val,
                        &email_val,
                        &password_val,
                        affiliate_val.clone(),
                        true,
                        language.as_path(),
                    )
                    .await
                    {
                        Ok(msg) => {
                            log_register(&format!("register:success {}", msg));
                            send_frontend_log(
                                "register",
                                "info",
                                "success",
                                Some(msg.clone()),
                            )
                            .await;
                            status_message.set(Some(msg));
                            let redirect = if let Some(ref_addr) = affiliate_val.clone() {
                                format!("/{}/login?registered=1&ref={}", language.as_path(), ref_addr)
                            } else {
                                format!("/{}/login?registered=1", language.as_path())
                            };
                            navigator.replace(redirect);
                        }
                        Err(err) => {
                            log_register(&format!("register:error {}", err));
                            send_frontend_log(
                                "register",
                                "error",
                                "failure",
                                Some(err.clone()),
                            )
                            .await;
                            error_message.set(Some(err));
                            loading.set(false);
                            return;
                        }
                    }

                    if let Ok(msg) = activate_trial(&email_val).await {
                        trial_message.set(Some(msg));
                    }

                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Registration is only supported in the web build.".into()));
            }
        }
    };

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "auth-form",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;", { t(language, "register.title") } }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;", { t(language, "register.subtitle") } }

                        form { onsubmit: on_submit,
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "register.username") } }
                                input {
                                    class: "form-input",
                                    value: "{username.read()}",
                                    oninput: move |evt| username.set(evt.value().clone()),
                                    placeholder: "satoshi",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "register.email") } }
                                input {
                                    class: "form-input",
                                    r#type: "email",
                                    value: "{email.read()}",
                                    oninput: move |evt| email.set(evt.value().clone()),
                                    placeholder: "you@example.com",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "register.password") } }
                                input {
                                    class: "form-input",
                                    r#type: "password",
                                    value: "{password.read()}",
                                    oninput: move |evt| password.set(evt.value().clone()),
                                    placeholder: "••••••••",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Confirm password" }
                                input {
                                    class: "form-input",
                                    r#type: "password",
                                    value: "{confirm_password.read()}",
                                    oninput: move |evt| confirm_password.set(evt.value().clone()),
                                    placeholder: "••••••••",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", style: "display: flex; align-items: center; gap: 0.6rem;" ,
                                    input {
                                        r#type: "checkbox",
                                        checked: *accept_legal.read(),
                                        oninput: move |_| {
                                            let current = *accept_legal.read();
                                            accept_legal.set(!current);
                                        },
                                    }
                                    span { style: "color: var(--text-muted); font-size: 0.95rem;",
                                        { t(language, "register.legal.prefix") }
                                        " "
                                        Link {
                                            to: Route::TermsRoute { lang: language },
                                            style: "color: var(--accent-green); text-decoration: underline;",
                                            { t(language, "register.legal.terms") }
                                        }
                                        " "
                                        { t(language, "register.legal.and") }
                                        " "
                                        Link {
                                            to: Route::PrivacyRoute { lang: language },
                                            style: "color: var(--accent-green); text-decoration: underline;",
                                            { t(language, "register.legal.privacy") }
                                        }
                                        { t(language, "register.legal.suffix") }
                                    }
                                }
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                disabled: *loading.read(),
                                style: "margin-top: 0.5rem; width: 100%;",
                                { if *loading.read() { "Submitting..." } else { t(language, "register.submit") } }
                            }
                        }

                        if let Some(msg) = status_message.read().clone() {
                            div { class: "alert alert-success", style: "margin-top: 1rem;", "{msg}" }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.5rem;", "{err}" }
                        }
                        if let Some(msg) = trial_message.read().clone() {
                            div { class: "alert alert-info", style: "margin-top: 0.5rem;",
                                strong { "Your free month is active." }
                                p { style: "margin: 0.4rem 0 0; color: var(--text-muted);", "{msg}" }
                                Link { class: "btn btn-outline-custom", to: Route::LoginRoute { lang: language }, "Log in and deploy your first bot" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn affiliate_from_query() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let location = window.location();
        let search = location.search().ok()?;
        let trimmed = search.trim_start_matches('?');
        for pair in trimmed.split('&') {
            let mut parts = pair.splitn(2, '=');
            if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                if key == "ref" && !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn parse_register_error(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Registration failed. Please try again.".to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return friendly_register_error(msg);
        }
        if let Some(msg) = value.get("error").and_then(|m| m.as_str()) {
            return friendly_register_error(msg);
        }
    }
    friendly_register_error(trimmed)
}

#[cfg(target_arch = "wasm32")]
fn friendly_register_error(message: &str) -> String {
    let normalized = message.trim();
    if normalized.is_empty() {
        return "Registration failed. Please try again.".to_string();
    }
    let lower = normalized.to_lowercase();
    if lower.contains("already exists") {
        return "Registration failed: account already exists.".to_string();
    }
    if lower.contains("email") && lower.contains("use") {
        return "Registration failed: email already in use.".to_string();
    }
    if lower.contains("username") && lower.contains("exists") {
        return "Registration failed: username already exists.".to_string();
    }
    if lower.contains("failed to fetch")
        || lower.contains("network/cors error")
        || lower.contains("network error")
        || lower.contains("cors")
    {
        return "Registration failed: cannot reach backend (check backend is running on port 5000 and ALLOWED_ORIGINS includes http://localhost:8080 and http://72.62.107.127:8080).".to_string();
    }
    format!("Registration failed: {normalized}")
}

#[cfg(target_arch = "wasm32")]
fn log_register(message: &str) {
    web_sys::console::log_1(&format!("[register] {}", message).into());
}

#[cfg(target_arch = "wasm32")]
async fn send_frontend_log(
    source: &str,
    level: &str,
    event: &str,
    detail: Option<String>,
) {
    let message = if let Some(detail) = detail {
        format!("{event} | {detail}")
    } else {
        event.to_string()
    };
    let payload = serde_json::json!({
        "source": source,
        "level": level,
        "message": message,
    });
    let _ = grpc_text("POST", "/api/log", Some(payload.to_string())).await;
}

#[cfg(target_arch = "wasm32")]
async fn perform_register_with_affiliate(
    username: &str,
    email: &str,
    password: &str,
    affiliate_address: Option<String>,
    legal_accepted: bool,
    consent_language: &str,
) -> Result<String, String> {
    let body = serde_json::json!({
        "username": username,
        "email": email,
        "password": password,
        "affiliate_address": affiliate_address,
        "terms_accepted": legal_accepted,
        "privacy_accepted": legal_accepted,
        "risk_acknowledged": legal_accepted,
        "consent_language": consent_language,
    });
    let response = match grpc_text("POST", "/api/auth/register", Some(body.to_string())).await {
        Ok(value) => value,
        Err(err) => {
            log_register(&format!("register:failure_body {}", err));
            send_frontend_log("register", "info", "response_body", Some(err.clone())).await;
            return Err(parse_register_error(err));
        }
    };
    log_register("register:response status=200");
    send_frontend_log(
        "register",
        "info",
        "response",
        Some("status=200".to_string()),
    )
    .await;

    log_register(&format!("register:body {}", response));
    send_frontend_log(
        "register",
        "info",
        "response_body",
        Some(response.clone()),
    )
    .await;

    if let Ok(value) = serde_json::from_str::<Value>(&response) {
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return Ok(msg.to_string());
        }
    }
    Ok(response)
}

#[cfg(not(target_arch = "wasm32"))]
fn perform_register_with_affiliate(
    _username: &str,
    _email: &str,
    _password: &str,
    _affiliate_address: Option<String>,
    _legal_accepted: bool,
    _consent_language: &str,
) -> Result<String, String> {
    Err("Registration is only supported in the web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn activate_trial(email: &str) -> Result<String, String> {
    let body = serde_json::json!({
        "email": email,
    });
    let _ = grpc_text("POST", "/api/trial/activate", Some(body.to_string())).await?;
    Ok("Next step: log in and deploy your first bot in 10 minutes.".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn activate_trial(_email: &str) -> Result<String, String> {
    Err("Trial activation is only supported in the web build.".into())
}
