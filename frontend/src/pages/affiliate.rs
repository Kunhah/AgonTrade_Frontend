use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
use crate::seo::{apply_seo, affiliate_seo};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Headers, Request, RequestInit, RequestMode, Response};

#[cfg(target_arch = "wasm32")]
const AUTH_TOKEN_KEY: &str = "epochalquant_auth_token";
#[cfg(target_arch = "wasm32")]
const AUTH_USER_KEY: &str = "epochalquant_auth_user";

#[derive(Clone, Debug)]
struct ExampleEarning {
    title: &'static str,
    detail: &'static str,
    payout: &'static str,
}

#[component]
pub fn AffiliatePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = affiliate_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let token = use_signal(|| Option::<String>::None);
    let username = use_signal(|| Option::<String>::None);
    let email = use_signal(|| Option::<String>::None);
    let affiliate_code = use_signal(String::new);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let is_activating = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![token, username, email, affiliate_code];
            move || {
                spawn_local(async move {
                    let stored_token = get_local_storage_item(AUTH_TOKEN_KEY);
                    let stored_user = get_local_storage_item(AUTH_USER_KEY);
                    if let Some(tok) = stored_token {
                        token.set(Some(tok.clone()));
                        if let Some(user) = stored_user {
                            if !user.trim().is_empty() {
                                username.set(Some(user.clone()));
                                if affiliate_code.read().trim().is_empty() {
                                    affiliate_code.set(user);
                                }
                            }
                        }
                        if let Ok(current) = fetch_current_user(&tok).await {
                            username.set(Some(current.username.clone()));
                            email.set(Some(current.email.clone()));
                            if affiliate_code.read().trim().is_empty() {
                                affiliate_code.set(current.username);
                            }
                        }
                    }
                });
            }
        });
    }

    let activate = {
        to_owned![
            token,
            username,
            email,
            affiliate_code,
            status_message,
            error_message,
            is_activating
        ];
        move |_| {
            status_message.set(None);
            error_message.set(None);

            #[cfg(target_arch = "wasm32")]
            {
                let tok = token.read().clone();
                let user_name = username.read().clone();
                let user_email = email.read().clone();
                let code = affiliate_code.read().trim().to_string();

                if tok.is_none() {
                    error_message.set(Some("Sign in to activate your affiliate link.".to_string()));
                    return;
                }
                if code.is_empty() {
                    error_message.set(Some("Add an affiliate code to continue.".to_string()));
                    return;
                }
                if user_name.is_none() || user_email.is_none() {
                    error_message.set(Some("We could not load your profile yet. Try again in a moment.".to_string()));
                    return;
                }

                is_activating.set(true);
                let tok = tok.unwrap();
                let user_name = user_name.unwrap();
                let user_email = user_email.unwrap();
                spawn_local(async move {
                    match register_affiliate(&tok, &code, &user_name, &user_email).await {
                        Ok(_) => {
                            status_message.set(Some("Affiliate activated. Your link is ready.".to_string()));
                        }
                        Err(err) => {
                            error_message.set(Some(err));
                        }
                    }
                    is_activating.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Affiliate activation is only supported in the web build.".to_string()));
            }
        }
    };

    let examples = vec![
        ExampleEarning {
            title: "10 Pro traders",
            detail: "$79/mo plan x 10 referrals",
            payout: "$474/mo at 60%",
        },
        ExampleEarning {
            title: "5 Advanced traders",
            detail: "$149/mo plan x 5 referrals",
            payout: "$447/mo at 60%",
        },
        ExampleEarning {
            title: "Tier 2 earnings",
            detail: "Your affiliate refers 8 Pro traders",
            payout: "$63/mo at 10%",
        },
    ];

    let lang_path = language.as_path().to_string();
    let link_value = affiliate_code.read().trim().to_string();
    let share_link = if link_value.is_empty() {
        format!("/{}/register?ref=YOURCODE", lang_path)
    } else {
        format!("/{}/register?ref={}", lang_path, link_value)
    };
    let mut affiliate_code_input = affiliate_code.clone();

    rsx! {
        div { class: "affiliate-page gradient-bg",
            section { class: "affiliate-hero",
                div { class: "container affiliate-hero-grid",
                    div { class: "affiliate-hero-copy fade-in-up",
                        p { class: "affiliate-eyebrow", "Affiliate Program" }
                        h1 { class: "affiliate-title", "Earn by referring traders" }
                        p { class: "affiliate-subtitle",
                            "Share your link and collect recurring commissions whenever your referrals subscribe."
                        }
                        div { class: "affiliate-highlights",
                            div { class: "affiliate-pill",
                                i { class: "fas fa-chart-line" }
                                span { "Recurring revenue lifetime" }
                            }
                            div { class: "affiliate-pill",
                                i { class: "fas fa-layer-group" }
                                span { "3-tier payouts" }
                            }
                            div { class: "affiliate-pill",
                                i { class: "fas fa-bolt" }
                                span { "Instant activation" }
                            }
                        }
                    }
                    div { class: "affiliate-hero-card glass-card",
                        h3 { "One-click affiliate activation" }
                        p { "Use your username as your referral code or edit it before activating." }
                        div { class: "form-group",
                            label { class: "form-label", "Affiliate code" }
                            input {
                                class: "form-input",
                                r#type: "text",
                                value: "{affiliate_code.read()}",
                                oninput: move |evt| affiliate_code_input.set(evt.value()),
                                placeholder: "your-username",
                            }
                        }
                        if token.read().is_none() {
                            p { class: "form-hint", "Sign in to activate your link." }
                            Link { class: "btn btn-primary-custom", to: Route::LoginPage { lang: language }, "Sign in" }
                        } else {
                            button {
                                class: "btn btn-primary-custom",
                                onclick: activate,
                                disabled: *is_activating.read(),
                                { if *is_activating.read() { "Activating..." } else { "Activate now" } }
                            }
                        }
                        div { class: "affiliate-link-preview",
                            span { "Your referral link" }
                            code { "{share_link}" }
                        }
                        if let Some(msg) = status_message.read().clone() {
                            div { class: "alert alert-success", style: "margin-top: 0.75rem;", "{msg}" }
                        }
                        if let Some(err) = error_message.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{err}" }
                        }
                    }
                }
            }

            section { class: "affiliate-section",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "Commission %" }
                        p { "Three tiers, paid on the discounted amount every renewal." }
                    }
                    div { class: "affiliate-commission-grid",
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Tier 1" }
                            p { "Direct referrals" }
                            span { "60%" }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Tier 2" }
                            p { "Referrals of your affiliates" }
                            span { "10%" }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Tier 3" }
                            p { "Third-level referrals" }
                            span { "5%" }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "Example earnings" }
                        p { "See what recurring payouts can look like each month." }
                    }
                    div { class: "affiliate-earnings-grid",
                        for example in examples.iter() {
                            div { class: "affiliate-earnings-card glass-card",
                                h4 { "{example.title}" }
                                p { "{example.detail}" }
                                span { "{example.payout}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Deserialize)]
struct CurrentUserResponse {
    username: String,
    email: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user(token: &str) -> Result<CurrentUserResponse, String> {
    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let headers = Headers::new().map_err(|_| "Failed to build headers".to_string())?;
    headers
        .set("Authorization", &format!("Bearer {}", token))
        .map_err(|_| "Failed to set auth header".to_string())?;
    opts.set_headers(&headers);

    let request = Request::new_with_str_and_init("/api/users/me", &opts)
        .map_err(|_| "Failed to build request".to_string())?;
    let window = web_sys::window().ok_or("Missing window".to_string())?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Failed to fetch profile".to_string())?;
    let response: Response = response.dyn_into().map_err(|_| "Invalid response".to_string())?;

    if !response.ok() {
        return Err("Failed to fetch profile".to_string());
    }

    let json = JsFuture::from(
        response.json().map_err(|_| "Failed to parse profile".to_string())?,
    )
    .await
    .map_err(|_| "Failed to parse profile".to_string())?;
    let data: CurrentUserResponse = json.into_serde().map_err(|_| "Invalid profile data".to_string())?;
    Ok(data)
}

#[cfg(target_arch = "wasm32")]
async fn register_affiliate(
    token: &str,
    affiliate_code: &str,
    username: &str,
    email: &str,
) -> Result<(), String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let headers = Headers::new().map_err(|_| "Failed to build headers".to_string())?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|_| "Failed to set content type".to_string())?;
    headers
        .set("Authorization", &format!("Bearer {}", token))
        .map_err(|_| "Failed to set auth header".to_string())?;
    opts.set_headers(&headers);

    let payload = serde_json::json!({
        "affiliate_address": affiliate_code,
        "username": username,
        "email": email,
        "source": "affiliate_portal"
    });
    opts.set_body(&JsValue::from_str(&payload.to_string()));

    let request = Request::new_with_str_and_init("/api/affiliate/register", &opts)
        .map_err(|_| "Failed to build request".to_string())?;
    let window = web_sys::window().ok_or("Missing window".to_string())?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| "Failed to contact server".to_string())?;
    let response: Response = response.dyn_into().map_err(|_| "Invalid response".to_string())?;

    if response.ok() {
        return Ok(());
    }
    if response.status() == 409 {
        return Err("Affiliate already exists for this email.".to_string());
    }
    Err("Affiliate activation failed. Try again.".to_string())
}

#[cfg(target_arch = "wasm32")]
fn get_local_storage_item(key: &str) -> Option<String> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok().flatten()?;
    storage.get_item(key).ok().flatten()
}
