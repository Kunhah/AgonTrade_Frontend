#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::i18n::t;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct OrgRow {
    org_id: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct OrgMemberRow {
    org_id: String,
    user_id: String,
    role: String,
    status: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CreateOrgPayload {
    name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct AddMemberPayload {
    user_id: Option<String>,
    email: Option<String>,
    role: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct UpdateMemberPayload {
    role: String,
}

#[component]
pub fn OrgPanel(tier: i32, lang: Language) -> Element {
    let language = lang;
    if tier < 5 {
        return rsx! { div {} };
    }

    let orgs = use_signal(|| Vec::<OrgRow>::new());
    let members = use_signal(|| Vec::<OrgMemberRow>::new());
    let status = use_signal(|| Option::<String>::None);
    let mut create_org_name = use_signal(String::new);
    let mut selected_org_id = use_signal(String::new);
    let mut member_user_id = use_signal(String::new);
    let mut member_email = use_signal(String::new);
    let mut member_role = use_signal(|| "viewer".to_string());
    let mut selected_member_id = use_signal(String::new);
    let mut update_member_role = use_signal(|| "viewer".to_string());

    {
        use_effect(move || {
            #[cfg(target_arch = "wasm32")]
            {
                let mut orgs = orgs.clone();
                let mut selected_org_id = selected_org_id.clone();
                let mut status = status.clone();
                spawn_local(async move {
                    match fetch_orgs().await {
                        Ok(list) => {
                            if selected_org_id.read().trim().is_empty() {
                                if let Some(first) = list.first() {
                                    selected_org_id.set(first.org_id.clone());
                                }
                            }
                            orgs.set(list);
                            status.set(None);
                        }
                        Err(_) => {
                            status.set(None);
                        }
                    }
                });
            }
        });
    }

    let mut load_orgs = {
        to_owned![orgs, selected_org_id, status];
        move || {
            #[cfg(target_arch = "wasm32")]
            {
                status.set(Some("Loading orgs...".to_string()));
                spawn_local(async move {
                    match fetch_orgs().await {
                        Ok(list) => {
                            if selected_org_id.read().trim().is_empty() {
                                if let Some(first) = list.first() {
                                    selected_org_id.set(first.org_id.clone());
                                }
                            }
                            orgs.set(list);
                            status.set(Some("Orgs loaded.".to_string()));
                        }
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let create_org_action = {
        to_owned![create_org_name, status, load_orgs];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let name = create_org_name.read().trim().to_string();
                if name.is_empty() {
                    status.set(Some(t(language, "errors.org.org_name_required").to_string()));
                    return;
                }
                status.set(Some("Creating organization...".to_string()));
                spawn_local(async move {
                    match create_org(CreateOrgPayload { name }).await {
                        Ok(_) => {
                            create_org_name.set(String::new());
                            load_orgs();
                        }
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let load_members_action = {
        to_owned![orgs, selected_org_id, selected_member_id, members, status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let org_id = selected_org_id.read().trim().to_string();
                if org_id.is_empty() {
                    status.set(Some(t(language, "errors.org.org_id_required").to_string()));
                    return;
                }
                if !orgs.read().iter().any(|org| org.org_id == org_id) {
                    status.set(Some(t(language, "errors.org.org_not_in_list").to_string()));
                    return;
                }
                status.set(Some("Loading members...".to_string()));
                spawn_local(async move {
                    match fetch_members(&org_id).await {
                        Ok(list) => {
                            if let Some(first) = list.first() {
                                selected_member_id.set(first.user_id.clone());
                            } else {
                                selected_member_id.set(String::new());
                            }
                            members.set(list);
                            status.set(Some("Members loaded.".to_string()));
                        }
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let add_member_action = {
        to_owned![selected_org_id, member_user_id, member_email, member_role, status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let org_id = selected_org_id.read().trim().to_string();
                if org_id.is_empty() {
                    status.set(Some(t(language, "errors.org.org_id_required").to_string()));
                    return;
                }
                let payload = AddMemberPayload {
                    user_id: if member_user_id.read().trim().is_empty() {
                        None
                    } else {
                        Some(member_user_id.read().trim().to_string())
                    },
                    email: if member_email.read().trim().is_empty() {
                        None
                    } else {
                        Some(member_email.read().trim().to_string())
                    },
                    role: member_role.read().trim().to_string(),
                };
                status.set(Some("Adding member...".to_string()));
                spawn_local(async move {
                    match add_member(&org_id, payload).await {
                        Ok(_) => status.set(Some("Member added.".to_string())),
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let update_member_action = {
        to_owned![selected_org_id, members, selected_member_id, update_member_role, status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let org_id = selected_org_id.read().trim().to_string();
                let member_id = selected_member_id.read().trim().to_string();
                if org_id.is_empty() || member_id.is_empty() {
                    status.set(Some(t(language, "errors.org.org_and_member_id_required").to_string()));
                    return;
                }
                if !members.read().iter().any(|member| member.user_id == member_id) {
                    status.set(Some(t(language, "errors.org.member_not_in_list").to_string()));
                    return;
                }
                let payload = UpdateMemberPayload {
                    role: update_member_role.read().trim().to_string(),
                };
                status.set(Some("Updating member...".to_string()));
                spawn_local(async move {
                    match update_member(&org_id, &member_id, payload).await {
                        Ok(_) => status.set(Some("Member updated.".to_string())),
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let remove_member_action = {
        to_owned![selected_org_id, selected_member_id, members, status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let org_id = selected_org_id.read().trim().to_string();
                let member_id = selected_member_id.read().trim().to_string();
                if org_id.is_empty() || member_id.is_empty() {
                    status.set(Some(t(language, "errors.org.org_and_member_id_required").to_string()));
                    return;
                }
                if !members.read().iter().any(|member| member.user_id == member_id) {
                    status.set(Some(t(language, "errors.org.member_not_in_list").to_string()));
                    return;
                }
                status.set(Some("Removing member...".to_string()));
                spawn_local(async move {
                    match remove_member(&org_id, &member_id).await {
                        Ok(_) => {
                            status.set(Some("Member removed.".to_string()));
                            match fetch_members(&org_id).await {
                                Ok(list) => {
                                    if let Some(first) = list.first() {
                                        selected_member_id.set(first.user_id.clone());
                                    } else {
                                        selected_member_id.set(String::new());
                                    }
                                    members.set(list);
                                }
                                Err(err) => status.set(Some(err)),
                            }
                        }
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let org_count = orgs.read().len();
    let member_count = members.read().len();
    let active_member_count = members
        .read()
        .iter()
        .filter(|member| member.status.as_deref().unwrap_or("active") == "active")
        .count();
    let trader_count = members.read().iter().filter(|member| member.role == "trader").count();
    let ops_count = members.read().iter().filter(|member| member.role == "ops").count();
    let access_badge = if tier >= 6 { "Enterprise workspace" } else { "Fund workspace" };
    let org_summary = orgs
        .read()
        .iter()
        .find(|org| org.org_id == *selected_org_id.read())
        .cloned();
    let selected_org_name = org_summary
        .as_ref()
        .map(|org| org.name.clone())
        .unwrap_or_else(|| "No organization selected".to_string());

    rsx! {
        div { class: "card dashboard-section-card", style: "margin-top: 1rem;",
            div { class: "card-header",
                h3 { class: "card-title", "Fund & enterprise workspace" }
                span { style: "color: var(--text-muted); font-size: 0.9rem;", "{access_badge}" }
            }
            p { style: "color: var(--text-muted); margin: 0 0 0.85rem;",
                "Set up a team workspace, control who can trade or operate it, and keep your paid-tier account ready for fund-style collaboration."
            }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted);", "{message}" }
            }
            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.65rem; margin-bottom: 0.9rem;",
                div { class: "indicator",
                    div { class: "indicator-label", "Organizations" }
                    div { class: "indicator-value", "{org_count}" }
                }
                div { class: "indicator",
                    div { class: "indicator-label", "Members loaded" }
                    div { class: "indicator-value", "{member_count}" }
                }
                div { class: "indicator",
                    div { class: "indicator-label", "Active seats" }
                    div { class: "indicator-value", "{active_member_count}" }
                }
            }

            div { style: "display: grid; gap: 0.75rem; margin-bottom: 0.9rem;" }
            div { class: "dashboard-panel-copy",
                strong { "What this panel is for" }
                span { "Use one shared organization for investor reporting, team access, credential separation, and org-level risk controls. Fund users get the same workspace foundation as enterprise accounts." }
            }

            div { class: "form-grid", style: "margin-top: 0.75rem;",
                input {
                    r#type: "text",
                    placeholder: "New organization name",
                    value: "{create_org_name.read()}",
                    oninput: move |evt| create_org_name.set(evt.value()),
                }
            }
            div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem; flex-wrap: wrap;",
                button { r#type: "button", class: "btn btn-primary-custom", onclick: create_org_action, "Create organization" }
                button { r#type: "button", class: "btn btn-outline-custom", onclick: move |_| load_orgs(), "Refresh orgs" }
            }

            if orgs.read().is_empty() {
                div { class: "indicator", style: "margin-top: 0.85rem;",
                    div { class: "indicator-label", "No organizations yet" }
                    div { class: "indicator-value", style: "font-size: 0.95rem;",
                        "Create your first workspace to start inviting traders, operators, or read-only stakeholders."
                    }
                }
            } else {
                ul { style: "list-style: none; padding: 0; margin: 0.75rem 0;",
                    for org in orgs.read().iter() {
                        li {
                            style: format!(
                                "padding: 0.75rem; border: 1px solid {}; border-radius: 14px; margin-bottom: 0.55rem; background: {};",
                                if org.org_id == *selected_org_id.read() {
                                    "rgba(0, 178, 252, 0.245)"
                                } else {
                                    "var(--border-color)"
                                },
                                if org.org_id == *selected_org_id.read() {
                                    "rgba(0, 178, 252, 0.056)"
                                } else {
                                    "rgba(255, 255, 255, 0.02)"
                                }
                            ),
                            strong { "{org.name}" }
                            div { style: "color: var(--text-muted); margin-top: 0.25rem; word-break: break-all;", "{org.org_id}" }
                        }
                    }
                }

                div { class: "form-grid", style: "margin-top: 0.75rem;",
                    select {
                        value: "{selected_org_id.read()}",
                        onchange: move |evt| selected_org_id.set(evt.value()),
                        for org in orgs.read().iter() {
                            option { value: "{org.org_id}", "{org.name} • {org.org_id}" }
                        }
                    }
                }
                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.65rem; margin-top: 0.75rem;",
                    div { class: "indicator",
                        div { class: "indicator-label", "Selected org" }
                        div { class: "indicator-value", style: "font-size: 1rem;", "{selected_org_name}" }
                    }
                    div { class: "indicator",
                        div { class: "indicator-label", "Ops users" }
                        div { class: "indicator-value", "{ops_count}" }
                    }
                    div { class: "indicator",
                        div { class: "indicator-label", "Trader users" }
                        div { class: "indicator-value", "{trader_count}" }
                    }
                }
                div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem; flex-wrap: wrap;",
                    button { r#type: "button", class: "btn btn-outline-custom", onclick: load_members_action, "Load members" }
                }

                div { class: "dashboard-panel-copy", style: "margin-top: 0.85rem;",
                    strong { "Team access" }
                    span { "Invite by email or assign an existing user ID. Give `ops` to operators, `trader` to execution seats, and `viewer` to investors or compliance reviewers." }
                }

                div { class: "form-grid", style: "margin-top: 0.75rem;",
                    input {
                        r#type: "text",
                        placeholder: "Member user_id (optional)",
                        value: "{member_user_id.read()}",
                        oninput: move |evt| member_user_id.set(evt.value()),
                    }
                    input {
                        r#type: "text",
                        placeholder: "Member email (optional)",
                        value: "{member_email.read()}",
                        oninput: move |evt| member_email.set(evt.value()),
                    }
                    select {
                        value: "{member_role.read()}",
                        onchange: move |evt| member_role.set(evt.value()),
                        option { value: "ops", "ops" }
                        option { value: "trader", "trader" }
                        option { value: "viewer", "viewer" }
                    }
                }
                button { r#type: "button", class: "btn btn-primary-custom", onclick: add_member_action, "Add member" }

                div { class: "form-grid", style: "margin-top: 0.75rem;",
                    select {
                        value: "{selected_member_id.read()}",
                        onchange: move |evt| selected_member_id.set(evt.value()),
                        option { value: "", "Select member" }
                        for member in members.read().iter() {
                            option { value: "{member.user_id}", "{member.user_id}" }
                        }
                    }
                    select {
                        value: "{update_member_role.read()}",
                        onchange: move |evt| update_member_role.set(evt.value()),
                        option { value: "ops", "ops" }
                        option { value: "trader", "trader" }
                        option { value: "viewer", "viewer" }
                    }
                }
                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.5rem;",
                    button { r#type: "button", class: "btn btn-outline-custom", onclick: update_member_action, "Update role" }
                    button { r#type: "button", class: "btn btn-danger", onclick: remove_member_action, "Remove member" }
                }

                if !members.read().is_empty() {
                    ul { style: "list-style: none; padding: 0; margin: 0.75rem 0 0;",
                        for member in members.read().iter() {
                            li { style: "padding: 0.7rem 0; border-bottom: 1px solid var(--border-color);",
                                div { style: "display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;" ,
                                    span { "{member.user_id}" }
                                    span { style: "color: var(--text-light); text-transform: uppercase; font-size: 0.8rem;", "{member.role}" }
                                }
                                div { style: "color: var(--text-muted); margin-top: 0.2rem;",
                                    "Status: {member.status.clone().unwrap_or_else(|| \"active\".to_string())}"
                                }
                            }
                        }
                    }
                }
            }

            // Per-org workspace panels. Rendered inside the same Fund/
            // Enterprise gate as the rest of OrgPanel so retail tiers
            // never see them. Hidden until an org is selected.
            //
            // Tier split (mirrors the backend gates): Fund (tier 5) is the
            // TEAM tier — members/RBAC, API keys, webhooks, desks, caps, SLA.
            // Enterprise (tier 6) adds the contract features: white-label
            // branding, SAML SSO, and the audit-retention policy. The backend
            // enforces the same split via org effective tier, so this is
            // presentation only.
            if !selected_org_id.read().trim().is_empty() {
                div { style: "margin-top: 1rem;",
                    crate::components::org_api_keys_panel::OrgApiKeysPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                div { style: "margin-top: 1rem;",
                    crate::components::org_webhooks_panel::OrgWebhooksPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                div { style: "margin-top: 1rem;",
                    crate::components::org_desks_panel::OrgDesksPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                div { style: "margin-top: 1rem;",
                    crate::components::org_caps_panel::OrgCapsPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                div { style: "margin-top: 1rem;",
                    crate::components::org_sla_panel::OrgSlaPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                // Team research workspace — part of the Fund team tier.
                div { style: "margin-top: 1rem;",
                    crate::components::org_research_panel::OrgResearchPanel {
                        lang: language,
                        org_id: selected_org_id.read().clone(),
                    }
                }
                if tier >= 6 {
                    div { style: "margin-top: 1rem;",
                        crate::components::org_governance_panel::OrgGovernancePanel {
                            lang: language,
                            org_id: selected_org_id.read().clone(),
                        }
                    }
                    div { style: "margin-top: 1rem;",
                        crate::components::org_branding_panel::OrgBrandingPanel {
                            lang: language,
                            org_id: selected_org_id.read().clone(),
                        }
                    }
                    div { style: "margin-top: 1rem;",
                        crate::components::org_saml_panel::OrgSamlPanel {
                            lang: language,
                            org_id: selected_org_id.read().clone(),
                        }
                    }
                    div { style: "margin-top: 1rem;",
                        crate::components::org_retention_panel::OrgRetentionPanel {
                            lang: language,
                            org_id: selected_org_id.read().clone(),
                        }
                    }
                    div { style: "margin-top: 1rem;",
                        crate::components::org_audit_panel::OrgAuditPanel {
                            lang: language,
                            org_id: selected_org_id.read().clone(),
                        }
                    }
                } else {
                    div { class: "dashboard-panel-copy", style: "margin-top: 1rem;",
                        strong { "Enterprise features" }
                        span {
                            "White-label branding, SAML SSO, governance policy (four-eyes go-live, exchange & leverage rules), org-wide audit exports, custom retention policy, and dedicated execution infrastructure are part of the Enterprise plan. Contact sales to upgrade this workspace."
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_org(payload: CreateOrgPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let _ = grpc_text("POST", "/api/orgs", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_org(_payload: CreateOrgPayload) -> Result<(), String> {
    Err("Org creation only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_orgs() -> Result<Vec<OrgRow>, String> {
    grpc_json("GET", "/api/orgs", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_orgs() -> Result<Vec<OrgRow>, String> {
    Err("Org fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_members(org_id: &str) -> Result<Vec<OrgMemberRow>, String> {
    let url = format!("/api/orgs/{org_id}/members");
    grpc_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_members(_org_id: &str) -> Result<Vec<OrgMemberRow>, String> {
    Err("Member fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn add_member(org_id: &str, payload: AddMemberPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let url = format!("/api/orgs/{org_id}/members");
    let _ = grpc_text("POST", &url, Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn add_member(_org_id: &str, _payload: AddMemberPayload) -> Result<(), String> {
    Err("Member add only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_member(org_id: &str, member_id: &str, payload: UpdateMemberPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    let url = format!("/api/orgs/{org_id}/members/{member_id}");
    let _ = grpc_text("PUT", &url, Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_member(_org_id: &str, _member_id: &str, _payload: UpdateMemberPayload) -> Result<(), String> {
    Err("Member update only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn remove_member(org_id: &str, member_id: &str) -> Result<(), String> {
    let url = format!("/api/orgs/{org_id}/members/{member_id}");
    let _ = grpc_text("DELETE", &url, None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn remove_member(_org_id: &str, _member_id: &str) -> Result<(), String> {
    Err("Member removal only supported in web build.".into())
}
