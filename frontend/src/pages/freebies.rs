use dioxus::prelude::*;
use dioxus_router::{use_navigator, Link};

use crate::app::Route;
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

    let can_continue = !email.read().trim().is_empty()
        && *account_consent.read()
        && *newsletter_consent.read();

    let toggle_account = {
        let account_consent = account_consent.clone();
        let show_error = show_error.clone();
        move |_| {
            account_consent.set(!*account_consent.read());
            show_error.set(false);
        }
    };

    let toggle_newsletter = {
        let newsletter_consent = newsletter_consent.clone();
        let show_error = show_error.clone();
        move |_| {
            newsletter_consent.set(!*newsletter_consent.read());
            show_error.set(false);
        }
    };

    let submit = {
        let show_error = show_error.clone();
        move |_| {
            if !can_continue {
                show_error.set(true);
                return;
            }
            navigator.push(Route::RegisterPage { lang: language });
        }
    };

    let show_error_for_name = show_error.clone();
    let show_error_for_email = show_error.clone();

    rsx! {
        div { class: "freebies-page gradient-bg",
            section { class: "freebies-hero",
                div { class: "container freebies-hero-grid",
                    div { class: "freebies-hero-copy fade-in-up",
                        p { class: "freebies-eyebrow", "Free Resource Vault" }
                        h1 { class: "freebies-title",
                            "Free e-books, trading playbooks, and bonus drops "
                            span { "on us." }
                        }
                        p { class: "freebies-subtitle",
                            "Get the Kairos starter library plus rotating extras. Create a free account and opt in to the newsletter to unlock the vault."
                        }
                        div { class: "freebies-offer",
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
                        }
                        ul { class: "freebies-list",
                            li { "Step-by-step trade setup guides" }
                            li { "Risk control checklists" }
                            li { "Monthly market memo and watchlist" }
                        }
                    }
                    div { class: "freebies-hero-card glass-card float-card",
                        div { class: "freebies-card-header",
                            h3 { "Claim the free vault" }
                            p { "Create a free account and join the newsletter to access every drop." }
                        }
                        form { class: "freebies-form",
                            div { class: "form-group",
                                label { class: "form-label", "Name" }
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{name.read()}",
                                    oninput: move |evt| {
                                        name.set(evt.value());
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
                                        email.set(evt.value());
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
                                span { "I want a free Kairos account." }
                            }
                            div { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *newsletter_consent.read(),
                                    onclick: toggle_newsletter,
                                }
                                span { "Add me to the newsletter for free updates." }
                            }
                            if *show_error.read() {
                                p { class: "form-hint error", "Please add your email and accept both checkboxes." }
                            } else {
                                p { class: "form-hint", "No spam. Unsubscribe anytime." }
                            }
                            button {
                                class: "btn btn-primary-custom freebies-submit",
                                r#type: "button",
                                disabled: !can_continue,
                                onclick: submit,
                                "Create my free account"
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
