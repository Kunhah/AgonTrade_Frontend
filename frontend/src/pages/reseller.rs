#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::app::Route;
use crate::components::billing_cycle_selector::{BillingCycle, BillingCycleSelector};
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
    let reseller_stats = use_signal(|| Option::<ResellerStats>::None);

    let mut reseller_code = use_signal(String::new);
    let mut price_input = use_signal(|| "79".to_string());
    let mut tier_input = use_signal(|| "pro".to_string());
    let mut billing_input = use_signal(|| BillingCycle::Monthly);
    let mut expires_input = use_signal(String::new);
    let mut purchase_quantity_input = use_signal(|| "10".to_string());
    let mut purchase_tier_input = use_signal(|| "pro".to_string());
    let purchase_quote = use_signal(|| Option::<ResellerPurchaseQuote>::None);
    let status_message = use_signal(|| Option::<String>::None);
    let error_message = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);
    let purchase_loading = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![
                username,
                email,
                reseller_account,
                reseller_credits,
                reseller_link,
                reseller_sales,
                reseller_stats,
                reseller_code
            ];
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
                        reseller_stats.set(me.stats.clone());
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
                let (Some(user_name), Some(user_email)) = (user_name, user_email) else {
                    error_message.set(Some("Sign in to request reseller access.".to_string()));
                    return;
                };
                loading.set(true);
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
                let billing = match *billing_input.read() {
                    BillingCycle::Monthly => "monthly".to_string(),
                    BillingCycle::Annual => "annual".to_string(),
                };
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

    let quote_bulk_purchase = {
        to_owned![purchase_quantity_input, purchase_tier_input, purchase_quote, error_message, status_message, purchase_loading];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let quantity = match purchase_quantity_input.read().trim().parse::<i32>() {
                    Ok(quantity) if quantity > 0 => quantity,
                    _ => {
                        error_message.set(Some("Enter a valid quantity greater than zero.".to_string()));
                        return;
                    }
                };
                let tier = purchase_tier_input.read().trim().to_string();
                purchase_loading.set(true);
                spawn_local(async move {
                    match fetch_purchase_quote(quantity, &tier).await {
                        Ok(quote) => {
                            purchase_quote.set(Some(quote));
                            status_message.set(Some("Bulk quote updated.".to_string()));
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    purchase_loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Bulk quote is only supported in the web build.".to_string()));
            }
        }
    };

    let buy_bulk_licenses = {
        to_owned![
            purchase_quantity_input,
            purchase_tier_input,
            purchase_quote,
            reseller_credits,
            reseller_stats,
            status_message,
            error_message,
            purchase_loading
        ];
        move |_| {
            status_message.set(None);
            error_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let quantity = match purchase_quantity_input.read().trim().parse::<i32>() {
                    Ok(quantity) if quantity > 0 => quantity,
                    _ => {
                        error_message.set(Some("Enter a valid quantity greater than zero.".to_string()));
                        return;
                    }
                };
                let tier = purchase_tier_input.read().trim().to_string();
                purchase_loading.set(true);
                spawn_local(async move {
                    match purchase_reseller_licenses(quantity, &tier).await {
                        Ok(checkout) => {
                            status_message.set(Some("Redirecting to secure checkout...".to_string()));
                            if let Some(window) = web_sys::window() {
                                let _ = window.location().set_href(&checkout.url);
                            }
                            if let Ok(quote) = fetch_purchase_quote(quantity, &tier).await {
                                purchase_quote.set(Some(quote));
                            }
                        }
                        Err(err) => error_message.set(Some(err)),
                    }
                    purchase_loading.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                error_message.set(Some("Bulk purchases are only supported in the web build.".to_string()));
            }
        }
    };

    let account = reseller_account.read().clone();
    let credits = reseller_credits.read().clone();
    let link = reseller_link.read().clone();
    let sales = reseller_sales.read().clone();
    let stats = reseller_stats.read().clone();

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
                            Link { class: "btn btn-primary-custom", to: Route::LoginRoute { lang: language }, "Sign in" }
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
                                p { class: "form-hint",
                                    {format!(
                                        "{}",
                                        credits
                                            .tier_credits
                                            .iter()
                                            .map(|entry| format!("{}: {} available", entry.tier, entry.available_licenses))
                                            .collect::<Vec<_>>()
                                            .join(" | ")
                                    )}
                                }
                            } else {
                                span { "0" }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Active link" }
                            if let Some(link) = link.clone() {
                                span { "Uses: " strong { "{link.uses}/{link.max_uses}" } }
                                p { "Price: " strong { {format!("${:.2}", link.price_cents as f64 / 100.0)} } }
                            } else {
                                span { "No link" }
                            }
                        }
                        div { class: "affiliate-commission-card glass-card",
                            h3 { "Performance" }
                            if let Some(stats) = stats.clone() {
                                span { "Conversions: " strong { "{stats.total_conversions}" } }
                                p { "Sold: " strong { {format!("${:.2}", stats.total_sold_cents as f64 / 100.0)} } }
                            } else {
                                span { "No data yet" }
                            }
                        }
                    }
                }
            }

            section { class: "affiliate-section affiliate-section-alt",
                div { class: "container",
                    div { class: "affiliate-section-title",
                        h2 { "Buy licenses in bulk" }
                        p { "Higher quantities automatically apply better discounts." }
                    }
                        div { class: "glass-card", style: "padding: 1.5rem; border-radius: 16px;",
                            div { class: "form-grid",
                                div { class: "form-group",
                                    label { class: "form-label", "Tier" }
                                    select {
                                        class: "form-input",
                                        value: "{purchase_tier_input.read()}",
                                        onchange: move |evt| purchase_tier_input.set(evt.value()),
                                        option { value: "basic", "Basic" }
                                        option { value: "pro", "Pro" }
                                        option { value: "advanced", "Advanced" }
                                        option { value: "vip", "VIP" }
                                        option { value: "fund", "Fund" }
                                        option { value: "enterprise", "Enterprise" }
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", "Quantity" }
                                    input {
                                    class: "form-input",
                                    value: "{purchase_quantity_input.read()}",
                                    oninput: move |evt| purchase_quantity_input.set(evt.value()),
                                    placeholder: "10",
                                }
                            }
                        }
                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 1rem;",
                            button {
                                class: "btn btn-secondary",
                                onclick: quote_bulk_purchase,
                                disabled: *purchase_loading.read(),
                                { if *purchase_loading.read() { "Loading..." } else { "Get quote" } }
                            }
                            button {
                                class: "btn btn-primary-custom",
                                onclick: buy_bulk_licenses,
                                disabled: *purchase_loading.read(),
                                { if *purchase_loading.read() { "Processing..." } else { "Buy licenses" } }
                            }
                        }
                        if let Some(quote) = purchase_quote.read().clone() {
                            div { class: "affiliate-link-preview",
                                span { "Bulk quote" }
                                code {
                                    {format!(
                                        "{} licenses | {} | unit ${} | discount {}% | total ${}",
                                        quote.quantity,
                                        quote.tier,
                                        format_money_cents(quote.unit_price_cents),
                                        quote.discount_percent,
                                        format_money_cents(quote.total_cents)
                                    )}
                                }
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
                                BillingCycleSelector {
                                    selected: *billing_input.read(),
                                    on_change: move |value| billing_input.set(value),
                                    title: "Billing",
                                    monthly_label: "Monthly",
                                    annual_label: "Annual",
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
                                            td { {format!("${:.2}", sale.amount_cents as f64 / 100.0)} }
                                            td { {format!("${:.2}", sale.payout_cents as f64 / 100.0)} }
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
    tier_credits: Vec<ResellerTierCredits>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerTierCredits {
    tier: String,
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
    stats: Option<ResellerStats>,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerStats {
    total_sales_count: i64,
    initial_sales_count: i64,
    renewal_sales_count: i64,
    total_conversions: i64,
    total_sold_cents: i64,
    total_payout_cents: i64,
    total_licenses_purchased: i32,
    total_license_purchase_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerPurchaseQuote {
    tier: String,
    quantity: i32,
    unit_price_cents: i64,
    discount_percent: i32,
    total_cents: i64,
}

#[cfg_attr(target_arch = "wasm32", derive(Deserialize))]
#[derive(Debug, Clone)]
struct ResellerPurchase {
    session_id: String,
    url: String,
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
async fn fetch_purchase_quote(quantity: i32, tier: &str) -> Result<ResellerPurchaseQuote, String> {
    let payload = serde_json::json!({ "quantity": quantity, "tier": tier });
    grpc_json("POST", "/api/reseller/purchase/quote", Some(payload.to_string()))
        .await
        .map_err(|_| "Failed to generate bulk quote".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn purchase_reseller_licenses(quantity: i32, tier: &str) -> Result<ResellerPurchase, String> {
    let payload = serde_json::json!({ "quantity": quantity, "tier": tier });
    grpc_json("POST", "/api/reseller/purchase/checkout", Some(payload.to_string()))
        .await
        .map_err(|_| "Failed to complete reseller purchase".to_string())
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

fn format_money_cents(value: i64) -> String {
    format!("{:.2}", value as f64 / 100.0)
}
