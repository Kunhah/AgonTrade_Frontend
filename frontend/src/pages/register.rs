#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;
#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::{
    app::Route,
    components::captcha::Captcha,
    components::wallet_sign_in::WalletSignInButton,
    data::pricing_data::{pricing_tiers, PricingTier},
    i18n::{t, Language},
    seo::{apply_seo, register_seo},
};

// The register flow shares its tier list with the public pricing page; both pull
// from `data::pricing_data`. Keep the old local name as an alias so the rest of
// this module is unchanged.
type RegisterTierOption = PricingTier;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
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
    // `?next=arbitrage` (the landing hero's CTA) survives the email
    // confirmation round trip in local storage; login consumes it once.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        if query_param("next").as_deref() == Some(crate::utils::post_login::ARBITRAGE) {
            crate::utils::post_login::remember(crate::utils::post_login::ARBITRAGE);
        }
    });

    let mut username = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirm_password = use_signal(String::new);
    let mut current_step = use_signal(|| 1usize);
    let mut selected_tier = use_signal(initial_selected_tier);
    let mut selected_billing = use_signal(initial_selected_billing);
    let mut selected_payment_method = use_signal(initial_selected_payment_method);
    let mut accept_legal = use_signal(|| false);
    // Optional self-reported discovery ("How did you hear about us?").
    let mut discovery_source = use_signal(String::new);
    let mut discovery_detail = use_signal(String::new);
    let mut accept_disclaimer = use_signal(|| false);
    let mut captcha_token = use_signal(|| Option::<String>::None);
    let affiliate = use_signal(affiliate_from_query);
    let campaign_origin = campaign_origin_from_query();
    let status_message = use_signal(|| Option::<String>::None);
    let trial_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let debug_trace = use_signal(String::new);
    let loading = use_signal(|| false);
    let tier_options = register_tier_options();
    // Set when the visitor started at Google, X, Discord or a wallet: the
    // provider already proved who they are, so the form only asks for what
    // is missing and never for a password.
    let mut intent = use_signal(|| Option::<SignupIntentView>::None);
    let intent_reload = use_signal(|| 0u32);

    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let _ = intent_reload.read();
        spawn_local(async move {
            let loaded = crate::utils::http::rest_json::<SignupIntentView>(
                "GET",
                "/api/auth/signup-intent",
                None,
            )
            .await
            .ok();
            if let Some(found) = loaded.as_ref() {
                if username.peek().trim().is_empty() {
                    if let Some(name) = found.suggested_username.clone() {
                        username.set(name);
                    }
                }
                if let Some(mail) = found.email.clone() {
                    email.set(mail);
                }
            }
            intent.set(loaded);
        });
    });

    // Preserve a single campaign-origin parameter for the registration POST.
    // The backend reads this first-party cookie after creating the account and
    // uses it for subscription/revenue attribution. `origin` is the concise
    // campaign convention; `utm_source` is accepted for ad-platform links.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        if let Some(origin) = campaign_origin.clone() {
            let sanitized = origin
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
                .take(60)
                .collect::<String>();
            if !sanitized.is_empty() {
                if let Some(document) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.dyn_into::<web_sys::HtmlDocument>().ok())
                {
                    let _ = document.set_cookie(&format!(
                        "eq_origin={sanitized}; Path=/; Max-Age=7776000; SameSite=Lax"
                    ));
                }
            }
        }
    });

    let mut go_to_plan_step = {
        to_owned![
            username,
            email,
            password,
            confirm_password,
            error_message,
            current_step,
            debug_trace,
            intent,
            language
        ];
        move |_| {
            let username_val = username.read().trim().to_string();
            let email_val = email.read().trim().to_string();
            let password_len = password.read().chars().count();
            let confirm_password_len = confirm_password.read().chars().count();
            debug_trace.set(format!(
                "step1_continue: username_len={} email={} password_len={} confirm_password_len={}",
                username_val.len(),
                email_val,
                password_len,
                confirm_password_len
            ));
            #[cfg(target_arch = "wasm32")]
            {
                log_register(&format!(
                    "register:step1_continue username_len={} email={} password_len={} confirm_password_len={}",
                    username_val.len(),
                    email_val,
                    password_len,
                    confirm_password_len
                ));
                spawn_local({
                    let email_val = email_val.clone();
                    async move {
                        send_frontend_log(
                            "register",
                            "info",
                            "step1_continue",
                            Some(format!("email={}", email_val)),
                        )
                        .await;
                    }
                });
            }
            let needs_password = intent.read().is_none();
            if username.read().trim().is_empty()
                || email.read().trim().is_empty()
                || (needs_password
                    && (password.read().trim().is_empty()
                        || confirm_password.read().trim().is_empty()))
            {
                debug_trace.set("step1_validation_error: missing_fields".to_string());
                #[cfg(target_arch = "wasm32")]
                log_register("register:step1_validation_error missing_fields");
                error_message.set(Some(t(language, "register.error.fields_required").to_string()));
                return;
            }
            if username.read().trim().chars().count() < 3 {
                debug_trace.set("step1_validation_error: username_too_short".to_string());
                #[cfg(target_arch = "wasm32")]
                log_register("register:step1_validation_error username_too_short");
                error_message.set(Some(
                    t(language, "register.error.username_too_short").to_string(),
                ));
                return;
            }
            if !looks_like_email(email.read().as_str()) {
                debug_trace.set("step1_validation_error: invalid_email".to_string());
                #[cfg(target_arch = "wasm32")]
                log_register("register:step1_validation_error invalid_email");
                error_message.set(Some(t(language, "register.fallback.invalid_email").to_string()));
                return;
            }
            if needs_password && password.read().chars().count() < 8 {
                debug_trace.set("step1_validation_error: weak_password".to_string());
                #[cfg(target_arch = "wasm32")]
                log_register("register:step1_validation_error weak_password");
                error_message.set(Some(
                    t(language, "register.fallback.password_too_short").to_string(),
                ));
                return;
            }
            if needs_password && password.read().as_str() != confirm_password.read().as_str() {
                debug_trace.set("step1_validation_error: password_mismatch".to_string());
                #[cfg(target_arch = "wasm32")]
                log_register("register:step1_validation_error password_mismatch");
                error_message.set(Some(t(language, "register.fallback.password_mismatch").to_string()));
                return;
            }
            debug_trace.set("step1_continue_success".to_string());
            #[cfg(target_arch = "wasm32")]
            log_register("register:step1_continue_success");
            error_message.set(None);
            current_step.set(2);
        }
    };

    let mut go_to_identity_step = {
        to_owned![current_step, error_message];
        move |_| {
            error_message.set(None);
            current_step.set(1);
        }
    };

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
            accept_disclaimer,
            captcha_token,
            intent,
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
                let discovery_source_val = Some(discovery_source.read().clone()).filter(|v| !v.is_empty());
                let discovery_detail_val = Some(discovery_detail.read().trim().to_string()).filter(|v| !v.is_empty());
                let selected_billing_val = selected_billing.read().clone();
                let selected_payment_method_val = selected_payment_method.read().clone();
                let via_provider = intent.read().is_some();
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
                if !*accept_disclaimer.read() {
                    log_register("register:validation_error disclaimer_not_accepted");
                    debug_trace.set("validation_error: disclaimer_not_accepted".to_string());
                    spawn_local(async move {
                        send_frontend_log(
                            "register",
                            "warn",
                            "validation_error",
                            Some("disclaimer_not_accepted".to_string()),
                        )
                        .await;
                    });
                    error_message.set(Some(t(language, "register.disclaimer.error").to_string()));
                    return;
                }
                let captcha_value = captcha_token.read().clone();
                if crate::components::captcha::captcha_configured()
                    && captcha_value
                        .as_ref()
                        .map(|v| v.trim().is_empty())
                        .unwrap_or(true)
                {
                    log_register("register:validation_error captcha_missing");
                    debug_trace.set("validation_error: captcha_missing".to_string());
                    error_message.set(Some(t(language, "captcha.required").to_string()));
                    return;
                }
                if username_val.trim().is_empty()
                    || email_val.trim().is_empty()
                    || (!via_provider
                        && (password_val.trim().is_empty()
                            || confirm_password_val.trim().is_empty()))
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
                    error_message.set(Some(t(language, "register.error.fields_required").to_string()));
                    return;
                }
                if username_val.trim().chars().count() < 3 {
                    log_register("register:validation_error username_too_short");
                    debug_trace.set("validation_error: username_too_short".to_string());
                    error_message.set(Some(
                        t(language, "register.error.username_too_short").to_string(),
                    ));
                    return;
                }
                if !looks_like_email(&email_val) {
                    log_register("register:validation_error invalid_email");
                    debug_trace.set("validation_error: invalid_email".to_string());
                    error_message.set(Some(t(language, "register.fallback.invalid_email").to_string()));
                    return;
                }
                if !via_provider && password_val.chars().count() < 8 {
                    log_register("register:validation_error weak_password");
                    debug_trace.set("validation_error: weak_password".to_string());
                    error_message.set(Some(
                        t(language, "register.fallback.password_too_short").to_string(),
                    ));
                    return;
                }
                if !via_provider && password_val != confirm_password_val {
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
                    error_message.set(Some(t(language, "register.fallback.password_mismatch").to_string()));
                    return;
                }
                loading.set(true);
                error_message.set(None);
                status_message.set(None);

                spawn_local(async move {
                    log_register("register:start");
                    debug_trace.set("request: /api/auth/register".to_string());
                    send_frontend_log("register", "info", "start", None).await;
                    let plan_query = checkout_query(
                        selected_tier_val.clone(),
                        selected_billing_val.clone(),
                        selected_payment_method_val.clone(),
                    );
                    match perform_register_with_affiliate(
                        language,
                        &username_val,
                        &email_val,
                        if via_provider { "" } else { &password_val },
                        affiliate_val.clone(),
                        true,
                        language.as_path(),
                        captcha_value.clone(),
                        plan_query.clone(),
                        discovery_source_val.clone(),
                        discovery_detail_val.clone(),
                    )
                    .await
                    {
                        Ok((_msg, true)) => {
                            // The provider already verified this email: the
                            // account is live and the session cookies are set.
                            // The login page resumes a paid plan's checkout.
                            let target = match plan_query {
                                Some(query) => format!("/{}/login?{}", language.as_path(), query),
                                None => format!("/{}/dashboard?welcome=1", language.as_path()),
                            };
                            if let Some(window) = web_sys::window() {
                                let _ = window.location().set_href(&target);
                            }
                            return;
                        }
                        Ok((msg, false)) => {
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

                    // The Pro trial no longer activates here: it now starts only
                    // once the user confirms their email (the backend grants it in
                    // confirm_user). The success page tells free signups to check
                    // their inbox. Activating pre-confirmation would fail the
                    // email-verified gate anyway.

                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some(t(language, "register.error.web_only").to_string()));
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
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    style { {r#"
                        @media (max-width: 860px) {
                            .register-step-grid,
                            .register-plan-layout {
                                grid-template-columns: 1fr !important;
                            }
                        }

                        @media (max-width: 640px) {
                            .register-tier-grid,
                            .register-checkout-grid {
                                grid-template-columns: 1fr !important;
                            }
                        }
                    "# } }
                    div { class: "auth-form auth-form-register",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;", { t(language, "register.title") } }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;", { t(language, "register.subtitle") } }
                        div {
                            class: "register-step-grid",
                            style: "display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0.75rem; margin-bottom: 1.25rem;",
                            div {
                                style: format!(
                                    "padding: 0.95rem 1rem; border-radius: 18px; border: 1px solid {}; background: {};",
                                    if *current_step.read() == 1 { "rgba(0, 178, 252, 0.315)" } else { "rgba(148, 163, 184, 0.18)" },
                                    if *current_step.read() == 1 { "linear-gradient(135deg, rgba(0, 43, 134, 0.95), rgba(9, 20, 24, 0.95))" } else { "rgba(10, 14, 22, 0.72)" },
                                ),
                                div { style: "color: var(--text-muted); font-size: 0.75rem; letter-spacing: 0.08em; text-transform: uppercase; font-weight: 700;", { t(language, "register.step1.label") } }
                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { t(language, "register.step1.title") } }
                                p { style: "color: var(--text-muted); margin: 0.3rem 0 0; font-size: 0.92rem;", { t(language, "register.step1.description") } }
                            }
                            div {
                                style: format!(
                                    "padding: 0.95rem 1rem; border-radius: 18px; border: 1px solid {}; background: {};",
                                    if *current_step.read() == 2 { "rgba(0, 178, 252, 0.315)" } else { "rgba(148, 163, 184, 0.18)" },
                                    if *current_step.read() == 2 { "linear-gradient(135deg, rgba(0, 43, 134, 0.95), rgba(9, 20, 24, 0.95))" } else { "rgba(10, 14, 22, 0.72)" },
                                ),
                                div { style: "color: var(--text-muted); font-size: 0.75rem; letter-spacing: 0.08em; text-transform: uppercase; font-weight: 700;", { t(language, "register.step2.label") } }
                                div { style: "color: var(--text-light); font-weight: 700; margin-top: 0.2rem;", { t(language, "register.step2.title") } }
                                p { style: "color: var(--text-muted); margin: 0.3rem 0 0; font-size: 0.92rem;", { t(language, "register.step2.description") } }
                            }
                        }

                        form { id: "register-form", onsubmit: on_submit, novalidate: true,
                            div {
                                id: "register-step-identity",
                                "data-register-step": "1",
                                style: format!(
                                    "display: {}; gap: 1rem;",
                                    if *current_step.read() == 1 { "grid" } else { "none" }
                                ),
                                div {
                                    style: "display: grid; gap: 1rem;",
                                    if let Some(found) = intent.read().clone() {
                                        div {
                                            class: "eq-panel eq-panel--accent eq-panel--tight eq-panel--no-crosshair",
                                            style: "display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.75rem;",
                                            div {
                                                strong { style: "color: var(--text-light);", { t(language, "register.intent.connected") } " " { provider_label(language, &found.provider) } }
                                                if let Some(addr) = found.wallet_address.as_deref() {
                                                    div { style: "color: var(--text-muted); font-family: 'IBM Plex Mono', monospace; font-size: 0.85rem;",
                                                        { crate::utils::wallet_auth::short_address(addr) }
                                                    }
                                                }
                                                p { style: "margin: 0.25rem 0 0; color: var(--text-muted); font-size: 0.88rem;",
                                                    if found.email_verified {
                                                        { t(language, "register.intent.email_verified") }
                                                    } else {
                                                        { t(language, "register.intent.email_needed") }
                                                    }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "btn btn-outline-custom",
                                                onclick: move |_| {
                                                    intent.set(None);
                                                    #[cfg(target_arch = "wasm32")]
                                                    spawn_local(async move {
                                                        let _ = crate::utils::http::rest_text("DELETE", "/api/auth/signup-intent", None).await;
                                                    });
                                                },
                                                { t(language, "register.intent.other_method") }
                                            }
                                        }
                                    } else {
                                        div { style: "display: grid; gap: 0.6rem;",
                                            WalletSignInButton {
                                                lang: language,
                                                on_logged_in: move |_path: String| {
                                                    #[cfg(target_arch = "wasm32")]
                                                    if let Some(window) = web_sys::window() {
                                                        let _ = window.location().set_href(&format!("/{}/dashboard", language.as_path()));
                                                    }
                                                },
                                                on_signup_required: move |_| {
                                                    let mut reload = intent_reload;
                                                    reload.set(reload() + 1);
                                                },
                                            }
                                            a {
                                                class: "btn btn-secondary",
                                                style: "width: 100%;",
                                                href: "/api/auth/google",
                                                { t(language, "auth.oauth.google") }
                                            }
                                            a {
                                                class: "btn btn-secondary",
                                                style: "width: 100%;",
                                                href: "/api/auth/x",
                                                { t(language, "auth.oauth.x") }
                                            }
                                            a {
                                                class: "btn btn-secondary",
                                                style: "width: 100%;",
                                                href: "/api/auth/discord",
                                                { t(language, "auth.oauth.discord") }
                                            }
                                        }
                                        div { style: "text-align: center; color: var(--text-muted); font-size: 0.9rem;",
                                            { t(language, "register.oauth.divider") }
                                        }
                                    }
                                    div {
                                        style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.9rem;",
                                        div { class: "form-group",
                                            label { class: "form-label", { t(language, "register.username") } }
                                            input {
                                                id: "register-username",
                                                class: "form-input",
                                                value: "{username.read()}",
                                                oninput: move |evt| username.set(evt.value().clone()),
                                                placeholder: t(language, "register.placeholder.username"),
                                            }
                                        }
                                        div { class: "form-group",
                                            label { class: "form-label", { t(language, "register.email") } }
                                            input {
                                                id: "register-email",
                                                class: "form-input",
                                                r#type: "email",
                                                value: "{email.read()}",
                                                readonly: intent.read().as_ref().map(|i| i.email_verified).unwrap_or(false),
                                                oninput: move |evt| email.set(evt.value().clone()),
                                                placeholder: t(language, "register.placeholder.email"),
                                            }
                                        }
                                    }
                                    div {
                                        style: if intent.read().is_some() { "display: none;" } else { "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.9rem;" },
                                        div { class: "form-group",
                                            label { class: "form-label", { t(language, "register.password") } }
                                            input {
                                                id: "register-password",
                                                class: "form-input",
                                                r#type: "password",
                                                value: "{password.read()}",
                                                oninput: move |evt| password.set(evt.value().clone()),
                                                placeholder: t(language, "register.placeholder.password"),
                                            }
                                        }
                                        div { class: "form-group",
                                            label { class: "form-label", { t(language, "register.confirm_password") } }
                                            input {
                                                id: "register-confirm-password",
                                                class: "form-input",
                                                r#type: "password",
                                                value: "{confirm_password.read()}",
                                                oninput: move |evt| confirm_password.set(evt.value().clone()),
                                                placeholder: t(language, "register.placeholder.password"),
                                            }
                                        }
                                    }
                                    div {
                                        style: "border-radius: 22px; border: 1px solid rgba(148, 163, 184, 0.16); background: linear-gradient(145deg, rgba(9, 13, 22, 0.96), rgba(10, 28, 26, 0.88)); padding: 1.2rem;",
                                        div { style: "color: var(--text-light); font-weight: 700; font-size: 1.04rem;", { t(language, "register.secure_onboarding.title") } }
                                        p { style: "color: var(--text-muted); margin: 0.45rem 0 0; line-height: 1.6;",
                                            { t(language, "register.secure_onboarding.body") }
                                        }
                                    }
                                    button {
                                        id: "register-next-step",
                                        class: "btn btn-primary",
                                        r#type: "button",
                                        onclick: go_to_plan_step,
                                        style: "width: 100%;",
                                        { t(language, "register.next_step") }
                                    }
                                }
                            }
                            div {
                                id: "register-step-plan",
                                "data-register-step": "2",
                                class: "register-plan-layout",
                                style: format!(
                                    "display: {}; grid-template-columns: minmax(0, 1.45fr) minmax(260px, 0.8fr); gap: 1rem; align-items: start;",
                                    if *current_step.read() == 2 { "grid" } else { "none" }
                                ),
                                div {
                                    style: "border-radius: 24px; border: 1px solid rgba(56, 189, 248, 0.18); background: linear-gradient(160deg, rgba(8, 14, 24, 0.98), rgba(7, 24, 25, 0.95)); padding: 1.1rem;",
                                    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                    // div { class: "form-group",
                                        // label { class: "form-label", { t(language, "register.plan.label") } }
                                        // p { style: "color: var(--text-muted); margin: 0 0 0.9rem; font-size: 0.94rem;",
                                            // { t(language, "register.plan.help") }
                                        // }
                                        // div { class: "register-tier-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 0.85rem;",
                                            // for option in tier_options.clone() {
                                                // button {
                                                    // r#type: "button",
                                                    // class: "btn",
                                                    // style: format!(
                                                        // "text-align: left; border-radius: 22px; padding: 1rem 1rem 1.05rem; min-height: 210px; border: 1px solid {}; background: {}; color: var(--text-light); display: flex; flex-direction: column; gap: 0.45rem; position: relative; box-shadow: {}; transform: {}; transition: transform 160ms ease, box-shadow 160ms ease, border-color 160ms ease;",
                                                        // if *selected_tier.read() == option.id { option.accent } else { "rgba(255,255,255,0.08)" },
                                                        // if *selected_tier.read() == option.id {
                                                            // format!("linear-gradient(155deg, {}, rgba(7, 18, 21, 0.96))", option.accent.replace("0.72", "0.28").replace("0.48", "0.22"))
                                                        // } else {
                                                            // "linear-gradient(155deg, rgba(12, 16, 26, 0.96), rgba(9, 12, 20, 0.92))".to_string()
                                                        // },
                                                        // if *selected_tier.read() == option.id { "0 20px 40px rgba(0,0,0,0.28)" } else { "none" },
                                                        // if *selected_tier.read() == option.id { "translateY(-3px)" } else { "translateY(0)" },
                                                    // ),
                                                    // onclick: move |_| selected_tier.set(option.id.to_string()),
                                                    // if option.featured {
                                                        // span { style: "position: absolute; top: 0.8rem; right: 0.8rem; font-size: 0.68rem; letter-spacing: 0.08em; font-weight: 700; color: #04140f; background: #33d69f; border: 1px solid rgba(255,255,255,0.24); border-radius: 999px; padding: 0.18rem 0.55rem;", { t(language, "register.tier.popular") } }
                                                    // }
                                                    // if *selected_tier.read() == option.id {
                                                        // span { style: "position: absolute; top: 0.85rem; left: 0.85rem; width: 28px; height: 28px; border-radius: 999px; background: rgba(52, 211, 153, 0.18); border: 1px solid rgba(52, 211, 153, 0.7); display: inline-flex; align-items: center; justify-content: center; color: #8ff7c8; font-weight: 800;", "✓" }
                                                    // }
                                                    // strong { style: "font-size: 1.05rem; padding-right: 5.8rem; margin-top: 1.8rem;", { t(language, option.name_key) } }
                                                    // div { style: "font-size: 1.2rem; font-weight: 700; color: var(--text-light);", { t(language, option.price_key) } }
                                                    // div { style: "font-size: 0.89rem; color: var(--text-muted); line-height: 1.5;", { t(language, option.summary_key) } }
                                                    // ul { style: "margin: 0.35rem 0 0; padding-left: 1rem; color: var(--text-muted); display: grid; gap: 0.3rem; font-size: 0.84rem;",
                                                        // for bullet_key in option.bullet_keys {
                                                            // li { { t(language, bullet_key) } }
                                                        // }
                                                    // }
                                                // }
                                            // }
                                        // }
                                    // }
                                    // div { class: "register-checkout-grid", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.8rem;" ,
                                        // div { class: "form-group", style: "margin-bottom: 0;",
                                            // label { class: "form-label", { t(language, "register.billing.label") } }
                                            // select {
                                                // class: "form-input",
                                                // value: "{selected_billing.read()}",
                                                // onchange: move |evt| selected_billing.set(evt.value()),
                                                // option { value: "monthly", { t(language, "register.billing.monthly") } }
                                                // option { value: "annual", { t(language, "register.billing.annual") } }
                                                // option { value: "annual_installments", { t(language, "register.billing.annual_installments") } }
                                            // }
                                        // }
                                        // div { class: "form-group", style: "margin-bottom: 0;",
                                            // label { class: "form-label", { t(language, "register.payment.label") } }
                                            // select {
                                                // class: "form-input",
                                                // value: "{selected_payment_method.read()}",
                                                // onchange: move |evt| selected_payment_method.set(evt.value()),
                                                // option { value: "stripe", { t(language, "register.payment.stripe") } }
                                                // option { value: "crypto", { t(language, "register.payment.crypto") } }
                                            // }
                                        // }
                                    // }
                                    div { class: "form-group",
                                        label { class: "form-label", r#for: "register-discovery", { t(language, "register.discovery.label") } }
                                        select {
                                            id: "register-discovery",
                                            class: "form-input",
                                            value: "{discovery_source.read()}",
                                            onchange: move |evt| discovery_source.set(evt.value()),
                                            option { value: "", { t(language, "register.discovery.skip") } }
                                            option { value: "chatgpt", { t(language, "register.discovery.chatgpt") } }
                                            option { value: "other_ai", { t(language, "register.discovery.other_ai") } }
                                            option { value: "google", { t(language, "register.discovery.google") } }
                                            option { value: "youtube", { t(language, "register.discovery.youtube") } }
                                            option { value: "x_twitter", { t(language, "register.discovery.x_twitter") } }
                                            option { value: "community", { t(language, "register.discovery.community") } }
                                            option { value: "friend", { t(language, "register.discovery.friend") } }
                                            option { value: "other", { t(language, "register.discovery.other") } }
                                        }
                                        if matches!(discovery_source.read().as_str(), "other_ai" | "community" | "other") {
                                            input {
                                                class: "form-input",
                                                style: "margin-top: 0.5rem;",
                                                r#type: "text",
                                                maxlength: "120",
                                                aria_label: t(language, "register.discovery.detail_placeholder"),
                                                placeholder: t(language, "register.discovery.detail_placeholder"),
                                                value: "{discovery_detail.read()}",
                                                oninput: move |evt| discovery_detail.set(evt.value()),
                                            }
                                        }
                                        small { style: "color: var(--text-muted); display: block; margin-top: 0.35rem;", { t(language, "register.discovery.hint") } }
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
                                                    style: "color: var(--accent-brand); text-decoration: underline;",
                                                    { t(language, "register.legal.terms") }
                                                }
                                                " "
                                                { t(language, "register.legal.and") }
                                                " "
                                                Link {
                                                    to: Route::PrivacyRoute { lang: language },
                                                    style: "color: var(--accent-brand); text-decoration: underline;",
                                                    { t(language, "register.legal.privacy") }
                                                }
                                                { t(language, "register.legal.suffix") }
                                            }
                                        }
                                    }
                                    div { class: "form-group", style: "margin-top: 0.25rem;",
                                        label { class: "form-label", style: "display: flex; align-items: center; gap: 0.6rem;" ,
                                            input {
                                                r#type: "checkbox",
                                                checked: *accept_disclaimer.read(),
                                                oninput: move |_| {
                                                    let current = *accept_disclaimer.read();
                                                    accept_disclaimer.set(!current);
                                                },
                                            }
                                            span { style: "color: var(--text-muted); font-size: 0.95rem;",
                                                { t(language, "register.disclaimer") }
                                            }
                                        }
                                    }
                                    div { class: "form-group", style: "margin-top: 0.25rem;",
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
                                    div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-top: 0.5rem;",
                                        button {
                                            id: "register-back-step",
                                            class: "btn btn-outline-custom",
                                            r#type: "button",
                                            onclick: go_to_identity_step,
                                            style: "flex: 1 1 180px;",
                                            { t(language, "register.back") }
                                        }
                                        button {
                                            class: "btn btn-primary",
                                            r#type: "submit",
                                            onclick: on_click_submit,
                                            disabled: *loading.read(),
                                            style: "flex: 1 1 240px;",
                                            { if *loading.read() { t(language, "register.submitting") } else { t(language, "register.submit") } }
                                        }
                                    }
                                }
                                div {
                                    style: "border-radius: 24px; border: 1px solid rgba(0, 178, 252, 0.14); background: linear-gradient(180deg, rgba(10, 18, 26, 0.96), rgba(7, 24, 21, 0.94)); padding: 1.1rem; position: sticky; top: 6.5rem;",
                                    div { style: "color: var(--text-muted); font-size: 0.76rem; text-transform: uppercase; letter-spacing: 0.08em; font-weight: 700;", { t(language, "register.summary.selection") } }
                                    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                    // div { style: "color: var(--text-light); font-size: 1.35rem; font-weight: 700; margin-top: 0.35rem;",
                                        // "{selected_plan_name(language, selected_tier.read().as_str(), &tier_options)}"
                                    // }
                                    // div { style: "color: var(--accent-brand); font-size: 1rem; font-weight: 700; margin-top: 0.25rem;",
                                        // "{selected_plan_price(language, selected_tier.read().as_str(), &tier_options)}"
                                    // }
                                    // p { style: "color: var(--text-muted); line-height: 1.6; margin: 0.8rem 0 0;",
                                        // "{selected_plan_summary(language, selected_tier.read().as_str(), &tier_options)}"
                                    // }
                                    div { style: "margin-top: 1rem; padding-top: 1rem; border-top: 1px solid rgba(148, 163, 184, 0.14); display: grid; gap: 0.55rem; color: var(--text-muted); font-size: 0.92rem;",
                                        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                                        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                                        // div { strong { style: "color: var(--text-light);", { t(language, "register.summary.billing") } } { selected_billing_label(language, selected_billing.read().as_str()) } }
                                        // div { strong { style: "color: var(--text-light);", { t(language, "register.summary.payment") } } { selected_payment_label(language, selected_payment_method.read().as_str()) } }
                                        div { strong { style: "color: var(--text-light);", { t(language, "register.summary.account") } } "{email.read()}" }
                                    }
                                }
                            }
                        }

                        if let Some(msg) = status_message.read().clone() {
                            div { class: "eq-panel eq-panel--accent eq-panel--tight eq-panel--no-crosshair",
                                style: "margin-top: 1rem; display: flex; align-items: center; gap: 0.6rem;",
                                span { class: "eq-pill eq-pill--accent eq-live" }
                                p { style: "margin: 0; color: var(--eq-body-ink);", "{msg}" }
                            }
                        }
                        if !debug_trace.read().is_empty() {
                            div { class: "eq-panel eq-panel--flat eq-panel--tight eq-panel--no-crosshair",
                                style: "margin-top: 0.5rem; font-family: 'IBM Plex Mono', monospace; font-size: 0.85rem; white-space: pre-wrap; color: var(--text-muted);",
                                "debug: {debug_trace.read().as_str()}"
                            }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "eq-panel eq-panel--tight eq-panel--no-crosshair",
                                style: "margin-top: 0.5rem; border-color: rgba(255, 71, 87, 0.35); background: rgba(255, 71, 87, 0.06);",
                                p { style: "margin: 0; color: #ffb3ba;", "{err}" }
                            }
                        }
                        if let Some(msg) = trial_message.read().clone() {
                            div { class: "eq-panel eq-panel--accent",
                                style: "margin-top: 0.5rem;",
                                p { class: "eq-kicker", { t(language, "register.trial.active") } }
                                p { class: "eq-display eq-display--md", style: "margin-bottom: 0.6rem;", { t(language, "register.trial.welcome") } }
                                p { style: "margin: 0 0 1rem; color: var(--eq-body-ink);", "{msg}" }
                                Link { class: "btn btn-outline-custom", to: Route::LoginRoute { lang: language }, { t(language, "register.trial.login_cta") } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
struct SignupIntentView {
    provider: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    suggested_username: Option<String>,
    #[serde(default)]
    wallet_address: Option<String>,
}

fn provider_label(language: Language, provider: &str) -> &'static str {
    match provider {
        "google" => "Google",
        "x" => "X",
        "discord" => "Discord",
        _ => t(language, "register.intent.wallet"),
    }
}

/// The paid plan as checkout query parameters (`tier=pro&billing=annual&…`),
/// or `None` for the free plan. Coupon and reseller ride along from the URL.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn checkout_query(tier: String, billing: String, payment_method: String) -> Option<String> {
    if tier.trim().is_empty() || tier == "free" {
        return None;
    }
    let mut params = vec![format!("tier={tier}")];
    if !billing.trim().is_empty() {
        params.push(format!("billing={billing}"));
    }
    if !payment_method.trim().is_empty() {
        params.push(format!("payment_method={payment_method}"));
    }
    for key in ["coupon", "reseller"] {
        if let Some(value) = query_param(key).filter(|value| !value.trim().is_empty()) {
            params.push(format!("{key}={value}"));
        }
    }
    Some(params.join("&"))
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

/// The one-value acquisition label used by campaign URLs. Prefer the explicit
/// `origin` parameter, while supporting the conventional UTM equivalent.
fn campaign_origin_from_query() -> Option<String> {
    query_param("origin").or_else(|| query_param("utm_source"))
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
    // Contact-sales tiers (Enterprise) have no self-serve checkout — they are
    // shown on the public pricing page with a "Contact sales" CTA, but must not
    // appear as a selectable plan in the signup flow.
    pricing_tiers()
        .into_iter()
        .filter(|tier| !tier.contact_sales)
        .collect()
}

fn selected_plan_name(language: Language, selected_tier: &str, options: &[RegisterTierOption]) -> &'static str {
    let key = options
        .iter()
        .find(|option| option.id == selected_tier)
        .map(|option| option.name_key)
        .unwrap_or("register.tier.pro.name");
    t(language, key)
}

fn selected_plan_price(language: Language, selected_tier: &str, options: &[RegisterTierOption]) -> &'static str {
    let key = options
        .iter()
        .find(|option| option.id == selected_tier)
        .map(|option| option.price_key)
        .unwrap_or("register.tier.pro.price");
    t(language, key)
}

fn selected_plan_summary(language: Language, selected_tier: &str, options: &[RegisterTierOption]) -> &'static str {
    let key = options
        .iter()
        .find(|option| option.id == selected_tier)
        .map(|option| option.summary_key)
        .unwrap_or("register.tier.pro.summary");
    t(language, key)
}

fn selected_billing_label(language: Language, billing: &str) -> &'static str {
    let key = match billing {
        "annual" => "register.billing.annual",
        "annual_installments" => "register.billing.annual_installments",
        _ => "register.billing.monthly",
    };
    t(language, key)
}

