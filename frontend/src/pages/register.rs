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

#[derive(Clone, Copy)]
struct RegisterTierOption {
    id: &'static str,
    name: &'static str,
    price: &'static str,
    summary: &'static str,
    featured: bool,
}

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
    let mut selected_tier = use_signal(initial_selected_tier);
    let mut selected_billing = use_signal(initial_selected_billing);
    let mut selected_payment_method = use_signal(initial_selected_payment_method);
    let mut accept_legal = use_signal(|| false);
    let affiliate = use_signal(affiliate_from_query);
    let status_message = use_signal(|| Option::<String>::None);
    let trial_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let debug_trace = use_signal(String::new);
    let loading = use_signal(|| false);
    let tier_options = register_tier_options();

    let mut submit_register = {
        to_owned![
            username,
            email,
            password,
            confirm_password,
            affiliate,
            selected_tier,
            selected_billing,
            selected_payment_method,
            status_message,
            trial_message,
            error_message,
            debug_trace,
            loading,
            accept_legal,
            language
        ];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let navigator = navigator.clone();
                let username_val = username.read().clone();
                let email_val = email.read().clone();
                let password_val = password.read().clone();
                let confirm_password_val = confirm_password.read().clone();
                let affiliate_val = affiliate.read().clone();
                let selected_tier_val = selected_tier.read().clone();
                let selected_billing_val = selected_billing.read().clone();
                let selected_payment_method_val = selected_payment_method.read().clone();
                log_register(&format!(
                    "register:submit username_len={} email={} affiliate_present={} tier={} billing={} legal_accepted={}",
                    username_val.trim().len(),
                    email_val.trim(),
                    affiliate_val.is_some(),
                    selected_tier_val,
                    selected_billing_val,
                    *accept_legal.read()
                ));
                debug_trace.set(format!(
                    "submit: email={} affiliate_present={} legal_accepted={}",
                    email_val.trim(),
                    affiliate_val.is_some(),
                    *accept_legal.read()
                ));
                spawn_local({
                    let email = email_val.clone();
                    let affiliate_present = affiliate_val.is_some();
                    let legal_accepted = *accept_legal.read();
                    async move {
                        send_frontend_log(
                            "register",
                            "info",
                            "submit",
                            Some(format!(
                                "email={} affiliate_present={} legal_accepted={}",
                                email.trim(),
                                affiliate_present,
                                legal_accepted
                            )),
                        )
                        .await;
                    }
                });
                if !*accept_legal.read() {
                    log_register("register:validation_error legal_not_accepted");
                    debug_trace.set("validation_error: legal_not_accepted".to_string());
                    spawn_local(async move {
                        send_frontend_log(
                            "register",
                            "warn",
                            "validation_error",
                            Some("legal_not_accepted".to_string()),
                        )
                        .await;
                    });
                    error_message.set(Some(t(language, "register.legal.error").to_string()));
                    return;
                }
                if username_val.trim().is_empty()
                    || email_val.trim().is_empty()
                    || password_val.trim().is_empty()
                    || confirm_password_val.trim().is_empty()
                {
                    log_register("register:validation_error missing_fields");
                    debug_trace.set("validation_error: missing_fields".to_string());
                    spawn_local(async move {
                        send_frontend_log(
                            "register",
                            "warn",
                            "validation_error",
                            Some("missing_fields".to_string()),
                        )
                        .await;
                    });
                    error_message.set(Some("All fields are required.".into()));
                    return;
                }
                if username_val.trim().chars().count() < 3 {
                    log_register("register:validation_error username_too_short");
                    debug_trace.set("validation_error: username_too_short".to_string());
                    error_message.set(Some(
                        "Username must have at least 3 characters.".to_string(),
                    ));
                    return;
                }
                if !looks_like_email(&email_val) {
                    log_register("register:validation_error invalid_email");
                    debug_trace.set("validation_error: invalid_email".to_string());
                    error_message.set(Some("Please enter a valid email address.".to_string()));
                    return;
                }
                if password_val.chars().count() < 8 {
                    log_register("register:validation_error weak_password");
                    debug_trace.set("validation_error: weak_password".to_string());
                    error_message.set(Some(
                        "Password must have at least 8 characters.".to_string(),
                    ));
                    return;
                }
                if password_val != confirm_password_val {
                    log_register("register:validation_error password_mismatch");
                    debug_trace.set("validation_error: password_mismatch".to_string());
                    spawn_local(async move {
                        send_frontend_log(
                            "register",
                            "warn",
                            "validation_error",
                            Some("password_mismatch".to_string()),
                        )
                        .await;
                    });
                    error_message.set(Some("Passwords do not match.".to_string()));
                    return;
                }
                loading.set(true);
                error_message.set(None);
                status_message.set(None);

                spawn_local(async move {
                    log_register("register:start");
                    debug_trace.set("request: /api/auth/register".to_string());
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
                            debug_trace.set(format!("success: {}", msg));
                            send_frontend_log(
                                "register",
                                "info",
                                "success",
                                Some(format!(
                                    "message={} affiliate_present={}",
                                    msg,
                                    affiliate_val.clone().is_some()
                                )),
                            )
                            .await;
                            status_message.set(Some(msg));
                            let redirect = register_success_redirect(
                                language.as_path(),
                                affiliate_val.clone(),
                                selected_tier_val.clone(),
                                selected_billing_val.clone(),
                                selected_payment_method_val.clone(),
                            );
                            log_register(&format!("register:redirect_success_page {}", redirect));
                            send_frontend_log(
                                "register",
                                "info",
                                "redirect_success_page",
                                Some(redirect.clone()),
                            )
                            .await;
                            navigator.replace(redirect);
                        }
                        Err(err) => {
                            log_register(&format!("register:error {}", err));
                            debug_trace.set(format!("error: {}", err));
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

                    if selected_tier_val == "free" {
                        if let Ok(msg) = activate_trial(&email_val).await {
                            trial_message.set(Some(msg));
                        }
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
    let on_submit = {
        let mut submit_register = submit_register.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            submit_register();
        }
    };
    let on_click_submit = {
        let mut submit_register = submit_register.clone();
        move |evt: MouseEvent| {
            evt.prevent_default();
            submit_register();
        }
    };

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "auth-form",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;", { t(language, "register.title") } }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;", { t(language, "register.subtitle") } }

                        form { id: "register-form", onsubmit: on_submit, novalidate: true,
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "register.username") } }
                                input {
                                    id: "register-username",
                                    class: "form-input",
                                    value: "{username.read()}",
                                    oninput: move |evt| username.set(evt.value().clone()),
                                    placeholder: "satoshi",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { t(language, "register.email") } }
                                input {
                                    id: "register-email",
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
                                    id: "register-password",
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
                                    id: "register-confirm-password",
                                    class: "form-input",
                                    r#type: "password",
                                    value: "{confirm_password.read()}",
                                    oninput: move |evt| confirm_password.set(evt.value().clone()),
                                    placeholder: "••••••••",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Choose your plan" }
                                p { style: "color: var(--text-muted); margin: 0 0 0.85rem; font-size: 0.94rem;",
                                    "Accounts are created on the free tier first. If you pick a paid plan, checkout continues right after login."
                                }
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 0.8rem;",
                                    for option in tier_options {
                                        button {
                                            r#type: "button",
                                            class: "btn",
                                            style: format!(
                                                "text-align: left; border-radius: 18px; padding: 0.95rem 1rem; min-height: 152px; border: 1px solid {}; background: {}; color: var(--text-light); display: flex; flex-direction: column; gap: 0.35rem; position: relative;",
                                                if *selected_tier.read() == option.id { "rgba(0, 182, 133, 0.55)" } else { "rgba(255,255,255,0.08)" },
                                                if *selected_tier.read() == option.id { "rgba(10, 64, 55, 0.88)" } else { "rgba(13, 16, 22, 0.85)" },
                                            ),
                                            onclick: move |_| selected_tier.set(option.id.to_string()),
                                            if option.featured {
                                                span { style: "position: absolute; top: 0.8rem; right: 0.8rem; font-size: 0.68rem; letter-spacing: 0.08em; font-weight: 700; color: #04140f; background: #33d69f; border: 1px solid rgba(255,255,255,0.24); border-radius: 999px; padding: 0.18rem 0.55rem;", "MOST POPULAR" }
                                            }
                                            strong { style: "font-size: 1rem; padding-right: 5.8rem;", "{option.name}" }
                                            div { style: "font-size: 1.15rem; font-weight: 700; color: var(--accent-green);", "{option.price}" }
                                            div { style: "font-size: 0.86rem; color: var(--text-muted); line-height: 1.45;", "{option.summary}" }
                                        }
                                    }
                                }
                            }
                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.8rem;" ,
                                div { class: "form-group", style: "margin-bottom: 0;",
                                    label { class: "form-label", "Billing cycle" }
                                    select {
                                        class: "form-input",
                                        value: "{selected_billing.read()}",
                                        onchange: move |evt| selected_billing.set(evt.value()),
                                        option { value: "monthly", "Monthly" }
                                        option { value: "annual", "Annual" }
                                    }
                                }
                                div { class: "form-group", style: "margin-bottom: 0;",
                                    label { class: "form-label", "Payment method" }
                                    select {
                                        class: "form-input",
                                        value: "{selected_payment_method.read()}",
                                        onchange: move |evt| selected_payment_method.set(evt.value()),
                                        option { value: "card", "Card / wallets" }
                                        option { value: "link", "Link" }
                                        option { value: "paypal", "PayPal" }
                                        option { value: "crypto", "Crypto" }
                                    }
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
                                onclick: on_click_submit,
                                disabled: *loading.read(),
                                style: "margin-top: 0.5rem; width: 100%;",
                                { if *loading.read() { "Submitting..." } else { t(language, "register.submit") } }
                            }
                        }

                        if let Some(msg) = status_message.read().clone() {
                            div { class: "alert alert-success", style: "margin-top: 1rem;", "{msg}" }
                        }
                        if !debug_trace.read().is_empty() {
                            div { class: "alert alert-secondary", style: "margin-top: 0.5rem; font-family: monospace; font-size: 0.85rem; white-space: pre-wrap;",
                                "debug: {debug_trace.read().as_str()}"
                            }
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
fn register_success_redirect(
    lang_path: &str,
    affiliate: Option<String>,
    selected_tier: String,
    selected_billing: String,
    selected_payment_method: String,
) -> String {
    let mut params: Vec<(String, String)> = Vec::new();
    if let Some(ref_addr) = affiliate.filter(|value| !value.trim().is_empty()) {
        params.push(("ref".to_string(), ref_addr));
    }
    if !selected_tier.trim().is_empty() && selected_tier != "free" {
        params.push(("tier".to_string(), selected_tier));
        if !selected_billing.trim().is_empty() {
            params.push(("billing".to_string(), selected_billing));
        }
        if !selected_payment_method.trim().is_empty() {
            params.push(("payment_method".to_string(), selected_payment_method));
        }
    }
    for key in ["coupon", "reseller"] {
        if let Some(value) = query_param(key).filter(|value| !value.trim().is_empty()) {
            params.push((key.to_string(), value));
        }
    }
    if params.is_empty() {
        return format!("/{}/register/success", lang_path);
    }
    let query = params
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    format!("/{}/register/success?{}", lang_path, query)
}

fn register_tier_options() -> Vec<RegisterTierOption> {
    vec![
        RegisterTierOption {
            id: "free",
            name: "Starter",
            price: "$0",
            summary: "Open your account with the free workspace and one bot slot.",
            featured: false,
        },
        RegisterTierOption {
            id: "basic",
            name: "Basic",
            price: "$27.70/mo",
            summary: "More bots, more backtests, and a cleaner step up from Starter.",
            featured: false,
        },
        RegisterTierOption {
            id: "pro",
            name: "Pro",
            price: "$77.70/mo",
            summary: "Best balance of bot capacity, simulations, and execution features.",
            featured: true,
        },
        RegisterTierOption {
            id: "advanced",
            name: "Advanced",
            price: "$147.70/mo",
            summary: "Higher limits and stronger research depth for active operators.",
            featured: false,
        },
        RegisterTierOption {
            id: "vip",
            name: "VIP",
            price: "$277.70/mo",
            summary: "Large-scale retail setup with premium limits and support.",
            featured: false,
        },
        RegisterTierOption {
            id: "fund",
            name: "Fund",
            price: "$477.70/mo",
            summary: "Fund-grade plan with max capacity and support.",
            featured: false,
        }
    ]
}

fn initial_selected_tier() -> String {
    query_param("tier")
        .filter(|value| matches!(value.as_str(), "free" | "basic" | "pro" | "advanced" | "vip" | "fund"))
        .unwrap_or_else(|| "pro".to_string())
}

fn initial_selected_billing() -> String {
    query_param("billing")
        .filter(|value| matches!(value.as_str(), "monthly" | "annual"))
        .unwrap_or_else(|| "monthly".to_string())
}

fn initial_selected_payment_method() -> String {
    query_param("payment_method")
        .filter(|value| matches!(value.as_str(), "card" | "link" | "paypal" | "crypto"))
        .unwrap_or_else(|| "card".to_string())
}

#[cfg(target_arch = "wasm32")]
fn query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let search = location.search().ok()?;
    let trimmed = search.trim_start_matches('?');
    for pair in trimmed.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if key == name {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn query_param(_name: &str) -> Option<String> {
    None
}

fn looks_like_email(email: &str) -> bool {
    let trimmed = email.trim();
    let (local, domain) = match trimmed.split_once('@') {
        Some(parts) => parts,
        None => return false,
    };
    !local.is_empty() && domain.contains('.') && !domain.ends_with('.')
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
        if let Some(msg) = value.get("detail").and_then(|m| m.as_str()) {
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
    if lower.contains("http 500")
        || lower.contains("backend communication failure")
        || lower.contains("all request targets failed")
        || lower.contains("request build error")
    {
        log_register(&format!(
            "register:cause synthetic_http_500_transport reason={normalized}"
        ));
        return format!(
            "HTTP 500: Registration failed because frontend could not communicate with backend. Reason: {normalized}"
        );
    }
    if lower.contains("already exists") {
        log_register("register:cause account already exists");
        return "This e-mail is already registered.".to_string();
    }
    if lower.contains("email") && lower.contains("use") {
        log_register("register:cause email already in use");
        return "This e-mail is already registered.".to_string();
    }
    if lower.contains("username") && lower.contains("exists") {
        log_register("register:cause username already exists");
        return "This username is already taken.".to_string();
    }
    if lower.contains("username, email, and password are required") {
        log_register("register:cause required_fields_missing_backend");
        return "Please fill in username, e-mail, and password.".to_string();
    }
    if lower.contains("terms of service") || lower.contains("risk acknowledgment") {
        log_register("register:cause legal_acceptance_required_backend");
        return "You need to accept the terms, privacy policy, and risk acknowledgment."
            .to_string();
    }
    if lower.contains("valid email is required") {
        log_register("register:cause invalid_email_backend");
        return "Please enter a valid e-mail address.".to_string();
    }
    if lower.contains("password") && lower.contains("short") {
        log_register("register:cause weak_password_backend");
        return "Password is too short. Use at least 8 characters.".to_string();
    }
    if lower.contains("could not send confirmation email") || lower.contains("email send failed") {
        log_register("register:cause confirmation_email_send_failed");
        return "Account created, but we could not send the confirmation e-mail. Please try again shortly."
            .to_string();
    }
    if lower.contains("configuration")
        || lower.contains("temporarily unavailable")
        || lower.contains("database")
    {
        log_register("register:cause backend_unavailable");
        return "Registration is temporarily unavailable. Please try again in a few minutes."
            .to_string();
    }
    if lower.contains("authentication failed unexpectedly") {
        log_register("register:cause unexpected backend failure");
        return "Registration failed due to an unexpected server error. Please try again."
            .to_string();
    }
    if lower.contains("service unavailable") {
        log_register("register:cause service unavailable");
        return "Registration service is unavailable right now. Please try again shortly."
            .to_string();
    }
    if lower.contains("failed to fetch")
        || lower.contains("network/cors error")
        || lower.contains("network error")
        || lower.contains("cors")
    {
        log_register(&format!(
            "register:cause backend unreachable or CORS reason={normalized}"
        ));
        return format!(
            "HTTP 500: Registration failed because frontend could not communicate with backend. Reason: {normalized}"
        );
    }
    log_register(&format!("register:cause backend_response {}", normalized));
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
    log_register(&format!(
        "register:request username={} email={} affiliate_present={} legal_accepted={}",
        username.trim(),
        email.trim(),
        affiliate_address.is_some(),
        legal_accepted
    ));
    send_frontend_log(
        "register",
        "info",
        "request_payload",
        Some(format!(
            "username={} email={} affiliate_present={} legal_accepted={} consent_language={}",
            username.trim(),
            email.trim(),
            affiliate_address.is_some(),
            legal_accepted,
            consent_language
        )),
    )
    .await;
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
            send_frontend_log("register", "error", "response_body", Some(err.clone())).await;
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
