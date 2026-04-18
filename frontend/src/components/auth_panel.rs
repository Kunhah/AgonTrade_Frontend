use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use sha2::{Digest, Sha256};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::window;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{get_cookie, rest_json, rest_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::decoded_query_param;
#[cfg(target_arch = "wasm32")]
use crate::utils::public_jwt::decode_public_jwt_username;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
const OAUTH_USER_PARAM: &str = "username";
#[cfg(target_arch = "wasm32")]
const OAUTH_ERROR_PARAM: &str = "error";
#[cfg(target_arch = "wasm32")]
const LOGOUT_IN_PROGRESS_STORAGE_KEY: &str = "eq_logout_in_progress";

#[cfg(target_arch = "wasm32")]
fn bootstrap_current_user() -> Option<CurrentUserResponse> {
    let window = web_sys::window()?;
    let value = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("__eqBootstrapUser")).ok()?;
    if value.is_null() || value.is_undefined() {
        return None;
    }
    let json = js_sys::JSON::stringify(&value).ok()?.as_string()?;
    serde_json::from_str(&json).ok()
}

#[cfg(target_arch = "wasm32")]
fn set_bootstrap_user(session: &AuthSession) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let user = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &user,
        &wasm_bindgen::JsValue::from_str("username"),
        &wasm_bindgen::JsValue::from_str(&session.username),
    );
    let _ = js_sys::Reflect::set(
        &user,
        &wasm_bindgen::JsValue::from_str("tier"),
        &wasm_bindgen::JsValue::from_f64(session.tier as f64),
    );
    let _ = js_sys::Reflect::set(
        &user,
        &wasm_bindgen::JsValue::from_str("is_admin"),
        &wasm_bindgen::JsValue::from_bool(session.is_admin),
    );
    let _ = js_sys::Reflect::set(
        &user,
        &wasm_bindgen::JsValue::from_str("post_login_path"),
        &wasm_bindgen::JsValue::from_str(&session.post_login_path),
    );
    let _ = js_sys::Reflect::set(
        &window,
        &wasm_bindgen::JsValue::from_str("__eqBootstrapUser"),
        &user,
    );
}

#[cfg(target_arch = "wasm32")]
fn logout_in_progress() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(Some(storage)) = window.session_storage() else {
        return false;
    };
    matches!(
        storage
            .get_item(LOGOUT_IN_PROGRESS_STORAGE_KEY)
            .ok()
            .flatten()
            .as_deref(),
        Some("1")
    )
}

