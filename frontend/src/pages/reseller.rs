#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};

#[component]
pub fn ResellerPage(lang: Language) -> Element {
    let language = lang;

    let username = use_signal(|| Option::<String>::None);
    let email = use_signal(|| Option::<String>::None);
    let reseller_account = use_signal(|| Option::<ResellerAccount>::None);
    let reseller_credits = use_signal(|| Option::<ResellerCredits>::None);
    let reseller_link = use_signal(|| Option::<ResellerLink>::None);
    let reseller_sales = use_signal(|| Vec::<ResellerSale>::new());

    let reseller_code = use_signal(String::new);
    let price_input = use_signal(|| "79".to_string());
    let tier_input = use_signal(|| "pro".to_string());
    let billing_input = use_signal(|| "monthly".to_string());
    let expires_input = use_signal(String::new);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![username, email, reseller_account, reseller_credits, reseller_link, reseller_sales, reseller_code];
            move || {
                spawn_local(async move {
                    if let Ok(current) = fetch_current_user().await {
                        username.set(Some(current.username.clone()));
                        email.set(Some(current.email.clone()));
                        if reseller_code.read().trim().is_empty() {
                            reseller_code.set(current.username);
                        }
                    }

                    if let Ok(me) = fetch_reseller_me().await {
                        reseller_account.set(me.account.clone());
                        reseller_credits.set(me.credits.clone());
                        reseller_link.set(me.link.clone());
                    }

                    if let Ok(sales) = fetch_reseller_sales().await {
                        reseller_sales.set(sales);
                    }
                });
            }
        });
    }

    let request_access = {
        to_owned![username, email, reseller_code, status_message, error_message, loading];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let user_name = username.read().clone();
                let user_email = email.read().clone();
                let code = reseller_code.read().trim().to_string();
                if user_name.is_none() || user_email.is_none() {
                    error_message.set(Some("Sign in to request reseller access.".to_string()));
                    return;
                }
                if code.is_empty() {
                    error_message.set(Some("Choose a reseller code to continue.".to_string()));
                    return;
                }
                loading.set(true);
                let user_name = user_name.unwrap();
                let user_email = user_email.unwrap();
                spawn_local(async move {
                    match register_reseller(&code, &user_name, &user_email).await {
                        Ok(_) => status_message.set(Some("Reseller request submitted. We will review it shortly.".to_string())),
                        Err(err) => error_message.set(Some(err)),
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Reseller activation is only supported in the web build.".to_string()));
            }
        }
    };

    let create_link = {
        to_owned![price_input, tier_input, billing_input, expires_input, status_message, error_message, loading, reseller_link];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let price_raw = price_input.read().trim().to_string();
                let tier = tier_input.read().trim().to_string();
                let billing = billing_input.read().trim().to_string();
                let expires_raw = expires_input.read().trim().to_string();
                let price_cents = match parse_price_cents(&price_raw) {
                    Ok(value) => value,
                    Err(err) => {
                        error_message.set(Some(err));
                        return;
                    }
                };
                let expires_days = expires_raw.parse::<i64>().ok();
                loading.set(true);
                spawn_local(async move {
                    match create_reseller_link(price_cents, &tier, &billing, expires_days).await {
                        Ok(link) => {
                            reseller_link.set(Some(link));
                            status_message.set(Some("Reseller link generated.".to_string()));
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Reseller links are only supported in the web build.".to_string()));
            }
        }
    };

    let account = reseller_account.read().clone();
    let credits = reseller_credits.read().clone();
    let link = reseller_link.read().clone();
    let sales = reseller_sales.read().clone();

    rsx! {
        div { class: "affiliate-page gradient-bg",
            section { class: "affiliate-hero",
                div { class: "container affiliate-hero-grid",
                    div { class: "affiliate-hero-copy fade-in-up",
                        p { class: "affiliate-eyebrow", "Reseller program" }
                        h1 { class: "affiliate-title", "Sell licenses with your own pricing" }
                        p { class: "affiliate-subtitle",
                            "Approved resellers pre-buy licenses, set custom pricing, and share signed links with their customers."
                        }
                    }
                    div { class: "affiliate-hero-card glass-card",
                        h3 { "Reseller access" }
                        p { "Request access or manage your reseller link once approved." }
                        div { class: "form-group",
                            label { class: "form-label", "Reseller code" }
                            input {
                                class: "form-input",
                                r#type: "text",
                                value: "{reseller_code.read()}",
                                oninput: move |evt| reseller_code.set(evt.value()),
                                placeholder: "your-reseller-code",
                            }
                        }
                        if username.read().is_none() {
                            p { class: "form-hint", "Sign in to request reseller access." }
                            Link { class: "btn btn-primary-custom", to: Route::LoginPage { lang: language }, "Sign in" }
                        } else {
                            button {
                                class: "btn btn-primary-custom",
                                onclick: request_access,
                                disabled: *loading.read(),
                                { if *loading.read() { "Submitting..." } else { "Request access" } }
                            }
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
                        h2 { "Reseller dashboard" }
                        p { "Monitor credits, generate signed links, and track sales." }
                    }
                    div { class: "affiliate-commission-grid",
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Status" }
                            if let Some(account) = account.clone() {
                                span { if account.approved { "Approved" } else { "Pending" } }
                                p { "Reseller ID: " strong { "{account.reseller_id}" } }
                            } else {
                                span { "Not registered" }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Credits" }
                            if let Some(credits) = credits.clone() {
                                span { "Available: " strong { "{credits.available_licenses}" } }
                                p { "Used: " strong { "{credits.used_licenses}" } }
                            } else {
                                span { "0" }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Active link" }
                            if let Some(link) = link.clone() {
                                span { "Uses: " strong { "{link.uses}/{link.max_uses}" } }
                                p { "Price: " strong { "{format!(\"${:.2}\", link.price_cents as f64 / 100.0)}" } }
                            } else {
                                span { "No link" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "Generate a reseller link" }
                        p { "Set your customer price and share a signed URL." }
                    }
                    div { class: "glass-card", style: "padding: 1.5rem; border-radius: 16px;",
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "form-label", "Price (USD)" }
                                input {
                                    class: "form-input",
                                    value: "{price_input.read()}",
                                    oninput: move |evt| price_input.set(evt.value()),
                                    placeholder: "79",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Tier" }
                                input {
                                    class: "form-input",
                                    value: "{tier_input.read()}",
                                    oninput: move |evt| tier_input.set(evt.value()),
                                    placeholder: "pro",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Billing" }
                                select {
                                    class: "form-input",
                                    value: "{billing_input.read()}",
                                    onchange: move |evt| billing_input.set(evt.value()),
                                    option { value: "monthly", "Monthly" }
                                    option { value: "annual", "Annual" }
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Expires (days, optional)" }
                                input {
                                    class: "form-input",
                                    value: "{expires_input.read()}",
                                    oninput: move |evt| expires_input.set(evt.value()),
                                    placeholder: "30",
                                }
                            }
                        }
                        button {
                            class: "btn btn-primary-custom",
                            onclick: create_link,
                            disabled: *loading.read(),
                            { if *loading.read() { "Creating..." } else { "Create link" } }
                        }
                        if let Some(link) = link.clone() {
                            div { class: "affiliate-link-preview",
                                span { "Your reseller link" }
                                code { "{link.url}" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "Recent sales" }
                        p { "Payments tagged to your reseller link." }
                    }
                    if sales.is_empty() {
                        div { class: "glass-card", style: "padding: 1.25rem; border-radius: 16px;", "No sales yet." }
                    } else {
                        div { class: "glass-card", style: "padding: 1.25rem; border-radius: 16px; overflow-x: auto;",
                            table { class: "table",
                                thead { tr { th { "Date" } th { "Type" } th { "Amount" } th { "Payout" } } }
                                tbody {
                                    for sale in sales.iter().take(10) {
                                        tr {
                                            td { "{sale.created_at}" }
                                            td { "{sale.sale_type}" }
                                            td { "{format!(\"${:.2}\", sale.amount_cents as f64 / 100.0)}" }
                                            td { "{format!(\"${:.2}\", sale.payout_cents as f64 / 100.0)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug)]
struct CurrentUserResponse {
    username: String,
    email: String,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| "Failed to fetch profile".to_string())
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerAccount {
    reseller_id: String,
    username: String,
    email: String,
    approved: bool,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerCredits {
    available_licenses: i32,
    used_licenses: i32,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerLink {
    link_id: String,
    url: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
    max_uses: i32,
    uses: i32,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerSale {
    created_at: String,
    sale_type: String,
    amount_cents: i64,
    payout_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug)]
struct ResellerMeResponse {
    account: Option<ResellerAccount>,
    credits: Option<ResellerCredits>,
    link: Option<ResellerLink>,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_me() -> Result<ResellerMeResponse, String> {
    grpc_json("GET", "/api/reseller/me", None)
        .await
        .map_err(|_| "Failed to load reseller details".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_reseller_sales() -> Result<Vec<ResellerSale>, String> {
    grpc_json("GET", "/api/reseller/sales", None)
        .await
        .map_err(|_| "Failed to load reseller sales".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn register_reseller(
    reseller_id: &str,
    username: &str,
    email: &str,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "reseller_id": reseller_id,
        "username": username,
        "email": email,
    });
    match grpc_text("POST", "/api/reseller/register", Some(payload.to_string())).await {
        Ok(_) => Ok(()),
        Err(err) if err.contains("409") => Err("Reseller request already exists.".to_string()),
        Err(_) => Err("Reseller request failed. Try again.".to_string()),
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_reseller_link(
    price_cents: i64,
    tier: &str,
    billing: &str,
    expires_days: Option<i64>,
) -> Result<ResellerLink, String> {
    let payload = serde_json::json!({
        "price_cents": price_cents,
        "tier": tier,
        "billing_period": billing,
        "expires_days": expires_days,
    });
    grpc_json("POST", "/api/reseller/link", Some(payload.to_string()))
        .await
        .map_err(|_| "Failed to generate reseller link".to_string())
}

fn parse_price_cents(raw: &str) -> Result<i64, String> {
    let clean = raw.trim();
    if clean.is_empty() {
        return Err("Price is required".to_string());
    }
    let normalized = clean.replace(',', ".");
    let value: f64 = normalized
        .parse()
        .map_err(|_| "Invalid price format".to_string())?;
    if value <= 0.0 {
        return Err("Price must be greater than zero".to_string());
    }
    Ok((value * 100.0).round() as i64)
}
