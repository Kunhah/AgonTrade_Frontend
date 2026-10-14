// In-workspace panel for managing trading desks under a given org.
// (Not to be confused with the platform-admin surface — this is the
// customer-facing self-serve UI for users holding the `Admin` role
// inside their own org.)
//
// Flows:
//   - **List** desks (active first; toggle to include inactive).
//   - **Create** a new desk (name + optional description).
//   - **Toggle Active** via PATCH `is_active`. Inactive desks pause
//     their per-desk risk policies without losing history.
//   - **Permanently delete** a desk via DELETE (CASCADEs through
//     `bot_desk_assignments`).
//   - **Inline bot view** — per-row expand that loads current bot
//     assignments + a "Assign bot by UUID" form + per-row Unassign.
//   - **Inline risk-limit editor** — per-row expand that loads
//     per-desk pre-trade risk caps via GET /api/risk/limits and saves
//     them back via POST, scoped to (org_id, "desk", desk_id).

use dioxus::prelude::*;
use serde::Deserialize;
#[cfg(target_arch = "wasm32")]
use serde_json::json;
use std::collections::HashMap;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Desk {
    desk_id: String,
    name: String,
    description: Option<String>,
    is_active: bool,
    created_at: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct BotAssignment {
    bot_id: String,
    desk_id: String,
    assigned_at: String,
}

#[derive(Debug, Clone, Deserialize)]
struct BotsEnvelope {
    bots: Vec<BotAssignment>,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(Vec<Desk>),
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
enum BotsState {
    Loading,
    Loaded(Vec<BotAssignment>),
    Error(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
struct BotInputState {
    value: String,
    error: Option<String>,
}

// All numeric risk fields are kept as strings client-side: empty
// means "unset / clear", a non-empty value gets parsed at submit
// time. This matches the server's `Option<Decimal>` / `Option<i32>`
// shape without forcing the user through unfocused number inputs that
// fight decimal separators across locales.
#[derive(Debug, Clone, Default, PartialEq)]
struct RiskFormFields {
    max_position_size: String,
    max_daily_loss: String,
    max_notional_per_order: String,
    max_daily_notional: String,
    max_open_orders: String,
    max_leverage: String,
    allowed_margin_types: String, // comma-separated
    kill_switch: bool,
    is_paused: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RiskLimitsResp {
    #[serde(default)]
    max_position_size: Option<serde_json::Value>,
    #[serde(default)]
    max_daily_loss: Option<serde_json::Value>,
    #[serde(default)]
    max_notional_per_order: Option<serde_json::Value>,
    #[serde(default)]
    max_daily_notional: Option<serde_json::Value>,
    #[serde(default)]
    max_open_orders: Option<i32>,
    #[serde(default)]
    max_leverage: Option<i32>,
    #[serde(default)]
    allowed_margin_types: Option<Vec<String>>,
    #[serde(default)]
    kill_switch: Option<bool>,
    #[serde(default)]
    is_paused: Option<bool>,
}

impl From<RiskLimitsResp> for RiskFormFields {
    fn from(r: RiskLimitsResp) -> Self {
        let dec_to_str = |v: Option<serde_json::Value>| -> String {
            match v {
                None => String::new(),
                Some(serde_json::Value::Null) => String::new(),
                Some(serde_json::Value::String(s)) => s,
                Some(serde_json::Value::Number(n)) => n.to_string(),
                Some(other) => other.to_string(),
            }
        };
        Self {
            max_position_size: dec_to_str(r.max_position_size),
            max_daily_loss: dec_to_str(r.max_daily_loss),
            max_notional_per_order: dec_to_str(r.max_notional_per_order),
            max_daily_notional: dec_to_str(r.max_daily_notional),
            max_open_orders: r.max_open_orders.map(|v| v.to_string()).unwrap_or_default(),
            max_leverage: r.max_leverage.map(|v| v.to_string()).unwrap_or_default(),
            allowed_margin_types: r
                .allowed_margin_types
                .map(|v| v.join(", "))
                .unwrap_or_default(),
            kill_switch: r.kill_switch.unwrap_or(false),
            is_paused: r.is_paused.unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum RiskState {
    Loading,
    Loaded { fields: RiskFormFields, message: Option<String>, error: Option<String> },
    Error(String),
}

#[component]
pub fn OrgDesksPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut desks = use_signal(|| LoadState::Idle);
    let mut show_inactive = use_signal(|| false);
    let mut new_name = use_signal(String::new);
    let mut new_description = use_signal(String::new);
    let mut creating = use_signal(|| false);
    let mut create_error = use_signal(|| Option::<String>::None);
    let mut action_message = use_signal(|| Option::<String>::None);
    let mut action_error = use_signal(|| Option::<String>::None);
    let mut bots_state = use_signal(|| HashMap::<String, BotsState>::new());
    let mut bot_inputs = use_signal(|| HashMap::<String, BotInputState>::new());
    let mut risk_state = use_signal(|| HashMap::<String, RiskState>::new());

    let load_desks = {
        let org_id = org_id.clone();
        move |include_inactive: bool| {
            let org_id = org_id.clone();
            let mut desks = desks;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    desks.set(LoadState::Loading);
                    match fetch_desks(&org_id, include_inactive).await {
                        Ok(list) => desks.set(LoadState::Loaded(list)),
                        Err(e) => desks.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, include_inactive, &mut desks);
            }
        }
    };

    {
        let load_desks = load_desks.clone();
        use_effect(move || {
            let mut load_desks = load_desks.clone();
            load_desks(false);
        });
    }

    let reload = {
        let load_desks = load_desks.clone();
        move |_| {
            let mut load_desks = load_desks.clone();
            action_message.set(None);
            action_error.set(None);
            load_desks(*show_inactive.read());
        }
    };

    let toggle_show_inactive = {
        let load_desks = load_desks.clone();
        move |_| {
            let new_val = !*show_inactive.read();
            show_inactive.set(new_val);
            let mut load_desks = load_desks.clone();
            load_desks(new_val);
        }
    };

    let submit_create = {
        let org_id = org_id.clone();
        let load_desks = load_desks.clone();
        move |_| {
            let name = new_name.read().trim().to_string();
            let description = new_description.read().trim().to_string();
            let org_id = org_id.clone();
            let mut load_desks = load_desks.clone();
            let mut creating = creating;
            let mut create_error = create_error;
            let mut new_name = new_name;
            let mut new_description = new_description;
            let include_inactive = *show_inactive.read();
            if *creating.read() {
                return;
            }
            if name.is_empty() {
                create_error.set(Some(t(language, "errors.org_desks.desk_name_required").to_string()));
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    creating.set(true);
                    create_error.set(None);
                    if let Err(e) = create_desk(&org_id, name, description).await {
                        create_error.set(Some(e));
                    } else {
                        new_name.set(String::new());
                        new_description.set(String::new());
                        load_desks(include_inactive);
                    }
                    creating.set(false);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    name,
                    description,
                    org_id,
                    &mut load_desks,
                    &mut creating,
                    &mut create_error,
                    &mut new_name,
                    &mut new_description,
                    include_inactive,
                );
            }
        }
    };

    let toggle_active = {
        let org_id = org_id.clone();
        let load_desks = load_desks.clone();
        std::rc::Rc::new(move |desk_id: String, new_active: bool| {
            let org_id = org_id.clone();
            let mut load_desks = load_desks.clone();
            let mut action_error = action_error;
            let include_inactive = *show_inactive.read();
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    action_error.set(None);
                    if let Err(e) = patch_desk(&org_id, &desk_id, new_active).await {
                        action_error.set(Some(e));
                        return;
                    }
                    load_desks(include_inactive);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    desk_id,
                    new_active,
                    &mut load_desks,
                    &mut action_error,
                    include_inactive,
                );
            }
        })
    };

    let delete_action = {
        let org_id = org_id.clone();
        let load_desks = load_desks.clone();
        std::rc::Rc::new(move |desk_id: String| {
            let org_id = org_id.clone();
            let mut load_desks = load_desks.clone();
            let mut action_error = action_error;
            let mut action_message = action_message;
            let include_inactive = *show_inactive.read();
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    let confirm =
                        web_sys::window().and_then(|w| {
                            w.confirm_with_message(
                                t(language, "errors.org_desks.confirm_delete_desk"),
                            )
                            .ok()
                        });
                    if confirm != Some(true) {
                        return;
                    }
                    action_error.set(None);
                    if let Err(e) = delete_desk(&org_id, &desk_id).await {
                        action_error.set(Some(e));
                        return;
                    }
                    action_message.set(Some(t(language, "errors.org_desks.desk_deleted").to_string()));
                    load_desks(include_inactive);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    desk_id,
                    &mut load_desks,
                    &mut action_error,
                    &mut action_message,
                    include_inactive,
                );
            }
        })
    };

    let toggle_bots = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |desk_id: String| {
            let org_id = org_id.clone();
            let mut bots_state = bots_state;
            // Already-shown desks collapse on click.
            let already_shown = matches!(
                bots_state.read().get(&desk_id),
                Some(BotsState::Loaded(_)) | Some(BotsState::Loading)
            );
            if already_shown {
                let mut map = bots_state.read().clone();
                map.remove(&desk_id);
                bots_state.set(map);
                return;
            }
            let mut loading_map = bots_state.read().clone();
            loading_map.insert(desk_id.clone(), BotsState::Loading);
            bots_state.set(loading_map);
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    let new_state = match fetch_bots(&org_id, &desk_id).await {
                        Ok(list) => BotsState::Loaded(list),
                        Err(e) => BotsState::Error(e),
                    };
                    let mut map = bots_state.read().clone();
                    map.insert(desk_id.clone(), new_state);
                    bots_state.set(map);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, desk_id, &mut bots_state);
            }
        })
    };

    // Pure-async action — synchronous validation lives in the form's
    // onsubmit handler so this closure can stay `Fn` (Rc<dyn Fn> needs
    // immutable call dispatch).
    let assign_bot_action = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |desk_id: String, bot_id: String| {
            let org_id = org_id.clone();
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    match assign_bot(&org_id, &desk_id, &bot_id).await {
                        Ok(_) => {
                            let mut map = bot_inputs.read().clone();
                            map.insert(desk_id.clone(), BotInputState::default());
                            bot_inputs.set(map);
                            match fetch_bots(&org_id, &desk_id).await {
                                Ok(list) => {
                                    let mut bmap = bots_state.read().clone();
                                    bmap.insert(desk_id.clone(), BotsState::Loaded(list));
                                    bots_state.set(bmap);
                                }
                                Err(e) => {
                                    let mut bmap = bots_state.read().clone();
                                    bmap.insert(desk_id.clone(), BotsState::Error(e));
                                    bots_state.set(bmap);
                                }
                            }
                        }
                        Err(e) => {
                            let mut map = bot_inputs.read().clone();
                            let entry = map.entry(desk_id.clone()).or_default();
                            entry.error = Some(e);
                            bot_inputs.set(map);
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, desk_id, bot_id);
            }
        })
    };

    let unassign_bot_action = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |desk_id: String, bot_id: String| {
            let org_id = org_id.clone();
            let mut bots_state = bots_state;
            let mut action_error = action_error;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    action_error.set(None);
                    if let Err(e) = unassign_bot(&org_id, &desk_id, &bot_id).await {
                        action_error.set(Some(e));
                        return;
                    }
                    match fetch_bots(&org_id, &desk_id).await {
                        Ok(list) => {
                            let mut map = bots_state.read().clone();
                            map.insert(desk_id.clone(), BotsState::Loaded(list));
                            bots_state.set(map);
                        }
                        Err(e) => {
                            let mut map = bots_state.read().clone();
                            map.insert(desk_id.clone(), BotsState::Error(e));
                            bots_state.set(map);
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, desk_id, bot_id, &mut bots_state, &mut action_error);
            }
        })
    };

    // Toggle the inline risk-limit editor for a desk. On open we
    // load the current values from `/api/risk/limits` so the form
    // is pre-populated; on close we drop the local form state. All
    // signal mutation happens inside `spawn_local` so the outer
    // closure stays `Fn` (Rc<dyn Fn> doesn't allow FnMut dispatch).
    let toggle_risk = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |desk_id: String| {
            let org_id = org_id.clone();
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    let already_shown = matches!(
                        risk_state.read().get(&desk_id),
                        Some(RiskState::Loaded { .. }) | Some(RiskState::Loading)
                    );
                    if already_shown {
                        let mut map = risk_state.read().clone();
                        map.remove(&desk_id);
                        risk_state.set(map);
                        return;
                    }
                    let mut loading_map = risk_state.read().clone();
                    loading_map.insert(desk_id.clone(), RiskState::Loading);
                    risk_state.set(loading_map);
                    let next = match fetch_risk_limits(&org_id, &desk_id).await {
                        Ok(resp) => RiskState::Loaded {
                            fields: resp.into(),
                            message: None,
                            error: None,
                        },
                        Err(e) => RiskState::Error(e),
                    };
                    let mut map = risk_state.read().clone();
                    map.insert(desk_id.clone(), next);
                    risk_state.set(map);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, desk_id);
            }
        })
    };

    // Pure helper: mutate a single field on the currently-loaded
    // risk form for `desk_id`, then write back. Called inline from
    // each oninput handler (which is itself an FnMut callback —
    // FnMut here is fine because it isn't held in an `Rc<dyn Fn>`).
    fn apply_risk_update(
        risk_state: &mut Signal<HashMap<String, RiskState>>,
        desk_id: &str,
        update: impl FnOnce(&mut RiskFormFields),
    ) {
        let mut map = risk_state.read().clone();
        if let Some(RiskState::Loaded { mut fields, .. }) = map.get(desk_id).cloned() {
            update(&mut fields);
            map.insert(
                desk_id.to_string(),
                RiskState::Loaded {
                    fields,
                    message: None,
                    error: None,
                },
            );
            risk_state.set(map);
        }
    }

    // All mutations (validation error case + post-save reload) happen
    // inside `spawn_local`, so the outer Rc-held closure stays `Fn`.
    let save_risk = {
        let org_id = org_id.clone();
        std::rc::Rc::new(move |desk_id: String| {
            let org_id = org_id.clone();
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    let current = risk_state.read().get(&desk_id).cloned();
                    let fields = match current {
                        Some(RiskState::Loaded { fields, .. }) => fields,
                        _ => return,
                    };
                    let body = match build_risk_body(&org_id, &desk_id, &fields) {
                        Ok(b) => b,
                        Err(err) => {
                            let mut map = risk_state.read().clone();
                            map.insert(
                                desk_id.clone(),
                                RiskState::Loaded {
                                    fields,
                                    message: None,
                                    error: Some(err),
                                },
                            );
                            risk_state.set(map);
                            return;
                        }
                    };
                    let outcome = save_risk_limits(body).await;
                    let mut map = risk_state.read().clone();
                    let next = match outcome {
                        Ok(()) => {
                            // Re-fetch to capture server-applied normalization.
                            match fetch_risk_limits(&org_id, &desk_id).await {
                                Ok(resp) => RiskState::Loaded {
                                    fields: resp.into(),
                                    message: Some(
                                        t(language, "errors.org_desks.risk_saved_applied").to_string(),
                                    ),
                                    error: None,
                                },
                                Err(_) => RiskState::Loaded {
                                    fields: fields.clone(),
                                    message: Some(
                                        t(language, "errors.org_desks.risk_saved_reload").to_string(),
                                    ),
                                    error: None,
                                },
                            }
                        }
                        Err(e) => RiskState::Loaded {
                            fields: fields.clone(),
                            message: None,
                            error: Some(e),
                        },
                    };
                    map.insert(desk_id.clone(), next);
                    risk_state.set(map);
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (org_id, desk_id);
            }
        })
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 1rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "desks.title") } }
                div { style: "display: flex; gap: 0.4rem; align-items: center;",
                    label { style: "font-size: 0.78rem; display: flex; gap: 0.3rem; align-items: center;",
                        input {
                            r#type: "checkbox",
                            checked: *show_inactive.read(),
                            oninput: toggle_show_inactive,
                        }
                        span { { t(language, "desks.show_inactive") } }
                    }
                    button {
                        class: "btn btn-outline-custom",
                        style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                        onclick: reload,
                        { t(language, "desks.reload") }
                    }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "desks.help") }
            }

            // -- Create form
            form {
                style: "display: grid; grid-template-columns: 1fr 2fr auto; gap: 0.6rem; align-items: end;",
                onsubmit: move |evt| {
                    evt.prevent_default();
                    submit_create(());
                },
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "desks.name") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: t(language, "desks.name_placeholder"),
                        value: "{new_name}",
                        oninput: move |evt| new_name.set(evt.value()),
                    }
                }
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "desks.description") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: t(language, "desks.description_placeholder"),
                        value: "{new_description}",
                        oninput: move |evt| new_description.set(evt.value()),
                    }
                }
                button {
                    class: "btn btn-primary-custom",
                    r#type: "submit",
                    style: "padding: 0.55rem 1rem;",
                    disabled: *creating.read(),
                    if *creating.read() {
                        { t(language, "desks.creating") }
                    } else {
                        { t(language, "desks.create") }
                    }
                }
            }
            if let Some(err) = create_error.read().clone() {
                div { class: "agon-form-error", style: "font-size: 0.85rem;", "{err}" }
            }
            if let Some(msg) = action_message.read().clone() {
                div { style: "font-size: 0.85rem; color: var(--agon-mint, #9ef8c7);", "{msg}" }
            }
            if let Some(err) = action_error.read().clone() {
                div { class: "agon-form-error", "{err}" }
            }

            // -- Listing
            match desks.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "desks.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(list) if list.is_empty() => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "desks.empty") }
                    }
                },
                LoadState::Loaded(list) => rsx! {
                    div { style: "display: flex; flex-direction: column; gap: 0.6rem;",
                        for desk in list.into_iter() {
                            {
                                let desk_id = desk.desk_id.clone();
                                let id_for_toggle = desk.desk_id.clone();
                                let id_for_delete = desk.desk_id.clone();
                                let id_for_bots = desk.desk_id.clone();
                                let id_for_active = desk.desk_id.clone();
                                let id_for_input_lookup = desk.desk_id.clone();
                                let is_active = desk.is_active;
                                let description_label = desk
                                    .description
                                    .as_ref()
                                    .filter(|s| !s.trim().is_empty())
                                    .cloned();
                                let status_label = if is_active {
                                    t(language, "desks.status.active").to_string()
                                } else {
                                    t(language, "desks.status.inactive").to_string()
                                };
                                let bots_for_desk = bots_state.read().get(&id_for_input_lookup).cloned();
                                let bot_input = bot_inputs
                                    .read()
                                    .get(&id_for_input_lookup)
                                    .cloned()
                                    .unwrap_or_default();
                                let risk_for_desk = risk_state.read().get(&id_for_input_lookup).cloned();
                                let id_for_risk_toggle = desk.desk_id.clone();
                                let toggle = toggle_bots.clone();
                                let toggle_active = toggle_active.clone();
                                let delete = delete_action.clone();
                                let assign = assign_bot_action.clone();
                                let unassign = unassign_bot_action.clone();
                                let risk_toggle = toggle_risk.clone();
                                let risk_save = save_risk.clone();
                                rsx! {
                                    div { key: "{desk_id}",
                                        style: "padding: 0.7rem 0.9rem; border: 1px solid var(--agon-line, rgba(255,255,255,0.08)); border-radius: 8px; display: flex; flex-direction: column; gap: 0.4rem;",
                                        div { style: "display: flex; justify-content: space-between; gap: 0.6rem; align-items: baseline;",
                                            div { style: "display: flex; flex-direction: column; gap: 0.2rem; min-width: 0;",
                                                strong { "{desk.name}" }
                                                if let Some(desc) = description_label.clone() {
                                                    span { style: "font-size: 0.82rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                                        "{desc}"
                                                    }
                                                }
                                            }
                                            span { style: "font-size: 0.8rem; white-space: nowrap;",
                                                "{status_label}"
                                            }
                                        }
                                        div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap;",
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| toggle.clone()(id_for_bots.clone()),
                                                if matches!(bots_for_desk, Some(BotsState::Loaded(_)) | Some(BotsState::Loading)) {
                                                    { t(language, "desks.hide_bots") }
                                                } else {
                                                    { t(language, "desks.show_bots") }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| risk_toggle(id_for_risk_toggle.clone()),
                                                if matches!(risk_for_desk, Some(RiskState::Loaded { .. }) | Some(RiskState::Loading)) {
                                                    { t(language, "desks.hide_risk") }
                                                } else {
                                                    { t(language, "desks.show_risk") }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| toggle_active.clone()(id_for_active.clone(), !is_active),
                                                if is_active {
                                                    { t(language, "desks.deactivate") }
                                                } else {
                                                    { t(language, "desks.reactivate") }
                                                }
                                            }
                                            button {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.25rem 0.65rem; font-size: 0.78rem;",
                                                onclick: move |_| delete.clone()(id_for_delete.clone()),
                                                { t(language, "desks.delete") }
                                            }
                                        }

                                        // Inline bots view
                                        if let Some(state) = bots_for_desk {
                                            match state {
                                                BotsState::Loading => rsx! {
                                                    p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                        { t(language, "desks.bots_loading") }
                                                    }
                                                },
                                                BotsState::Error(message) => rsx! {
                                                    div { class: "agon-form-error", style: "font-size: 0.78rem;", "{message}" }
                                                },
                                                BotsState::Loaded(bots) => {
                                                    let id_for_inputs = id_for_toggle.clone();
                                                    let assign_clone = assign.clone();
                                                    let unassign_clone = unassign.clone();
                                                    let mut bot_inputs_signal = bot_inputs;
                                                    rsx! {
                                                        div { style: "display: flex; flex-direction: column; gap: 0.35rem; padding-top: 0.3rem;",
                                                            if bots.is_empty() {
                                                                span { style: "font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                                    { t(language, "desks.bots_empty") }
                                                                }
                                                            } else {
                                                                for b in bots.into_iter() {
                                                                    {
                                                                        let bkey = b.bot_id.clone();
                                                                        let bid_for_unassign = b.bot_id.clone();
                                                                        let desk_for_unassign = b.desk_id.clone();
                                                                        let assigned_at = short_datetime(&b.assigned_at);
                                                                        let unassign_inner = unassign_clone.clone();
                                                                        rsx! {
                                                                            div { key: "{bkey}",
                                                                                style: "display: flex; justify-content: space-between; gap: 0.6rem; align-items: center; font-size: 0.82rem;",
                                                                                code { style: "font-family: monospace; word-break: break-all;", "{b.bot_id}" }
                                                                                span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55)); white-space: nowrap;",
                                                                                    "{assigned_at}"
                                                                                }
                                                                                button {
                                                                                    class: "btn btn-outline-custom",
                                                                                    style: "padding: 0.15rem 0.5rem; font-size: 0.74rem;",
                                                                                    onclick: move |_| unassign_inner.clone()(desk_for_unassign.clone(), bid_for_unassign.clone()),
                                                                                    { t(language, "desks.unassign") }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }

                                                            // Assign form
                                                            form {
                                                                style: "display: flex; gap: 0.4rem; align-items: center; padding-top: 0.3rem;",
                                                                onsubmit: {
                                                                    let assign_in = assign_clone.clone();
                                                                    let id_for_submit = id_for_inputs.clone();
                                                                    let mut bot_inputs_sig = bot_inputs_signal;
                                                                    move |evt: FormEvent| {
                                                                        evt.prevent_default();
                                                                        let raw = bot_inputs_sig
                                                                            .read()
                                                                            .get(&id_for_submit)
                                                                            .map(|s| s.value.clone())
                                                                            .unwrap_or_default();
                                                                        let bot_id = raw.trim().to_string();
                                                                        // Validate sync; mutation here is fine
                                                                        // (this closure is FnMut, not held in Rc).
                                                                        if bot_id.is_empty() {
                                                                            let mut map = bot_inputs_sig.read().clone();
                                                                            let entry = map
                                                                                .entry(id_for_submit.clone())
                                                                                .or_default();
                                                                            entry.error = Some(
                                                                                t(language, "errors.org_desks.bot_uuid_required").to_string(),
                                                                            );
                                                                            bot_inputs_sig.set(map);
                                                                            return;
                                                                        }
                                                                        if !looks_like_uuid(&bot_id) {
                                                                            let mut map = bot_inputs_sig.read().clone();
                                                                            let entry = map
                                                                                .entry(id_for_submit.clone())
                                                                                .or_default();
                                                                            entry.error = Some(t(language, "errors.org_desks.bot_uuid_invalid").to_string());
                                                                            bot_inputs_sig.set(map);
                                                                            return;
                                                                        }
                                                                        assign_in(id_for_submit.clone(), bot_id);
                                                                    }
                                                                },
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem; flex: 1;",
                                                                    placeholder: "bot UUID e.g. 11111111-2222-3333-4444-555555555555",
                                                                    value: "{bot_input.value}",
                                                                    oninput: {
                                                                        let id_oninput = id_for_inputs.clone();
                                                                        move |evt: FormEvent| {
                                                                            let value = evt.value();
                                                                            let mut map = bot_inputs_signal.read().clone();
                                                                            let entry = map.entry(id_oninput.clone()).or_default();
                                                                            entry.value = value;
                                                                            entry.error = None;
                                                                            bot_inputs_signal.set(map);
                                                                        }
                                                                    },
                                                                }
                                                                button {
                                                                    class: "btn btn-outline-custom",
                                                                    r#type: "submit",
                                                                    style: "padding: 0.25rem 0.7rem; font-size: 0.78rem;",
                                                                    { t(language, "desks.assign") }
                                                                }
                                                            }
                                                            if let Some(err) = bot_input.error.clone() {
                                                                div { class: "agon-form-error", style: "font-size: 0.78rem;", "{err}" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        // Inline risk-limit editor
                                        if let Some(rstate) = risk_for_desk {
                                            match rstate {
                                                RiskState::Loading => rsx! {
                                                    p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                        { t(language, "desks.risk_loading") }
                                                    }
                                                },
                                                RiskState::Error(message) => rsx! {
                                                    div { class: "agon-form-error", style: "font-size: 0.78rem;", "{message}" }
                                                },
                                                RiskState::Loaded { fields, message, error } => {
                                                    let f = fields.clone();
                                                    let id_for_risk = id_for_input_lookup.clone();
                                                    let save = risk_save.clone();
                                                    // Each input gets its own clone of the desk id so the
                                                    // oninput closure (FnMut) can mutate risk_state via
                                                    // apply_risk_update. risk_state is Signal: Copy, so the
                                                    // move-capture is cheap.
                                                    let id_a = id_for_risk.clone();
                                                    let id_b = id_for_risk.clone();
                                                    let id_c = id_for_risk.clone();
                                                    let id_d = id_for_risk.clone();
                                                    let id_e = id_for_risk.clone();
                                                    let id_f = id_for_risk.clone();
                                                    let id_g = id_for_risk.clone();
                                                    let id_h = id_for_risk.clone();
                                                    let id_i = id_for_risk.clone();
                                                    let id_save = id_for_risk.clone();
                                                    rsx! {
                                                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.5rem 0.7rem; padding: 0.5rem 0 0;",
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_position_size") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_position_size}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_a, |fields| {
                                                                            fields.max_position_size = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_daily_loss") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_daily_loss}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_b, |fields| {
                                                                            fields.max_daily_loss = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_notional_per_order") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_notional_per_order}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_c, |fields| {
                                                                            fields.max_notional_per_order = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_daily_notional") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_daily_notional}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_d, |fields| {
                                                                            fields.max_daily_notional = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_open_orders") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_open_orders}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_e, |fields| {
                                                                            fields.max_open_orders = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                            label { style: "display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.78rem;",
                                                                span { { t(language, "desks.risk.max_leverage") } }
                                                                input {
                                                                    r#type: "text",
                                                                    class: "form-control",
                                                                    style: "font-family: monospace; font-size: 0.78rem;",
                                                                    placeholder: "—",
                                                                    value: "{f.max_leverage}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value();
                                                                        apply_risk_update(&mut risk_state, &id_f, |fields| {
                                                                            fields.max_leverage = v;
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                        }
                                                        label {
                                                            style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.78rem; padding-top: 0.5rem;",
                                                            span { { t(language, "desks.risk.allowed_margin_types") } }
                                                            input {
                                                                r#type: "text",
                                                                class: "form-control",
                                                                style: "font-size: 0.78rem;",
                                                                placeholder: "isolated, cross",
                                                                value: "{f.allowed_margin_types}",
                                                                oninput: move |evt: FormEvent| {
                                                                    let v = evt.value();
                                                                    apply_risk_update(&mut risk_state, &id_g, |fields| {
                                                                        fields.allowed_margin_types = v;
                                                                    });
                                                                },
                                                            }
                                                            span { style: "font-size: 0.72rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                                                { t(language, "desks.risk.allowed_margin_types_help") }
                                                            }
                                                        }
                                                        div { style: "display: flex; gap: 1rem; padding-top: 0.4rem; font-size: 0.82rem; flex-wrap: wrap;",
                                                            label { style: "display: flex; gap: 0.4rem; align-items: center;",
                                                                input {
                                                                    r#type: "checkbox",
                                                                    checked: "{f.kill_switch}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value() == "true";
                                                                        apply_risk_update(&mut risk_state, &id_h, |fields| {
                                                                            fields.kill_switch = v;
                                                                        });
                                                                    },
                                                                }
                                                                span { { t(language, "desks.risk.kill_switch") } }
                                                            }
                                                            label { style: "display: flex; gap: 0.4rem; align-items: center;",
                                                                input {
                                                                    r#type: "checkbox",
                                                                    checked: "{f.is_paused}",
                                                                    oninput: move |evt: FormEvent| {
                                                                        let v = evt.value() == "true";
                                                                        apply_risk_update(&mut risk_state, &id_i, |fields| {
                                                                            fields.is_paused = v;
                                                                        });
                                                                    },
                                                                }
                                                                span { { t(language, "desks.risk.is_paused") } }
                                                            }
                                                        }
                                                        div { style: "display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; padding-top: 0.5rem;",
                                                            button {
                                                                class: "btn btn-primary-custom",
                                                                r#type: "button",
                                                                style: "padding: 0.35rem 0.9rem; font-size: 0.82rem;",
                                                                onclick: move |_| save(id_save.clone()),
                                                                { t(language, "desks.risk.save") }
                                                            }
                                                            if let Some(msg) = message.clone() {
                                                                span { style: "font-size: 0.78rem; color: var(--agon-mint, #9ef8c7);", "{msg}" }
                                                            }
                                                        }
                                                        if let Some(err) = error.clone() {
                                                            div { class: "agon-form-error", style: "font-size: 0.78rem;", "{err}" }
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
async fn fetch_desks(org_id: &str, include_inactive: bool) -> Result<Vec<Desk>, String> {
    let path = if include_inactive {
        format!("/api/orgs/{}/desks?include_inactive=true", org_id)
    } else {
        format!("/api/orgs/{}/desks", org_id)
    };
    rest_json("GET", &path, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_desks(_org_id: &str, _include_inactive: bool) -> Result<Vec<Desk>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots(org_id: &str, desk_id: &str) -> Result<Vec<BotAssignment>, String> {
    let env: BotsEnvelope = rest_json(
        "GET",
        &format!("/api/orgs/{}/desks/{}/bots", org_id, desk_id),
        None,
    )
    .await?;
    Ok(env.bots)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bots(_org_id: &str, _desk_id: &str) -> Result<Vec<BotAssignment>, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn create_desk(org_id: &str, name: String, description: String) -> Result<(), String> {
    let body = if description.is_empty() {
        json!({ "name": name })
    } else {
        json!({ "name": name, "description": description })
    };
    let _ = rest_text(
        "POST",
        &format!("/api/orgs/{}/desks", org_id),
        Some(body.to_string()),
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_desk(_org_id: &str, _name: String, _description: String) -> Result<(), String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn patch_desk(org_id: &str, desk_id: &str, is_active: bool) -> Result<(), String> {
    let body = json!({ "is_active": is_active });
    let _ = rest_text(
        "PATCH",
        &format!("/api/orgs/{}/desks/{}", org_id, desk_id),
        Some(body.to_string()),
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn patch_desk(_org_id: &str, _desk_id: &str, _is_active: bool) -> Result<(), String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn delete_desk(org_id: &str, desk_id: &str) -> Result<(), String> {
    let _ = rest_text(
        "DELETE",
        &format!("/api/orgs/{}/desks/{}", org_id, desk_id),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn delete_desk(_org_id: &str, _desk_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn assign_bot(org_id: &str, desk_id: &str, bot_id: &str) -> Result<(), String> {
    let body = json!({ "bot_id": bot_id });
    let _ = rest_text(
        "POST",
        &format!("/api/orgs/{}/desks/{}/bots", org_id, desk_id),
        Some(body.to_string()),
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn assign_bot(_org_id: &str, _desk_id: &str, _bot_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn unassign_bot(org_id: &str, desk_id: &str, bot_id: &str) -> Result<(), String> {
    let _ = rest_text(
        "DELETE",
        &format!("/api/orgs/{}/desks/{}/bots/{}", org_id, desk_id, bot_id),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn unassign_bot(_org_id: &str, _desk_id: &str, _bot_id: &str) -> Result<(), String> {
    Err("only available in web build".into())
}

/// Same UUID-shape check the SSO login button uses. Lightweight to
/// keep the WASM bundle free of the `uuid` crate.
fn looks_like_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, b) in bytes.iter().enumerate() {
        let expect_dash = matches!(i, 8 | 13 | 18 | 23);
        if expect_dash {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn short_datetime(iso: &str) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &iso[..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk_limits(org_id: &str, desk_id: &str) -> Result<RiskLimitsResp, String> {
    let url = format!(
        "/api/risk/limits?org_id={}&scope_type=desk&scope_id={}",
        org_id, desk_id
    );
    rest_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_risk_limits(_org_id: &str, _desk_id: &str) -> Result<RiskLimitsResp, String> {
    Err("only available in web build".into())
}

#[cfg(target_arch = "wasm32")]
async fn save_risk_limits(body: serde_json::Value) -> Result<(), String> {
    let _ = rest_text("POST", "/api/risk/limits", Some(body.to_string())).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_risk_limits(_body: serde_json::Value) -> Result<(), String> {
    Err("only available in web build".into())
}

/// Convert the per-desk risk form state into the JSON body the
/// `POST /api/risk/limits` endpoint expects. Empty inputs become
/// JSON null (clear the cap); non-empty inputs parse to numbers /
/// arrays. Validation errors short-circuit before we hit the wire.
pub(crate) fn build_risk_body(
    org_id: &str,
    desk_id: &str,
    f: &RiskFormFields,
) -> Result<serde_json::Value, String> {
    let mut map = serde_json::Map::new();
    map.insert(
        "org_id".into(),
        serde_json::Value::String(org_id.to_string()),
    );
    map.insert("scope_type".into(), serde_json::Value::String("desk".into()));
    map.insert(
        "scope_id".into(),
        serde_json::Value::String(desk_id.to_string()),
    );

    // Helper: parse a non-empty decimal-ish string into a JSON
    // Number (server-side `Option<Decimal>` deserializes either
    // strings or numbers, but numbers match the existing API shape
    // and our tests assert that).
    fn parse_decimal(field: &str, raw: &str) -> Result<serde_json::Value, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(serde_json::Value::Null);
        }
        let parsed: f64 = trimmed
            .replace(',', ".")
            .parse()
            .map_err(|_| format!("{field} must be a number"))?;
        if !parsed.is_finite() || parsed < 0.0 {
            return Err(format!("{field} must be non-negative"));
        }
        serde_json::Number::from_f64(parsed)
            .map(serde_json::Value::Number)
            .ok_or_else(|| format!("{field} is out of range"))
    }

    fn parse_i32(field: &str, raw: &str) -> Result<serde_json::Value, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(serde_json::Value::Null);
        }
        let parsed: i32 = trimmed
            .parse()
            .map_err(|_| format!("{field} must be an integer"))?;
        if parsed < 0 {
            return Err(format!("{field} must be non-negative"));
        }
        Ok(serde_json::Value::Number(parsed.into()))
    }

    map.insert(
        "max_position_size".into(),
        parse_decimal("max_position_size", &f.max_position_size)?,
    );
    map.insert(
        "max_daily_loss".into(),
        parse_decimal("max_daily_loss", &f.max_daily_loss)?,
    );
    map.insert(
        "max_notional_per_order".into(),
        parse_decimal("max_notional_per_order", &f.max_notional_per_order)?,
    );
    map.insert(
        "max_daily_notional".into(),
        parse_decimal("max_daily_notional", &f.max_daily_notional)?,
    );
    map.insert(
        "max_open_orders".into(),
        parse_i32("max_open_orders", &f.max_open_orders)?,
    );
    map.insert(
        "max_leverage".into(),
        parse_i32("max_leverage", &f.max_leverage)?,
    );

    let margins: Vec<String> = f
        .allowed_margin_types
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if margins.is_empty() {
        map.insert("allowed_margin_types".into(), serde_json::Value::Null);
    } else {
        map.insert(
            "allowed_margin_types".into(),
            serde_json::Value::Array(
                margins.into_iter().map(serde_json::Value::String).collect(),
            ),
        );
    }
    map.insert("kill_switch".into(), serde_json::Value::Bool(f.kill_switch));
    map.insert("is_paused".into(), serde_json::Value::Bool(f.is_paused));

    Ok(serde_json::Value::Object(map))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_like_uuid_accepts_valid() {
        assert!(looks_like_uuid("11111111-2222-3333-4444-555555555555"));
        assert!(looks_like_uuid("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"));
    }

    #[test]
    fn looks_like_uuid_rejects_invalid() {
        assert!(!looks_like_uuid(""));
        assert!(!looks_like_uuid("nope"));
        assert!(!looks_like_uuid("11111111222233334444555555555555")); // no dashes
        assert!(!looks_like_uuid("zz111111-2222-3333-4444-555555555555")); // non-hex
    }

    #[test]
    fn short_datetime_slices_iso_or_passes_through() {
        assert_eq!(short_datetime("2026-05-15T12:34:56Z"), "2026-05-15 12:34");
        assert_eq!(short_datetime("garbage"), "garbage");
        assert_eq!(short_datetime(""), "");
    }

    fn empty_form() -> RiskFormFields {
        RiskFormFields::default()
    }

    #[test]
    fn build_risk_body_sends_scope_metadata_and_clears_unset_fields() {
        let body = build_risk_body("org-abc", "desk-xyz", &empty_form()).unwrap();
        assert_eq!(body["org_id"], "org-abc");
        assert_eq!(body["scope_type"], "desk");
        assert_eq!(body["scope_id"], "desk-xyz");
        // Empty inputs become explicit nulls.
        assert_eq!(body["max_position_size"], serde_json::Value::Null);
        assert_eq!(body["max_daily_loss"], serde_json::Value::Null);
        assert_eq!(body["max_open_orders"], serde_json::Value::Null);
        assert_eq!(body["max_leverage"], serde_json::Value::Null);
        assert_eq!(body["allowed_margin_types"], serde_json::Value::Null);
        // Booleans default to false.
        assert_eq!(body["kill_switch"], false);
        assert_eq!(body["is_paused"], false);
    }

    #[test]
    fn build_risk_body_parses_decimals_and_int_fields() {
        let mut f = empty_form();
        f.max_position_size = "12.5".into();
        f.max_daily_loss = "1000".into();
        f.max_notional_per_order = "50000".into();
        f.max_daily_notional = "1500000".into();
        f.max_open_orders = "20".into();
        f.max_leverage = "5".into();
        f.kill_switch = true;
        f.is_paused = false;
        let body = build_risk_body("org", "desk", &f).unwrap();
        assert_eq!(body["max_position_size"], 12.5);
        assert_eq!(body["max_daily_loss"], 1000.0);
        assert_eq!(body["max_notional_per_order"], 50000.0);
        assert_eq!(body["max_daily_notional"], 1500000.0);
        assert_eq!(body["max_open_orders"], 20);
        assert_eq!(body["max_leverage"], 5);
        assert_eq!(body["kill_switch"], true);
    }

    #[test]
    fn build_risk_body_handles_locale_comma_decimal() {
        let mut f = empty_form();
        f.max_position_size = "12,5".into();
        let body = build_risk_body("org", "desk", &f).unwrap();
        assert_eq!(body["max_position_size"], 12.5);
    }

    #[test]
    fn build_risk_body_rejects_negative_values() {
        let mut f = empty_form();
        f.max_leverage = "-5".into();
        let err = build_risk_body("org", "desk", &f).unwrap_err();
        assert!(err.contains("non-negative"));

        let mut f = empty_form();
        f.max_daily_loss = "-1".into();
        let err = build_risk_body("org", "desk", &f).unwrap_err();
        assert!(err.contains("non-negative"));
    }

    #[test]
    fn build_risk_body_rejects_non_numeric() {
        let mut f = empty_form();
        f.max_position_size = "abc".into();
        let err = build_risk_body("org", "desk", &f).unwrap_err();
        assert!(err.contains("number"));

        let mut f = empty_form();
        f.max_open_orders = "10.5".into(); // not an integer
        let err = build_risk_body("org", "desk", &f).unwrap_err();
        assert!(err.contains("integer"));
    }

    #[test]
    fn build_risk_body_parses_allowed_margin_list() {
        let mut f = empty_form();
        f.allowed_margin_types = "isolated, cross  isolated".into();
        let body = build_risk_body("org", "desk", &f).unwrap();
        // Split on commas + whitespace, trim, dedupe handled server-side.
        let arr = body["allowed_margin_types"].as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0], "isolated");
        assert_eq!(arr[1], "cross");
        assert_eq!(arr[2], "isolated");
    }

    #[test]
    fn build_risk_body_empty_margin_list_serializes_as_null() {
        let mut f = empty_form();
        f.allowed_margin_types = "   ,  ,  ".into();
        let body = build_risk_body("org", "desk", &f).unwrap();
        assert_eq!(body["allowed_margin_types"], serde_json::Value::Null);
    }
}
