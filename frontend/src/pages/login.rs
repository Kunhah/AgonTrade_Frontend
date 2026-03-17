use dioxus::prelude::*;
use dioxus_router::use_navigator;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use serde_json::json;

use crate::components::allowance_approval::AllowanceApprovalCard;
use crate::components::auth_panel::{AuthPanel, AuthSession};
use crate::i18n::Language;
use crate::seo::{apply_seo, login_seo};
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

#[cfg(target_arch = "wasm32")]
use web_sys;

#[component]
pub fn LoginPage(lang: Language) -> Element {
    let language = lang;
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
                if let Some(val) = get_query_param("registered") {
                    if !val.is_empty() && val != "0" {
                        registered_message.set(Some(
                            "Registration successful. Check your email to confirm, then log in.".to_string(),
                        ));
                        show_allowance_prompt.set(true);
                        allowance_referrer.set(get_query_param("ref"));
                    }
                }
            }
        });
    }

    let handle_auth = move |session: AuthSession| {
        #[cfg(target_arch = "wasm32")]
        {
            let navigator = navigator.clone();
            spawn_local(async move {
                if let Some(checkout) = pending_checkout_from_query() {
                    if start_checkout_after_login(checkout, language).await.is_ok() {
                        return;
                    }
                }
                if session.post_login_path == "/vault-9f3c7b" {
                    navigator.replace(Route::VaultRoute { lang: language });
                    return;
                }
                navigator.replace(Route::DashboardRoute { lang: language });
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
            main { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    if let Some(msg) = registered_message.read().clone() {
                        div { class: "alert alert-success", style: "margin-bottom: 1rem;", "{msg}" }
                    }
                    if *show_allowance_prompt.read() {
                        AllowanceApprovalCard {
                            lang: language,
                            referrer: allowance_referrer.read().clone(),
                        }
                    }
                    AuthPanel {
                        lang: language,
                        allow_register: true,
                        restore_session: false,
                        on_login: handle_auth,
                    }
                }
            }
        }
    }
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
    let tier = get_query_param("tier")?;
    let billing = get_query_param("billing").unwrap_or_else(|| "monthly".to_string());
    let payment_method =
        get_query_param("payment_method").unwrap_or_else(|| "card".to_string());
    Some(PendingCheckout {
        tier,
        billing,
        payment_method,
        coupon: get_query_param("coupon").filter(|value| !value.trim().is_empty()),
        reseller: get_query_param("reseller").filter(|value| !value.trim().is_empty()),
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
                    if let Some(win) = web_sys::window() {
                        win.location().set_href(&target).ok();
                        return Ok(());
                    }
                }
            }
        }
    }
    if let Some(url) = value.get("url").and_then(|v| v.as_str()) {
        if let Some(win) = web_sys::window() {
            win.location().set_href(url).ok();
        }
        return Ok(());
    }
    Err("Missing checkout url".to_string())
}
