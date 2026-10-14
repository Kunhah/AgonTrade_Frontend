// Org governance panel — "compliance as code" (Enterprise).
//
// Two halves:
//   1. The org policy editor (PUT /api/orgs/{org}/policy): four-eyes
//      go-live requirement, minimum paper-trading duration, allowed live
//      exchanges, live leverage cap. The backend enforces these server-side
//      at strategy Paper→Live transitions and live-bot creation.
//   2. Four-eyes sign-offs (POST /api/orgs/{org}/strategy-approvals): an
//      org admin approves a teammate's paper strategy for go-live. The
//      approval is bound to the strategy's exact config hash and consumed
//      by the go-live that uses it.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
struct OrgPolicyDto {
    #[serde(default)]
    require_live_approval: bool,
    #[serde(default)]
    min_paper_days: Option<i32>,
    #[serde(default)]
    allowed_live_exchanges: Option<Vec<String>>,
    #[serde(default)]
    max_live_leverage: Option<i32>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct ApprovalDto {
    approval_id: String,
    strategy_id: String,
    strategy_owner_id: String,
    config_hash: String,
    approved_by: String,
    #[serde(default)]
    note: Option<String>,
    created_at: String,
    #[serde(default)]
    consumed_at: Option<String>,
}

#[component]
pub fn OrgGovernancePanel(lang: Language, org_id: String) -> Element {
    let _ = lang;
    let status = use_signal(|| Option::<String>::None);
    let mut require_approval = use_signal(|| false);
    let mut min_paper_days = use_signal(String::new);
    let mut allowed_exchanges = use_signal(String::new);
    let mut max_leverage = use_signal(String::new);
    let approvals = use_signal(Vec::<ApprovalDto>::new);
    let mut approve_strategy_id = use_signal(String::new);
    let mut approve_owner_id = use_signal(String::new);
    let mut approve_note = use_signal(String::new);

    let load = {
        let org_id = org_id.clone();
        move || {
            let org_id = org_id.clone();
            let mut require_approval = require_approval;
            let mut min_paper_days = min_paper_days;
            let mut allowed_exchanges = allowed_exchanges;
            let mut max_leverage = max_leverage;
            let mut approvals = approvals;
            let mut status = status;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    match rest_json::<OrgPolicyDto>(
                        "GET",
                        &format!("/api/orgs/{}/policy", org_id),
                        None,
                    )
                    .await
                    {
                        Ok(policy) => {
                            require_approval.set(policy.require_live_approval);
                            min_paper_days.set(
                                policy.min_paper_days.map(|d| d.to_string()).unwrap_or_default(),
                            );
                            allowed_exchanges.set(
                                policy
                                    .allowed_live_exchanges
                                    .map(|list| list.join(", "))
                                    .unwrap_or_default(),
                            );
                            max_leverage.set(
                                policy.max_live_leverage.map(|l| l.to_string()).unwrap_or_default(),
                            );
                        }
                        // 404 = no policy row yet; keep defaults.
                        Err(_) => {}
                    }
                    match rest_json::<Vec<ApprovalDto>>(
                        "GET",
                        &format!("/api/orgs/{}/strategy-approvals", org_id),
                        None,
                    )
                    .await
                    {
                        Ok(list) => approvals.set(list),
                        Err(e) => status.set(Some(format!("Failed to load approvals: {e}"))),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    org_id,
                    &mut require_approval,
                    &mut min_paper_days,
                    &mut allowed_exchanges,
                    &mut max_leverage,
                    &mut approvals,
                    &mut status,
                );
            }
        }
    };

    {
        let load = load.clone();
        use_effect(move || load());
    }

    let save_policy = {
        let org_id = org_id.clone();
        let load = load.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut status = status;
            let exchange_list: Vec<String> = allowed_exchanges
                .read()
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            let exchanges_value = if exchange_list.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::json!(exchange_list)
            };
            let min_days = min_paper_days.read().trim().parse::<i32>().ok();
            let max_lev = max_leverage.read().trim().parse::<i32>().ok();
            let payload = serde_json::json!({
                "require_live_approval": *require_approval.read(),
                "min_paper_days": min_days,
                "allowed_live_exchanges": exchanges_value,
                "max_live_leverage": max_lev,
            });
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                let load = load.clone();
                spawn_local(async move {
                    status.set(Some("Saving policy...".to_string()));
                    match rest_text(
                        "PUT",
                        &format!("/api/orgs/{}/policy", org_id),
                        Some(payload.to_string()),
                    )
                    .await
                    {
                        Ok(_) => {
                            status.set(Some("Policy saved. It is enforced server-side immediately.".to_string()));
                            load();
                        }
                        Err(e) => status.set(Some(format!("Failed to save policy: {e}"))),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, payload, &mut status, &load);
        }
    };

