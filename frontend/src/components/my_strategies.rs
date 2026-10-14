//! "My strategies" — the user-facing surface of the strategy lifecycle.
//!
//! This is where the research platform's spine becomes clickable:
//!
//!   create a strategy → run its research report / walk-forward (evidence is
//!   persisted automatically) → promote it research → validated → paper →
//!   live, with the server enforcing every rule and this panel showing the
//!   server's explanation verbatim whenever a move is refused.
//!
//! Rendered in the dashboard "Strategies" workspace above the validated
//! catalog. Wasm-only data flow; on SSG the panel renders nothing.

use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::components::bot_form::{
    fetch_strategy_library, render_research_report_card, render_walk_forward_result_card,
};
use crate::i18n::Language;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct StrategyDto {
    id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    category: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    config: Value,
    #[serde(default)]
    config_hash: String,
    #[serde(default)]
    updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct StatusEventDto {
    #[serde(default)]
    from_status: Option<String>,
    to_status: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    evidence_run_id: Option<String>,
    #[serde(default)]
    created_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct RunSummaryDto {
    run_id: String,
    kind: String,
    verdict: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    timeframe: String,
    #[serde(default)]
    created_at: String,
}

#[cfg(target_arch = "wasm32")]
async fn api_get<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    crate::utils::grpc_proxy::grpc_json::<T>("GET", path, None).await
}
#[cfg(not(target_arch = "wasm32"))]
async fn api_get<T: serde::de::DeserializeOwned>(_path: &str) -> Result<T, String> {
    Err("web build only".into())
}
#[cfg(target_arch = "wasm32")]
async fn api_post<T: serde::de::DeserializeOwned>(path: &str, body: Value) -> Result<T, String> {
    crate::utils::grpc_proxy::grpc_json::<T>("POST", path, Some(body.to_string())).await
}
#[cfg(not(target_arch = "wasm32"))]
async fn api_post<T: serde::de::DeserializeOwned>(_path: &str, _body: Value) -> Result<T, String> {
    Err("web build only".into())
}

fn status_pill_style(status: &str) -> &'static str {
    match status {
        "live" => "padding: 0.16rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: #22c55e; border: 1px solid rgba(34,197,94,0.5); background: rgba(34,197,94,0.12);",
        "validated" => "padding: 0.16rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: #2dd4bf; border: 1px solid rgba(45, 212, 191,0.5); background: rgba(45, 212, 191,0.1);",
        "paper" => "padding: 0.16rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: #eab308; border: 1px solid rgba(234,179,8,0.5); background: rgba(234,179,8,0.1);",
        "deprecated" => "padding: 0.16rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: #f87171; border: 1px solid rgba(248,113,113,0.45); background: rgba(248,113,113,0.08);",
        _ => "padding: 0.16rem 0.6rem; border-radius: 999px; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: #94a3b8; border: 1px solid rgba(148,163,184,0.4); background: rgba(148,163,184,0.08);",
    }
}

/// The lifecycle targets a user can ask for from each state. The SERVER is
/// the enforcer — this list only trims obviously-illegal buttons; anything
/// the server refuses comes back with its explanation and we show it.
fn transition_targets(status: &str) -> Vec<&'static str> {
    match status {
        "research" => vec!["validated", "paper", "deprecated"],
        "validated" => vec!["paper", "research", "deprecated"],
        "paper" => vec!["validated", "live", "research", "deprecated"],
        "live" => vec!["paper", "research", "deprecated"],
        "deprecated" => vec!["research"],
        _ => vec![],
    }
}

const EXAMPLE_CONFIG: &str = r#"{"symbol":"BTCUSDT","timeframe":"1h","bot":{"broker":"binance","indicator_config":{"strategy_mode":"mean_reversion"}}}"#;

