// Per-org SLA panel.
//
// `GET /api/orgs/{org_id}/sla` scopes the report to THIS workspace: the
// shared engine uptime windows (the platform SLA every tenant runs on)
// plus the org's own order activity — per-status counts and order-
// resolution latency percentiles over the report window. This is the
// monthly evidence an Enterprise SLA conversation references.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct WindowUptime {
    label: String,
    #[allow(dead_code)]
    window_minutes: i64,
    up_minutes: i64,
    uptime_ratio: f64,
    meets_target: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct SlaReport {
    target: f64,
    current_status: String, // serde renames "Up"/"Degraded"/"Down" → strings
    last_heartbeat_at: Option<String>,
    windows: Vec<WindowUptime>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct OrgOrderStats {
    total_orders: i64,
    total_events: i64,
    status_counts: Vec<(String, i64)>,
    median_resolution_secs: Option<f64>,
    p95_resolution_secs: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct OrgSlaReport {
    window_days: i64,
    engine: SlaReport,
    orders: OrgOrderStats,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(OrgSlaReport),
    Error(String),
}

#[component]
pub fn OrgSlaPanel(lang: Language, org_id: String) -> Element {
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
                    match fetch_sla(&org_id).await {
                        Ok(report) => state.set(LoadState::Loaded(report)),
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
                    match fetch_sla(&org_id).await {
                        Ok(report) => state.set(LoadState::Loaded(report)),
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
                h3 { style: "margin: 0;", { t(language, "sla.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "sla.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "sla.help") }
            }
            match state.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "sla.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(org_report) => {
                    let report = org_report.engine.clone();
                    let orders = org_report.orders.clone();
                    let window_days = org_report.window_days;
                    let (status_label, status_color) = status_chip(&report.current_status, language);
                    let target_pct = format!("{:.2}%", report.target * 100.0);
                    let last_hb = report
                        .last_heartbeat_at
                        .clone()
                        .map(|s| short_datetime(&s))
                        .unwrap_or_else(|| t(language, "sla.no_heartbeat").to_string());
                    rsx! {
                        div { style: "display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap;",
                            span {
                                style: format!(
                                    "display: inline-block; padding: 0.25rem 0.6rem; border-radius: 999px; \
                                     font-weight: 600; font-size: 0.85rem; background: {bg}; color: {fg};",
                                    bg = status_color,
                                    fg = "#04140f",
                                ),
                                "{status_label}"
                            }
                            span { style: "font-size: 0.85rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.7));",
                                { format!("{}: {}", t(language, "sla.target"), target_pct) }
                            }
                        }
                        div { style: "display: grid; grid-template-columns: max-content 1fr; gap: 0.3rem 0.7rem; font-size: 0.85rem;",
                            span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                { t(language, "sla.last_heartbeat") }
                            }
                            code { "{last_hb}" }
                        }
                        if report.windows.is_empty() {
                            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                { t(language, "sla.no_windows") }
                            }
                        } else {
                            table {
                                style: "width: 100%; border-collapse: collapse; font-size: 0.85rem;",
                                thead {
                                    tr {
                                        th { style: "text-align: left; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "sla.col_window") }
                                        }
                                        th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "sla.col_uptime") }
                                        }
                                        th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "sla.col_up_minutes") }
                                        }
                                        th { style: "text-align: center; padding: 0.35rem 0.5rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                                            { t(language, "sla.col_meets_target") }
                                        }
                                    }
                                }
                                tbody {
                                    for window in report.windows.iter() {
                                        tr {
                                            td { style: "padding: 0.3rem 0.5rem; font-family: 'IBM Plex Mono', monospace;",
                                                "{window.label}"
                                            }
                                            td { style: "padding: 0.3rem 0.5rem; text-align: right;",
                                                { format!("{:.4}%", window.uptime_ratio * 100.0) }
                                            }
                                            td { style: "padding: 0.3rem 0.5rem; text-align: right; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.7));",
                                                "{window.up_minutes}"
                                            }
                                            td { style: "padding: 0.3rem 0.5rem; text-align: center;",
                                                {
                                                    if window.meets_target {
                                                        t(language, "sla.meets_yes")
                                                    } else {
                                                        t(language, "sla.meets_no")
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        h4 { style: "margin: 0.75rem 0 0;", "This workspace's order activity ({window_days}d)" }
                        div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.65rem;",
                            div { class: "indicator",
                                div { class: "indicator-label", "Orders" }
                                div { class: "indicator-value", "{orders.total_orders}" }
                            }
                            div { class: "indicator",
                                div { class: "indicator-label", "Order events" }
                                div { class: "indicator-value", "{orders.total_events}" }
                            }
                            div { class: "indicator",
                                div { class: "indicator-label", "Median resolution" }
                                div { class: "indicator-value",
                                    { orders.median_resolution_secs.map(|s| format!("{s:.1}s")).unwrap_or_else(|| "—".to_string()) }
                                }
                            }
                            div { class: "indicator",
                                div { class: "indicator-label", "p95 resolution" }
                                div { class: "indicator-value",
                                    { orders.p95_resolution_secs.map(|s| format!("{s:.1}s")).unwrap_or_else(|| "—".to_string()) }
                                }
                            }
                        }
                        if !orders.status_counts.is_empty() {
                            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; font-size: 0.82rem;",
                                for (status, count) in orders.status_counts.iter().take(8) {
                                    span { style: "padding: 0.2rem 0.55rem; border-radius: 999px; border: 1px solid var(--border-color); color: var(--text-muted);",
                                        "{status}: {count}"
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

/// Maps the `current_status` JSON variant to a user-facing label and the
/// CSS color we tint the chip with.
fn status_chip(raw: &str, language: Language) -> (&'static str, &'static str) {
    match raw {
        "Up" => (t(language, "sla.status.up"), "#78c6a2"),
        "Degraded" => (t(language, "sla.status.degraded"), "#e8c46b"),
        "Down" => (t(language, "sla.status.down"), "#e58a5b"),
        _ => (t(language, "sla.status.unknown"), "#9ca3af"),
    }
}

fn short_datetime(raw: &str) -> String {
    if raw.len() >= 16 {
        let mut out = raw[..16].to_string();
        out = out.replacen('T', " ", 1);
        out
    } else {
        raw.to_string()
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_sla(org_id: &str) -> Result<OrgSlaReport, String> {
    rest_json::<OrgSlaReport>("GET", &format!("/api/orgs/{}/sla", org_id), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_sla(_org_id: &str) -> Result<OrgSlaReport, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_datetime_strips_seconds() {
        assert_eq!(short_datetime("2026-05-21T14:30:45Z"), "2026-05-21 14:30");
    }

    #[test]
    fn short_datetime_passthrough_for_short_input() {
        assert_eq!(short_datetime("n/a"), "n/a");
    }

    #[test]
    fn status_chip_maps_known_variants() {
        let (label_up, _) = status_chip("Up", Language::EnUs);
        let (label_down, _) = status_chip("Down", Language::EnUs);
        let (label_degraded, _) = status_chip("Degraded", Language::EnUs);
        let (label_unknown, _) = status_chip("Wat", Language::EnUs);
        assert_eq!(label_up, t(Language::EnUs, "sla.status.up"));
        assert_eq!(label_down, t(Language::EnUs, "sla.status.down"));
        assert_eq!(label_degraded, t(Language::EnUs, "sla.status.degraded"));
        assert_eq!(label_unknown, t(Language::EnUs, "sla.status.unknown"));
    }
}