    let approve = {
        let org_id = org_id.clone();
        let load = load.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut status = status;
            let note = approve_note.read().trim().to_string();
            let note_value = if note.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::json!(note)
            };
            let payload = serde_json::json!({
                "strategy_id": approve_strategy_id.read().trim(),
                "owner_user_id": approve_owner_id.read().trim(),
                "note": note_value,
            });
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                let load = load.clone();
                spawn_local(async move {
                    status.set(Some("Recording sign-off...".to_string()));
                    match rest_text(
                        "POST",
                        &format!("/api/orgs/{}/strategy-approvals", org_id),
                        Some(payload.to_string()),
                    )
                    .await
                    {
                        Ok(_) => {
                            status.set(Some(
                                "Sign-off recorded for the strategy's current configuration. It is consumed by the go-live that uses it and voided if the config changes.".to_string(),
                            ));
                            load();
                        }
                        Err(e) => status.set(Some(format!("Failed to record sign-off: {e}"))),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, payload, &mut status, &load);
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 0.85rem;",
            h3 { style: "margin: 0;", "Governance policy" }
            p { style: "color: var(--text-muted); margin: 0;",
                "Deployment rules enforced server-side for every member of this workspace: a strategy cannot go live in violation of these, no matter which UI or API call attempts it."
            }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted); margin: 0;", "{message}" }
            }
            label { style: "display: flex; align-items: center; gap: 0.5rem;",
                input {
                    r#type: "checkbox",
                    checked: *require_approval.read(),
                    onchange: move |e| require_approval.set(e.checked()),
                }
                span { "Require a second admin's sign-off before any strategy goes live (four-eyes)" }
            }
            div { class: "form-grid",
                input {
                    r#type: "number",
                    placeholder: "Minimum paper-trading days before go-live (empty = none)",
                    value: "{min_paper_days}",
                    oninput: move |e| min_paper_days.set(e.value()),
                }
                input {
                    r#type: "text",
                    placeholder: "Allowed live exchanges, comma-separated (empty = all)",
                    value: "{allowed_exchanges}",
                    oninput: move |e| allowed_exchanges.set(e.value()),
                }
                input {
                    r#type: "number",
                    placeholder: "Max live leverage (empty = no cap)",
                    value: "{max_leverage}",
                    oninput: move |e| max_leverage.set(e.value()),
                }
            }
            button { class: "btn btn-primary-custom", onclick: save_policy, "Save policy" }

            h4 { style: "margin: 0.5rem 0 0;", "Go-live sign-offs" }
            p { style: "color: var(--text-muted); margin: 0;",
                "Approve a teammate's paper strategy for go-live. The sign-off binds to the strategy's exact current configuration and is consumed by one go-live."
            }
            div { class: "form-grid",
                input {
                    r#type: "text",
                    placeholder: "Strategy ID",
                    value: "{approve_strategy_id}",
                    oninput: move |e| approve_strategy_id.set(e.value()),
                }
                input {
                    r#type: "text",
                    placeholder: "Owner user ID",
                    value: "{approve_owner_id}",
                    oninput: move |e| approve_owner_id.set(e.value()),
                }
                input {
                    r#type: "text",
                    placeholder: "Review note (optional)",
                    value: "{approve_note}",
                    oninput: move |e| approve_note.set(e.value()),
                }
            }
            button { class: "btn btn-outline-custom", onclick: approve, "Record sign-off" }

            if !approvals.read().is_empty() {
                ul { style: "list-style: none; padding: 0; margin: 0.5rem 0 0;",
                    for approval in approvals.read().iter().take(20) {
                        li { style: "padding: 0.55rem 0; border-bottom: 1px solid var(--border-color); font-size: 0.88rem;",
                            div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                span { "Strategy {approval.strategy_id}" }
                                span { style: "color: var(--text-muted);",
                                    if approval.consumed_at.is_some() { "CONSUMED" } else { "ACTIVE" }
                                }
                            }
                            div { style: "color: var(--text-muted); margin-top: 0.15rem;",
                                "By {approval.approved_by} · {approval.created_at} · config {approval.config_hash.chars().take(12).collect::<String>()}…"
                            }
                            if let Some(note) = approval.note.clone() {
                                div { style: "color: var(--text-muted); margin-top: 0.15rem;", "“{note}”" }
                            }
                        }
                    }
                }
            }
        }
    }
}
