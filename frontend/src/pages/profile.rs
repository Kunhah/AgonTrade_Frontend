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
#[cfg(target_arch = "wasm32")]
use web_sys;

#[derive(Clone, Debug, Default)]
struct ProfileState {
    username: String,
    email: String,
    confirmed: bool,
    tier: i32,
}

#[derive(Clone, Copy)]
struct UpgradePlan {
    id: &'static str,
    name: &'static str,
    monthly_price: &'static str,
    summary: &'static str,
    tier_value: i32,
    featured: bool,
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
    let mut active_tab = use_signal(initial_profile_tab);
    let mut billing_period = use_signal(|| "monthly".to_string());
    let mut payment_method = use_signal(|| "card".to_string());
    let checkout_loading = use_signal(|| false);
    let checkout_status = use_signal(|| Option::<String>::None);
    let plans = upgrade_plans();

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
                                tier: current.tier,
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
                            div { style: "display: flex; flex-wrap: wrap; gap: 0.75rem; margin-bottom: 1rem;",
                                button {
                                    class: "btn",
                                    style: format!(
                                        "padding: 0.7rem 1rem; border-radius: 999px; border: 1px solid {}; background: {}; color: {}; font-weight: 600;",
                                        if *active_tab.read() == "account" { "rgba(0,182,133,0.55)" } else { "rgba(255,255,255,0.08)" },
                                        if *active_tab.read() == "account" { "rgba(10,64,55,0.9)" } else { "rgba(13,16,22,0.78)" },
                                        if *active_tab.read() == "account" { "var(--accent-green)" } else { "var(--text-muted)" },
                                    ),
                                    onclick: move |_| active_tab.set("account".to_string()),
                                    "Account"
                                }
                                button {
                                    class: "btn",
                                    style: format!(
                                        "padding: 0.7rem 1rem; border-radius: 999px; border: 1px solid {}; background: {}; color: {}; font-weight: 600;",
                                        if *active_tab.read() == "upgrade" { "rgba(0,182,133,0.55)" } else { "rgba(255,255,255,0.08)" },
                                        if *active_tab.read() == "upgrade" { "rgba(10,64,55,0.9)" } else { "rgba(13,16,22,0.78)" },
                                        if *active_tab.read() == "upgrade" { "var(--accent-green)" } else { "var(--text-muted)" },
                                    ),
                                    onclick: move |_| active_tab.set("upgrade".to_string()),
                                    "Upgrade"
                                }
                            }
                            if *active_tab.read() == "account" {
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
                                    div { class: "indicator",
                                        div { class: "indicator-label", "Current plan" }
                                        div { class: "indicator-value", "{tier_label(profile.read().tier)}" }
                                    }
                                }
                            } else {
                                div { style: "display: grid; gap: 1rem;",
                                    div { style: "display: flex; flex-wrap: wrap; align-items: end; gap: 0.8rem; justify-content: space-between;" ,
                                        div {
                                            h4 { style: "margin: 0 0 0.2rem; color: var(--text-light);", "Upgrade your workspace" }
                                            p { style: "margin: 0; color: var(--text-muted);", "Choose a paid plan and continue to secure checkout. Pro is the default recommendation." }
                                        }
                                        div { style: "display: flex; flex-wrap: wrap; gap: 0.65rem;",
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Billing" }
                                                select {
                                                    class: "form-control",
                                                    style: "min-width: 150px;",
                                                    value: "{billing_period.read()}",
                                                    onchange: move |evt| billing_period.set(evt.value()),
                                                    option { value: "monthly", "Monthly" }
                                                    option { value: "annual", "Annual" }
                                                }
                                            }
                                            div {
                                                label { style: "display: block; font-size: 0.8rem; color: var(--text-muted); margin-bottom: 0.35rem;", "Payment" }
                                                select {
                                                    class: "form-control",
                                                    style: "min-width: 160px;",
                                                    value: "{payment_method.read()}",
                                                    onchange: move |evt| payment_method.set(evt.value()),
                                                    option { value: "card", "Card / wallets" }
                                                    option { value: "link", "Link" }
                                                    option { value: "paypal", "PayPal" }
                                                    option { value: "crypto", "Crypto" }
                                                }
                                            }
                                        }
                                    }
                                    if let Some(msg) = checkout_status.read().clone() {
                                        div { class: "alert alert-info", style: "margin: 0;", "{msg}" }
                                    }
                                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 1rem;" ,
                                        for plan in plans {
                                            {
                                                let profile = profile.clone();
                                                let billing_period = billing_period.clone();
                                                let payment_method = payment_method.clone();
                                                let checkout_loading = checkout_loading.clone();
                                                let checkout_status = checkout_status.clone();
                                                let language = language;
                                                rsx! {
                                                    div {
                                                        style: format!(
                                                            "position: relative; border-radius: 22px; padding: 1rem; min-height: 220px; border: 1px solid {}; background: {}; display: flex; flex-direction: column; gap: 0.55rem;",
                                                            if plan.featured { "rgba(0,182,133,0.45)" } else { "rgba(255,255,255,0.08)" },
                                                            if plan.featured { "linear-gradient(180deg, rgba(12,33,31,0.96), rgba(10,16,22,0.94))" } else { "rgba(13,16,22,0.82)" },
                                                        ),
                                                        if plan.featured {
                                                            span { style: "position: absolute; top: 0.9rem; right: 0.9rem; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.08em; border-radius: 999px; padding: 0.2rem 0.55rem; color: #04140f; background: #33d69f; border: 1px solid rgba(255,255,255,0.24);", "MOST POPULAR" }
                                                        }
                                                        div { style: "font-size: 0.85rem; color: var(--text-muted);", "Plan" }
                                                        h4 { style: "margin: 0; color: var(--text-light);", "{plan.name}" }
                                                        div { style: "font-size: 1.4rem; font-weight: 700; color: var(--accent-green);", "{display_upgrade_price(plan, billing_period.read().as_str())}" }
                                                        p { style: "margin: 0; color: var(--text-muted); line-height: 1.45;", "{plan.summary}" }
                                                        div { style: "margin-top: auto;" ,
                                                            if profile.read().tier == plan.tier_value {
                                                                button { class: "btn btn-outline-custom", disabled: true, style: "width: 100%; opacity: 0.72;", "Current plan" }
                                                            } else if plan.id == "enterprise" {
                                                                a { class: "btn btn-outline-custom", href: format!("/{}/business/request", language.as_path()), style: "width: 100%;", "Talk to sales" }
                                                            } else {
                                                                button {
                                                                    class: "btn btn-primary-custom",
                                                                    disabled: *checkout_loading.read(),
                                                                    style: "width: 100%;",
                                                                    onclick: move |_| {
                                                                        let tier = plan.id.to_string();
                                                                        let billing = billing_period.read().clone();
                                                                        let payment = payment_method.read().clone();
                                                                        launch_profile_checkout(
                                                                            tier,
                                                                            billing,
                                                                            payment,
                                                                            language,
                                                                            checkout_loading,
                                                                            checkout_status,
                                                                            plan.name,
                                                                        );
                                                                    },
                                                                    { if *checkout_loading.read() { "Opening checkout..." } else if plan.tier_value > profile.read().tier { "Upgrade now" } else { "Switch plan" } }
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
    tier: i32,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None)
        .await
        .map_err(|_| "Failed to fetch profile".to_string())
}

#[cfg(target_arch = "wasm32")]
async fn start_profile_checkout(
    tier: &str,
    billing_period: &str,
    payment_method: &str,
    language: Language,
) -> Result<(), String> {
    let body = serde_json::json!({
        "tier": tier,
        "billing_period": billing_period,
        "payment_method": payment_method,
    });
    let value: serde_json::Value =
        grpc_json("POST", "/api/payment/create", Some(body.to_string())).await?;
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

#[cfg(target_arch = "wasm32")]
fn launch_profile_checkout(
    tier: String,
    billing: String,
    payment: String,
    language: Language,
    mut checkout_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    plan_name: &'static str,
) {
    checkout_loading.set(true);
    checkout_status.set(Some(format!("Starting {} checkout...", plan_name)));
    spawn_local(async move {
        let result = start_profile_checkout(&tier, &billing, &payment, language).await;
        if let Err(err) = result {
            checkout_status.set(Some(err));
        }
        checkout_loading.set(false);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn launch_profile_checkout(
    _tier: String,
    _billing: String,
    _payment: String,
    _language: Language,
    mut checkout_loading: Signal<bool>,
    mut checkout_status: Signal<Option<String>>,
    _plan_name: &'static str,
) {
    checkout_loading.set(false);
    checkout_status.set(Some(
        "Checkout is only available in the web build.".to_string(),
    ));
}

fn initial_profile_tab() -> String {
    query_param("tab")
        .filter(|value| matches!(value.as_str(), "account" | "upgrade"))
        .unwrap_or_else(|| "account".to_string())
}

fn tier_label(tier: i32) -> &'static str {
    match tier {
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Starter",
    }
}

fn upgrade_plans() -> Vec<UpgradePlan> {
    vec![
        UpgradePlan {
            id: "basic",
            name: "Basic",
            monthly_price: "$27.70/mo",
            summary: "Three bots, more backtests, and a stronger starter operating range.",
            tier_value: 1,
            featured: false,
        },
        UpgradePlan {
            id: "pro",
            name: "Pro",
            monthly_price: "$77.70/mo",
            summary: "The most balanced plan for active users. More bots, more simulations, and better execution depth.",
            tier_value: 2,
            featured: true,
        },
        UpgradePlan {
            id: "advanced",
            name: "Advanced",
            monthly_price: "$147.70/mo",
            summary: "Higher throughput, stronger research limits, and better support posture.",
            tier_value: 3,
            featured: false,
        },
        UpgradePlan {
            id: "vip",
            name: "VIP",
            monthly_price: "$277.70/mo",
            summary: "Large-scale retail access with premium limits and expanded operational headroom.",
            tier_value: 4,
            featured: false,
        },
        UpgradePlan {
            id: "fund",
            name: "Fund",
            monthly_price: "$477.70/mo",
            summary: "Fund-level trading capacity with highest allowance and support.",
            tier_value: 5,
            featured: false,
        },
        UpgradePlan {
            id: "enterprise",
            name: "Enterprise",
            monthly_price: "Custom",
            summary: "Custom infrastructure, negotiated billing, and sales-assisted onboarding.",
            tier_value: 6,
            featured: false,
        },
    ]
}

fn display_upgrade_price(plan: UpgradePlan, billing_period: &str) -> &'static str {
    match (plan.id, billing_period) {
        ("basic", "annual") => "$23.08/mo",
        ("pro", "annual") => "$64.75/mo",
        ("advanced", "annual") => "$123.08/mo",
        ("vip", "annual") => "$231.42/mo",
        ("fund", "annual") => "$398.08/mo",
        _ => plan.monthly_price,
    }
}

#[cfg(target_arch = "wasm32")]
fn query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let search = location.search().ok()?;
    let trimmed = search.trim_start_matches('?');
    for pair in trimmed.split('&') {
        let mut parts = pair.splitn(2, '=');
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if key == name && !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn query_param(_name: &str) -> Option<String> {
    None
}

 