fn selected_payment_label(language: Language, payment: &str) -> &'static str {
    let key = match payment {
        "crypto" => "register.payment.crypto",
        "performance" => "register.payment.performance",
        _ => "register.payment.stripe",
    };
    t(language, key)
}

fn initial_selected_tier() -> String {
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // Signup is free-only while pricing is hidden, so no paid checkout starts after registering.
    // query_param("tier")
        // .filter(|value| matches!(value.as_str(), "free" | "basic" | "pro" | "advanced"))
        // .unwrap_or_else(|| "pro".to_string())
    "free".to_string()
}

fn initial_selected_billing() -> String {
    query_param("billing")
        .filter(|value| matches!(value.as_str(), "monthly" | "annual" | "annual_installments"))
        .unwrap_or_else(|| "monthly".to_string())
}

fn initial_selected_payment_method() -> String {
    query_param("payment_method")
        .map(|value| match value.as_str() {
            "card" | "link" | "paypal" | "wallet" => "stripe".to_string(),
            other => other.to_string(),
        })
        // "performance" (profit-share billing) intentionally omitted — the SaaS-only
        // billing positioning means signup no longer offers profit-tied payment.
        .filter(|value| matches!(value.as_str(), "stripe" | "crypto"))
        .unwrap_or_else(|| "stripe".to_string())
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
fn parse_register_error(language: Language, raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return t(language, "register.error.try_again").to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return friendly_register_error(language, msg);
        }
        if let Some(msg) = value.get("error").and_then(|m| m.as_str()) {
            return friendly_register_error(language, msg);
        }
        if let Some(msg) = value.get("detail").and_then(|m| m.as_str()) {
            return friendly_register_error(language, msg);
        }
    }
    friendly_register_error(language, trimmed)
}

