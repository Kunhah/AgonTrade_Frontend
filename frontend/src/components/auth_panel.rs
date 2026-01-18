use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Request, RequestCredentials, RequestInit, RequestMode, Response};

#[cfg(target_arch = "wasm32")]
const AUTH_TOKEN_KEY: &str = "epochalquant_auth_token";
#[cfg(target_arch = "wasm32")]
const AUTH_USER_KEY: &str = "epochalquant_auth_user";
#[cfg(target_arch = "wasm32")]
const OAUTH_TOKEN_PARAM: &str = "token";
#[cfg(target_arch = "wasm32")]
const OAUTH_USER_PARAM: &str = "username";
#[cfg(target_arch = "wasm32")]
const OAUTH_ERROR_PARAM: &str = "error";

#[derive(Clone, Debug, Default, PartialEq)]
struct LoginState {
    identifier_input: String,
    password_input: String,
    loading: bool,
    error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuthSession {
    pub token: String,
    pub username: String,
}

#[derive(Props, PartialEq, Clone)]
pub struct AuthPanelProps {
    pub lang: Language,
    pub on_login: EventHandler<AuthSession>,
    #[props(default = true)]
    pub allow_register: bool,
}

#[component]
pub fn AuthPanel(props: AuthPanelProps) -> Element {
    let language = props.lang;
    let mut login = use_signal(LoginState::default);
    let did_restore = use_signal(|| false);

    use_effect({
        to_owned![did_restore, login];
        let on_login = props.on_login.clone();
        move || {
            if *did_restore.read() {
                return;
            }
            did_restore.set(true);
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(err) = get_query_param(OAUTH_ERROR_PARAM) {
                    login.write().error = Some(friendly_oauth_error(&err));
                    return;
                }
                if let Some(token) = get_query_param(OAUTH_TOKEN_PARAM) {
                    let user = get_query_param(OAUTH_USER_PARAM).unwrap_or_default();
                    if !token.trim().is_empty() {
                        set_local_storage_item(AUTH_TOKEN_KEY, &token);
                        if !user.trim().is_empty() {
                            set_local_storage_item(AUTH_USER_KEY, &user);
                        }
                        on_login.call(AuthSession {
                            token,
                            username: user,
                        });
                        return;
                    }
                }
                if let Some(saved_token) = get_local_storage_item(AUTH_TOKEN_KEY) {
                    let saved_user = get_local_storage_item(AUTH_USER_KEY).unwrap_or_default();
                    if !saved_token.trim().is_empty() {
                        on_login.call(AuthSession {
                            token: saved_token,
                            username: saved_user,
                        });
                    }
                }
            }
        }
    });

