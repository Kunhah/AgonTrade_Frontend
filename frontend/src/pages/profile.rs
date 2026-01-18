use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
use crate::seo::{apply_seo, profile_seo};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Headers, Request, RequestInit, RequestMode, Response};

#[cfg(target_arch = "wasm32")]
const AUTH_TOKEN_KEY: &str = "epochalquant_auth_token";

#[derive(Clone, Debug, Default)]
struct ProfileState {
    username: String,
    email: String,
    confirmed: bool,
}

#[component]
pub fn ProfilePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = profile_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let profile = use_signal(ProfileState::default);
    let loading = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);
    let has_token = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![profile, loading, error, has_token];
            move || {
                if let Some(token) = get_local_storage_item(AUTH_TOKEN_KEY) {
                    has_token.set(true);
                    loading.set(true);
                    spawn_local(async move {
                        match fetch_current_user(&token).await {
                            Ok(current) => {
                                profile.set(ProfileState {
                                    username: current.username,
                                    email: current.email,
                                    confirmed: current.confirmed,
                                });
                            }
                            Err(err) => {
                                error.set(Some(err));
                            }
                        }
                        loading.set(false);
                    });
                }
            }
        });
    }

    rsx! {
        div { class: "dashboard-page",
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "card", style: "margin-bottom: 1.5rem;",
                        div { class: "card-header",
                            h3 { class: "card-title", "Profile" }
                            span { style: "color: var(--text-muted);", "Manage your account details" }
                        }
                        if !*has_token.read() {
                            div { class: "loading", "Sign in to view your profile." }
                            Link { class: "btn btn-primary-custom", to: Route::LoginPage { lang: language }, "Sign in" }
                        } else if *loading.read() {
                            div { class: "loading", "Loading profile..." }
                        } else if let Some(msg) = error.read().clone() {
                            div { class: "alert alert-danger", style: "margin-top: 0.75rem;", "{msg}" }
                        } else {
                            div { class: "indicator-grid",
                                div { class: "indicator",
                                    div { class: "indicator-label", "Username" }
                                    div { class: "indicator-value", "{profile.read().username}" }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", "Email" }
                                    div { class: "indicator-value", "{profile.read().email}" }
                                }
                                div { class: "indicator",
                                    div { class: "indicator-label", "Email status" }
                                    div { class: "indicator-value",
                                        { if profile.read().confirmed { "Confirmed" } else { "Unconfirmed" } }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "card affiliate-card",
                        div { class: "card-header",
                            h3 { class: "card-title", "Earn by referring traders" }
                            span { style: "color: var(--text-muted);", "Launch your affiliate link in minutes." }
                        }
                        p { style: "margin: 0 0 1rem; color: var(--text-muted);",
                            "Share your referral code and collect 60%, 10%, and 5% recurring commissions."
                        }
                        Link { class: "btn btn-primary-custom", to: Route::AffiliatePage { lang: language }, "Become an affiliate" }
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
    confirmed: bool,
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
fn get_local_storage_item(key: &str) -> Option<String> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok().flatten()?;
    storage.get_item(key).ok().flatten()
}
