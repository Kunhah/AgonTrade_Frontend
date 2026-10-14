// Org research workspace panel — the team's shared research log.
//
// Reads GET /api/orgs/{org}/research-log: every validation run across every
// member's strategies, newest first, with per-member attribution. Rows of
// kind `research_report` link to the client-deliverable HTML artifact
// (/api/research-report/export), which renders under the org's white-label
// branding when configured.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct OrgResearchEntry {
    owner_user_id: String,
    #[serde(default)]
    owner_email: Option<String>,
    run_id: String,
    strategy_id: String,
    strategy_name: String,
    strategy_status: String,
    kind: String,
    verdict: String,
    symbol: String,
    created_at: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
struct OrgResearchLog {
    #[serde(default)]
    entries: Vec<OrgResearchEntry>,
    #[serde(default)]
    truncated: bool,
}

#[component]
pub fn OrgResearchPanel(lang: Language, org_id: String) -> Element {
    let _ = lang;
    let log = use_signal(OrgResearchLog::default);
    let status = use_signal(|| Option::<String>::None);
    let mut query = use_signal(String::new);

    let load = {
        let org_id = org_id.clone();
        move || {
            let org_id = org_id.clone();
            let q = query.read().trim().to_string();
            let mut log = log;
            let mut status = status;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    status.set(Some("Loading team research log...".to_string()));
                    let mut path = format!("/api/orgs/{}/research-log", org_id);
                    if !q.is_empty() {
                        path = format!("{path}?q={}", crate::utils::navigation::encode_query_value(&q));
                    }
                    match rest_json::<OrgResearchLog>("GET", &path, None).await {
                        Ok(data) => {
                            status.set(if data.truncated {
                                Some("Showing the newest entries (log truncated).".to_string())
                            } else {
                                None
                            });
                            log.set(data);
                        }
                        Err(e) => status.set(Some(format!("Failed to load the research log: {e}"))),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, q, &mut log, &mut status);
        }
    };

    {
        let mut load = load.clone();
        use_effect(move || load());
    }

    let search = {
        let mut load = load.clone();
        move |_| load()
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 0.85rem;",
            h3 { style: "margin: 0;", "Team research log" }
            p { style: "color: var(--text-muted); margin: 0;",
                "Every validation run across the workspace — including rejections — attributed per member. Research reports export as client-ready documents under your branding."
            }
            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                input {
                    r#type: "text",
                    style: "flex: 1; min-width: 200px;",
                    placeholder: "Search by strategy, member, verdict, symbol…",
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
                button { class: "btn btn-outline-custom", onclick: search, "Search" }
            }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted); margin: 0;", "{message}" }
            }
            if log.read().entries.is_empty() {
                p { style: "color: var(--text-muted); margin: 0;",
                    "No validation runs yet. Runs appear here automatically as members backtest, walk-forward and report on their strategies."
                }
            } else {
                div { style: "overflow-x: auto;",
                    table { style: "width: 100%; border-collapse: collapse; font-size: 0.86rem;",
                        thead {
                            tr { style: "color: var(--text-muted); text-align: left;",
                                th { style: "padding: 0.4rem 0.5rem;", "When" }
                                th { style: "padding: 0.4rem 0.5rem;", "Member" }
                                th { style: "padding: 0.4rem 0.5rem;", "Strategy" }
                                th { style: "padding: 0.4rem 0.5rem;", "Kind" }
                                th { style: "padding: 0.4rem 0.5rem;", "Verdict" }
                                th { style: "padding: 0.4rem 0.5rem;", "Symbol" }
                                th { style: "padding: 0.4rem 0.5rem;", "" }
                            }
                        }
                        tbody {
                            for entry in log.read().entries.iter().take(100) {
                                tr { style: "border-top: 1px solid var(--border-color);",
                                    td { style: "padding: 0.4rem 0.5rem; white-space: nowrap;",
                                        {entry.created_at.chars().take(16).collect::<String>().replacen('T', " ", 1)}
                                    }
                                    td { style: "padding: 0.4rem 0.5rem;",
                                        {entry.owner_email.clone().unwrap_or_else(|| entry.owner_user_id.chars().take(8).collect())}
                                    }
                                    td { style: "padding: 0.4rem 0.5rem;",
                                        "{entry.strategy_name} "
                                        span { style: "color: var(--text-muted); font-size: 0.78rem;", "({entry.strategy_status})" }
                                    }
                                    td { style: "padding: 0.4rem 0.5rem;", "{entry.kind}" }
                                    td { style: "padding: 0.4rem 0.5rem; font-weight: 600;", "{entry.verdict}" }
                                    td { style: "padding: 0.4rem 0.5rem;", "{entry.symbol}" }
                                    td { style: "padding: 0.4rem 0.5rem;",
                                        if entry.kind == "research_report" {
                                            a {
                                                class: "btn btn-outline-custom",
                                                style: "padding: 0.2rem 0.6rem; font-size: 0.78rem;",
                                                href: "/api/research-report/export?strategy_id={entry.strategy_id}&run_id={entry.run_id}&org_id={org_id}&owner_id={entry.owner_user_id}",
                                                target: "_blank",
                                                "Export report"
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
