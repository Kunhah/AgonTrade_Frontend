// Platform-admin notification composer (lives on the Vault page).
//
// Lets an operator send an in-app + multi-channel notification to:
//   - **All users** (every active account),
//   - a **tier segment** (everyone at or above a tier), or
//   - **specific users** pasted as emails, usernames, or raw user ids.
//
// Posts to the admin broadcast endpoint, which fans the message out across
// the recipients' enabled channels (in-app inbox always, plus email / Telegram
// / Discord per their preferences). The same payload drives the email body, so
// "send a notification" and "send the email" are a single action here.

use dioxus::prelude::*;
#[cfg(target_arch = "wasm32")]
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::{json, Value};

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::app::VAULT_API_PREFIX;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Deserialize)]
struct BroadcastResult {
    #[serde(default)]
    sent: i64,
}

#[component]
pub fn AdminBroadcastPanel(lang: Language) -> Element {
    // "all" | "tier" | "specific"
    let mut target_mode = use_signal(|| "all".to_string());
    let mut tier_at_least = use_signal(|| "1".to_string());
    let mut recipients = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut message = use_signal(String::new);
    let mut category = use_signal(|| "support".to_string());
    let mut severity = use_signal(|| "info".to_string());
    let mut action_url = use_signal(String::new);
    let mut ch_email = use_signal(|| true);
    let mut ch_telegram = use_signal(|| true);
    let mut ch_discord = use_signal(|| true);
    let mut sending = use_signal(|| false);
    let mut status = use_signal(|| Option::<String>::None);
    let mut error = use_signal(|| Option::<String>::None);

    let submit = move |_| {
        if *sending.read() {
            return;
        }
        let mode = target_mode.read().clone();
        let tier_raw = tier_at_least.read().clone();
        let recips_raw = recipients.read().clone();
        let title_v = title.read().trim().to_string();
        let message_v = message.read().trim().to_string();
        let category_v = category.read().clone();
        let severity_v = severity.read().clone();
        let action_v = action_url.read().trim().to_string();
        let want_email = *ch_email.read();
        let want_telegram = *ch_telegram.read();
        let want_discord = *ch_discord.read();

        let mut sending = sending;
        let mut status = status;
        let mut error = error;

        if title_v.is_empty() || message_v.is_empty() {
            error.set(Some(t(lang, "admin_broadcast.err_title_message_required").to_string()));
            status.set(None);
            return;
        }

        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            spawn_local(async move {
                sending.set(true);
                error.set(None);
                status.set(None);

                let mut body = json!({
                    "category": category_v,
                    "severity": severity_v,
                    "title": title_v,
                    "message": message_v,
                });
                let obj = body.as_object_mut().unwrap();
                if !action_v.is_empty() {
                    obj.insert("action_url".into(), Value::String(action_v));
                }

                // Channel selection: omit entirely to mean "all enabled channels".
                let mut channels: Vec<String> = Vec::new();
                if want_email {
                    channels.push("email".into());
                }
                if want_telegram {
                    channels.push("telegram".into());
                }
                if want_discord {
                    channels.push("discord".into());
                }
                if !channels.is_empty() {
                    obj.insert("channels".into(), json!(channels));
                }

                match mode.as_str() {
                    "tier" => {
                        if let Ok(t) = tier_raw.trim().parse::<i32>() {
                            obj.insert("tier_at_least".into(), json!(t));
                        }
                    }
                    "specific" => {
                        let (ids, emails, usernames) = classify_recipients(&recips_raw);
                        if ids.is_empty() && emails.is_empty() && usernames.is_empty() {
                            error.set(Some(
                                t(lang, "admin_broadcast.err_no_recipients").to_string(),
                            ));
                            sending.set(false);
                            return;
                        }
                        if !ids.is_empty() {
                            obj.insert("user_ids".into(), json!(ids));
                        }
                        if !emails.is_empty() {
                            obj.insert("user_emails".into(), json!(emails));
                        }
                        if !usernames.is_empty() {
                            obj.insert("usernames".into(), json!(usernames));
                        }
                    }
                    // "all" → no targeting fields = every active user.
                    _ => {}
                }

                let url = format!("{}/notifications/broadcast", VAULT_API_PREFIX);
                match grpc_json::<BroadcastResult>("POST", &url, Some(body.to_string())).await {
                    Ok(res) => {
                        status.set(Some(format!(
                            "{} {} {}",
                            t(lang, "admin_broadcast.sent_prefix"),
                            res.sent,
                            t(lang, "admin_broadcast.sent_suffix")
                        )));
                        title.set(String::new());
                        message.set(String::new());
                        action_url.set(String::new());
                    }
                    Err(e) => error.set(Some(e)),
                }
                sending.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (
                mode,
                tier_raw,
                recips_raw,
                category_v,
                severity_v,
                action_v,
                want_email,
                want_telegram,
                want_discord,
                &mut sending,
                &mut status,
                &mut error,
            );
        }
    };

    let mode = target_mode.read().clone();

    rsx! {
        div {
            class: "card vault-section-card",
            id: "notifications",
            style: "background: linear-gradient(160deg, rgba(7,16,24,0.98), rgba(16,24,34,0.95)); padding: 1.1rem; border: 1px solid rgba(0, 178, 252, 0.098); margin-top: 1rem; box-shadow: 0 18px 40px rgba(0,0,0,0.18);",

            h3 { style: "color: var(--accent-brand); margin: 0 0 0.35rem;", { t(lang, "admin_broadcast.heading") } }
            p { style: "color: var(--text-muted); margin: 0 0 1rem; font-size: 0.9rem;",
                { t(lang, "admin_broadcast.intro") }
            }

            // Targeting
            div { style: "display: flex; gap: 1rem; flex-wrap: wrap; margin-bottom: 0.85rem;",
                label { style: "display: flex; align-items: center; gap: 0.35rem; font-size: 0.9rem;",
                    input {
                        r#type: "radio", name: "broadcast-target", checked: mode == "all",
                        onchange: move |_| target_mode.set("all".to_string()),
                    }
                    { t(lang, "admin_broadcast.target_all") }
                }
                label { style: "display: flex; align-items: center; gap: 0.35rem; font-size: 0.9rem;",
                    input {
                        r#type: "radio", name: "broadcast-target", checked: mode == "tier",
                        onchange: move |_| target_mode.set("tier".to_string()),
                    }
                    { t(lang, "admin_broadcast.target_tier") }
                }
                label { style: "display: flex; align-items: center; gap: 0.35rem; font-size: 0.9rem;",
                    input {
                        r#type: "radio", name: "broadcast-target", checked: mode == "specific",
                        onchange: move |_| target_mode.set("specific".to_string()),
                    }
                    { t(lang, "admin_broadcast.target_specific") }
                }
            }

            if mode == "tier" {
                label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "admin_broadcast.min_tier_label") }
                    input {
                        r#type: "number", min: "0", max: "6",
                        class: "form-control", style: "max-width: 160px; margin-top: 0.3rem;",
                        value: "{tier_at_least}",
                        oninput: move |e| tier_at_least.set(e.value()),
                    }
                }
            }

            if mode == "specific" {
                label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "admin_broadcast.recipients_label") }
                    textarea {
                        class: "form-control", rows: "3", style: "margin-top: 0.3rem;",
                        placeholder: t(lang, "admin_broadcast.recipients_placeholder").to_string(),
                        value: "{recipients}",
                        oninput: move |e| recipients.set(e.value()),
                    }
                }
            }

            // Content
            div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; margin-bottom: 0.75rem;",
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "admin_broadcast.category") }
                    select {
                        class: "form-control", style: "margin-top: 0.3rem;",
                        value: "{category}",
                        onchange: move |e| category.set(e.value()),
                        option { value: "support", { t(lang, "admin_broadcast.cat_support") } }
                        option { value: "incident", { t(lang, "admin_broadcast.cat_incident") } }
                        option { value: "upgrade", { t(lang, "admin_broadcast.cat_upgrade") } }
                        option { value: "trial", { t(lang, "admin_broadcast.cat_trial") } }
                        option { value: "bot_alert", { t(lang, "admin_broadcast.cat_bot_alert") } }
                    }
                }
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "admin_broadcast.severity") }
                    select {
                        class: "form-control", style: "margin-top: 0.3rem;",
                        value: "{severity}",
                        onchange: move |e| severity.set(e.value()),
                        option { value: "info", { t(lang, "admin_broadcast.sev_info") } }
                        option { value: "success", { t(lang, "admin_broadcast.sev_success") } }
                        option { value: "warning", { t(lang, "admin_broadcast.sev_warning") } }
                        option { value: "error", { t(lang, "admin_broadcast.sev_error") } }
                    }
                }
            }

            label { style: "display: block; margin-bottom: 0.6rem; font-size: 0.85rem; color: var(--text-muted);",
                { t(lang, "admin_broadcast.field_title") }
                input {
                    r#type: "text", class: "form-control", style: "margin-top: 0.3rem;",
                    placeholder: t(lang, "admin_broadcast.title_placeholder").to_string(),
                    value: "{title}",
                    oninput: move |e| title.set(e.value()),
                }
            }
            label { style: "display: block; margin-bottom: 0.6rem; font-size: 0.85rem; color: var(--text-muted);",
                { t(lang, "admin_broadcast.field_message") }
                textarea {
                    class: "form-control", rows: "4", style: "margin-top: 0.3rem;",
                    placeholder: t(lang, "admin_broadcast.message_placeholder").to_string(),
                    value: "{message}",
                    oninput: move |e| message.set(e.value()),
                }
            }
            label { style: "display: block; margin-bottom: 0.75rem; font-size: 0.85rem; color: var(--text-muted);",
                { t(lang, "admin_broadcast.action_link_label") }
                input {
                    r#type: "text", class: "form-control", style: "margin-top: 0.3rem;",
                    placeholder: "/en-us/dashboard",
                    value: "{action_url}",
                    oninput: move |e| action_url.set(e.value()),
                }
            }

            // Channels
            div { style: "display: flex; gap: 1.2rem; flex-wrap: wrap; margin-bottom: 1rem; font-size: 0.9rem;",
                span { style: "color: var(--text-muted);", { t(lang, "admin_broadcast.channels_label") } }
                label { style: "display: flex; align-items: center; gap: 0.3rem;",
                    input { r#type: "checkbox", checked: *ch_email.read(), onchange: move |e| ch_email.set(e.checked()) }
                    { t(lang, "admin_broadcast.ch_email") }
                }
                label { style: "display: flex; align-items: center; gap: 0.3rem;",
                    input { r#type: "checkbox", checked: *ch_telegram.read(), onchange: move |e| ch_telegram.set(e.checked()) }
                    "Telegram"
                }
                label { style: "display: flex; align-items: center; gap: 0.3rem;",
                    input { r#type: "checkbox", checked: *ch_discord.read(), onchange: move |e| ch_discord.set(e.checked()) }
                    "Discord"
                }
                span { style: "color: var(--text-muted); font-size: 0.78rem;",
                    { t(lang, "admin_broadcast.channels_note") }
                }
            }

            button {
                class: "btn btn-primary-custom",
                style: "padding: 0.55rem 1.4rem;",
                disabled: *sending.read(),
                onclick: submit,
                if *sending.read() { { t(lang, "admin_broadcast.sending") } } else { { t(lang, "admin_broadcast.send_btn") } }
            }

            if let Some(msg) = status.read().clone() {
                div { style: "margin-top: 0.8rem; color: var(--accent-brand); font-size: 0.9rem;", "{msg}" }
            }
            if let Some(err) = error.read().clone() {
                div { style: "margin-top: 0.8rem; color: #ffb3bd; font-size: 0.9rem;", "{err}" }
            }
        }
    }
}

/// Split a free-form recipients blob and bucket each token by shape:
/// contains `@` → email, looks like a UUID → user id, otherwise username.
#[cfg(target_arch = "wasm32")]
fn classify_recipients(raw: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut ids = Vec::new();
    let mut emails = Vec::new();
    let mut usernames = Vec::new();
    for token in raw.split([',', ' ', '\n', '\t', ';']) {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if t.contains('@') {
            emails.push(t.to_string());
        } else if looks_like_uuid(t) {
            ids.push(t.to_string());
        } else {
            usernames.push(t.to_string());
        }
    }
    (ids, emails, usernames)
}

/// 8-4-4-4-12 hex with dashes, case-insensitive — enough to route the token to
/// the `user_ids` bucket; the server validates the real UUID.
#[cfg(target_arch = "wasm32")]
fn looks_like_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, b) in bytes.iter().enumerate() {
        let is_dash_pos = matches!(i, 8 | 13 | 18 | 23);
        if is_dash_pos {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}
