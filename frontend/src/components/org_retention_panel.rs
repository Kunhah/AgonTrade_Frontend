// Read-only audit-retention status panel.
//
// Surfaces what `GET /api/orgs/{org_id}/limits/retention` returns:
//   - The currently configured retention window (in days), or "kept
//     forever" when none is set.
//   - A per-table snapshot of the oldest record we still hold for the
//     org and the row count, so customers can verify enforcement.
//
// Writes go through the internal-admin endpoint (`PUT
// /api/internal/orgs/{org_id}/limits/retention`) and stay off this
// panel — changing retention has compliance implications and isn't
// self-serve in this release.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct OldestRecord {
    table: String,
    oldest_at: Option<String>,
    row_count: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct RetentionStatus {
    #[allow(dead_code)]
    org_id: String,
    retention_days: Option<i32>,
    tables: Vec<OldestRecord>,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(RetentionStatus),
    Error(String),
}

#[component]
pub fn OrgRetentionPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut state = use_signal(|| LoadState::Idle);

    {
        let org_id = org_id.clone();
        use_effect(move || {
            let org_id = org_id.clone();
            let mut state = state;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_retention(&org_id).await {
                        Ok(status) => state.set(LoadState::Loaded(status)),
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, &mut state);
        });
    }

    let reload = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut state = state;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_retention(&org_id).await {
                        Ok(status) => state.set(LoadState::Loaded(status)),
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, &mut state);
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 0.85rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "retention.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "retention.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "retention.help") }
            }
            match state.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "retention.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(status) => {
                    let policy = match status.retention_days {
                        Some(days) => format!(
                            "{} {}",
                            days,
                            t(language, "retention.days_suffix")
                        ),
                        None => t(language, "retention.kept_forever").to_string(),
                    };
                    rsx! {
                        div { style: "display: grid; grid-template-columns: max-content 1fr; gap: 0.3rem 0.7rem; font-size: 0.9rem;",
                            span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                { t(language, "retention.policy") }
                            }
                            strong { "{policy}" }
                        }
                        if status.tables.is_empty() {
                            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                { t(language, "retention.no_tables") }
                            }
                        } else {
                            table {
                                style: "width: 100%; border-collapse: collapse; font-size: 0.85rem;",
                                thead {
                                    tr {
                                        th { style: "text-align: left; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "retention.col_table") }
                                        }
                                        th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "retention.col_rows") }
                                        }
                                        th { style: "text-align: left; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "retention.col_oldest") }
                                        }
                                    }
                                }
                                tbody {
                                    for row in status.tables.iter() {
                                        tr {
                                            td { style: "padding: 0.3rem 0.5rem; font-family: 'IBM Plex Mono', monospace;",
                                                "{row.table}"
                                            }
                                            td { style: "padding: 0.3rem 0.5rem; text-align: right;",
                                                "{row.row_count}"
                                            }
                                            td { style: "padding: 0.3rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.7));",
                                                {
                                                    row.oldest_at
                                                        .clone()
                                                        .map(|s| short_datetime(&s))
                                                        .unwrap_or_else(|| {
                                                            t(language, "retention.oldest_none").to_string()
                                                        })
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                            { t(language, "retention.write_note") }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_retention(org_id: &str) -> Result<RetentionStatus, String> {
    rest_json::<RetentionStatus>(
        "GET",
        &format!("/api/orgs/{}/limits/retention", org_id),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_retention(_org_id: &str) -> Result<RetentionStatus, String> {
    Err("REST requests are only supported in web builds.".into())
}

/// Trim an ISO-8601 timestamp to "YYYY-MM-DD HH:MM" — keeps the table
/// compact and avoids a chrono dependency in the WASM bundle.
fn short_datetime(raw: &str) -> String {
    if raw.len() >= 16 {
        let mut out = raw[..16].to_string();
        out = out.replacen('T', " ", 1);
        out
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_datetime_strips_seconds_and_replaces_t() {
        assert_eq!(
            short_datetime("2026-05-21T14:30:00Z"),
            "2026-05-21 14:30"
        );
    }

    #[test]
    fn short_datetime_passes_through_short_strings() {
        assert_eq!(short_datetime("not-a-date"), "not-a-date");
        assert_eq!(short_datetime(""), "");
    }
}
