// In-workspace panel for managing outbound webhook subscriptions
// under a given org. (Not to be confused with the platform-admin
// surface — this is the customer-facing self-serve UI for users
// holding the `Admin` role inside their own org.)
//
// Five flows in one panel:
//   - **List**: webhook rows with status badge (active / failing).
//   - **Create**: name + URL + comma-separated event types →
//     one-time plaintext signing secret disclosure.
//   - **Rotate secret**: new plaintext disclosed once.
//   - **Test ping**: enqueue a `webhook.test` delivery on the normal
//     dispatcher path, surface the resulting delivery_id.
//   - **Recent deliveries**: per-row toggle that loads the last ~25
//     attempts inline (status + http_status + age + duration).

use dioxus::prelude::*;
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::json;
use std::collections::HashMap;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Webhook {
    webhook_id: String,
    name: String,
    url: String,
    event_types: Vec<String>,
    is_active: bool,
    consecutive_failures: i32,
    last_success_at: Option<String>,
    last_failure_at: Option<String>,
    created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
struct CreatedWebhook {
    webhook_id: String,
    #[serde(default)]
    name: Option<String>,
    signing_secret: String,
}

#[derive(Debug, Clone, Deserialize)]
struct RotatedSecret {
    #[allow(dead_code)]
    webhook_id: String,
    signing_secret: String,
}

#[derive(Debug, Clone, Deserialize)]
struct TestPingResp {
    delivery_id: Option<String>,
    already_enqueued: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct WebhookDelivery {
    delivery_id: String,
    event_type: String,
    status: String,
    attempt_count: i32,
    last_http_status: Option<i32>,
    duration_ms: Option<i32>,
    created_at: String,
    completed_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct DeliveriesEnvelope {
    deliveries: Vec<WebhookDelivery>,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(Vec<Webhook>),
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
enum DeliveriesState {
    Hidden,
    Loading,
    Loaded(Vec<WebhookDelivery>),
    Error(String),
}

#[component]
pub fn OrgWebhooksPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut webhooks = use_signal(|| LoadState::Idle);
    let mut new_name = use_signal(String::new);
    let mut new_url = use_signal(String::new);
    let mut new_events = use_signal(String::new);
    let mut creating = use_signal(|| false);
    let mut created_plaintext = use_signal(|| Option::<CreatedWebhook>::None);
    let mut create_error = use_signal(|| Option::<String>::None);
    let mut action_message = use_signal(|| Option::<String>::None);
    let mut action_error = use_signal(|| Option::<String>::None);
    let mut rotated_secret = use_signal(|| Option::<RotatedSecret>::None);
    let mut deliveries_state =
        use_signal(|| HashMap::<String, DeliveriesState>::new());

    {
        let org_id = org_id.clone();
        use_effect(move || {
            let org_id = org_id.clone();
            let mut webhooks = webhooks;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    webhooks.set(LoadState::Loading);
                    match fetch_webhooks(&org_id).await {
                        Ok(list) => webhooks.set(LoadState::Loaded(list)),
                        Err(e) => webhooks.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, &mut webhooks);
            }
        });
    }

    let reload = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut webhooks = webhooks;
            let mut action_message = action_message;
            let mut action_error = action_error;
            action_message.set(None);
            action_error.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    webhooks.set(LoadState::Loading);
                    match fetch_webhooks(&org_id).await {
                        Ok(list) => webhooks.set(LoadState::Loaded(list)),
                        Err(e) => webhooks.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, &mut webhooks);
            }
        }
    };

    let submit_create = {
        let org_id = org_id.clone();
        move |_| {
            let name = new_name.read().trim().to_string();
            let url = new_url.read().trim().to_string();
            let events_raw = new_events.read().clone();
            let org_id = org_id.clone();
            let mut webhooks = webhooks;
            let mut creating = creating;
            let mut created_plaintext = created_plaintext;
            let mut create_error = create_error;
            let mut new_name = new_name;
            let mut new_url = new_url;
            let mut new_events = new_events;
            if *creating.read() {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    creating.set(true);
                    create_error.set(None);
                    match issue_webhook(&org_id, name, url, parse_event_types(&events_raw)).await {
                        Ok(new_hook) => {
                            created_plaintext.set(Some(new_hook));
                            new_name.set(String::new());
                            new_url.set(String::new());
                            new_events.set(String::new());
                            if let Ok(list) = fetch_webhooks(&org_id).await {
                                webhooks.set(LoadState::Loaded(list));
                            }
                        }
                        Err(e) => create_error.set(Some(e)),
                    }
                    creating.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    name,
                    url,
                    events_raw,
                    org_id,
                    &mut webhooks,
                    &mut creating,
                    &mut created_plaintext,
                    &mut create_error,
                    &mut new_name,
                    &mut new_url,
                    &mut new_events,
                );
            }
        }
    };

    let dismiss_plaintext = move |_| {
        created_plaintext.set(None);
    };
    let dismiss_rotated = move |_| {
        rotated_secret.set(None);
    };

    let delete_action = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |webhook_id: String| {
            let org_id = org_id.clone();
            let mut webhooks = webhooks;
            let mut action_error = action_error;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    action_error.set(None);
                    if let Err(e) = delete_webhook(&org_id, &webhook_id).await {
                        action_error.set(Some(e));
                        return;
                    }
                    if let Ok(list) = fetch_webhooks(&org_id).await {
                        webhooks.set(LoadState::Loaded(list));
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, webhook_id, &mut webhooks, &mut action_error);
            }
        })
    };

    let rotate_action = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |webhook_id: String| {
            let org_id = org_id.clone();
            let mut rotated_secret = rotated_secret;
            let mut action_error = action_error;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    action_error.set(None);
                    match rotate_secret(&org_id, &webhook_id).await {
                        Ok(s) => rotated_secret.set(Some(s)),
                        Err(e) => action_error.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, webhook_id, &mut rotated_secret, &mut action_error);
            }
        })
    };

    let test_action = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |webhook_id: String| {
            let org_id = org_id.clone();
            let mut action_message = action_message;
            let mut action_error = action_error;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    action_message.set(None);
                    action_error.set(None);
                    match test_ping(&org_id, &webhook_id).await {
                        Ok(resp) => {
                            let msg = match (resp.already_enqueued, resp.delivery_id.clone()) {
                                (true, _) => {
                                    "Test ping was already enqueued for this webhook.".to_string()
                                }
                                (false, Some(id)) => {
                                    format!("Test ping enqueued. Delivery id: {}", id)
                                }
                                (false, None) => "Test ping enqueued.".to_string(),
                            };
                            action_message.set(Some(msg));
                        }
                        Err(e) => action_error.set(Some(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    webhook_id,
                    &mut action_message,
                    &mut action_error,
                );
            }
        })
    };

    let toggle_deliveries = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |webhook_id: String| {
            let org_id = org_id.clone();
            let mut deliveries_state = deliveries_state;
            // Already-shown rows collapse on click.
            let already_shown = matches!(
                deliveries_state.read().get(&webhook_id),
                Some(DeliveriesState::Loaded(_)) | Some(DeliveriesState::Loading)
            );
            if already_shown {
                let mut map = deliveries_state.read().clone();
                map.remove(&webhook_id);
                deliveries_state.set(map);
                return;
            }
            let mut loading_map = deliveries_state.read().clone();
            loading_map.insert(webhook_id.clone(), DeliveriesState::Loading);
            deliveries_state.set(loading_map);
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    let new_state = match fetch_deliveries(&org_id, &webhook_id, 25).await {
                        Ok(list) => DeliveriesState::Loaded(list),
                        Err(e) => DeliveriesState::Error(e),
                    };
                    let mut map = deliveries_state.read().clone();
                    map.insert(webhook_id.clone(), new_state);
                    deliveries_state.set(map);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, webhook_id, &mut deliveries_state);
            }
        })
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 1rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "webhooks.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "webhooks.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "webhooks.help") }
            }

            // -- Create form
            form {
                style: "display: grid; grid-template-columns: 1fr 2fr 2fr auto; gap: 0.6rem; align-items: end;",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    submit_create(());
                },
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "webhooks.name") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: t(language, "webhooks.name_placeholder"),
                        value: "{new_name}",
                        oninput: move |evt| new_name.set(evt.value()),
                    }
                }
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "webhooks.url") } }
                    input {
                        r#type: "url",
                        class: "form-control",
                        placeholder: "https://hooks.example.com/eq",
                        value: "{new_url}",
                        oninput: move |evt| new_url.set(evt.value()),
                    }
                }
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "webhooks.event_types") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: "order.executed, order.failed",
                        value: "{new_events}",
                        oninput: move |evt| new_events.set(evt.value()),
                    }
                }
                button {
                    class: "btn btn-primary-custom",
                    r#type: "submit",
                    style: "padding: 0.55rem 1rem;",
                    disabled: *creating.read(),
                    if *creating.read() {
                        { t(language, "webhooks.creating") }
                    } else {
                        { t(language, "webhooks.create") }
                    }
                }
            }
            p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                { t(language, "webhooks.event_types_help") }
            }
            if let Some(err) = create_error.read().clone() {
                div { class: "agon-form-error", style: "font-size: 0.85rem;", "{err}" }
            }

            // -- One-time plaintext disclosures
            if let Some(created) = created_plaintext.read().clone() {
                div { class: "agon-panel agon-panel--accent agon-panel--tight",
                    style: "padding: 0.85rem 1rem;",
                    div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: baseline;",
                        strong { { t(language, "webhooks.created_title") } }
                        button {
                            class: "btn btn-outline-custom",
                            style: "padding: 0.25rem 0.7rem; font-size: 0.78rem;",
                            onclick: dismiss_plaintext,
                            { t(language, "webhooks.created_dismiss") }
                        }
                    }
                    p { style: "margin: 0.4rem 0; font-size: 0.85rem;",
                        { t(language, "webhooks.created_warning") }
                    }
                    pre {
                        style: "margin: 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; overflow-x: auto; font-size: 0.85rem;",
                        "{created.signing_secret}"
                    }
                    p { style: "margin: 0.4rem 0 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { format!("{}: {}",
                            t(language, "webhooks.name"),
                            created.name.unwrap_or_else(|| "—".into()),
                        ) }
                    }
                }
            }
            if let Some(rotated) = rotated_secret.read().clone() {
                div { class: "agon-panel agon-panel--accent agon-panel--tight",
                    style: "padding: 0.85rem 1rem;",
                    div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: baseline;",
                        strong { { t(language, "webhooks.rotated_title") } }
                        button {
                            class: "btn btn-outline-custom",
                            style: "padding: 0.25rem 0.7rem; font-size: 0.78rem;",
                            onclick: dismiss_rotated,
                            { t(language, "webhooks.created_dismiss") }
                        }
                    }
                    pre {
                        style: "margin: 0.4rem 0 0; padding: 0.6rem 0.8rem; background: rgba(0,0,0,0.25); border-radius: 6px; overflow-x: auto; font-size: 0.85rem;",
                        "{rotated.signing_secret}"
                    }
                }
            }

            if let Some(msg) = action_message.read().clone() {
                div { style: "font-size: 0.85rem; color: var(--agon-mint, #9ef8c7);", "{msg}" }
            }
            if let Some(err) = action_error.read().clone() {
                div { class: "agon-form-error", "{err}" }
            }

            // -- Listing
            match webhooks.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "webhooks.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(list) if list.is_empty() => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "webhooks.empty") }
                    }
                },
                LoadState::Loaded(list) => rsx! {
                    div { style: "display: flex; flex-direction: column; gap: 0.6rem;",
                        for hook in list.into_iter() {
                            {
                                let webhook_id = hook.webhook_id.clone();
                                let id_for_test = hook.webhook_id.clone();
                                let id_for_rotate = hook.webhook_id.clone();
                                let id_for_delete = hook.webhook_id.clone();
                                let id_for_toggle = hook.webhook_id.clone();
                                let id_for_status_lookup = hook.webhook_id.clone();
                                let event_summary = if hook.event_types.is_empty() {
                                    t(language, "webhooks.all_events").to_string()
                                } else {
                                    hook.event_types.join(", ")
                                };
                                let status_label = if !hook.is_active {
                                    t(language, "webhooks.status.inactive").to_string()
                                } else if hook.consecutive_failures > 0 {
                                    format!(
                                        "{} ({})",
                                        t(language, "webhooks.status.failing"),
                                        hook.consecutive_failures
                                    )
                                } else {
                                    t(language, "webhooks.status.active").to_string()
                                };
                                let deliveries = deliveries_state
                                    .read()
                                    .get(&id_for_status_lookup)
                                    .cloned();
                                let test = test_action.clone();
                                let rotate = rotate_action.clone();
                                let delete = delete_action.clone();
                                let toggle = toggle_deliveries.clone();
                                rsx! {
                                    div { key: "{webhook_id}",
                                        style: "padding: 0.7rem 0.9rem; border: 1px solid var(--agon-line, rgba(255,255,255,0.08)); border-radius: 8px; display: flex; flex-direction: column; gap: 0.4rem;",
                                        div { style: "display: flex; justify-content: space-between; gap: 0.6rem; align-items: baseline;",
                                            div { style: "display: flex; flex-direction: column; gap: 0.2rem; min-width: 0;",
                                                strong { "{hook.name}" }
                                                code { style: "font-size: 0.8rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis;",
                                                    "{hook.url}"
                                                }
                                            }
                                            span { style: "font-size: 0.8rem; white-space: nowrap;",
                                                "{status_label}"
                                            }
                                        }
                                        p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                            { format!("{}: {}", t(language, "webhooks.event_types"), event_summary) }
                                        }
                                        div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| test.clone()(id_for_test.clone()),
                                                { t(language, "webhooks.test") }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| rotate.clone()(id_for_rotate.clone()),
                                                { t(language, "webhooks.rotate") }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| toggle.clone()(id_for_toggle.clone()),
                                                if matches!(deliveries, Some(DeliveriesState::Loaded(_)) | Some(DeliveriesState::Loading)) {
                                                    { t(language, "webhooks.hide_deliveries") }
                                                } else {
                                                    { t(language, "webhooks.show_deliveries") }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| delete.clone()(id_for_delete.clone()),
                                                { t(language, "webhooks.delete") }
                                            }
                                        }

                                        // Inline deliveries view
                                        if let Some(state) = deliveries {
                                            match state {
                                                DeliveriesState::Hidden => rsx! { },
                                                DeliveriesState::Loading => rsx! {
                                                    p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                        { t(language, "webhooks.deliveries_loading") }
                                                    }
                                                },
                                                DeliveriesState::Error(message) => rsx! {
                                                    div { class: "agon-form-error", style: "font-size: 0.78rem;", "{message}" }
                                                },
                                                DeliveriesState::Loaded(deliveries) if deliveries.is_empty() => rsx! {
                                                    p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                        { t(language, "webhooks.deliveries_empty") }
                                                    }
                                                },
                                                DeliveriesState::Loaded(deliveries) => rsx! {
                                                    div { style: "overflow-x: auto;",
                                                        table { style: "width: 100%; border-collapse: collapse; font-size: 0.78rem;",
                                                            thead {
                                                                tr {
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.event") } }
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.status") } }
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.http") } }
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.attempts") } }
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.ms") } }
                                                                    th { style: "text-align: left; padding: 0.3rem 0.5rem;", { t(language, "webhooks.col.created") } }
                                                                }
                                                            }
                                                            tbody {
                                                                for d in deliveries.into_iter() {
                                                                    {
                                                                        let dkey = d.delivery_id.clone();
                                                                        let http = d.last_http_status.map(|h| h.to_string()).unwrap_or_else(|| "—".into());
                                                                        let ms = d.duration_ms.map(|m| m.to_string()).unwrap_or_else(|| "—".into());
                                                                        let when = short_datetime(&d.created_at);
                                                                        let _ = d.completed_at;
                                                                        rsx! {
                                                                            tr { key: "{dkey}", style: "border-top: 1px solid var(--agon-line, rgba(255,255,255,0.06));",
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{d.event_type}" }
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{d.status}" }
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{http}" }
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{d.attempt_count}" }
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{ms}" }
                                                                                td { style: "padding: 0.3rem 0.5rem;", "{when}" }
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
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_webhooks(org_id: &str) -> Result<Vec<Webhook>, String> {
    rest_json("GET", &format!("/api/orgs/{}/webhooks", org_id), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_webhooks(_org_id: &str) -> Result<Vec<Webhook>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_deliveries(
    org_id: &str,
    webhook_id: &str,
    limit: i64,
) -> Result<Vec<WebhookDelivery>, String> {
    let env: DeliveriesEnvelope = rest_json(
        "GET",
        &format!(
            "/api/orgs/{}/webhooks/{}/deliveries?limit={}",
            org_id, webhook_id, limit
        ),
        None,
    )
    .await?;
    Ok(env.deliveries)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_deliveries(
    _org_id: &str,
    _webhook_id: &str,
    _limit: i64,
) -> Result<Vec<WebhookDelivery>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn issue_webhook(
    org_id: &str,
    name: String,
    url: String,
    event_types: Vec<String>,
) -> Result<CreatedWebhook, String> {
    let body = json!({
        "name": name,
        "url": url,
        "event_types": event_types,
    });
    rest_json(
        "POST",
        &format!("/api/orgs/{}/webhooks", org_id),
        Some(body.to_string()),
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn issue_webhook(
    _org_id: &str,
    _name: String,
    _url: String,
    _event_types: Vec<String>,
) -> Result<CreatedWebhook, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_webhook(org_id: &str, webhook_id: &str) -> Result<(), String> {
    let _ = rest_text(
        "DELETE",
        &format!("/api/orgs/{}/webhooks/{}", org_id, webhook_id),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_webhook(_org_id: &str, _webhook_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_secret(org_id: &str, webhook_id: &str) -> Result<RotatedSecret, String> {
    rest_json(
        "POST",
        &format!("/api/orgs/{}/webhooks/{}/rotate-secret", org_id, webhook_id),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_secret(
    _org_id: &str,
    _webhook_id: &str,
) -> Result<RotatedSecret, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn test_ping(org_id: &str, webhook_id: &str) -> Result<TestPingResp, String> {
    rest_json(
        "POST",
        &format!("/api/orgs/{}/webhooks/{}/test", org_id, webhook_id),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn test_ping(_org_id: &str, _webhook_id: &str) -> Result<TestPingResp, String> {
    Err("only available in web build".into())
}

/// Parse comma- or whitespace-separated event types into a tidy list.
/// Empty input → empty vec (server treats this as "subscribe to all").
pub(crate) fn parse_event_types(raw: &str) -> Vec<String> {
    raw.split([',', ' ', '\n', '\t'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Minimal ISO-8601 → "YYYY-MM-DD HH:MM" formatter, sharing the same
/// trick the API-keys panel uses to avoid pulling `chrono` into the
/// WASM bundle.
fn short_datetime(iso: &str) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &iso[..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_event_types_handles_comma_and_whitespace_variants() {
        assert_eq!(parse_event_types(""), Vec::<String>::new());
        assert_eq!(parse_event_types("   "), Vec::<String>::new());
        assert_eq!(
            parse_event_types("order.executed,order.failed"),
            vec!["order.executed".to_string(), "order.failed".to_string()]
        );
        assert_eq!(
            parse_event_types("order.executed, order.failed"),
            vec!["order.executed".to_string(), "order.failed".to_string()]
        );
        assert_eq!(
            parse_event_types("a b c"),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(
            parse_event_types(" order.executed ,, order.failed , "),
            vec!["order.executed".to_string(), "order.failed".to_string()]
        );
    }

    #[test]
    fn short_datetime_formats_iso_or_passes_through() {
        assert_eq!(short_datetime("2026-05-15T12:34:56Z"), "2026-05-15 12:34");
        assert_eq!(short_datetime("garbage"), "garbage");
        assert_eq!(short_datetime(""), "");
    }
}