#[component]
pub fn MyStrategiesSection(lang: Language) -> Element {
    let _ = lang; // copy is deliberately English-first like the research cards
    let mut strategies = use_signal(Vec::<StrategyDto>::new);
    let mut loaded = use_signal(|| false);
    // (strategy_id, action) currently in flight — one at a time keeps the
    // evidence story simple and the compute load sane.
    let mut busy = use_signal(|| Option::<(String, &'static str)>::None);
    // Per-panel message: (strategy_id or "" for the create form, text, is_error).
    let mut notice = use_signal(|| Option::<(String, String, bool)>::None);
    // Inline result card for the last run: (strategy_id, kind, value).
    let mut last_result = use_signal(|| Option::<(String, &'static str, Value)>::None);
    // Expanded strategy (history + runs fetched on expand).
    let mut expanded = use_signal(|| Option::<String>::None);
    let mut expanded_events = use_signal(Vec::<StatusEventDto>::new);
    let mut expanded_runs = use_signal(Vec::<RunSummaryDto>::new);
    // Create form state (owned here so closing the form preserves drafts).
    let mut show_create = use_signal(|| false);
    let new_name = use_signal(String::new);
    let new_description = use_signal(String::new);
    let new_category = use_signal(|| "alpha".to_string());
    let new_config = use_signal(String::new);

    let refresh = move || async move {
        match api_get::<Vec<StrategyDto>>("/api/strategies").await {
            Ok(list) => strategies.set(list),
            Err(_) => strategies.set(Vec::new()),
        }
        loaded.set(true);
    };

    use_effect(move || {
        spawn(async move {
            refresh().await;
        });
    });

    let list = strategies.read().clone();
    // Signed-out / SSG / fetch-failed with nothing to show: render nothing.
    if !*loaded.read() && list.is_empty() {
        return rsx! {};
    }

    rsx! {
        section { style: "margin-bottom: 1.6rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45); padding: 1rem 1.1rem;",
            div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.8rem; flex-wrap: wrap;",
                div {
                    h3 { style: "margin: 0; font-size: 1.1rem; color: var(--text-primary);", "My strategies" }
                    p { style: "margin: 0.25rem 0 0; color: var(--text-muted); font-size: 0.84rem; max-width: 72ch; line-height: 1.5;",
                        "Every strategy moves through a fixed pipeline: "
                        strong { "research → validated → paper → live" }
                        ". Promotion requires passing walk-forward evidence for the exact current config, live is only reachable from paper, and editing a config sends the strategy back to research. The server enforces all of it — when a move is refused, the reason appears here."
                    }
                }
                button {
                    r#type: "button",
                    style: "padding: 0.5rem 0.95rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 700; font-size: 0.86rem; border: none; cursor: pointer;",
                    onclick: move |_| {
                        let showing = *show_create.read();
                        show_create.set(!showing);
                    },
                    { if *show_create.read() { "Close" } else { "+ New strategy" } }
                }
            }

            if *show_create.read() {
                CreateStrategyForm {
                    new_name, new_description, new_category, new_config,
                    on_created: EventHandler::new(move |msg: Result<String, String>| {
                        match msg {
                            Ok(name) => {
                                notice.set(Some((String::new(), format!("Strategy '{name}' created in research. Run its research report to start earning validation evidence."), false)));
                                show_create.set(false);
                                spawn(async move { refresh().await; });
                            }
                            Err(e) => notice.set(Some((String::new(), e, true))),
                        }
                    }),
                }
            }
            if let Some((sid, msg, is_err)) = notice.read().clone() {
                if sid.is_empty() {
                    div {
                        style: if is_err { "margin-top: 0.7rem; padding: 0.6rem 0.8rem; border-radius: 8px; font-size: 0.84rem; color: #fca5a5; background: rgba(239,68,68,0.08); border: 1px solid rgba(239,68,68,0.3);" }
                               else { "margin-top: 0.7rem; padding: 0.6rem 0.8rem; border-radius: 8px; font-size: 0.84rem; color: #86efac; background: rgba(34,197,94,0.08); border: 1px solid rgba(34,197,94,0.3);" },
                        "{msg}"
                    }
                }
            }

            if list.is_empty() {
                p { style: "color: var(--text-muted); font-size: 0.86rem; margin: 0.9rem 0 0;",
                    "No strategies yet. Create one from your own config, or apply a validated preset below and save its config here to put it through the pipeline."
                }
            }

            div { style: "display: flex; flex-direction: column; gap: 0.8rem; margin-top: 0.9rem;",
                for s in list.iter() {
                    {
                        let s = s.clone();
                        let sid = s.id.clone();
                        let is_busy_here = busy.read().as_ref().map(|(id, _)| id == &sid).unwrap_or(false);
                        let any_busy = busy.read().is_some();
                        let busy_action = busy.read().as_ref().filter(|(id, _)| id == &sid).map(|(_, a)| *a);
                        let is_expanded = expanded.read().as_deref() == Some(sid.as_str());
                        let card_notice = notice.read().clone().filter(|(nid, _, _)| nid == &sid);
                        let result_here = last_result.read().clone().filter(|(rid, _, _)| rid == &sid);
                        rsx! {
                            div { style: "border: 1px solid rgba(148,163,184,0.16); border-radius: 10px; background: rgba(2,6,23,0.35); padding: 0.85rem 0.95rem;",
                                div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.7rem; flex-wrap: wrap;",
                                    div { style: "display: flex; align-items: center; gap: 0.55rem; flex-wrap: wrap;",
                                        span { style: status_pill_style(&s.status), "{s.status}" }
                                        span { style: "color: var(--text-primary); font-weight: 700; font-size: 0.95rem;", "{s.name}" }
                                        span { style: "color: var(--text-muted); font-size: 0.72rem;",
                                            { if s.category == "risk_overlay" { "risk overlay" } else { "alpha" } }
                                        }
                                    }
                                    span { style: "color: var(--text-muted); font-size: 0.7rem; font-family: monospace;",
                                        { format!("config {}", s.config_hash.chars().take(10).collect::<String>()) }
                                    }
                                }
                                if let Some(desc) = s.description.as_ref().filter(|d| !d.is_empty()) {
                                    p { style: "margin: 0.4rem 0 0; color: var(--text-secondary); font-size: 0.82rem; line-height: 1.45;", "{desc}" }
                                }
                                // ── Actions: evidence first, then lifecycle. ──
                                div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap; margin-top: 0.65rem;",
                                    button {
                                        r#type: "button",
                                        style: "padding: 0.4rem 0.8rem; border-radius: 7px; background: #00b2fc; color: #02110b; font-weight: 700; font-size: 0.78rem; border: none; cursor: pointer;",
                                        disabled: any_busy,
                                        title: "Full battery (backtest + causal permutation + walk-forward + Monte Carlo). The run is stored as evidence; if its walk-forward passes, it unlocks promotion to validated.",
                                        onclick: {
                                            let sid = sid.clone();
                                            move |_| {
                                                let sid = sid.clone();
                                                busy.set(Some((sid.clone(), "report")));
                                                notice.set(None);
                                                spawn(async move {
                                                    let body = json!({"strategy_id": sid, "initial_balance": 10_000.0, "n_segments": 6});
                                                    match api_post::<Value>("/api/research-report", body).await {
                                                        Ok(v) => {
                                                            let verdict = v.get("decision").and_then(|d| d.get("verdict")).and_then(|x| x.as_str()).unwrap_or("complete").to_string();
                                                            notice.set(Some((sid.clone(), format!("Research report stored: {verdict}."), false)));
                                                            last_result.set(Some((sid.clone(), "report", v)));
                                                        }
                                                        Err(e) => notice.set(Some((sid.clone(), e, true))),
                                                    }
                                                    busy.set(None);
                                                    refresh().await;
                                                });
                                            }
                                        },
                                        { if busy_action == Some("report") { "Compiling…" } else { "📋 Research report" } }
                                    }
                                    button {
                                        r#type: "button",
                                        style: "padding: 0.4rem 0.8rem; border-radius: 7px; background: rgba(148,163,184,0.12); color: var(--text-primary); font-weight: 700; font-size: 0.78rem; border: 1px solid rgba(148,163,184,0.3); cursor: pointer;",
                                        disabled: any_busy,
                                        title: "Walk-forward only. Stored as validation evidence for the current config.",
                                        onclick: {
                                            let sid = sid.clone();
                                            move |_| {
                                                let sid = sid.clone();
                                                busy.set(Some((sid.clone(), "wf")));
                                                notice.set(None);
                                                spawn(async move {
                                                    let body = json!({"strategy_id": sid, "initial_balance": 10_000.0, "n_segments": 6});
                                                    match api_post::<Value>("/api/walk-forward", body).await {
                                                        Ok(v) => {
                                                            let verdict = v.get("verdict").and_then(|x| x.as_str()).unwrap_or("done").to_string();
                                                            notice.set(Some((sid.clone(), format!("Walk-forward stored: {verdict}."), false)));
                                                            last_result.set(Some((sid.clone(), "wf", v)));
                                                        }
                                                        Err(e) => notice.set(Some((sid.clone(), e, true))),
                                                    }
                                                    busy.set(None);
                                                    refresh().await;
                                                });
                                            }
                                        },
                                        { if busy_action == Some("wf") { "Validating…" } else { "✓ Walk-forward" } }
                                    }
                                    for target in transition_targets(&s.status) {
                                        button {
                                            r#type: "button",
                                            style: "padding: 0.4rem 0.8rem; border-radius: 7px; background: rgba(2,6,23,0.5); color: var(--text-muted); font-weight: 600; font-size: 0.78rem; border: 1px solid rgba(148,163,184,0.25); cursor: pointer;",
                                            disabled: any_busy,
                                            onclick: {
                                                let sid = sid.clone();
                                                move |_| {
                                                    let sid = sid.clone();
                                                    busy.set(Some((sid.clone(), "transition")));
                                                    notice.set(None);
                                                    spawn(async move {
                                                        let body = json!({"to_status": target});
                                                        match api_post::<Value>(&format!("/api/strategies/{sid}/transition"), body).await {
                                                            Ok(_) => notice.set(Some((sid.clone(), format!("Moved to {target}."), false))),
                                                            // The server's refusal is the product: show it verbatim.
                                                            Err(e) => notice.set(Some((sid.clone(), e, true))),
                                                        }
                                                        busy.set(None);
                                                        refresh().await;
                                                    });
                                                }
                                            },
                                            { format!("→ {target}") }
                                        }
                                    }
                                    button {
                                        r#type: "button",
                                        style: "padding: 0.4rem 0.8rem; border-radius: 7px; background: transparent; color: var(--text-muted); font-size: 0.78rem; border: 1px solid rgba(148,163,184,0.2); cursor: pointer;",
                                        onclick: {
                                            let sid = sid.clone();
                                            move |_| {
                                                if expanded.read().as_deref() == Some(sid.as_str()) {
                                                    expanded.set(None);
                                                    return;
                                                }
                                                let sid = sid.clone();
                                                expanded.set(Some(sid.clone()));
                                                expanded_events.set(Vec::new());
                                                expanded_runs.set(Vec::new());
                                                spawn(async move {
                                                    if let Ok(ev) = api_get::<Vec<StatusEventDto>>(&format!("/api/strategies/{sid}/events")).await {
                                                        expanded_events.set(ev);
                                                    }
                                                    if let Ok(runs) = api_get::<Vec<RunSummaryDto>>(&format!("/api/strategies/{sid}/runs")).await {
                                                        expanded_runs.set(runs);
                                                    }
                                                });
                                            }
                                        },
                                        { if is_expanded { "Hide history" } else { "History & evidence" } }
                                    }
                                }
                                if is_busy_here {
                                    p { style: "margin: 0.5rem 0 0; color: var(--text-muted); font-size: 0.78rem;",
                                        "Working — heavier runs (research report) can take 1–3 minutes…"
                                    }
                                }
                                if let Some((_, msg, is_err)) = card_notice {
                                    div {
                                        style: if is_err { "margin-top: 0.6rem; padding: 0.55rem 0.75rem; border-radius: 8px; font-size: 0.82rem; color: #fca5a5; background: rgba(239,68,68,0.08); border: 1px solid rgba(239,68,68,0.3); line-height: 1.45;" }
                                               else { "margin-top: 0.6rem; padding: 0.55rem 0.75rem; border-radius: 8px; font-size: 0.82rem; color: #86efac; background: rgba(34,197,94,0.08); border: 1px solid rgba(34,197,94,0.3);" },
                                        "{msg}"
                                    }
                                }
                                if is_expanded {
                                    div { style: "margin-top: 0.7rem; display: grid; gap: 0.8rem; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));",
                                        div {
                                            span { style: "display: block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--text-muted); margin-bottom: 0.35rem;", "Status history" }
                                            if expanded_events.read().is_empty() {
                                                p { style: "margin: 0; color: var(--text-muted); font-size: 0.78rem;", "Loading…" }
                                            }
                                            for e in expanded_events.read().iter().take(12) {
                                                div { style: "font-size: 0.78rem; color: var(--text-secondary); padding: 0.3rem 0; border-bottom: 1px solid rgba(148,163,184,0.08); line-height: 1.4;",
                                                    span { style: "color: var(--text-primary); font-weight: 700;",
                                                        { format!("{} → {}", e.from_status.clone().unwrap_or_else(|| "·".into()), e.to_status) }
                                                    }
                                                    span { style: "color: var(--text-muted);", { format!("  {}", e.created_at.chars().take(10).collect::<String>()) } }
                                                    div { style: "color: var(--text-muted);", "{e.reason}" }
                                                }
                                            }
                                        }
                                        div {
                                            span { style: "display: block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--text-muted); margin-bottom: 0.35rem;", "Validation evidence" }
                                            if expanded_runs.read().is_empty() {
                                                p { style: "margin: 0; color: var(--text-muted); font-size: 0.78rem;", "No stored runs for this strategy yet." }
                                            }
                                            for r in expanded_runs.read().iter().take(12) {
                                                div { style: "display: flex; justify-content: space-between; gap: 0.5rem; font-size: 0.78rem; padding: 0.3rem 0; border-bottom: 1px solid rgba(148,163,184,0.08);",
                                                    span { style: "color: var(--text-secondary);",
                                                        { format!("{} · {} {} · {}", r.kind.replace('_', "-"), r.symbol, r.timeframe, r.created_at.chars().take(10).collect::<String>()) }
                                                    }
                                                    span {
                                                        style: match r.verdict.as_str() {
                                                            "APPROVED" | "Validated" => "color: #4ade80; font-weight: 700;",
                                                            "REJECTED" | "Likely no edge" => "color: #ef4444; font-weight: 700;",
                                                            _ => "color: #eab308; font-weight: 700;",
                                                        },
                                                        "{r.verdict}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some((_, kind, value)) = result_here {
                                    div { style: "margin-top: 0.8rem;",
                                        if kind == "report" {
                                            { render_research_report_card(&value) }
                                        } else {
                                            { render_walk_forward_result_card(&value) }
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

/// The create form, including "start from a validated preset" which copies a
/// catalog template's exact config into the strategy — the bridge from the
/// public library into the user's own lifecycle.
#[component]
fn CreateStrategyForm(
    new_name: Signal<String>,
    new_description: Signal<String>,
    new_category: Signal<String>,
    new_config: Signal<String>,
    on_created: EventHandler<Result<String, String>>,
) -> Element {
    let mut submitting = use_signal(|| false);
    let templates = use_resource(|| async move { fetch_strategy_library().await });
    let input_style = "width: 100%; padding: 0.5rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.3); background: rgba(2,6,23,0.5); color: var(--text-primary); font-size: 0.86rem;";
    rsx! {
        div { style: "margin-top: 0.9rem; padding: 0.9rem; border: 1px solid rgba(148,163,184,0.2); border-radius: 10px; background: rgba(2,6,23,0.3); display: flex; flex-direction: column; gap: 0.6rem;",
            div { style: "display: grid; gap: 0.6rem; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));",
                div {
                    label { style: "display: block; font-size: 0.74rem; color: var(--text-muted); margin-bottom: 0.2rem;", "Name" }
                    input { style: "{input_style}", value: "{new_name}", placeholder: "e.g. BTC funding fade v2",
                        oninput: move |e| new_name.set(e.value()) }
                }
                div {
                    label { style: "display: block; font-size: 0.74rem; color: var(--text-muted); margin-bottom: 0.2rem;", "Category" }
                    select { style: "{input_style}", value: "{new_category}",
                        onchange: move |e| new_category.set(e.value()),
                        option { value: "alpha", "Alpha (seeks excess return)" }
                        option { value: "risk_overlay", "Risk overlay (seeks risk reduction)" }
                    }
                }
                if let Some(list) = templates.read().as_ref() {
                    if !list.is_empty() {
                        div {
                            label { style: "display: block; font-size: 0.74rem; color: var(--text-muted); margin-bottom: 0.2rem;", "Start from a validated preset (optional)" }
                            select {
                                style: "{input_style}",
                                onchange: {
                                    let list = list.clone();
                                    move |e: Event<FormData>| {
                                        if let Some(tpl) = list.iter().find(|t| t.id == e.value()) {
                                            let envelope = json!({
                                                "symbol": "BTCUSDT",
                                                "timeframe": "1h",
                                                "bot": { "broker": "binance", "indicator_config": tpl.config.clone() },
                                            });
                                            new_config.set(serde_json::to_string_pretty(&envelope).unwrap_or_default());
                                            if new_name.read().trim().is_empty() {
                                                new_name.set(format!("My {}", tpl.name));
                                            }
                                        }
                                    }
                                },
                                option { value: "", "—" }
                                for t in list.iter() {
                                    option { value: "{t.id}", "{t.name}" }
                                }
                            }
                        }
                    }
                }
            }
            div {
                label { style: "display: block; font-size: 0.74rem; color: var(--text-muted); margin-bottom: 0.2rem;", "Economic rationale (why should this work?)" }
                input { style: "{input_style}", value: "{new_description}", placeholder: "e.g. Crowded funding gets faded; entry only when live flow disagrees with the crowd",
                    oninput: move |e| new_description.set(e.value()) }
            }
            div {
                label { style: "display: block; font-size: 0.74rem; color: var(--text-muted); margin-bottom: 0.2rem;",
                    "Config (the same envelope the bot form's advanced payload uses)"
                }
                textarea { style: "{input_style} min-height: 130px; font-family: monospace; resize: vertical;",
                    value: "{new_config}", placeholder: EXAMPLE_CONFIG,
                    oninput: move |e| new_config.set(e.value()) }
                span { style: "font-size: 0.72rem; color: var(--text-muted);",
                    "Changing this later resets the strategy to research — evidence is only valid for the exact config it was produced from."
                }
            }
            button {
                r#type: "button",
                style: "align-self: flex-start; padding: 0.5rem 1rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 700; font-size: 0.86rem; border: none; cursor: pointer;",
                disabled: *submitting.read(),
                onclick: move |_| {
                    let name = new_name.read().trim().to_string();
                    if name.is_empty() {
                        on_created.call(Err("Give the strategy a name.".to_string()));
                        return;
                    }
                    let config_raw = new_config.read().clone();
                    let config: Value = match serde_json::from_str(config_raw.trim()) {
                        Ok(v) => v,
                        Err(e) => {
                            on_created.call(Err(format!("Config is not valid JSON: {e}")));
                            return;
                        }
                    };
                    let description = new_description.read().trim().to_string();
                    let category = new_category.read().clone();
                    submitting.set(true);
                    let on_created = on_created;
                    spawn(async move {
                        let body = json!({
                            "name": name,
                            "description": if description.is_empty() { Value::Null } else { Value::String(description) },
                            "category": category,
                            "config": config,
                        });
                        match api_post::<Value>("/api/strategies", body).await {
                            Ok(_) => on_created.call(Ok(name)),
                            Err(e) => on_created.call(Err(e)),
                        }
                        submitting.set(false);
                    });
                },
                { if *submitting.read() { "Creating…" } else { "Create strategy" } }
            }
        }
    }
}
