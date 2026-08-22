#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;

use crate::{
    app::Route,
    i18n::{t, Language},
};

#[cfg(target_arch = "wasm32")]
use web_sys;

#[component]
pub fn RegisterSuccessPage(lang: Language) -> Element {
    let language = lang;
    let login_href = build_login_href(language);
    let selected_tier = selected_checkout_tier();

    rsx! {
        div { class: "dashboard-page",
            // The `main` landmark is owned by AppShell (app.rs), which renders it once
            // around the router Outlet and uses it as the skip-link target. A second
            // `main` here would nest the element (invalid HTML) and give the document
            // two `main` landmarks. This keeps the layout, drops the duplicate role.
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container",
                    div { class: "auth-form",
                        h2 { style: "color: var(--text-light); font-weight: 700; margin-bottom: 0.5rem;",
                            { t(language, "register.success.title") }
                        }
                        p { style: "color: var(--text-muted); margin-bottom: 1.25rem;",
                            { t(language, "register.success.subtitle") }
                        }
                        div { class: "alert alert-success", style: "margin-bottom: 1rem;",
                            { t(language, "register.success.notice") }
                        }
                        if let Some(tier) = selected_tier.clone() {
                            div { class: "alert alert-info", style: "margin-bottom: 1rem;",
                                "Your account is ready. Log in to continue your "
                                strong { " {tier} " }
                                "checkout."
                            }
                        } else {
                            // Free signup: the Pro trial starts the moment they click
                            // the confirmation link (backend grants it in confirm_user).
                            div { class: "alert alert-info", style: "margin-bottom: 1rem;",
                                { t(language, "register.success.trial_notice") }
                            }
                        }
                        a {
                            class: "btn btn-primary",
                            href: "{login_href}",
                            style: "width: 100%;",
                            { t(language, "register.success.login_cta") }
                        }
                        div { style: "margin-top: 0.75rem; text-align: center;",
                            Link {
                                to: Route::HomeRoute { lang: language },
                                style: "color: var(--text-muted); text-decoration: underline;",
                                { t(language, "register.success.home_cta") }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn selected_checkout_tier() -> Option<String> {
    query_param("tier")
        .filter(|value| !value.trim().is_empty() && value != "free")
        .map(|value| match value.as_str() {
            "basic" => "Basic".to_string(),
            "pro" => "Pro".to_string(),
            "advanced" => "Advanced".to_string(),
            "vip" => "VIP".to_string(),
            "enterprise" => "Enterprise".to_string(),
            _ => value,
        })
}

fn ref_from_query() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let location = window.location();
        let search = location.search().ok()?;
        let trimmed = search.trim_start_matches('?');
        for pair in trimmed.split('&') {
            let mut parts = pair.splitn(2, '=');
            if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                if key == "ref" && !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn build_login_href(language: Language) -> String {
    let mut params = vec![("registered".to_string(), "1".to_string())];
    if let Some(ref_addr) = ref_from_query() {
        params.push(("ref".to_string(), ref_addr));
    }
    for key in ["tier", "billing", "payment_method", "coupon", "reseller"] {
        if let Some(value) = query_param(key).filter(|value| !value.trim().is_empty()) {
            params.push((key.to_string(), value));
        }
    }
    let query = params
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    format!("/{}/login?{}", language.as_path(), query)
}

fn query_param(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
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
    }
    None
}