#[cfg(target_arch = "wasm32")]
fn friendly_register_error(language: Language, message: &str) -> String {
    let normalized = message.trim();
    if normalized.is_empty() {
        return t(language, "register.error.try_again").to_string();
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
            "{}{normalized}",
            t(language, "register.fallback.http500_prefix")
        );
    }
    if lower.contains("email") && lower.contains("use") {
        log_register("register:cause email already in use");
        return t(language, "register.error.email_already").to_string();
    }
    if lower.contains("email") && lower.contains("exist") {
        log_register("register:cause email already exists");
        return t(language, "register.error.email_already").to_string();
    }
    if lower.contains("username") && lower.contains("exists") {
        log_register("register:cause username already exists");
        return t(language, "register.error.username_taken").to_string();
    }
    if lower.contains("already exists") {
        log_register("register:cause account already exists");
        return t(language, "register.error.account_exists").to_string();
    }
    if lower.contains("username, email, and password are required") {
        log_register("register:cause required_fields_missing_backend");
        return t(language, "register.error.required_fields_backend").to_string();
    }
    if lower.contains("terms of service") || lower.contains("risk acknowledgment") {
        log_register("register:cause legal_acceptance_required_backend");
        return t(language, "register.error.legal_required_backend").to_string();
    }
    if lower.contains("valid email is required") {
        log_register("register:cause invalid_email_backend");
        return t(language, "register.error.invalid_email_backend").to_string();
    }
    if lower.contains("password") && lower.contains("short") {
        log_register("register:cause weak_password_backend");
        return t(language, "register.error.password_short_backend").to_string();
    }
    if lower.contains("could not send confirmation email") || lower.contains("email send failed") {
        log_register("register:cause confirmation_email_send_failed");
        return t(language, "register.error.confirmation_email_failed").to_string();
    }
    if lower.contains("configuration")
        || lower.contains("temporarily unavailable")
        || lower.contains("database")
    {
        log_register("register:cause backend_unavailable");
        return t(language, "register.error.backend_unavailable").to_string();
    }
    if lower.contains("authentication failed unexpectedly") {
        log_register("register:cause unexpected backend failure");
        return t(language, "register.error.unexpected_failure").to_string();
    }
    if lower.contains("service unavailable") {
        log_register("register:cause service unavailable");
        return t(language, "register.error.service_unavailable").to_string();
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
            "{}{normalized}",
            t(language, "register.fallback.http500_prefix")
        );
    }
    log_register(&format!("register:cause backend_response {}", normalized));
    format!("{}{normalized}", t(language, "register.error.generic_prefix"))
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
    language: Language,
    username: &str,
    email: &str,
    password: &str,
    affiliate_address: Option<String>,
    legal_accepted: bool,
    consent_language: &str,
    captcha_token: Option<String>,
    signup_plan: Option<String>,
    discovery_source: Option<String>,
    discovery_detail: Option<String>,
) -> Result<(String, bool), String> {
    send_frontend_log(
        "register",
        "info",
        "request_started",
        Some(format!(
            "affiliate_present={} legal_accepted={} consent_language={} captcha_present={}",
            affiliate_address.is_some(),
            legal_accepted,
            consent_language,
            captcha_token.is_some(),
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
        "cf_turnstile_token": captcha_token,
        "signup_plan": signup_plan,
        "discovery_source": discovery_source,
        "discovery_detail": discovery_detail,
    });
    let response = match grpc_text("POST", "/api/auth/register", Some(body.to_string())).await {
        Ok(value) => value,
        Err(err) => {
            log_register("register:request_failed");
            send_frontend_log("register", "error", "request_failed", None).await;
            return Err(parse_register_error(language, err));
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

    send_frontend_log(
        "register",
        "info",
        "request_completed",
        None,
    )
    .await;

    if let Ok(value) = serde_json::from_str::<Value>(&response) {
        let session_started = value
            .get("session_started")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return Ok((msg.to_string(), session_started));
        }
        return Ok((response, session_started));
    }
    Ok((response, false))
}

#[cfg(not(target_arch = "wasm32"))]
fn perform_register_with_affiliate(
    language: Language,
    _username: &str,
    _email: &str,
    _password: &str,
    _affiliate_address: Option<String>,
    _legal_accepted: bool,
    _consent_language: &str,
    _captcha_token: Option<String>,
    _signup_plan: Option<String>,
    _discovery_source: Option<String>,
    _discovery_detail: Option<String>,
) -> Result<(String, bool), String> {
    Err(t(language, "register.error.web_only").to_string())
}
