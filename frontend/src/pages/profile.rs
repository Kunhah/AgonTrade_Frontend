#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;
use crate::seo::{apply_seo, profile_seo};

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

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
    let is_authed = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![profile, loading, error, is_authed];
            move || {
                loading.set(true);
                spawn_local(async move {
                    match fetch_current_user().await {
                        Ok(current) => {
                            is_authed.set(true);
                            profile.set(ProfileState {
                                username: current.username,
                                email: current.email,
                                confirmed: current.confirmed,
                            });
                        }
                        Err(err) => {
                            is_authed.set(false);
                            error.set(Some(err));
                        }
                    }
                    loading.set(false);
                });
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
                        if !*is_authed.read() {
                            div { class: "loading", "Sign in to view your profile." }
                            Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, "Sign in" }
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
                        Link { class: "btn btn-primary-custom", to: Route::AffiliateRoute { lang: language }, "Become an affiliate" }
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
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| "Failed to fetch profile".to_string())
}

 