#[cfg(target_arch = "wasm32")]
fn set_logout_in_progress(active: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(Some(storage)) = window.session_storage() else {
        return;
    };
    if active {
        let _ = storage.set_item(LOGOUT_IN_PROGRESS_STORAGE_KEY, "1");
    } else {
        let _ = storage.remove_item(LOGOUT_IN_PROGRESS_STORAGE_KEY);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LoginState {
    identifier_input: String,
    password_input: String,
    otp_input: String,
    requires_verification_code: bool,
    loading: bool,
    error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct ResetRequestState {
    email_input: String,
    loading: bool,
    error: Option<String>,
    status: Option<String>,
    open: bool,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
struct LoginFailure {
    message: String,
    requires_verification_code: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuthSession {
    pub username: String,
    pub tier: i32,
    pub is_admin: bool,
    pub post_login_path: String,
}

#[derive(Props, PartialEq, Clone)]
pub struct AuthPanelProps {
    pub lang: Language,
    pub on_login: EventHandler<AuthSession>,
    #[props(default = true)]
    pub allow_register: bool,
    #[props(default = true)]
    pub restore_session: bool,
}

#[component]
pub fn AuthPanel(props: AuthPanelProps) -> Element {
    let language = props.lang;
    let mut login = use_signal(LoginState::default);
    let mut reset_request = use_signal(ResetRequestState::default);
    let did_restore = use_signal(|| false);

    use_effect({
        to_owned![did_restore, login];
        let on_login = props.on_login.clone();
        let restore_session = props.restore_session;
        move || {
            if *did_restore.read() || !restore_session {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            if logout_in_progress() {
                did_restore.set(true);
                return;
            }
            did_restore.set(true);
            #[cfg(target_arch = "wasm32")]
            {
                let on_login = on_login.clone();
                let mut login = login.clone();
                spawn_local(async move {
                    if login.read().identifier_input.trim().is_empty() {
                        if let Some(token) = get_cookie("access_token_public") {
                            if let Some(username) = decode_public_jwt_username(&token) {
                                login.write().identifier_input = username;
                            }
                        }
                    }
                    if let Some(err) = decoded_query_param(OAUTH_ERROR_PARAM) {
                        login.write().error = Some(friendly_oauth_error(&err));
                        return;
                    }
                    if let Some(user) = bootstrap_current_user() {
                        log_auth(&format!(
                            "restore:bootstrap hint username={} tier={} admin={}",
                            user.username, user.tier, user.is_admin
                        ));
                    }
                    match fetch_current_user().await {
                        Ok(user) => {
                            on_login.call(AuthSession {
                                username: user.username,
                                tier: user.tier,
                                is_admin: user.is_admin,
                                post_login_path: user.post_login_path,
                            });
                            return;
                        }
                        Err(_) => {
                            if refresh_session().await.is_ok() {
                                if let Ok(user) = fetch_current_user().await {
                                    on_login.call(AuthSession {
                                        username: user.username,
                                        tier: user.tier,
                                        is_admin: user.is_admin,
                                        post_login_path: user.post_login_path,
                                    });
                                    return;
                                }
                            }
                        }
                    }
                    if let Some(user) = decoded_query_param(OAUTH_USER_PARAM) {
                        if !user.trim().is_empty() {
                            login.write().identifier_input = user;
                        }
                    }
                });
            }
        }
    });
    use_effect(move || {
        #[cfg(target_arch = "wasm32")]
        {
            scrub_sensitive_query_params();
        }
    });

    let mut submit_login = {
        let on_login = props.on_login.clone();
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let form = login.read().clone();
                if form.identifier_input.trim().is_empty() || form.password_input.trim().is_empty() {
                    login.write().error =
                        Some(t(language, "dashboard.auth.error.missing_credentials").to_string());
                    return;
                }
                login.write().loading = true;
                login.write().error = None;
                spawn_local({
                    let form = form.clone();
                    to_owned![login];
                    let on_login = on_login.clone();
                    let language = language;
                    async move {
                        log_auth("login:start");
                        send_frontend_log(
                            "login",
                            "info",
                            "start",
                            Some(format!(
                                "identifier={} otp_present={}",
                                form.identifier_input.trim(),
                                !form.otp_input.trim().is_empty()
                            )),
                        )
                        .await;
                        match perform_login(
                            language,
                            &form.identifier_input,
                            &form.password_input,
                            &form.otp_input,
                        )
                        .await
                        {
                            Ok(session) => {
                                log_auth(&format!("login:success user={}", session.username));
                                send_frontend_log(
                                    "login",
                                    "info",
                                    "success",
                                    Some(format!(
                                        "user={} identifier={} otp_present={}",
                                        session.username,
                                        form.identifier_input.trim(),
                                        !form.otp_input.trim().is_empty()
                                    )),
                                )
                                .await;
                                set_logout_in_progress(false);
                                set_bootstrap_user(&session);
                                login.set(LoginState::default());
                                on_login.call(session);
                            }
                            Err(err) => {
                                log_auth(&format!("login:error {}", err.message));
                                send_frontend_log(
                                    "login",
                                    "error",
                                    "failure",
                                    Some(format!(
                                        "identifier={} requires_verification_code={} cause={}",
                                        form.identifier_input.trim(),
                                        err.requires_verification_code,
                                        err.message
                                    )),
                                )
                                .await;
                                let mut login_write = login.write();
                                login_write.error = Some(err.message.clone());
                                login_write.loading = false;
                                login_write.password_input.clear();
                                if err.requires_verification_code {
                                    login_write.requires_verification_code = true;
                                }
                            }
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                login.write().error = Some(t(language, "dashboard.auth.error.web_only").to_string());
            }
        }
    };

    let handle_login = {
        let mut submit_login = submit_login.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            submit_login();
        }
    };
    let handle_login_click = {
        let mut submit_login = submit_login.clone();
        move |evt: MouseEvent| {
            evt.prevent_default();
            submit_login();
        }
    };

    let mut request_reset = {
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let email_value = reset_request.read().email_input.trim().to_string();
                if email_value.is_empty() {
                    reset_request.write().error =
                        Some("Enter the e-mail address linked to your account.".to_string());
                    return;
                }
                reset_request.write().loading = true;
                reset_request.write().error = None;
                reset_request.write().status = None;
                spawn_local({
                    to_owned![reset_request];
                    async move {
                        match request_password_reset(&email_value).await {
                            Ok(message) => {
                                let mut state = reset_request.write();
                                state.loading = false;
                                state.status = Some(message);
                                state.error = None;
                            }
                            Err(message) => {
                                let mut state = reset_request.write();
                                state.loading = false;
                                state.error = Some(message);
                                state.status = None;
                            }
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                reset_request.write().error =
                    Some("Password reset is only available in the web app.".to_string());
            }
        }
    };

    let show_register = props.allow_register;
    let register_href = format!("/{}/register", language.as_path());
    let reset_href = format!("/{}/reset-password", language.as_path());

    rsx! {
        div { class: "auth-form",
            h2 { style: "color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;", { t(language, "dashboard.auth.title") } }
            form { id: "login-form", onsubmit: handle_login, autocomplete: "off",
                div { class: "form-group",
                    label { class: "form-label", r#for: "identifier", { t(language, "dashboard.auth.identifier") } }
                    input {
                        r#type: "text",
                        id: "identifier",
                        class: "form-input",
                        required: true,
                        autocomplete: "off",
                        placeholder: t(language, "dashboard.auth.identifier_placeholder"),
                        value: "{login.read().identifier_input}",
                        oninput: move |e| login.write().identifier_input = e.value(),
                    }
                }
                div { class: "form-group",
                    label { class: "form-label", r#for: "password", { t(language, "dashboard.auth.password") } }
                    input {
                        r#type: "password",
                        id: "password",
                        class: "form-input",
                        required: true,
                        autocomplete: "off",
                        value: "{login.read().password_input}",
                        oninput: move |e| login.write().password_input = e.value(),
                    }
                }
                div { class: "form-group", style: "margin-top: -0.15rem; display: flex; gap: 0.75rem; align-items: center; justify-content: space-between; flex-wrap: wrap;",
                    a {
                        class: "btn btn-link",
                        href: "{reset_href}",
                        style: "padding: 0; font-size: 0.9rem; font-weight: 600; color: var(--accent-green); text-decoration: none; display: inline-flex; align-items: center; gap: 0.42rem;",
                        span {
                            style: "display: inline-flex; width: 1.28rem; height: 1.28rem; align-items: center; justify-content: center; border-radius: 999px; background: rgba(0, 200, 150, 0.14); border: 1px solid rgba(0, 200, 150, 0.22); font-size: 0.76rem;",
                            "?"
                        }
                        { t(language, "auth.reset.link") }
                    }
                    button {
                        r#type: "button",
                        class: "btn btn-link",
                        style: "padding: 0; font-size: 0.88rem; color: var(--text-muted); text-decoration: underline;",
                        onclick: move |_| {
                            let next_open = !reset_request.read().open;
                            let identifier = login.read().identifier_input.trim().to_string();
                            let mut state = reset_request.write();
                            state.open = next_open;
                            state.error = None;
                            state.status = None;
                            if next_open && state.email_input.trim().is_empty() && identifier.contains('@') {
                                state.email_input = identifier;
                            }
                        },
                        { if reset_request.read().open { t(language, "auth.reset.inline.hide") } else { t(language, "auth.reset.inline.open") } }
                    }
                }
                if reset_request.read().open {
                    div {
                        class: "form-group",
                        style: "padding: 1rem; border: 1px solid rgba(0, 200, 150, 0.14); border-radius: 18px; background: linear-gradient(180deg, rgba(10, 18, 22, 0.96), rgba(14, 24, 28, 0.92)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.03);",
                        div {
                            style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 0.8rem; margin-bottom: 0.9rem; flex-wrap: wrap;",
                            div {
                                div { style: "color: var(--accent-green); font-size: 0.76rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", { t(language, "auth.reset.inline.title") } }
                                p {
                                    style: "margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.93rem;",
                                    { t(language, "auth.reset.inline.body") }
                                }
                            }
                            button {
                                r#type: "button",
                                class: "btn btn-link",
                                style: "padding: 0; font-size: 0.88rem; color: var(--text-muted); text-decoration: none;",
                                onclick: move |_| {
                                    let mut state = reset_request.write();
                                    state.open = false;
                                    state.error = None;
                                    state.status = None;
                                },
                                { t(language, "common.close") }
                            }
                        }
                        label { class: "form-label", r#for: "reset-email", { t(language, "auth.reset.email_label") } }
                        input {
                            r#type: "email",
                            id: "reset-email",
                            class: "form-input",
                            autocomplete: "email",
                            placeholder: t(language, "auth.reset.email_placeholder"),
                            value: "{reset_request.read().email_input}",
                            oninput: move |e| reset_request.write().email_input = e.value(),
                        }
                        p {
                            style: "margin: 0.65rem 0 0; color: var(--text-muted); font-size: 0.92rem;",
                            { t(language, "auth.reset.inline.help") }
                        }
                        div { style: "display: flex; gap: 0.75rem; margin-top: 0.9rem; flex-wrap: wrap;",
                            button {
                                r#type: "button",
                                class: "btn btn-secondary",
                                onclick: move |_| request_reset(),
                                disabled: reset_request.read().loading,
                                {
                                    if reset_request.read().loading {
                                        { t(language, "auth.reset.inline.sending") }
                                    } else {
                                        { t(language, "auth.reset.inline.send") }
                                    }
                                }
                            }
                            a {
                                class: "btn btn-outline-custom",
                                style: "min-width: min(11rem, 100%);",
                                href: "{reset_href}",
                                { t(language, "auth.reset.inline.open_page") }
                            }
                        }
                        if let Some(msg) = &reset_request.read().status {
                            div {
                                class: "alert alert-success",
                                style: "margin-top: 0.85rem;",
                                "{msg}"
                            }
                        }
                        if let Some(err) = &reset_request.read().error {
                            div {
                                class: "error-message",
                                style: "margin-top: 0.85rem;",
                                "{err}"
                            }
                        }
                    }
                }
                if login.read().requires_verification_code {
                    div { class: "form-group",
                        label { class: "form-label", r#for: "otp", { t(language, "dashboard.auth.verification_label") } }
                        input {
                            r#type: "text",
                            id: "otp",
                            class: "form-input",
                            autocomplete: "off",
                            placeholder: t(language, "dashboard.auth.verification_placeholder"),
                            value: "{login.read().otp_input}",
                            oninput: move |e| login.write().otp_input = e.value(),
                        }
                        small {
                            style: "display: block; margin-top: 0.4rem; color: var(--text-muted);",
                            { t(language, "dashboard.auth.verification_help") }
                        }
                    }
                }
                div { class: "form-group",
                    button {
                        r#type: "submit",
                        onclick: handle_login_click,
                        class: "btn btn-primary",
                        style: "width: 100%;",
                        disabled: login.read().loading,
                        { if login.read().loading { "Signing in..." } else { t(language, "dashboard.auth.login_button") } }
                    }
                }
                if show_register {
                    div { class: "form-group", style: "text-align: center; margin-top: 0.5rem;",
                        a {
                            class: "btn btn-secondary",
                            style: "width: 100%;",
                            href: "{register_href}",
                            { t(language, "nav.register") }
                        }
                    }
                }
                if let Some(err) = &login.read().error {
                    div { id: "auth-error", class: "error-message", "{err}" }
                } else {
                    div { id: "auth-error", class: "error-message hidden" }
                }
            }
            div { style: "text-align: center; margin: 1rem 0 0.75rem; color: var(--text-muted); font-size: 0.9rem;",
                { t(language, "auth.oauth.divider") }
            }
            div { style: "display: grid; gap: 0.6rem;",
                a {
                    class: "btn btn-secondary",
                    href: "/api/auth/google",
                    { t(language, "auth.oauth.google") }
                }
                a {
                    class: "btn btn-secondary",
                    href: "/api/auth/x",
                    { t(language, "auth.oauth.x") }
                }
            }
        }
    }
}

pub fn clear_auth_storage() {
    #[cfg(target_arch = "wasm32")]
    {
        clear_cookie("access_token");
        clear_cookie("refresh_token");
        clear_cookie("access_token_public");
        clear_cookie("csrf_token");
        clear_local_storage("epochalquant_auth_token");
        if let Some(window) = window() {
            let _ = js_sys::Reflect::set(
                &window,
                &wasm_bindgen::JsValue::from_str("__eqBootstrapUser"),
                &wasm_bindgen::JsValue::NULL,
            );
        }

    }
}

#[cfg(target_arch = "wasm32")]
pub async fn logout_current_session() {
    set_logout_in_progress(true);
    let _ = rest_text("POST", "/api/auth/logout", None).await;
    clear_auth_storage();
}

#[cfg(target_arch = "wasm32")]
pub fn redirect_to_login(language: Language) {
    let target = format!("/{}/login?logout=1", language.as_path());
    if let Some(window) = window() {
        let _ = window.location().set_href(&target);
    }
}

#[cfg(target_arch = "wasm32")]
fn clear_cookie(name: &str) {
    if let Some(window) = window() {
        if let Some(document) = window.document() {
            let document: web_sys::HtmlDocument = match document.dyn_into() {
                Ok(doc) => doc,
                Err(_) => return,
            };
            let value = format!("{name}=; Path=/; Max-Age=0; SameSite=Lax");
            let _ = document.set_cookie(&value);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn clear_local_storage(key: &str) {
    if let Some(window) = window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.remove_item(key);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn friendly_oauth_error(raw: &str) -> String {
    if raw.is_empty() {
        "Social login failed. Please try again.".to_string()
    } else {
        format!("Social login failed: {raw}")
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_login_error(language: Language, raw: String) -> LoginFailure {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_verification_code: false,
        };
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(msg) = value.get("error").and_then(|m| m.as_str()) {
            return friendly_login_error(language, msg);
        }
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return friendly_login_error(language, msg);
        }
        if let Some(msg) = value.get("detail").and_then(|m| m.as_str()) {
            return friendly_login_error(language, msg);
        }
    }
    friendly_login_error(language, trimmed)
}

#[cfg(target_arch = "wasm32")]
fn parse_password_reset_request_error(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Could not send the reset link. Please try again.".to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        for key in ["message", "error", "detail"] {
            if let Some(message) = value.get(key).and_then(|v| v.as_str()) {
                return message.to_string();
            }
        }
    }
    trimmed.to_string()
}

#[cfg(target_arch = "wasm32")]
fn friendly_login_error(language: Language, message: &str) -> LoginFailure {
    let normalized = message.trim();
    if normalized.is_empty() {
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_verification_code: false,
        };
    }
    let lower = normalized.to_lowercase();
    if lower.contains("http 500")
        || lower.contains("backend communication failure")
        || lower.contains("all request targets failed")
        || lower.contains("request build error")
    {
        log_auth(&format!("login:cause synthetic_http_500_transport reason={normalized}"));
        return LoginFailure {
            message: format!(
                "HTTP 500: Login failed because frontend could not communicate with backend. Reason: {normalized}"
            ),
            requires_verification_code: false,
        };
    }
    if lower.contains("failed to fetch")
        || lower.contains("network/cors error")
        || lower.contains("network error")
        || lower.contains("cors")
    {
        log_auth(&format!("login:cause backend unreachable or CORS reason={normalized}"));
        return LoginFailure {
            message: format!(
                "HTTP 500: Login failed because frontend could not communicate with backend. Reason: {normalized}"
            ),
            requires_verification_code: false,
        };
    }
    if lower.contains("invalid credentials") {
        log_auth("login:cause invalid credentials");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_credentials").to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("not found") {
        log_auth("login:cause user not found");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_credentials").to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("confirm your email") {
        log_auth("login:cause email unconfirmed");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.confirm_email").to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("csrf")
        || lower.contains("missing csrf")
        || lower.contains("invalid csrf")
        || lower.contains("session")
    {
        log_auth("login:cause session or csrf");
        return LoginFailure {
            message: "Your session expired. Please refresh and try again.".to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("unauthorized") {
        log_auth("login:cause unauthorized");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("two-factor authentication required")
        || lower.contains("two factor authentication required")
    {
        log_auth("login:cause verification required");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.verification_required").to_string(),
            requires_verification_code: true,
        };
    }
    if lower.contains("invalid two-factor authentication code")
        || lower.contains("invalid two factor authentication code")
    {
        log_auth("login:cause invalid verification code");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_verification_code").to_string(),
            requires_verification_code: true,
        };
    }
    if lower.contains("another admin must approve this login") {
        log_auth("login:cause admin approval required");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.admin_approval_required").to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("temporarily unavailable")
        || lower.contains("configuration")
        || lower.contains("database")
        || lower.contains("service unavailable")
    {
        log_auth("login:cause backend unavailable");
        return LoginFailure {
            message: "Login is temporarily unavailable. Please try again in a few minutes."
                .to_string(),
            requires_verification_code: false,
        };
    }
    if lower.contains("authentication failed unexpectedly") {
        log_auth("login:cause unexpected backend failure");
        return LoginFailure {
            message: "Login failed due to an unexpected server error. Please try again."
                .to_string(),
            requires_verification_code: false,
        };
    }
    log_auth(&format!("login:cause backend_response {}", normalized));
    LoginFailure {
        message: format!(
            "{}{}",
            t(language, "dashboard.auth.error.generic_prefix"),
            normalized
        ),
        requires_verification_code: false,
    }
}

#[cfg(target_arch = "wasm32")]
async fn perform_login(
    language: Language,
    identifier: &str,
    password: &str,
    otp_code: &str,
) -> Result<AuthSession, LoginFailure> {
    let machine_fingerprint = machine_fingerprint();
    let otp_value = {
        let trimmed = otp_code.trim();
        if trimmed.is_empty() {
            Value::Null
        } else {
            Value::String(trimmed.to_string())
        }
    };
    let body = serde_json::json!({
        "username": identifier,
        "password": password,
        "otp_code": otp_value,
        "machine_fingerprint": machine_fingerprint,
    });
    let response = match rest_text("POST", "/api/auth/login", Some(body.to_string())).await {
        Ok(value) => value,
        Err(err) => {
            log_auth("login:request_failed");
            send_frontend_log("login", "warn", "request_failed", None).await;
            return Err(parse_login_error(language, err));
        }
    };
    log_auth("login:response status=200");
    send_frontend_log(
        "login",
        "info",
        "response",
        Some("status=200".to_string()),
    )
    .await;

    let value: Value = serde_json::from_str(&response).map_err(|e| LoginFailure {
        message: format!("{e:?}"),
        requires_verification_code: false,
    })?;
    log_auth("login:validating session via /api/users/me");
    match fetch_current_user().await {
        Ok(current) if !current.username.trim().is_empty() => {
            log_auth(&format!("login:session confirmed user={}", current.username));
            return Ok(AuthSession {
                username: current.username,
                tier: current.tier,
                is_admin: current.is_admin,
                post_login_path: current.post_login_path,
            });
        }
        Ok(_) => {
            log_auth("login:session validation returned empty username");
        }
        Err(err) => {
            log_auth(&format!("login:session validation failed {}", err));
        }
    }
    if refresh_session().await.is_ok() {
        log_auth("login:refresh after login succeeded, retrying /api/users/me");
        if let Ok(current) = fetch_current_user().await {
            if !current.username.trim().is_empty() {
                log_auth(&format!("login:session confirmed after refresh user={}", current.username));
                return Ok(AuthSession {
                    username: current.username,
                    tier: current.tier,
                    is_admin: current.is_admin,
                    post_login_path: current.post_login_path,
                });
            }
        }
    }
    let fallback_user = value
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    Err(LoginFailure {
        message: if fallback_user.is_empty() {
            "Login response succeeded, but the browser session was not established.".to_string()
        } else {
            format!(
                "Login succeeded for {fallback_user}, but the browser session was not established."
            )
        },
        requires_verification_code: false,
    })
}

#[cfg(target_arch = "wasm32")]
async fn request_password_reset(email: &str) -> Result<String, String> {
    let body = serde_json::json!({
        "email": email,
    });
    let response = rest_text(
        "POST",
        "/api/auth/password-reset/request",
        Some(body.to_string()),
    )
    .await
    .map_err(parse_password_reset_request_error)?;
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
fn machine_fingerprint() -> String {
    let mut parts = Vec::new();
    if let Some(win) = window() {
        let nav = win.navigator();
        parts.push(nav.user_agent().unwrap_or_default());
        parts.push(nav.language().unwrap_or_default());
        parts.push(format!("hw:{}", nav.hardware_concurrency()));
        parts.push(format!("touch:{}", nav.max_touch_points()));
        let cookie_enabled = js_sys::Reflect::get(&nav, &"cookieEnabled".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        parts.push(format!("cookie:{cookie_enabled}"));
        if let Some(platform) = js_sys::Reflect::get(&nav, &"platform".into())
            .ok()
            .and_then(|v| v.as_string())
        {
            parts.push(platform);
        }
        if let Ok(screen) = win.screen() {
            parts.push(format!(
                "{}x{}x{}",
                screen.width().unwrap_or_default(),
                screen.height().unwrap_or_default(),
                screen.color_depth().unwrap_or_default()
            ));
        }
        parts.push(format!("dpr:{:.2}", win.device_pixel_ratio()));
        let resolved = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new())
            .resolved_options();
        let tz = js_sys::Reflect::get(&resolved, &"timeZone".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "unknown".to_string());
        parts.push(tz);
        let offset_min = js_sys::Date::new_0().get_timezone_offset();
        parts.push(format!("tz_offset:{offset_min}"));
    }
    if parts.is_empty() {
        "unknown-device".to_string()
    } else {
        let raw = parts.join("|");
        let mut hasher = Sha256::new();
        hasher.update(raw.as_bytes());
        let digest = hasher.finalize();
        format!("v2:{}", hex::encode(digest))
    }
}

#[cfg(target_arch = "wasm32")]
fn scrub_sensitive_query_params() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let search = location.search().unwrap_or_default();
    let lower = search.to_lowercase();
    if !(lower.contains("password=") || lower.contains("identifier=") || lower.contains("otp=")) {
        return;
    }
    let pathname = location.pathname().unwrap_or_else(|_| "/".to_string());
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&pathname),
        );
    }
    log_auth("login:scrubbed sensitive query params from URL");
}

#[cfg(target_arch = "wasm32")]
fn log_auth(message: &str) {
    web_sys::console::log_1(&format!("[auth] {}", message).into());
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
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    rest_json("GET", "/api/users/me", None).await
}

#[cfg(target_arch = "wasm32")]
async fn refresh_session() -> Result<(), String> {
    let _ = rest_text("POST", "/api/auth/refresh", None).await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[derive(Deserialize)]
struct CurrentUserResponse {
    username: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_admin: bool,
    #[serde(default = "default_post_login_path")]
    post_login_path: String,
}

#[cfg(target_arch = "wasm32")]
fn default_post_login_path() -> String {
    "/dashboard".to_string()
}
