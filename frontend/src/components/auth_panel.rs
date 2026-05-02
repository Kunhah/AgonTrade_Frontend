use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use sha2::{Digest, Sha256};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::window;

use crate::components::captcha::Captcha;
use crate::i18n::{t, Language};

const LOGIN_FAILURES_BEFORE_CAPTCHA: u32 = 3;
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
    let value = js_sys::Reflect::get(
        &window,
        &wasm_bindgen::JsValue::from_str("__eqBootstrapUser"),
    )
    .ok()?;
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
fn notify_auth_changed() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(event) = web_sys::Event::new("eq-auth-changed") else {
        return;
    };
    let _ = window.dispatch_event(&event);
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
    email_otp_input: String,
    totp_input: String,
    requires_email_otp: bool,
    requires_totp: bool,
    loading: bool,
    error: Option<String>,
    failure_count: u32,
    captcha_token: Option<String>,
}

impl LoginState {
    fn requires_verification_code(&self) -> bool {
        self.requires_email_otp || self.requires_totp
    }

    fn requires_captcha(&self) -> bool {
        self.failure_count >= LOGIN_FAILURES_BEFORE_CAPTCHA
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
struct LoginFailure {
    message: String,
    requires_email_otp: bool,
    requires_totp: bool,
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
                        login.write().error = Some(friendly_oauth_error(language, &err));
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
            remove_bootstrap_fallback_otp();
        }
    });

    let mut submit_login = {
        let on_login = props.on_login.clone();
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                let form = login.read().clone();
                let in_verify = form.requires_verification_code();
                if in_verify {
                    if form.identifier_input.trim().is_empty()
                        || form.password_input.trim().is_empty()
                    {
                        login.write().requires_email_otp = false;
                        login.write().requires_totp = false;
                        login.write().error = Some(
                            t(language, "auth.error.session_timeout").to_string(),
                        );
                        return;
                    }
                    let needs_email = form.requires_email_otp;
                    let needs_totp = form.requires_totp;
                    let email_filled = !form.email_otp_input.trim().is_empty();
                    let totp_filled = !form.totp_input.trim().is_empty();
                    if (needs_email && !email_filled) || (needs_totp && !totp_filled) {
                        login.write().error = Some(
                            t(language, "auth.error.verification_code_required").to_string(),
                        );
                        return;
                    }
                } else if form.identifier_input.trim().is_empty()
                    || form.password_input.trim().is_empty()
                {
                    login.write().error =
                        Some(t(language, "dashboard.auth.error.missing_credentials").to_string());
                    return;
                }
                if form.requires_captcha()
                    && form
                        .captcha_token
                        .as_ref()
                        .map(|v| v.trim().is_empty())
                        .unwrap_or(true)
                {
                    login.write().error = Some(t(language, "captcha.required").to_string());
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
                                "identifier={} email_otp_present={} totp_present={}",
                                form.identifier_input.trim(),
                                !form.email_otp_input.trim().is_empty(),
                                !form.totp_input.trim().is_empty()
                            )),
                        )
                        .await;
                        match perform_login(
                            language,
                            &form.identifier_input,
                            &form.password_input,
                            &form.email_otp_input,
                            &form.totp_input,
                            form.captcha_token.clone(),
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
                                        "user={} identifier={} email_otp_present={} totp_present={}",
                                        session.username,
                                        form.identifier_input.trim(),
                                        !form.email_otp_input.trim().is_empty(),
                                        !form.totp_input.trim().is_empty()
                                    )),
                                )
                                .await;
                                set_logout_in_progress(false);
                                set_bootstrap_user(&session);
                                notify_auth_changed();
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
                                        "identifier={} requires_email_otp={} requires_totp={} cause={}",
                                        form.identifier_input.trim(),
                                        err.requires_email_otp,
                                        err.requires_totp,
                                        err.message
                                    )),
                                )
                                .await;
                                let mut login_write = login.write();
                                login_write.error = Some(err.message.clone());
                                login_write.loading = false;
                                if err.requires_email_otp || err.requires_totp {
                                    login_write.requires_email_otp = err.requires_email_otp;
                                    login_write.requires_totp = err.requires_totp;
                                } else {
                                    login_write.password_input.clear();
                                    login_write.failure_count =
                                        login_write.failure_count.saturating_add(1);
                                }
                                login_write.captcha_token = None;
                                if !err.requires_email_otp {
                                    login_write.email_otp_input.clear();
                                }
                                if !err.requires_totp {
                                    login_write.totp_input.clear();
                                }
                            }
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                login.write().error =
                    Some(t(language, "dashboard.auth.error.web_only").to_string());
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
    let show_register = props.allow_register;
    let register_href = format!("/{}/register", language.as_path());
    let reset_href = format!("/{}/reset-password", language.as_path());

    let in_verify_step = login.read().requires_verification_code();
    let needs_email = login.read().requires_email_otp;
    let needs_totp = login.read().requires_totp;
    let needs_captcha = login.read().requires_captcha();
    let identifier_value = login.read().identifier_input.clone();

    rsx! {
        div { class: "auth-form",
            h2 { style: "color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;",
                if in_verify_step {
                    { t(language, "auth.verify.title") }
                } else {
                    { t(language, "dashboard.auth.title") }
                }
            }
            form { id: "login-form", onsubmit: handle_login, autocomplete: "off",
                if !in_verify_step {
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
                            style: "padding: 0; font-size: 0.9rem; font-weight: 600; color: rgba(146, 177, 164, 0.96); text-decoration: none; display: inline-flex; align-items: center; gap: 0.42rem;",
                            span {
                                style: "display: inline-flex; width: 1.28rem; height: 1.28rem; align-items: center; justify-content: center; border-radius: 999px; background: rgba(122, 156, 142, 0.12); border: 1px solid rgba(122, 156, 142, 0.2); color: rgba(178, 212, 196, 0.9); font-size: 0.76rem;",
                                "?"
                            }
                            { t(language, "auth.reset.link") }
                        }
                    }
                } else {
                    div { class: "form-group",
                        style: "padding: 0.85rem 0.95rem; border-radius: 12px; background: rgba(0,182,133,0.08); border: 1px solid rgba(0,182,133,0.28); color: var(--text-light); display: flex; align-items: flex-start; gap: 0.7rem;",
                        span {
                            style: "flex: 0 0 auto; display: inline-flex; width: 1.6rem; height: 1.6rem; align-items: center; justify-content: center; border-radius: 999px; background: rgba(0,182,133,0.18); color: var(--accent-green); font-weight: 700;",
                            "2"
                        }
                        div {
                            style: "flex: 1 1 auto;",
                            div { style: "font-weight: 700; margin-bottom: 0.15rem;",
                                if needs_email && needs_totp {
                                    { t(language, "auth.verify.both_codes_title") }
                                } else if needs_totp {
                                    { t(language, "auth.verify.totp_title") }
                                } else {
                                    { t(language, "auth.verify.email_title") }
                                }
                            }
                            div { style: "color: var(--text-muted); font-size: 0.92rem; line-height: 1.4;",
                                if needs_email && needs_totp {
                                    {format!("{} {}. {}", t(language, "auth.verify.signed_in_as"), identifier_value, t(language, "auth.verify.both_codes_explanation"))}
                                } else if needs_totp {
                                    {format!("{} {}. {}", t(language, "auth.verify.signed_in_as"), identifier_value, t(language, "auth.verify.totp_explanation"))}
                                } else {
                                    {format!("{} {}. {}", t(language, "auth.verify.signed_in_as"), identifier_value, t(language, "auth.verify.email_explanation"))}
                                }
                            }
                        }
                    }
                    if needs_email && needs_totp {
                        div { class: "form-group",
                            label { class: "form-label", r#for: "otp-email", { t(language, "auth.verify.email_label") } }
                            input {
                                r#type: "text",
                                id: "otp-email",
                                class: "form-input",
                                autocomplete: "one-time-code",
                                inputmode: "numeric",
                                maxlength: "8",
                                placeholder: t(language, "auth.verify.email_placeholder"),
                                value: "{login.read().email_otp_input}",
                                oninput: move |e| login.write().email_otp_input = e.value(),
                            }
                        }
                        div { class: "form-group",
                            label { class: "form-label", r#for: "otp-totp", { t(language, "auth.verify.totp_label") } }
                            input {
                                r#type: "text",
                                id: "otp-totp",
                                class: "form-input",
                                autocomplete: "one-time-code",
                                inputmode: "numeric",
                                maxlength: "6",
                                placeholder: t(language, "auth.verify.totp_placeholder"),
                                value: "{login.read().totp_input}",
                                oninput: move |e| login.write().totp_input = e.value(),
                            }
                        }
                    } else {
                        div { class: "form-group",
                            label { class: "form-label", r#for: "verification-code", { t(language, "auth.verify.code_label") } }
                            input {
                                r#type: "text",
                                id: "verification-code",
                                class: "form-input",
                                style: "font-size: 1.15rem; letter-spacing: 0.18em; text-align: center; font-family: 'Roboto Mono', ui-monospace, monospace;",
                                autocomplete: "one-time-code",
                                inputmode: "numeric",
                                maxlength: "8",
                                placeholder: "123456",
                                autofocus: true,
                                value: if needs_totp { "{login.read().totp_input}" } else { "{login.read().email_otp_input}" },
                                oninput: move |e| {
                                    let value = e.value();
                                    let mut state = login.write();
                                    if state.requires_totp {
                                        state.totp_input = value;
                                    } else {
                                        state.email_otp_input = value;
                                    }
                                },
                            }
                        }
                    }
                }
                if needs_captcha && !in_verify_step {
                    div { class: "form-group",
                        label { class: "form-label", style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "captcha.label") } }
                        p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0 0 0.4rem;", { t(language, "captcha.help") } }
                        Captcha {
                            lang: language,
                            theme: "dark".to_string(),
                            on_token: move |token: Option<String>| {
                                login.write().captcha_token = token;
                            },
                        }
                    }
                }
                div { class: "form-group",
                    button {
                        r#type: "submit",
                        class: "btn btn-primary",
                        style: "width: 100%;",
                        disabled: login.read().loading,
                        {
                            if login.read().loading {
                                if in_verify_step { t(language, "auth.verify.verifying") } else { t(language, "auth.verify.signing_in") }
                            } else if in_verify_step {
                                t(language, "auth.verify.submit")
                            } else {
                                t(language, "dashboard.auth.login_button")
                            }
                        }
                    }
                }
                if in_verify_step {
                    div { class: "form-group", style: "text-align: center; margin-top: 0.25rem;",
                        button {
                            r#type: "button",
                            class: "btn btn-link",
                            style: "background: transparent; border: 0; color: var(--text-muted); font-size: 0.88rem; cursor: pointer; padding: 0.4rem;",
                            disabled: login.read().loading,
                            onclick: move |_| {
                                let mut state = login.write();
                                state.requires_email_otp = false;
                                state.requires_totp = false;
                                state.email_otp_input.clear();
                                state.totp_input.clear();
                                state.password_input.clear();
                                state.error = None;
                            },
                            { t(language, "auth.verify.use_different") }
                        }
                    }
                }
                if !in_verify_step && show_register {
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
            if !in_verify_step {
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
        notify_auth_changed();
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
pub fn redirect_to_home(language: Language) {
    let target = format!("/{}", language.as_path());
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
fn friendly_oauth_error(language: Language, raw: &str) -> String {
    if raw.is_empty() {
        t(language, "auth.oauth.error_generic").to_string()
    } else {
        format!("{}{raw}", t(language, "auth.oauth.error_prefix"))
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_login_error(language: Language, raw: String) -> LoginFailure {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        let msg = value
            .get("error")
            .and_then(|m| m.as_str())
            .or_else(|| value.get("message").and_then(|m| m.as_str()))
            .or_else(|| value.get("detail").and_then(|m| m.as_str()))
            .unwrap_or(trimmed);
        let mut failure = friendly_login_error(language, msg);
        if let Some(required) = value.get("email_otp_required").and_then(|v| v.as_bool()) {
            failure.requires_email_otp = required;
        }
        if let Some(required) = value.get("totp_required").and_then(|v| v.as_bool()) {
            failure.requires_totp = required;
        }
        return failure;
    }
    friendly_login_error(language, trimmed)
}

#[cfg(target_arch = "wasm32")]
fn friendly_login_error(language: Language, message: &str) -> LoginFailure {
    let normalized = message.trim();
    if normalized.is_empty() {
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    let lower = normalized.to_lowercase();
    if lower.contains("http 500")
        || lower.contains("backend communication failure")
        || lower.contains("all request targets failed")
        || lower.contains("request build error")
    {
        log_auth(&format!(
            "login:cause synthetic_http_500_transport reason={normalized}"
        ));
        return LoginFailure {
            message: format!(
                "{}{normalized}",
                t(language, "dashboard.auth.error.fallback_http500_prefix")
            ),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("failed to fetch")
        || lower.contains("network/cors error")
        || lower.contains("network error")
        || lower.contains("cors")
    {
        log_auth(&format!(
            "login:cause backend unreachable or CORS reason={normalized}"
        ));
        return LoginFailure {
            message: format!(
                "{}{normalized}",
                t(language, "dashboard.auth.error.fallback_http500_prefix")
            ),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("invalid credentials") {
        log_auth("login:cause invalid credentials");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_credentials").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("not found") {
        log_auth("login:cause user not found");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_credentials").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("confirm your email") {
        log_auth("login:cause email unconfirmed");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.confirm_email").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("csrf")
        || lower.contains("missing csrf")
        || lower.contains("invalid csrf")
        || lower.contains("session")
    {
        log_auth("login:cause session or csrf");
        return LoginFailure {
            message: t(language, "auth.error.session_expired").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("unauthorized") {
        log_auth("login:cause unauthorized");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.login_failed").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("two-factor authentication required")
        || lower.contains("two factor authentication required")
    {
        log_auth("login:cause verification required");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.verification_required").to_string(),
            requires_email_otp: true,
            requires_totp: false,
        };
    }
    if lower.contains("invalid two-factor authentication code")
        || lower.contains("invalid two factor authentication code")
    {
        log_auth("login:cause invalid verification code");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.invalid_verification_code").to_string(),
            requires_email_otp: true,
            requires_totp: false,
        };
    }
    if lower.contains("another admin must approve this login") {
        log_auth("login:cause admin approval required");
        return LoginFailure {
            message: t(language, "dashboard.auth.error.admin_approval_required").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("temporarily unavailable")
        || lower.contains("configuration")
        || lower.contains("database")
        || lower.contains("service unavailable")
    {
        log_auth("login:cause backend unavailable");
        return LoginFailure {
            message: t(language, "auth.error.temporarily_unavailable").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    if lower.contains("authentication failed unexpectedly") {
        log_auth("login:cause unexpected backend failure");
        return LoginFailure {
            message: t(language, "auth.error.unexpected_failure").to_string(),
            requires_email_otp: false,
            requires_totp: false,
        };
    }
    log_auth(&format!("login:cause backend_response {}", normalized));
    LoginFailure {
        message: format!(
            "{}{}",
            t(language, "dashboard.auth.error.generic_prefix"),
            normalized
        ),
        requires_email_otp: false,
        requires_totp: false,
    }
}

#[cfg(target_arch = "wasm32")]
async fn perform_login(
    language: Language,
    identifier: &str,
    password: &str,
    email_otp_code: &str,
    totp_code: &str,
    captcha_token: Option<String>,
) -> Result<AuthSession, LoginFailure> {
    let machine_fingerprint = machine_fingerprint();
    let email_otp_value = {
        let trimmed = email_otp_code.trim();
        if trimmed.is_empty() {
            Value::Null
        } else {
            Value::String(trimmed.to_string())
        }
    };
    let totp_value = {
        let trimmed = totp_code.trim();
        if trimmed.is_empty() {
            Value::Null
        } else {
            Value::String(trimmed.to_string())
        }
    };
    let captcha_value = captcha_token
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| Value::String(v.to_string()))
        .unwrap_or(Value::Null);
    let body = serde_json::json!({
        "username": identifier,
        "password": password,
        "email_otp_code": email_otp_value,
        "totp_code": totp_value,
        "machine_fingerprint": machine_fingerprint,
        "cf_turnstile_token": captcha_value,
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
    send_frontend_log("login", "info", "response", Some("status=200".to_string())).await;

    let value: Value = serde_json::from_str(&response).map_err(|e| LoginFailure {
        message: format!("{e:?}"),
        requires_email_otp: false,
        requires_totp: false,
    })?;
    let fallback_session = session_from_login_payload(&value);
    log_auth("login:validating session via /api/users/me");
    match fetch_current_user().await {
        Ok(current) if !current.username.trim().is_empty() => {
            log_auth(&format!(
                "login:session confirmed user={}",
                current.username
            ));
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
            if let Some(session) = fallback_session.clone() {
                if is_rate_limited_error(&err) {
                    log_auth(&format!(
                        "login:accepting login payload after rate-limited session validation user={}",
                        session.username
                    ));
                    return Ok(session);
                }
            }
        }
    }
    match refresh_session().await {
        Ok(()) => {
            log_auth("login:refresh after login succeeded, retrying /api/users/me");
            match fetch_current_user().await {
                Ok(current) if !current.username.trim().is_empty() => {
                    log_auth(&format!(
                        "login:session confirmed after refresh user={}",
                        current.username
                    ));
                    return Ok(AuthSession {
                        username: current.username,
                        tier: current.tier,
                        is_admin: current.is_admin,
                        post_login_path: current.post_login_path,
                    });
                }
                Ok(_) => {
                    log_auth("login:session validation after refresh returned empty username");
                }
                Err(err) => {
                    log_auth(&format!(
                        "login:session validation after refresh failed {}",
                        err
                    ));
                    if let Some(session) = fallback_session.clone() {
                        if is_rate_limited_error(&err) {
                            log_auth(&format!(
                                "login:accepting login payload after rate-limited refresh validation user={}",
                                session.username
                            ));
                            return Ok(session);
                        }
                    }
                }
            }
        }
        Err(err) => {
            log_auth(&format!("login:refresh after login failed {}", err));
            if let Some(session) = fallback_session.clone() {
                if is_rate_limited_error(&err) {
                    log_auth(&format!(
                        "login:accepting login payload after rate-limited refresh user={}",
                        session.username
                    ));
                    return Ok(session);
                }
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
            t(language, "auth.error.session_not_established").to_string()
        } else {
            format!(
                "{} {fallback_user}{}",
                t(language, "auth.error.session_succeeded_for"),
                t(language, "auth.error.session_not_established_user")
            )
        },
        requires_email_otp: false,
        requires_totp: false,
    })
}

#[cfg(target_arch = "wasm32")]
fn session_from_login_payload(value: &Value) -> Option<AuthSession> {
    let username = value.get("username")?.as_str()?.trim();
    if username.is_empty() {
        return None;
    }
    Some(AuthSession {
        username: username.to_string(),
        tier: value
            .get("tier")
            .and_then(|v| v.as_i64())
            .unwrap_or_default() as i32,
        is_admin: value
            .get("is_admin")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        post_login_path: value
            .get("post_login_path")
            .and_then(|v| v.as_str())
            .filter(|v| !v.trim().is_empty())
            .unwrap_or("/dashboard")
            .to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
fn is_rate_limited_error(err: &str) -> bool {
    err.to_ascii_lowercase().contains("too many requests")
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
        let resolved =
            js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new())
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
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&pathname));
    }
    log_auth("login:scrubbed sensitive query params from URL");
}

#[cfg(target_arch = "wasm32")]
fn remove_bootstrap_fallback_otp() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    for id in [
        "otp-fallback-wrap",
        "otp-fallback",
        "otp-back-btn",
        "otp-step-title",
        "otp-step-help",
        "login-inline-error",
    ] {
        if let Some(element) = document.get_element_by_id(id) {
            element.remove();
        }
    }
    for id in ["identifier", "password"] {
        if let Some(element) = document.get_element_by_id(id) {
            let _ = element.remove_attribute("readonly");
            if let Some(parent) = element.parent_element() {
                let _ = parent.remove_attribute("style");
            }
        }
    }
    if let Some(form) = document.get_element_by_id("login-form") {
        let _ = form.remove_attribute("data-eq-otp-mode");
    }
}

#[cfg(target_arch = "wasm32")]
fn log_auth(message: &str) {
    web_sys::console::log_1(&format!("[auth] {}", message).into());
}

#[cfg(target_arch = "wasm32")]
async fn send_frontend_log(source: &str, level: &str, event: &str, detail: Option<String>) {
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
