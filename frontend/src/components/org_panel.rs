use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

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
pub fn OrgPanel(token: String) -> Element {
    let orgs = use_signal(|| Vec::<OrgRow>::new());
    let members = use_signal(|| Vec::<OrgMemberRow>::new());
    let status = use_signal(|| Option::<String>::None);
    let mut selected_org_id = use_signal(String::new);
    let mut member_user_id = use_signal(String::new);
    let mut member_email = use_signal(String::new);
    let mut member_role = use_signal(|| "viewer".to_string());
    let mut update_member_id = use_signal(String::new);
    let mut update_member_role = use_signal(|| "viewer".to_string());

    let token_empty = token.is_empty();

    {
        let token = token.clone();
        use_effect(move || {
            if token.is_empty() {
                return;
            }
            #[cfg(target_arch = "wasm32")]
            {
                let orgs = orgs.clone();
                let status = status.clone();
                spawn_local(async move {
                    match fetch_orgs(&token).await {
                        Ok(list) => {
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
        to_owned![orgs, status];
        let token = token.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if token.is_empty() {
                    status.set(Some("Login required.".to_string()));
                    return;
                }
                status.set(Some("Loading orgs...".to_string()));
                spawn_local(async move {
                    match fetch_orgs(&token).await {
                        Ok(list) => {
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
        to_owned![selected_org_id, members, status];
        let token = token.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if token.is_empty() {
                    status.set(Some("Login required.".to_string()));
                    return;
                }
                let org_id = selected_org_id.read().trim().to_string();
                if org_id.is_empty() {
                    status.set(Some("Org ID is required.".to_string()));
                    return;
                }
                status.set(Some("Loading members...".to_string()));
                spawn_local(async move {
                    match fetch_members(&token, &org_id).await {
                        Ok(list) => {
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
        let token = token.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if token.is_empty() {
                    status.set(Some("Login required.".to_string()));
                    return;
                }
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
                    match add_member(&token, &org_id, payload).await {
                        Ok(_) => status.set(Some("Member added.".to_string())),
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let update_member_action = {
        to_owned![selected_org_id, update_member_id, update_member_role, status];
        let token = token.clone();
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                if token.is_empty() {
                    status.set(Some("Login required.".to_string()));
                    return;
                }
                let org_id = selected_org_id.read().trim().to_string();
                let member_id = update_member_id.read().trim().to_string();
                if org_id.is_empty() || member_id.is_empty() {
                    status.set(Some("Org ID and member ID are required.".to_string()));
                    return;
                }
                let payload = UpdateMemberPayload {
                    role: update_member_role.read().trim().to_string(),
                };
                status.set(Some("Updating member...".to_string()));
                spawn_local(async move {
                    match update_member(&token, &org_id, &member_id, payload).await {
                        Ok(_) => status.set(Some("Member updated.".to_string())),
                        Err(err) => status.set(Some(err)),
                    }
                });
            }
        }
    };

    let has_org_access = !orgs.read().is_empty();

    if token_empty || !has_org_access {
        return rsx! { div {} };
    }

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.75rem;", "Organization" }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted);", "{message}" }
            }
            div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem;",
                button { class: "btn btn-outline-custom", disabled: token_empty, onclick: load_orgs, "Refresh orgs" }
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
                input {
                    r#type: "text",
                    placeholder: "Org ID",
                    value: "{selected_org_id.read()}",
                    oninput: move |evt| selected_org_id.set(evt.value()),
                }
            }
            div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem;",
                button { class: "btn btn-outline-custom", disabled: token_empty, onclick: load_members_action, "Load members" }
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
                    option { value: "admin", "admin" }
                    option { value: "trader", "trader" }
                    option { value: "viewer", "viewer" }
                }
            }
            button { class: "btn btn-primary-custom", disabled: token_empty, onclick: add_member_action, "Add member" }

            div { class: "form-grid", style: "margin-top: 0.75rem;",
                input {
                    r#type: "text",
                    placeholder: "Update member user_id",
                    value: "{update_member_id.read()}",
                    oninput: move |evt| update_member_id.set(evt.value()),
                }
                select {
                    value: "{update_member_role.read()}",
                    onchange: move |evt| update_member_role.set(evt.value()),
                    option { value: "admin", "admin" }
                    option { value: "trader", "trader" }
                    option { value: "viewer", "viewer" }
                }
            }
            button { class: "btn btn-outline-custom", disabled: token_empty, onclick: update_member_action, "Update role" }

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
async fn fetch_orgs(token: &str) -> Result<Vec<OrgRow>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/orgs", &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<OrgRow> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_orgs(_token: &str) -> Result<Vec<OrgRow>, String> {
    Err("Org fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_members(token: &str, org_id: &str) -> Result<Vec<OrgMemberRow>, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);
    let url = format!("/api/orgs/{org_id}/members");

    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Vec<OrgMemberRow> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(value)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_members(_token: &str, _org_id: &str) -> Result<Vec<OrgMemberRow>, String> {
    Err("Member fetch only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn add_member(token: &str, org_id: &str, payload: AddMemberPayload) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let url = format!("/api/orgs/{org_id}/members");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn add_member(_token: &str, _org_id: &str, _payload: AddMemberPayload) -> Result<(), String> {
    Err("Member add only supported in web build.".into())
}

#[cfg(target_arch = "wasm32")]
async fn update_member(token: &str, org_id: &str, member_id: &str, payload: UpdateMemberPayload) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let mut opts = RequestInit::new();
    opts.set_method("PUT");
    opts.set_mode(RequestMode::Cors);
    let body = serde_json::to_string(&payload).map_err(|e| format!("{e:?}"))?;
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));

    let url = format!("/api/orgs/{org_id}/members/{member_id}");
    let request = Request::new_with_str_and_init(&url, &opts)
        .map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").ok();
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn update_member(_token: &str, _org_id: &str, _member_id: &str, _payload: UpdateMemberPayload) -> Result<(), String> {
    Err("Member update only supported in web build.".into())
}
