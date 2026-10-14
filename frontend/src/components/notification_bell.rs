// In-app notification bell for the dashboard top bar.
//
// Shows an unread badge, and on click drops down the most recent inbox entries
// (the canonical `in_app` deliveries the backend records for every notification,
// independent of email/Telegram/Discord). "Mark all read" clears the badge.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct InboxItem {
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub severity: String,
    pub title: String,
    pub message: String,
    #[serde(default)]
    pub action_url: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub read: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct InboxResponse {
    #[serde(default)]
    pub items: Vec<InboxItem>,
    #[serde(default)]
    pub unread_count: i64,
}

#[component]
pub fn NotificationBell(lang: Language) -> Element {
    let mut open = use_signal(|| false);
    let mut inbox = use_signal(|| InboxResponse {
        items: Vec::new(),
        unread_count: 0,
    });

    // Initial load.
    use_effect(move || {
        let mut inbox = inbox;
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            spawn_local(async move {
                if let Some(res) = fetch_inbox().await {
                    inbox.set(res);
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut inbox;
        }
    });

    let toggle = move |_| {
        let next = !*open.read();
        open.set(next);
        if next {
            let mut inbox = inbox;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    if let Some(res) = fetch_inbox().await {
                        inbox.set(res);
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = &mut inbox;
            }
        }
    };

    let mark_all = move |_| {
        let mut inbox = inbox;
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            spawn_local(async move {
                if mark_all_read().await {
                    if let Some(res) = fetch_inbox().await {
                        inbox.set(res);
                    }
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = &mut inbox;
        }
    };

    let snapshot = inbox.read().clone();
    let unread = snapshot.unread_count;
    let is_open = *open.read();

    rsx! {
        div { style: "position: relative; display: inline-block;",
            button {
                r#type: "button",
                class: "dex-topbar-link is-quiet",
                style: "position: relative; display: inline-flex; align-items: center; justify-content: center; padding: 0.4rem 0.55rem; background: none; border: none; cursor: pointer; line-height: 1; color: #cfeee8;",
                title: t(lang, "notif.title").to_string(),
                onclick: toggle,
                // Lucide "bell" (ISC-licensed). currentColor inherits the button color.
                svg {
                    width: "20",
                    height: "20",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    path { d: "M10.268 21a2 2 0 0 0 3.464 0" }
                    path { d: "M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326" }
                }
                if unread > 0 {
                    span {
                        style: "position: absolute; top: -2px; right: -2px; min-width: 18px; height: 18px; padding: 0 4px; border-radius: 999px; background: #ef4444; color: #fff; font-size: 0.68rem; font-weight: 700; display: flex; align-items: center; justify-content: center;",
                        { if unread > 99 { "99+".to_string() } else { unread.to_string() } }
                    }
                }
            }

            if is_open {
                div {
                    style: "position: absolute; right: 0; top: 2.4rem; width: 340px; max-height: 440px; overflow-y: auto; background: #0b1620; border: 1px solid rgba(0, 178, 252, 0.14); border-radius: 10px; box-shadow: 0 18px 44px rgba(0,0,0,0.45); z-index: 1000;",
                    div { style: "display: flex; align-items: center; justify-content: space-between; padding: 0.7rem 0.9rem; border-bottom: 1px solid rgba(255,255,255,0.08);",
                        strong { style: "color: #e6fff8; font-size: 0.92rem;", { t(lang, "notif.title") } }
                        if unread > 0 {
                            button {
                                r#type: "button",
                                style: "background: none; border: none; color: #00b2fc; cursor: pointer; font-size: 0.8rem;",
                                onclick: mark_all,
                                { t(lang, "notif.mark_all_read") }
                            }
                        }
                    }

                    if snapshot.items.is_empty() {
                        div { style: "padding: 1.2rem 0.9rem; color: #8aa; font-size: 0.88rem; text-align: center;",
                            { t(lang, "notif.empty") }
                        }
                    } else {
                        for item in snapshot.items.iter() {
                            {
                                let dot = severity_color(&item.severity);
                                let bg = if item.read { "transparent" } else { "rgba(0, 178, 252, 0.042)" };
                                let href = item.action_url.clone();
                                let when = short_datetime(&item.created_at);
                                rsx! {
                                    a {
                                        key: "{item.id}",
                                        href: href.clone().unwrap_or_else(|| "#".to_string()),
                                        style: "display: block; text-decoration: none; color: inherit; padding: 0.7rem 0.9rem; border-bottom: 1px solid rgba(255,255,255,0.05); background: {bg};",
                                        div { style: "display: flex; align-items: center; gap: 0.45rem; margin-bottom: 0.2rem;",
                                            span { style: "width: 8px; height: 8px; border-radius: 999px; background: {dot}; flex: none;" }
                                            strong { style: "color: #e6fff8; font-size: 0.87rem;", "{item.title}" }
                                        }
                                        p { style: "margin: 0; color: #b9c8c6; font-size: 0.8rem; line-height: 1.35;", "{item.message}" }
                                        if !when.is_empty() {
                                            span { style: "color: #6b8480; font-size: 0.72rem;", "{when}" }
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

fn severity_color(severity: &str) -> &'static str {
    match severity {
        "error" => "#ef4444",
        "warning" => "#f59e0b",
        "success" => "#22c55e",
        _ => "#00b2fc",
    }
}

/// Minimal ISO-8601 → "YYYY-MM-DD HH:MM" (avoids pulling chrono into WASM).
fn short_datetime(iso: &str) -> String {
    if iso.len() >= 16 && iso.as_bytes().get(10) == Some(&b'T') {
        format!("{} {}", &iso[..10], &iso[11..16])
    } else {
        iso.to_string()
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_inbox() -> Option<InboxResponse> {
    grpc_json::<InboxResponse>("GET", "/api/notifications/inbox?limit=20", None)
        .await
        .ok()
}

#[cfg(target_arch = "wasm32")]
async fn mark_all_read() -> bool {
    grpc_json::<serde_json::Value>(
        "POST",
        "/api/notifications/inbox/read",
        Some("{}".to_string()),
    )
    .await
    .is_ok()
}
