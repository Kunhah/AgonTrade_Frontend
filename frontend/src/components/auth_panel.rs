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
use web_sys::{Headers, Request, RequestInit, RequestMode, Response};

#[cfg(target_arch = "wasm32")]
const AUTH_TOKEN_KEY: &str = "kairos_auth_token";
#[cfg(target_arch = "wasm32")]
const AUTH_USER_KEY: &str = "kairos_auth_user";

#[derive(Clone, Debug, Default, PartialEq)]
struct LoginState {
    identifier_input: String,
    email_input: String,
    password_input: String,
    error: Option<String>,
    info: Option<String>,
    is_registering: bool,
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
        to_owned![did_restore];
        let on_login = props.on_login.clone();
        move || {
            if *did_restore.read() {
                return;
            }
            did_restore.set(true);
            #[cfg(target_arch = "wasm32")]
            {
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

    let allow_register = props.allow_register;
    let handle_login = {
        let on_login = props.on_login.clone();
        move |evt: FormEvent| {
            evt.prevent_default();
            #[cfg(target_arch = "wasm32")]
            {
                let form = login.read().clone();
                if form.is_registering && allow_register {
                    spawn_local({
                        let form = form.clone();
                        to_owned![login];
                        async move {
                            match perform_register(&form.identifier_input, &form.email_input, &form.password_input).await {
                                Ok(message) => {
                                    login.set(LoginState {
                                        identifier_input: form.identifier_input,
                                        email_input: form.email_input,
                                        password_input: String::new(),
                                        error: None,
                                        info: Some(format!("{message} Once confirmed, sign in below.")),
                                        is_registering: false,
                                    });
                                }
                                Err(err) => {
                                    login.write().error = Some(err);
                                    login.write().info = None;
                                }
                            }
                        }
                    });
                    return;
                }
                spawn_local({
                    let form = form.clone();
                    to_owned![login];
                    let on_login = on_login.clone();
                    async move {
                        match perform_login(&form.identifier_input, &form.password_input).await {
                            Ok((tok, user)) => {
                                set_local_storage_item(AUTH_TOKEN_KEY, &tok);
                                set_local_storage_item(AUTH_USER_KEY, &user);
                                login.set(LoginState::default());
                                on_login.call(AuthSession {
                                    token: tok,
                                    username: user,
                                });
                            }
                            Err(err) => {
                                login.write().error = Some(err);
                                login.write().info = None;
                            }
                        }
                    }
                });
            }
        }
    };

    let show_register = allow_register;

    let identifier_label = if show_register && login.read().is_registering {
        t(language, "register.username")
    } else {
        t(language, "dashboard.auth.identifier")
    };
    let identifier_placeholder = if show_register && login.read().is_registering {
        "satoshi".to_string()
    } else {
        t(language, "dashboard.auth.identifier_placeholder").to_string()
    };

    rsx! {
        div { class: "auth-form",
            h2 { style: "color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;", { t(language, "dashboard.auth.title") } }
            form { id: "login-form", onsubmit: handle_login,
                div { class: "form-group",
                    label { class: "form-label", r#for: "identifier", "{identifier_label}" }
                    input {
                        r#type: "text",
                        id: "identifier",
                        name: "identifier",
                        class: "form-input",
                        required: true,
                        placeholder: "{identifier_placeholder}",
                        value: "{login.read().identifier_input}",
                        oninput: move |e| login.write().identifier_input = e.value(),
                    }
                }
                if show_register && login.read().is_registering {
                    div { class: "form-group",
                        label { class: "form-label", r#for: "email", { t(language, "register.email") } }
                        input {
                            r#type: "email",
                            id: "email",
                            name: "email",
                            class: "form-input",
                            required: true,
                            value: "{login.read().email_input}",
                            oninput: move |e| login.write().email_input = e.value(),
                        }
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
                        { if show_register && login.read().is_registering { "Create account" } else { t(language, "dashboard.auth.login_button") } }
                    }
                }
                if show_register {
                    div { class: "form-group", style: "text-align: center; margin-top: 0.5rem;",
                        button {
                            r#type: "button",
                            class: "btn btn-secondary",
                            style: "width: 100%;",
                            onclick: move |_| {
                                let mut state = login.write();
                                state.is_registering = !state.is_registering;
                                state.error = None;
                                state.info = None;
                            },
                            { if login.read().is_registering { "Back to login" } else { "Create account" } }
                        }
                    }
                }
                if let Some(info) = &login.read().info {
                    div { class: "info-message", style: "color: var(--accent-green); margin-top: 0.75rem; text-align: center;", "{info}" }
                }
                if let Some(err) = &login.read().error {
                    div { id: "auth-error", class: "error-message", "{err}" }
                } else {
                    div { id: "auth-error", class: "error-message hidden" }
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
async fn perform_register(username: &str, email: &str, password: &str) -> Result<String, String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = serde_json::json!({ "username": username, "email": email, "password": password });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/auth/register", &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    let text = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
        .await
        .ok()
        .and_then(|t| t.as_string())
        .unwrap_or_else(|| "Unexpected server response".into());

    if resp.ok() {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
                return Ok(msg.to_string());
            }
        }
        return Ok(text);
    }

    Err(text)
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

    let body = serde_json::json!({ "username": identifier, "password": password });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/auth/login", &opts).map_err(|e| format!("{e:?}"))?;
    let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
    headers.append("Content-Type", "application/json").ok();
    request.headers().set("Content-Type", "application/json").ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        let text = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
            .await
            .ok()
            .and_then(|t| t.as_string())
            .unwrap_or_else(|| "Invalid credentials".into());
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
