#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

use crate::components::captcha::Captcha;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, business_request_seo};

#[component]
pub fn BusinessRequestPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = business_request_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut org_name = use_signal(String::new);
    let mut contact_name = use_signal(String::new);
    let mut contact_email = use_signal(String::new);
    let mut contact_role = use_signal(String::new);
    let mut website = use_signal(String::new);
    let mut deployment = use_signal(|| "saas".to_string());
    let mut use_case = use_signal(|| "fund".to_string());
    let mut timeline = use_signal(|| "1-3m".to_string());
    let mut scale = use_signal(|| "<100".to_string());
    let mut volume = use_signal(String::new);
    let mut notes = use_signal(String::new);
    let status = use_signal(|| Option::<String>::None);
    let error = use_signal(|| Option::<String>::None);
    let sending = use_signal(|| false);
    let mut captcha_token = use_signal(|| Option::<String>::None);

    use_hook(move || {
        #[cfg(target_arch = "wasm32")]
        {
            if business_query_param("topic").as_deref() == Some("performance-billing") {
                let tier = business_query_param("tier").unwrap_or_default();
                let billing = business_query_param("billing").unwrap_or_default();
                let tier_label = if tier.is_empty() { "(unspecified)".to_string() } else { tier };
                let billing_label = if billing.is_empty() { "(unspecified)".to_string() } else { billing };
                let prefill = format!(
                    "Performance billing request — interested tier: {}, billing cycle: {}. Please contact me to set up performance-tied billing.",
                    tier_label, billing_label,
                );
                notes.set(prefill);
            }
        }
    });

    let submit = {
        to_owned![
            org_name,
            contact_name,
            contact_email,
            contact_role,
            website,
            deployment,
            use_case,
            timeline,
            scale,
            volume,
            notes,
            status,
            error,
            sending,
            captcha_token
        ];
        move |event: FormEvent| {
            // The controls now live in a real `form`, so Enter submits — call
            // off the browser's own navigation before doing anything else.
            event.prevent_default();
            let email = contact_email.read().trim().to_string();
            let org = org_name.read().trim().to_string();
            if email.is_empty() || org.is_empty() {
                error.set(Some(t(language, "business.request.error.required").to_string()));
                status.set(None);
                return;
            }
            let captcha_value = captcha_token.read().clone();
            if crate::components::captcha::captcha_configured()
                && captcha_value
                    .as_ref()
                    .map(|v| v.trim().is_empty())
                    .unwrap_or(true)
            {
                error.set(Some(t(language, "captcha.required").to_string()));
                status.set(None);
                return;
            }
            sending.set(true);
            status.set(Some(t(language, "business.request.status.submitting").to_string()));
            error.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let payload = BusinessRequestPayload {
                    org_name: org,
                    contact_name: contact_name.read().trim().to_string(),
                    contact_email: email,
                    contact_role: contact_role.read().trim().to_string(),
                    website: website.read().trim().to_string(),
                    deployment: deployment.read().trim().to_string(),
                    use_case: use_case.read().trim().to_string(),
                    timeline: timeline.read().trim().to_string(),
                    scale: scale.read().trim().to_string(),
                    volume_estimate: volume.read().trim().to_string(),
                    notes: notes.read().trim().to_string(),
                    cf_turnstile_token: captcha_value.clone(),
                };
                let mut status = status.clone();
                let mut error = error.clone();
                let mut sending = sending.clone();
                spawn_local(async move {
                    match send_business_request(payload).await {
                        Ok(message) => {
                            status.set(Some(message));
                            error.set(None);
                        }
                        Err(err) => {
                            error.set(Some(err));
                        }
                    }
                    sending.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                sending.set(false);
                status.set(Some(t(language, "business.request.status.web_only").to_string()));
            }
        }
    };

    rsx! {
        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { class: "biz-landing biz-request",
            section { class: "biz-hero",
                div { class: "biz-hero-bg" }
                div { class: "container biz-request-grid",
                    div { class: "biz-request-copy biz-reveal",
                        span { class: "biz-badge", { t(language, "business.request.badge") } }
                        h1 { { t(language, "business.request.title") } }
                        p { class: "biz-lede",
                            { t(language, "business.request.lede") }
                        }
                        div { class: "biz-request-points",
                            div { class: "biz-meta-card",
                                span { class: "biz-meta-label", { t(language, "business.request.response_time.label") } }
                                span { class: "biz-meta-value", { t(language, "business.request.response_time.value") } }
                            }
                            div { class: "biz-meta-card",
                                span { class: "biz-meta-label", { t(language, "business.request.deployment.label") } }
                                span { class: "biz-meta-value", { t(language, "business.request.deployment.value") } }
                            }
                        }
                    }
                    div { class: "biz-request-form biz-reveal", style: "animation-delay: 120ms;",
                        h3 { { t(language, "business.request.form.title") } }
                        p { class: "biz-form-helper", { t(language, "business.request.form.helper") } }

                        // The outcome of a submit is the one thing on this page
                        // a screen-reader user cannot see happen, so it is
                        // announced rather than only drawn.
                        div { role: "status", aria_live: "polite",
                            if let Some(msg) = status.read().clone() {
                                p { class: "biz-form-status", "{msg}" }
                            }
                            if let Some(msg) = error.read().clone() {
                                p { class: "biz-form-error", "{msg}" }
                            }
                        }

                        // Every control used to carry its question in a
                        // placeholder — and the four selects carried it
                        // nowhere at all, so a visitor met four dropdowns
                        // showing "Crypto fund", "SaaS", "Launching in < 1
                        // month" and "< 100 end users" with nothing saying
                        // what was being asked. Placeholders also vanish the
                        // moment a field has a value, are never announced as
                        // an accessible name, and defeat autofill. On the
                        // page that captures the enterprise lead, that is the
                        // most expensive place in the product to get wrong.
                        form { class: "biz-form", onsubmit: submit,
                            fieldset { class: "biz-form-fieldset",
                                legend { class: "biz-form-section-label",
                                    { t(language, "business.request.form.section.contact") }
                                }
                                div { class: "biz-form-grid",
                                    div { class: "biz-field",
                                        label { r#for: "biz-org", { t(language, "business.request.form.org") } }
                                        input {
                                            id: "biz-org",
                                            name: "organization",
                                            r#type: "text",
                                            autocomplete: "organization",
                                            required: true,
                                            value: "{org_name.read()}",
                                            oninput: move |evt| org_name.set(evt.value()),
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-website", { t(language, "business.request.form.website") } }
                                        input {
                                            id: "biz-website",
                                            name: "url",
                                            r#type: "url",
                                            autocomplete: "url",
                                            placeholder: "https://",
                                            value: "{website.read()}",
                                            oninput: move |evt| website.set(evt.value()),
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-name", { t(language, "business.request.form.contact_name") } }
                                        input {
                                            id: "biz-name",
                                            name: "name",
                                            r#type: "text",
                                            autocomplete: "name",
                                            value: "{contact_name.read()}",
                                            oninput: move |evt| contact_name.set(evt.value()),
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-email", { t(language, "business.request.form.contact_email") } }
                                        input {
                                            id: "biz-email",
                                            name: "email",
                                            r#type: "email",
                                            autocomplete: "email",
                                            required: true,
                                            value: "{contact_email.read()}",
                                            oninput: move |evt| contact_email.set(evt.value()),
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-role", { t(language, "business.request.form.contact_role") } }
                                        input {
                                            id: "biz-role",
                                            name: "organization-title",
                                            r#type: "text",
                                            autocomplete: "organization-title",
                                            value: "{contact_role.read()}",
                                            oninput: move |evt| contact_role.set(evt.value()),
                                        }
                                    }
                                }
                            }

                            fieldset { class: "biz-form-fieldset",
                                legend { class: "biz-form-section-label",
                                    { t(language, "business.request.form.section.fit") }
                                }
                                div { class: "biz-form-grid",
                                    div { class: "biz-field",
                                        label { r#for: "biz-use-case", { t(language, "business.request.form.use_case.label") } }
                                        select {
                                            id: "biz-use-case",
                                            name: "use_case",
                                            value: "{use_case.read()}",
                                            onchange: move |evt| use_case.set(evt.value()),
                                            option { value: "fund", { t(language, "business.request.form.use_case.fund") } }
                                            option { value: "white_label", { t(language, "business.request.form.use_case.white_label") } }
                                            option { value: "broker_fintech", { t(language, "business.request.form.use_case.broker_fintech") } }
                                            option { value: "signal_provider", { t(language, "business.request.form.use_case.signal_provider") } }
                                            option { value: "internal_desk", { t(language, "business.request.form.use_case.internal_desk") } }
                                            option { value: "other", { t(language, "business.request.form.use_case.other") } }
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-deployment", { t(language, "business.request.form.deployment.label") } }
                                        select {
                                            id: "biz-deployment",
                                            name: "deployment",
                                            value: "{deployment.read()}",
                                            onchange: move |evt| deployment.set(evt.value()),
                                            option { value: "saas", { t(language, "business.request.form.deployment.saas") } }
                                            option { value: "dedicated", { t(language, "business.request.form.deployment.dedicated") } }
                                            option { value: "on-prem", { t(language, "business.request.form.deployment.on_prem") } }
                                            option { value: "unsure", { t(language, "business.request.form.deployment.unsure") } }
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-timeline", { t(language, "business.request.form.timeline.label") } }
                                        select {
                                            id: "biz-timeline",
                                            name: "timeline",
                                            value: "{timeline.read()}",
                                            onchange: move |evt| timeline.set(evt.value()),
                                            option { value: "<1m", { t(language, "business.request.form.timeline.lt1m") } }
                                            option { value: "1-3m", { t(language, "business.request.form.timeline.1to3m") } }
                                            option { value: "3-6m", { t(language, "business.request.form.timeline.3to6m") } }
                                            option { value: "exploring", { t(language, "business.request.form.timeline.exploring") } }
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-scale", { t(language, "business.request.form.scale.label") } }
                                        select {
                                            id: "biz-scale",
                                            name: "scale",
                                            value: "{scale.read()}",
                                            onchange: move |evt| scale.set(evt.value()),
                                            option { value: "<100", { t(language, "business.request.form.scale.lt100") } }
                                            option { value: "100-1k", { t(language, "business.request.form.scale.100to1k") } }
                                            option { value: "1k-10k", { t(language, "business.request.form.scale.1kto10k") } }
                                            option { value: "10k+", { t(language, "business.request.form.scale.10kplus") } }
                                        }
                                    }
                                    div { class: "biz-field",
                                        label { r#for: "biz-volume", { t(language, "business.request.form.volume") } }
                                        input {
                                            id: "biz-volume",
                                            name: "volume",
                                            r#type: "text",
                                            inputmode: "numeric",
                                            value: "{volume.read()}",
                                            oninput: move |evt| volume.set(evt.value()),
                                        }
                                    }
                                }
                            }

                            div { class: "biz-field",
                                label { r#for: "biz-notes", { t(language, "business.request.form.notes.label") } }
                                textarea {
                                    id: "biz-notes",
                                    name: "notes",
                                    class: "biz-form-textarea",
                                    placeholder: t(language, "business.request.form.notes").to_string(),
                                    value: "{notes.read()}",
                                    oninput: move |evt| notes.set(evt.value()),
                                }
                            }

                            div { class: "biz-form-captcha",
                                Captcha {
                                    lang: language,
                                    theme: "dark".to_string(),
                                    on_token: {
                                        let mut t = captcha_token;
                                        move |token: Option<String>| t.set(token)
                                    },
                                }
                            }

                            button {
                                r#type: "submit",
                                class: "btn btn-primary-custom",
                                disabled: *sending.read(),
                                if *sending.read() {
                                    { t(language, "business.request.form.sending") }
                                } else {
                                    { t(language, "business.request.form.submit") }
                                }
                            }
                            p { class: "biz-form-privacy", { t(language, "business.request.form.privacy") } }
                        }
                    }
                }
            }
        }
    }
}

#[derive(serde::Serialize)]
struct BusinessRequestPayload {
    org_name: String,
    contact_name: String,
    contact_email: String,
    contact_role: String,
    website: String,
    deployment: String,
    use_case: String,
    timeline: String,
    scale: String,
    volume_estimate: String,
    notes: String,
    cf_turnstile_token: Option<String>,
}

#[cfg(target_arch = "wasm32")]
async fn send_business_request(payload: BusinessRequestPayload) -> Result<String, String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let _ = grpc_text("POST", "/api/business/request", Some(body)).await?;
    Ok(t(Language::EnUs, "business.request.status.success").to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_business_request(_payload: BusinessRequestPayload) -> Result<String, String> {
    Err(t(Language::EnUs, "business.request.status.web_only").to_string())
}

#[cfg(target_arch = "wasm32")]
fn business_query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(name).filter(|v| !v.is_empty())
}
