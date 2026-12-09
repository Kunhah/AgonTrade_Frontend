//! Copyright notice channel (`/{lang}/copyright`). Posts to
//! `POST /api/copyright/notices`; the takedown flow behind it lives in the
//! backend's `copyright` module.

use dioxus::prelude::*;

use crate::components::captcha::Captcha;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, copyright_seo};

#[component]
pub fn CopyrightPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = copyright_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });
    let mut claimant_name = use_signal(String::new);
    let mut claimant_email = use_signal(String::new);
    let mut claimant_role = use_signal(|| "owner".to_string());
    let mut rights_holder = use_signal(String::new);
    let mut work_description = use_signal(String::new);
    let mut content_urls = use_signal(String::new);
    let mut details = use_signal(String::new);
    let mut good_faith = use_signal(|| false);
    let mut accurate = use_signal(|| false);
    let mut signature = use_signal(String::new);
    let captcha_token = use_signal(|| Option::<String>::None);
    let mut sending = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    let mut protocol = use_signal(|| Option::<String>::None);

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        if !*good_faith.read() || !*accurate.read() {
            error.set(Some(t(language, "copyright.error.statements").to_string()));
            return;
        }
        let body = serde_json::json!({
            "claimant_name": claimant_name.read().trim(),
            "claimant_email": claimant_email.read().trim(),
            "claimant_role": claimant_role.read().as_str(),
            "rights_holder": rights_holder.read().trim(),
            "work_description": work_description.read().trim(),
            "content_urls": content_urls
                .read()
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>(),
            "details": details.read().trim(),
            "good_faith": *good_faith.read(),
            "accurate": *accurate.read(),
            "signature": signature.read().trim(),
            "cf_turnstile_token": captcha_token.read().clone(),
        });
        sending.set(true);
        error.set(None);
        spawn(async move {
            match crate::utils::http::rest_json::<serde_json::Value>(
                "POST",
                "/api/copyright/notices",
                Some(body.to_string()),
            )
            .await
            {
                Ok(value) => {
                    let number = value
                        .get("protocol")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    protocol.set(Some(number));
                }
                Err(err) => error.set(Some(err)),
            }
            sending.set(false);
        });
    };

    rsx! {
        section { class: "gradient-bg legal-page",
            div { class: "container legal-shell",
                header { class: "legal-hero",
                    h1 { class: "legal-title", { t(language, "copyright.title") } }
                    p { class: "legal-subtitle", { t(language, "copyright.subtitle") } }
                }
                div { class: "legal-sections",
                    article { class: "glass-card legal-section-card",
                        h2 { class: "legal-section-title", { t(language, "copyright.how.title") } }
                        ol { style: "margin: 0.5rem 0 0; padding-left: 1.2rem; color: var(--text-muted); line-height: 1.7;",
                            li { { t(language, "copyright.how.step1") } }
                            li { { t(language, "copyright.how.step2") } }
                            li { { t(language, "copyright.how.step3") } }
                            li { { t(language, "copyright.how.step4") } }
                        }
                        p { style: "margin: 0.8rem 0 0; color: var(--text-muted); line-height: 1.6;",
                            { t(language, "copyright.how.false_claims") }
                        }
                    }

                    if let Some(number) = protocol.read().clone() {
                        article { class: "glass-card legal-section-card", role: "status",
                            h2 { class: "legal-section-title", { t(language, "copyright.done.title") } }
                            p { style: "color: var(--text-light); font-size: 1.1rem; font-weight: 700; font-variant-numeric: tabular-nums;", "{number}" }
                            p { style: "color: var(--text-muted); line-height: 1.6;", { t(language, "copyright.done.body") } }
                        }
                    } else {
                        form { class: "glass-card legal-section-card", onsubmit: submit,
                            h2 { class: "legal-section-title", { t(language, "copyright.form.title") } }
                            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.9rem;",
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "cr-name", { t(language, "copyright.form.name") } }
                                    input { id: "cr-name", class: "form-input", required: true, autocomplete: "name",
                                        value: "{claimant_name.read()}", oninput: move |e| claimant_name.set(e.value()) }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "cr-email", { t(language, "copyright.form.email") } }
                                    input { id: "cr-email", class: "form-input", r#type: "email", required: true, autocomplete: "email",
                                        value: "{claimant_email.read()}", oninput: move |e| claimant_email.set(e.value()) }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "cr-role", { t(language, "copyright.form.role") } }
                                    select { id: "cr-role", class: "form-input",
                                        value: "{claimant_role.read()}", onchange: move |e| claimant_role.set(e.value()),
                                        option { value: "owner", { t(language, "copyright.form.role.owner") } }
                                        option { value: "agent", { t(language, "copyright.form.role.agent") } }
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "cr-holder", { t(language, "copyright.form.holder") } }
                                    input { id: "cr-holder", class: "form-input", required: true,
                                        value: "{rights_holder.read()}", oninput: move |e| rights_holder.set(e.value()) }
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", r#for: "cr-work", { t(language, "copyright.form.work") } }
                                textarea { id: "cr-work", class: "form-input", required: true, rows: "3", minlength: "20",
                                    value: "{work_description.read()}", oninput: move |e| work_description.set(e.value()) }
                            }
                            div { class: "form-group",
                                label { class: "form-label", r#for: "cr-urls", { t(language, "copyright.form.urls") } }
                                textarea { id: "cr-urls", class: "form-input", required: true, rows: "3",
                                    placeholder: "https://",
                                    value: "{content_urls.read()}", oninput: move |e| content_urls.set(e.value()) }
                                small { style: "color: var(--text-muted);", { t(language, "copyright.form.urls.help") } }
                            }
                            div { class: "form-group",
                                label { class: "form-label", r#for: "cr-details", { t(language, "copyright.form.details") } }
                                textarea { id: "cr-details", class: "form-input", rows: "3",
                                    value: "{details.read()}", oninput: move |e| details.set(e.value()) }
                            }
                            label { style: "display: flex; gap: 0.6rem; align-items: flex-start; color: var(--text-muted); line-height: 1.5; margin-top: 0.4rem;",
                                input { r#type: "checkbox", checked: *good_faith.read(), onchange: move |e| good_faith.set(e.checked()) }
                                span { { t(language, "copyright.form.good_faith") } }
                            }
                            label { style: "display: flex; gap: 0.6rem; align-items: flex-start; color: var(--text-muted); line-height: 1.5; margin-top: 0.4rem;",
                                input { r#type: "checkbox", checked: *accurate.read(), onchange: move |e| accurate.set(e.checked()) }
                                span { { t(language, "copyright.form.accurate") } }
                            }
                            div { class: "form-group", style: "margin-top: 0.6rem;",
                                label { class: "form-label", r#for: "cr-signature", { t(language, "copyright.form.signature") } }
                                input { id: "cr-signature", class: "form-input", required: true,
                                    value: "{signature.read()}", oninput: move |e| signature.set(e.value()) }
                            }
                            Captcha {
                                lang: language,
                                theme: "dark".to_string(),
                                on_token: {
                                    let mut token = captcha_token;
                                    move |value: Option<String>| token.set(value)
                                },
                            }
                            if let Some(message) = error.read().clone() {
                                div { class: "alert alert-danger", role: "alert", "{message}" }
                            }
                            button { class: "btn btn-primary-custom", r#type: "submit", disabled: *sending.read(),
                                { t(language, if *sending.read() { "copyright.form.sending" } else { "copyright.form.submit" }) }
                            }
                        }
                    }
                }
            }
        }
    }
}