    let handle_login = {
        let on_login = props.on_login.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            #[cfg(target_arch = "wasm32")]
            {
                let form = login.read().clone();
                if form.identifier_input.trim().is_empty() || form.password_input.trim().is_empty() {
                    login.write().error = Some("Please enter your username/email and password.".to_string());
                    return;
                }
                login.write().loading = true;
                login.write().error = None;
                spawn_local({
                    let form = form.clone();
                    to_owned![login];
                    let on_login = on_login.clone();
                    async move {
                        log_auth("login:start");
                        send_frontend_log("login", "info", "start", None).await;
                        match perform_login(&form.identifier_input, &form.password_input).await {
                            Ok((tok, user)) => {
                                log_auth(&format!("login:success user={}", user));
                                send_frontend_log(
                                    "login",
                                    "info",
                                    "success",
                                    Some(format!("user={}", user)),
                                )
                                .await;
                                set_local_storage_item(AUTH_TOKEN_KEY, &tok);
                                set_local_storage_item(AUTH_USER_KEY, &user);
                                login.set(LoginState::default());
                                on_login.call(AuthSession {
                                    token: tok,
                                    username: user,
                                });
                            }
                            Err(err) => {
                                log_auth(&format!("login:error {}", err));
                                send_frontend_log(
                                    "login",
                                    "error",
                                    "failure",
                                    Some(err.clone()),
                                )
                                .await;
                                login.write().error = Some(err);
                                login.write().loading = false;
                            }
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                login.write().error = Some("Login is only supported in the web build.".to_string());
            }
        }
    };

    let show_register = props.allow_register;
    let register_href = format!("/{}/register", language.as_path());

    rsx! {
        div { class: "auth-form",
            h2 { style: "color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;", { t(language, "dashboard.auth.title") } }
            form { id: "login-form", onsubmit: handle_login,
                div { class: "form-group",
                    label { class: "form-label", r#for: "identifier", { t(language, "dashboard.auth.identifier") } }
                    input {
                        r#type: "text",
                        id: "identifier",
                        name: "identifier",
                        class: "form-input",
                        required: true,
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
                        name: "password",
                        class: "form-input",
                        required: true,
                        value: "{login.read().password_input}",
                        oninput: move |e| login.write().password_input = e.value(),
                    }
                }
                div { class: "form-group",
                    button { r#type: "submit", class: "btn btn-primary", style: "width: 100%;",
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

#[cfg(target_arch = "wasm32")]
pub fn clear_auth_storage() {
    clear_local_storage_item(AUTH_TOKEN_KEY);
    clear_local_storage_item(AUTH_USER_KEY);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_auth_storage() {}

#[cfg(target_arch = "wasm32")]
fn get_local_storage_item(key: &str) -> Option<String> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok().flatten()?;
    storage.get_item(key).ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn get_query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let search = location.search().ok()?;
    let trimmed = search.trim_start_matches('?');
    for pair in trimmed.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if key == name {
                return Some(value.replace('+', " "));
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn friendly_oauth_error(raw: &str) -> String {
    let cleaned = raw.replace('+', " ");
    if cleaned.is_empty() {
        "Social login failed. Please try again.".to_string()
    } else {
        format!("Social login failed: {cleaned}")
    }
}

#[cfg(target_arch = "wasm32")]
fn set_local_storage_item(key: &str, value: &str) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.set_item(key, value);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn clear_local_storage_item(key: &str) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.remove_item(key);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_login_error(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Login failed. Please check your credentials.".to_string();
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if let Some(msg) = value.get("error").and_then(|m| m.as_str()) {
            return friendly_login_error(msg);
        }
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return friendly_login_error(msg);
        }
    }
    friendly_login_error(trimmed)
}

#[cfg(target_arch = "wasm32")]
fn friendly_login_error(message: &str) -> String {
    let normalized = message.trim();
    if normalized.is_empty() {
        return "Login failed. Please check your credentials.".to_string();
    }
    let lower = normalized.to_lowercase();
    if lower.contains("invalid credentials") {
        return "Login failed: incorrect email/username or password.".to_string();
    }
    if lower.contains("confirm your email") {
        return "Please confirm your email before logging in.".to_string();
    }
    if lower.contains("unauthorized") {
        return "Login failed. Please check your credentials.".to_string();
    }
    format!("Login failed: {normalized}")
}

#[cfg(target_arch = "wasm32")]
async fn perform_login(identifier: &str, password: &str) -> Result<(String, String), String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_credentials(web_sys::RequestCredentials::SameOrigin);

    let body = serde_json::json!({ "username": identifier, "password": password });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/auth/login", &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;
    log_auth(&format!("login:response status={}", resp.status()));
    send_frontend_log(
        "login",
        "info",
        "response",
        Some(format!("status={}", resp.status())),
    )
    .await;

    if !resp.ok() {
        let text = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
            .await
            .ok()
            .and_then(|t| t.as_string())
            .unwrap_or_else(|| "Invalid credentials".into());
        log_auth(&format!("login:failure_body {}", text));
        send_frontend_log(
            "login",
            "warn",
            "response_body",
            Some(text.clone()),
        )
        .await;
        return Err(parse_login_error(text));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    let token = value
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or("Missing token")?
        .to_string();
    let user = value
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((token, user))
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
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_credentials(RequestCredentials::SameOrigin);
    opts.set_body(&JsValue::from_str(&payload.to_string()));

    if let Ok(request) = Request::new_with_str_and_init("/api/log", &opts) {
        let _ = request.headers().set("Content-Type", "application/json");
        if let Some(window) = web_sys::window() {
            let _ = JsFuture::from(window.fetch_with_request(&request)).await;
        }
    }
}
