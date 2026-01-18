use dioxus::prelude::*;
use dioxus_router::{use_navigator, Link};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Request, RequestInit, RequestMode, Response};

use crate::app::Route;
use crate::components::upsell_popup::UpsellPopup;
use crate::i18n::Language;
use crate::seo::{apply_seo, freebies_seo};

#[component]
pub fn FreebiesPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();
    let seo_content = freebies_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let name = use_signal(String::new);
    let email = use_signal(String::new);
    let account_consent = use_signal(|| false);
    let newsletter_consent = use_signal(|| false);
    let show_error = use_signal(|| false);
    let show_upsell = use_signal(|| false);
    let freebies_message = use_signal(|| Option::<String>::None);
    let freebies_error = use_signal(|| Option::<String>::None);

    let can_continue = !email.read().trim().is_empty() && *account_consent.read();

    let toggle_account = {
        let mut account_consent = account_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *account_consent.read();
            account_consent.set(!current);
            show_error.set(false);
        }
    };

    let toggle_newsletter = {
        let mut newsletter_consent = newsletter_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *newsletter_consent.read();
            newsletter_consent.set(!current);
            show_error.set(false);
        }
    };

    let submit = {
        let mut show_error = show_error.clone();
        move |_| {
            if !can_continue {
                show_error.set(true);
                return;
            }
            navigator.push(Route::RegisterPage { lang: language });
        }
    };

    let mut show_error_for_name = show_error.clone();
    let mut show_error_for_email = show_error.clone();
    let mut name_input = name.clone();
    let mut email_input = email.clone();

    let open_upsell = {
        let mut show_upsell = show_upsell.clone();
        let mut freebies_message = freebies_message.clone();
        let mut freebies_error = freebies_error.clone();
        let email = email.clone();
        #[cfg(target_arch = "wasm32")]
        let name = name.clone();
        #[cfg(target_arch = "wasm32")]
        let newsletter_consent = newsletter_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let email_value = email.read().trim().to_string();
            if email_value.is_empty() {
                show_error.set(true);
                freebies_error.set(Some("Add your email above to receive the vault link.".to_string()));
                return;
            }
            freebies_error.set(None);
            freebies_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let name_value = name.read().trim().to_string();
                let subscribe = *newsletter_consent.read();
                let mut show_upsell = show_upsell.clone();
                let mut freebies_message = freebies_message.clone();
                let mut freebies_error = freebies_error.clone();
                spawn_local(async move {
                    match send_freebies_email(&email_value, &name_value, subscribe).await {
                        Ok(message) => {
                            freebies_message.set(Some(message));
                            show_upsell.set(true);
                        }
                        Err(err) => {
                            freebies_error.set(Some(err));
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                show_upsell.set(true);
            }
        }
    };

    let close_upsell = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
        }
    };

    let upsell_cta = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
            navigator.push(Route::RegisterPage { lang: language });
        }
    };

    rsx! {
        div { class: "freebies-page gradient-bg",
            UpsellPopup {
                show: *show_upsell.read(),
                on_close: close_upsell,
                on_cta: upsell_cta,
            }
            section { class: "freebies-hero",
                div { class: "container freebies-hero-grid",
                    div { class: "freebies-hero-copy fade-in-up",
                        p { class: "freebies-eyebrow", "Free Month + Resource Vault" }
                        h1 { class: "freebies-title",
                            "Get 1 free month of EpochalQuant "
                            span { "+ the private trading vault." }
                        }
                        p { class: "freebies-subtitle",
                            "Try the full EpochalQuant trading bot free for 30 days. Plus unlock the starter library with e-books, playbooks, and monthly drops."
                        }
                        p { class: "freebies-subtitle",
                            "No credit card. Real product access, plus practical resources you can use immediately."
                        }
                        div { class: "freebies-offer",
                            div { class: "freebies-pill",
                                i { class: "fas fa-bolt" }
                                span { "30-day full access" }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-book-open" }
                                span { "3 free e-books" }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-layer-group" }
                                span { "Strategy templates" }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-gift" }
                                span { "Surprise bonuses" }
                            }
                            div { class: "freebies-pill",
                                i { class: "fas fa-lock-open" }
                                span { "No credit card" }
                            }
                        }
                        ul { class: "freebies-list",
                            li { "Full EpochalQuant access free for 1 month" }
                            li { "Step-by-step trade setup guides" }
                            li { "Risk control checklists" }
                            li { "Monthly market memo and watchlist" }
                        }
                    }
                    div { class: "freebies-hero-card glass-card float-card",
                        div { class: "freebies-card-header",
                            h3 { "Activate your free month" }
                            p { "Create a free account to start your 30-day trial and unlock the resource vault." }
                        }
                        form { class: "freebies-form",
                            div { class: "form-group",
                                label { class: "form-label", "Name" }
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{name.read()}",
                                    oninput: move |evt| {
                                        name_input.set(evt.value());
                                        show_error_for_name.set(false);
                                    },
                                    placeholder: "Taylor",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", "Email" }
                                input {
                                    class: "form-input",
                                    r#type: "email",
                                    value: "{email.read()}",
                                    oninput: move |evt| {
                                        email_input.set(evt.value());
                                        show_error_for_email.set(false);
                                    },
                                    placeholder: "you@example.com",
                                }
                            }
                            div { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *account_consent.read(),
                                    onclick: toggle_account,
                                }
                                span { "I want a free EpochalQuant account and 30-day trial." }
                            }
                            div { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *newsletter_consent.read(),
                                    onclick: toggle_newsletter,
                                }
                                span { "Add me to the newsletter for bonus drops and market memos." }
                            }
                            if *show_error.read() {
                                p { class: "form-hint error", "Please add your email and accept the free account to continue." }
                            } else {
                                p { class: "form-hint", "Newsletter is optional. Unsubscribe anytime." }
                            }
                            button {
                                class: "btn btn-primary-custom freebies-submit",
                                r#type: "button",
                                disabled: !can_continue,
                                onclick: submit,
                                "Start my free month"
                            }
                            p { class: "form-disclaimer",
                                "Already a member? "
                                Link { to: Route::LoginPage { lang: language }, "Log in" }
                            }
                        }
                    }
                }
            }

            section { class: "freebies-section",
                div { class: "container",
                    div { class: "freebies-section-title",
                        h2 { "Inside the starter library" }
                        p { "Practical guides you can use immediately, written for real trading workflows." }
                    }
                    div { class: "freebies-grid",
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-book" }
                            }
                            h3 { "The 30-Minute Bot Launch" }
                            p { "A step-by-step playbook to configure a conservative bot in under an hour." }
                            span { class: "freebies-tag", "E-book 01" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-chart-line" }
                            }
                            h3 { "Momentum Signals That Actually Work" }
                            p { "A simple framework for RSI + MACD confirmation with real examples." }
                            span { class: "freebies-tag", "E-book 02" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-shield-alt" }
                            }
                            h3 { "Risk Control Checklist" }
                            p { "Reduce drawdown with a pre-flight checklist before you deploy." }
                            span { class: "freebies-tag", "E-book 03" }
                        }
                    }
                    div { class: "freebies-cta",
                        button {
                            class: "btn btn-outline-custom freebies-ebook-cta",
                            r#type: "button",
                            onclick: open_upsell,
                            "Email me the e-books"
                        }
                        p { class: "freebies-cta-note", "We will send the vault link to your inbox." }
                        if let Some(message) = freebies_message.read().clone() {
                            p { class: "freebies-cta-note", "{message}" }
                        }
                        if let Some(message) = freebies_error.read().clone() {
                            p { class: "form-hint error", "{message}" }
                        }
                    }
                }
            }

            section { class: "freebies-section",
                div { class: "container",
                    div { class: "freebies-section-title",
                        h2 { "Your free month, step by step" }
                        p { "Get the e-books now, then activate the full trial to unlock the real product." }
                    }
                    div { class: "freebies-grid",
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-user-plus" }
                            }
                            h3 { "Create your account" }
                            p { "Start your 30-day trial instantly. No credit card required." }
                            span { class: "freebies-tag", "Step 01" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-rocket" }
                            }
                            h3 { "Launch your first bot" }
                            p { "Follow the quick-start playbook from the vault and go live fast." }
                            span { class: "freebies-tag", "Step 02" }
                        }
                        div { class: "freebies-card glass-card fade-in-up",
                            div { class: "freebies-card-icon",
                                i { class: "fas fa-tags" }
                            }
                            h3 { "Unlock a founder discount" }
                            p { "Upgrade before your trial ends to lock in a reduced first-year price." }
                            span { class: "freebies-tag", "Step 03" }
                        }
                    }
                }
            }

            section { class: "freebies-section freebies-bonus",
                div { class: "container freebies-bonus-grid",
                    div { class: "freebies-bonus-copy",
                        h2 { "Plus rotating bonus drops" }
                        p { "You will get more than e-books. We rotate new assets every month so you keep discovering value." }
                        ul { class: "freebies-bonus-list",
                            li { "Scenario-based backtest templates" }
                            li { "Weekly trade review prompts" }
                            li { "Surprise resources announced in the newsletter" }
                        }
                    }
                    div { class: "freebies-bonus-card glass-card",
                        h3 { "How it works" }
                        div { class: "freebies-steps",
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "01" }
                                div {
                                    h4 { "Create a free account" }
                                    p { "Unlock your resource hub in minutes." }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "02" }
                                div {
                                    h4 { "Join the newsletter" }
                                    p { "We email fresh drops and market notes." }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "03" }
                                div {
                                    h4 { "Download anytime" }
                                    p { "Access everything in one vault, anytime." }
                                }
                            }
                        }
                        Link { class: "btn btn-outline-custom freebies-secondary", to: Route::RegisterPage { lang: language }, "Get the vault access" }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn send_freebies_email(
    email: &str,
    name: &str,
    subscribe_newsletter: bool,
) -> Result<String, String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = serde_json::json!({
        "email": email,
        "name": if name.is_empty() { None } else { Some(name) },
        "subscribe_newsletter": subscribe_newsletter,
    });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/freebies/send", &opts)
        .map_err(|e| format!("{e:?}"))?;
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
        Ok("Vault link sent. Check your inbox.".to_string())
    } else {
        Err(text)
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_freebies_email(
    _email: &str,
    _name: &str,
    _subscribe_newsletter: bool,
) -> Result<String, String> {
    Err("Freebies email is only supported in the web build.".into())
}
