#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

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
pub fn OrgPanel() -> Element {
    let orgs = use_signal(|| Vec::<OrgRow>::new());
    let members = use_signal(|| Vec::<OrgMemberRow>::new());
    let status = use_signal(|| Option::<String>::None);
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

    let load_orgs = {
        to_owned![orgs, selected_org_id, status];
        move |_| {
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

    let load_members_action = {
        to_owned![orgs, selected_org_id, selected_member_id, members, status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let org_id = selected_org_id.read().trim().to_string();
                if org_id.is_empty() {
                    status.set(Some("Org ID is required.".to_string()));
                    return;
                }
                if !orgs.read().iter().any(|org| org.org_id == org_id) {
                    status.set(Some("Selected org is not available in your org list.".to_string()));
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
                    status.set(Some("Org ID is required.".to_string()));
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
                    status.set(Some("Org ID and member ID are required.".to_string()));
                    return;
                }
                if !members.read().iter().any(|member| member.user_id == member_id) {
                    status.set(Some("Selected member is not available in the current org members list.".to_string()));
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

    let has_org_access = !orgs.read().is_empty();

    if !has_org_access {
        return rsx! { div {} };
    }

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.75rem;", "Organization" }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted);", "{message}" }
            }
            div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem;",
                button { class: "btn btn-outline-custom", onclick: load_orgs, "Refresh orgs" }
            }

            if !orgs.read().is_empty() {
                ul { style: "list-style: none; padding: 0; margin: 0.75rem 0;",
                    for org in orgs.read().iter() {
                        li { style: "padding: 0.5rem 0; border-bottom: 1px solid var(--border-color);",
                            strong { "{org.name}" }
                            span { style: "color: var(--text-muted); margin-left: 0.5rem;", "{org.org_id}" }
                        }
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
            div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem;",
                button { class: "btn btn-outline-custom", onclick: load_members_action, "Load members" }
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
            button { class: "btn btn-primary-custom", onclick: add_member_action, "Add member" }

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
            button { class: "btn btn-outline-custom", onclick: update_member_action, "Update role" }

            if !members.read().is_empty() {
                ul { style: "list-style: none; padding: 0; margin: 0.75rem 0;",
                    for member in members.read().iter() {
                        li { style: "padding: 0.5rem 0; border-bottom: 1px solid var(--border-color);",
                            span { "{member.user_id} — {member.role}" }
                        }
                    }
                }
            }
        }
    }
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
