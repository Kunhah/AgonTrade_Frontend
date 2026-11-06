use dioxus::prelude::*;
use dioxus_router::use_navigator;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use serde_json::json;

use crate::components::allowance_approval::AllowanceApprovalCard;
use crate::components::auth_panel::{AuthPanel, AuthSession};
use crate::components::sso_login_button::SsoLoginButton;
use crate::components::wallet_sign_in::WalletSignInButton;
use crate::i18n::Language;
use crate::seo::{apply_seo, login_seo};
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::navigation::{decoded_query_param, navigate_to_checkout_url, navigate_to_internal_path};

#[component]
pub fn LoginPage(lang: Language) -> Element {
    let language = lang;
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    let navigator = use_navigator();
    let registered_message = use_signal(|| Option::<String>::None);
    let show_allowance_prompt = use_signal(|| false);
    let allowance_referrer = use_signal(|| Option::<String>::None);
    let seo_content = login_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![registered_message, show_allowance_prompt, allowance_referrer];
            move || {
                if decoded_query_param("confirmed").is_some() {
                    registered_message.set(Some(
                        crate::i18n::t(language, "login.confirmed.notice").to_string(),
                    ));
                }
                if let Some(val) = decoded_query_param("registered") {
                    if !val.is_empty() && val != "0" {
                        registered_message.set(Some(
                            crate::i18n::t(language, "register.success.notice").to_string(),
                        ));
                        show_allowance_prompt.set(true);
                        allowance_referrer.set(decoded_query_param("ref"));
                    }
                }
            }
        });
    }

    let handle_auth = move |session: AuthSession| {
        #[cfg(target_arch = "wasm32")]
        {
            spawn_local(async move {
                // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
                // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
                // if let Some(checkout) = pending_checkout_from_query() {
                    // if start_checkout_after_login(checkout, language).await.is_ok() {
                        // return;
                    // }
                // }
                let target = if session.post_login_path == "/vault-9f3c7b" {
                    format!("/{}/vault-9f3c7b", language.as_path())
                } else if let Some(next) = crate::utils::post_login::take() {
                    format!("/{}/{next}", language.as_path())
                } else {
                    format!("/{}/dashboard", language.as_path())
                };
                if let Some(window) = web_sys::window() {
                    if window.location().set_href(&target).is_ok() {
                        return;
                    }
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = session;
            navigator.replace(Route::DashboardRoute { lang: language });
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
                    if let Some(msg) = registered_message.read().clone() {
                        div { class: "eq-panel eq-panel--accent eq-panel--tight eq-panel--no-crosshair",
                            style: "margin-bottom: 1rem; display: flex; align-items: center; gap: 0.75rem;",
                            span { class: "eq-pill eq-pill--accent eq-live" }
                            p { style: "margin: 0; color: var(--eq-body-ink);", "{msg}" }
                        }
                    }
                    if *show_allowance_prompt.read() {
                        AllowanceApprovalCard {
                            lang: language,
                            referrer: allowance_referrer.read().clone(),
                        }
                    }
                    SsoLoginButton { lang: language }
                    AuthPanel {
                        lang: language,
                        allow_register: true,
                        restore_session: true,
                        on_login: handle_auth,
                        oauth_extra: rsx! {
                            WalletSignInButton {
                                lang: language,
                                on_logged_in: move |path: String| {
                                    handle_auth(AuthSession {
                                        username: String::new(),
                                        tier: 0,
                                        is_admin: false,
                                        post_login_path: path,
                                    });
                                },
                                on_signup_required: move |_| {
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let target = format!("/{}/register?signup=wallet", language.as_path());
                                        let _ = navigate_to_internal_path(&target);
                                    }
                                },
                            }
                        },
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
struct PendingCheckout {
    tier: String,
    billing: String,
    payment_method: String,
    coupon: Option<String>,
    reseller: Option<String>,
}

#[cfg(target_arch = "wasm32")]
fn pending_checkout_from_query() -> Option<PendingCheckout> {
    let tier = decoded_query_param("tier")?;
    let billing = decoded_query_param("billing")
        .filter(|value| matches!(value.as_str(), "monthly" | "annual" | "annual_installments"))
        .unwrap_or_else(|| "monthly".to_string());
    let payment_method =
        decoded_query_param("payment_method")
            .map(|value| match value.as_str() {
                "card" | "link" | "paypal" | "wallet" => "stripe".to_string(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| "stripe".to_string());
    Some(PendingCheckout {
        tier,
        billing,
        payment_method,
        coupon: decoded_query_param("coupon").filter(|value| !value.trim().is_empty()),
        reseller: decoded_query_param("reseller").filter(|value| !value.trim().is_empty()),
    })
}

#[cfg(target_arch = "wasm32")]
async fn start_checkout_after_login(
    pending: PendingCheckout,
    language: Language,
) -> Result<(), String> {
    let body = json!({
        "tier": pending.tier,
        "billing_period": pending.billing,
        "payment_method": pending.payment_method,
        "coupon_code": pending.coupon,
        "reseller_token": pending.reseller,
    });
    let value: serde_json::Value = grpc_json("POST", "/api/payment/create", Some(body.to_string())).await?;
    if let Some(gateway) = value.get("gateway").and_then(|v| v.as_str()) {
        if gateway == "crypto" {
            if let Some(invoice) = value.get("crypto_invoice") {
                if let Some(invoice_id) = invoice.get("invoice_id").and_then(|v| v.as_str()) {
                    let target = format!("/{}/payment/crypto/{}", language.as_path(), invoice_id);
                    navigate_to_internal_path(&target)?;
                    return Ok(());
                }
            }
        }
    }
    if let Some(url) = value.get("url").and_then(|v| v.as_str()) {
        navigate_to_checkout_url(url)?;
        return Ok(());
    }
    Err("Missing checkout url".to_string())
}
