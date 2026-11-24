//! Shared "Built-in strategy presets" surface — the curated, validated strategy
//! catalog (`/api/strategy-library`) rendered as ready-to-use preset cards,
//! plus the platform's transparency surfaces:
//!
//!   * evidence BADGES on every card (derived server-side from stored
//!     validation runs, with provenance in the tooltip),
//!   * the REJECTED research section — strategies we tested and killed,
//!     published with the evidence, and
//!   * the user's searchable RESEARCH LOG (dashboard context only).
//!
//! Used in two places so the logic lives once:
//!   * the public Trading Presets page, and
//!   * the dashboard "Strategies" workspace.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::components::bot_form::{
    LibraryNotesDto, RejectedStrategyDto, StrategyTemplateDto, fetch_strategy_library_full,
};
use crate::components::strategy_i18n::{localize_notes, localize_strategy};
use crate::i18n::{Language, t};

/// The catalog section: heading + intro + the preset grid, with proper
/// loading / couldn't-load / loaded states (use_resource: None = loading,
/// Some(empty) = loaded-but-empty, Some(list) = data). The rejected-research
/// section renders beneath the grid from the same fetch.
#[component]
pub fn BuiltInStrategiesSection(
    lang: Language,
    #[props(default)] on_use: Option<EventHandler<String>>,
) -> Element {
    let library = use_resource(|| async move { fetch_strategy_library_full().await });
    let in_dashboard = on_use.is_some();
    rsx! {
        section { style: "margin-top: 1rem;",
            div { style: "margin-bottom: 0.75rem;",
                h2 { style: "margin: 0; font-size: 1.25rem;", { t(lang, "strategy_preset.heading") } }
                p { style: "margin: 0.35rem 0 0; color: var(--text-muted); max-width: 70ch; font-size: 0.92rem;",
                    { t(lang, "strategy_preset.intro") }
                }
            }
            match library.read().as_ref() {
                None => rsx! {
                    p { style: "color: var(--text-muted); padding: 1rem 0; font-size: 0.9rem;",
                        { t(lang, "strategy_preset.loading") } }
                },
                Some((list, rejected, _)) if list.is_empty() => rsx! {
                    p { style: "color: var(--text-muted); padding: 1rem 0; font-size: 0.9rem;",
                        { t(lang, "strategy_preset.load_error") } }
                    RejectedResearchSection { rejected: rejected.clone() }
                },
                Some((list, rejected, notes)) => {
                    // Localize the backend (English) copy to the active language for
                    // display; id/config are preserved so apply behaviour is unchanged.
                    let items: Vec<StrategyTemplateDto> =
                        list.iter().map(|tpl| localize_strategy(lang, tpl)).collect();
                    let rejected = rejected.clone();
                    // Localize the two framing-note bodies to the active language
                    // (backend English is the source / en fallback).
                    let notes = localize_notes(lang, notes);
                    // Distinct families, in first-seen order, so we can group the
                    // grid into "Trend-following", "Mean-reversion", … sections.
                    let mut families: Vec<String> = Vec::new();
                    for it in &items {
                        if !it.family.is_empty() && !families.contains(&it.family) {
                            families.push(it.family.clone());
                        }
                    }
                    rsx! {
                        LibraryFramingNotes { lang: lang, notes: notes }
                        // One section per family; each renders its own preset grid.
                        for family in families.into_iter() {
                            {
                                let cards: Vec<StrategyTemplateDto> =
                                    items.iter().filter(|t| t.family == family).cloned().collect();
                                rsx! {
                                    section { style: "margin-top: 1.4rem;",
                                        h3 { style: "margin: 0 0 0.6rem; font-size: 1rem; color: var(--text-primary); border-bottom: 1px solid rgba(148,163,184,0.15); padding-bottom: 0.35rem;",
                                            "{family}" }
                                        div { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));",
                                            for tpl in cards.into_iter() {
                                                StrategyPresetCard { lang: lang, tpl: tpl, on_use: on_use }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Any preset without a family (older backend) still shows.
                        {
                            let orphans: Vec<StrategyTemplateDto> =
                                items.iter().filter(|t| t.family.is_empty()).cloned().collect();
                            if orphans.is_empty() {
                                rsx! {}
                            } else {
                                rsx! {
                                    div { style: "display: grid; gap: 1rem; margin-top: 1.4rem; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));",
                                        for tpl in orphans.into_iter() {
                                            StrategyPresetCard { lang: lang, tpl: tpl, on_use: on_use }
                                        }
                                    }
                                }
                            }
                        }
                        RejectedResearchSection { rejected: rejected }
                    }
                }
            }
            if in_dashboard {
                ResearchLogSection { lang: lang }
            }
        }
    }
}

/// The two always-shown framing notes above the grid: (1) these are situational
/// tools, not always-on edges — knowing WHEN to run each is the user's job; and
/// (2) the automatic regime filter LAGS and often switches too late. Both bodies
/// come from the backend (single source of truth); the titles are localized.
/// Renders nothing if the backend didn't send the notes (older backend).
#[component]
fn LibraryFramingNotes(lang: Language, notes: LibraryNotesDto) -> Element {
    if notes.situational.trim().is_empty() && notes.regime_filter.trim().is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.7rem; margin: 0.4rem 0 0.2rem;",
            if !notes.situational.trim().is_empty() {
                div { style: "border: 1px solid rgba(234,179,8,0.35); border-left: 3px solid #eab308; border-radius: 10px; background: rgba(234,179,8,0.06); padding: 0.8rem 1rem;",
                    p { style: "margin: 0 0 0.3rem; font-weight: 700; font-size: 0.9rem; color: #eab308;",
                        { format!("⚠️ {}", t(lang, "strategy_preset.situational_title")) } }
                    p { style: "margin: 0; font-size: 0.86rem; color: var(--text-secondary); line-height: 1.55;",
                        "{notes.situational}" }
                }
            }
            if !notes.regime_filter.trim().is_empty() {
                div { style: "border: 1px solid rgba(148,163,184,0.28); border-left: 3px solid #7dd3fc; border-radius: 10px; background: rgba(15,23,42,0.4); padding: 0.8rem 1rem;",
                    p { style: "margin: 0 0 0.3rem; font-weight: 700; font-size: 0.9rem; color: #7dd3fc;",
                        { format!("🕒 {}", t(lang, "strategy_preset.regime_note_title")) } }
                    p { style: "margin: 0; font-size: 0.86rem; color: var(--text-secondary); line-height: 1.55;",
                        "{notes.regime_filter}" }
                }
            }
        }
    }
}

/// One built-in validated strategy preset card. LEADS with when-to-turn-on /
/// when-to-turn-off and in-regime vs wrong-regime behaviour (these are
/// situational tools, so that — not an average gain — is the headline), then the
/// market it's for (category), how it makes money (summary), the honest downside
/// (caveat), its evidence badges, and a "Use this strategy" action.
#[component]
fn StrategyPresetCard(
    lang: Language,
    tpl: StrategyTemplateDto,
    #[props(default)] on_use: Option<EventHandler<String>>,
) -> Element {
    let use_href = format!("/dashboard?strategy={}", tpl.id);
    let card_btn_style = "margin-top: auto; align-self: flex-start; padding: 0.55rem 1rem; border-radius: 8px; background: #00b2fc; color: #02110b; font-weight: 600; text-decoration: none; font-size: 0.9rem; border: none; cursor: pointer;";
    // "Engine revalidated <date> · <verdict>" line, when a stored run exists.
    let revalidated_line = tpl.last_validated.as_ref().map(|lv| {
        let date = lv
            .get("created_at")
            .and_then(|v| v.as_str())
            .map(|s| s.chars().take(10).collect::<String>())
            .unwrap_or_default();
        let verdict = lv.get("verdict").and_then(|v| v.as_str()).unwrap_or("");
        let symbol = lv.get("symbol").and_then(|v| v.as_str()).unwrap_or("");
        format!("Engine revalidated {date} on {symbol} — {verdict}")
    });
    rsx! {
        div {
            style: "display: flex; flex-direction: column; gap: 0.6rem; padding: 1.1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45);",
            span { style: "align-self: flex-start; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; background: rgba(0, 178, 252, 0.084); border: 1px solid rgba(0, 178, 252, 0.28); color: #a6e1ff;",
                { format!("{} {}", t(lang, "strategy_preset.best_for_label"), tpl.category) } }
            div { style: "display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.4rem 0.5rem;",
                h3 { style: "margin: 0; font-size: 1.08rem; color: var(--text-primary);", "{tpl.name}" }
                // Listed without passing a validation gate (product decision).
                if tpl.status == "experimental" {
                    span {
                        title: match lang {
                            Language::PtBr => "Não passou no nosso teste de validação. Listada como estratégia experimental; leia os números antes de usar.",
                            Language::Es => "No pasó nuestra prueba de validación. Listada como estrategia experimental; lee los números antes de usarla.",
                            _ => "Did not pass our validation test. Listed as an experimental strategy; read the numbers before using it.",
                        },
                        style: "padding: 0.12rem 0.5rem; border-radius: 999px; font-size: 0.66rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; background: rgba(255,107,53,0.12); border: 1px solid rgba(255,107,53,0.5); color: #ff6b35; cursor: help; white-space: nowrap;",
                        { match lang { Language::PtBr => "Experimental · não validada", Language::Es => "Experimental · no validada", _ => "Experimental · not validated" } }
                    }
                }
                // Flagged parameter variant of a validated mechanism — never hidden.
                if tpl.is_variant {
                    span {
                        title: "A parameter tweak of a validated strategy — same mechanism, not separately walk-forward validated. Bot-only.",
                        style: "padding: 0.12rem 0.5rem; border-radius: 999px; font-size: 0.66rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; background: rgba(234,179,8,0.12); border: 1px solid rgba(234,179,8,0.5); color: #eab308; cursor: help; white-space: nowrap;",
                        { t(lang, "strategy_preset.variant_badge") }
                    }
                }
            }
            // Evidence badges. Earned = solid green ✓; unearned = muted ○.
            // Hover the chip for the evidence and its provenance — a badge
            // that can't say where it came from wouldn't be worth showing.
            if !tpl.badges.is_empty() {
                div { style: "display: flex; flex-wrap: wrap; gap: 0.35rem;",
                    for b in tpl.badges.iter() {
                        span {
                            title: "{b.detail}",
                            style: if b.earned {
                                "padding: 0.18rem 0.55rem; border-radius: 999px; font-size: 0.72rem; font-weight: 700; background: rgba(34,197,94,0.12); border: 1px solid rgba(34,197,94,0.45); color: #4ade80; cursor: help;"
                            } else {
                                "padding: 0.18rem 0.55rem; border-radius: 999px; font-size: 0.72rem; font-weight: 600; background: rgba(148,163,184,0.08); border: 1px solid rgba(148,163,184,0.25); color: var(--text-muted); cursor: help;"
                            },
                            { if b.earned { format!("✓ {}", b.label) } else { format!("○ {}", b.label) } }
                        }
                    }
                }
            }
            // ── HEADLINE: when to turn it on / off (situational tools). This is
            // the lead, in place of an average-gain number, because none of these
            // are meant to run always-on. Only rendered when the backend supplies
            // the fields (older backends fall back to the summary below).
            if !tpl.best_when.is_empty() || !tpl.avoid_when.is_empty() {
                div { style: "display: flex; flex-direction: column; gap: 0.45rem; padding: 0.6rem 0.7rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 10px; background: rgba(2,6,23,0.35);",
                    if !tpl.best_when.is_empty() {
                        div {
                            span { style: "display:block; font-size: 0.72rem; font-weight: 700; color: #4ade80; margin-bottom: 0.1rem;", { t(lang, "strategy_preset.when_to_use") } }
                            p { style: "margin: 0; font-size: 0.86rem; color: var(--text-secondary); line-height: 1.5;", "{tpl.best_when}" }
                        }
                    }
                    if !tpl.avoid_when.is_empty() {
                        div {
                            span { style: "display:block; font-size: 0.72rem; font-weight: 700; color: #f87171; margin-bottom: 0.1rem;", { t(lang, "strategy_preset.when_to_avoid") } }
                            p { style: "margin: 0; font-size: 0.86rem; color: var(--text-secondary); line-height: 1.5;", "{tpl.avoid_when}" }
                        }
                    }
                }
            }
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", { t(lang, "strategy_preset.how_it_profits") } }
                p { style: "margin: 0; font-size: 0.9rem; color: var(--text-secondary); line-height: 1.55;", "{tpl.in_regime}" }
            }
            div {
                span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.15rem;", { t(lang, "strategy_preset.when_it_lags") } }
                p { style: "margin: 0; font-size: 0.86rem; color: var(--text-muted); font-style: italic; line-height: 1.5;", "{tpl.honest_caveat}" }
            }
            // How it performed in the walk-forward tests.
            if !tpl.metrics.is_empty() {
                div { style: "border-top: 1px solid rgba(148,163,184,0.15); padding-top: 0.5rem; display: flex; flex-direction: column; gap: 0.25rem;",
                    span { style: "display:block; font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.03em; color: var(--text-muted); margin-bottom: 0.1rem;", { t(lang, "strategy_preset.test_results") } }
                    for stat in tpl.metrics.iter() {
                        div { style: "display: flex; justify-content: space-between; gap: 0.6rem; font-size: 0.82rem;",
                            span { style: "color: var(--text-muted);", "{stat.label}" }
                            span { style: "color: var(--text-secondary); text-align: right; font-weight: 600;", "{stat.value}" }
                        }
                    }
                }
            }
            p { style: "margin: 0; font-size: 0.78rem; color: var(--text-muted);", { t(lang, "strategy_preset.benchmark_note") } }
            if tpl.id == "drawdown_shield" {
                p { style: "margin: 0; font-size: 0.78rem; color: #eab308;", { t(lang, "strategy_preset.paper_first") } }
            }
            details { style: "font-size: 0.72rem; color: var(--text-muted);",
                summary { style: "cursor: pointer;", { t(lang, "strategy_preset.evidence_details") } }
                p { style: "margin: 0.3rem 0;", "{tpl.validation}" }
            }
            if let Some(line) = revalidated_line {
                span { style: "font-size: 0.72rem; color: #7dd3fc;", "{line}" }
            }
            match on_use {
                Some(handler) => {
                    let id = tpl.id.clone();
                    rsx! {
                        button {
                            r#type: "button",
                            style: "{card_btn_style}",
                            onclick: move |_| handler.call(id.clone()),
                            { t(lang, "strategy_preset.use") } " →"
                        }
                    }
                }
                None => rsx! {
                    a { href: "{use_href}", style: "{card_btn_style}", { t(lang, "strategy_preset.use") } " →" }
                }
            }
        }
    }
}

/// The rejection log: strategy families we tested and killed, with evidence.
/// Deliberately public and prominent-but-collapsed — the validated set above
/// only means something next to the graveyard.
#[component]
fn RejectedResearchSection(rejected: Vec<RejectedStrategyDto>) -> Element {
    if rejected.is_empty() {
        return rsx! {};
    }
    rsx! {
        details { style: "margin-top: 1.4rem; border: 1px solid rgba(239,68,68,0.25); border-radius: 12px; background: rgba(15,23,42,0.45); padding: 0.9rem 1.1rem;",
            summary { style: "cursor: pointer; font-weight: 700; color: var(--text-primary); font-size: 1rem;",
                { format!("What we tested and rejected ({})", rejected.len()) }
                span { style: "display: block; font-weight: 400; color: var(--text-muted); font-size: 0.84rem; margin-top: 0.2rem;",
                    "Rejected research is published with its evidence. If it isn't in the catalog above, this is usually why."
                }
            }
            div { style: "display: grid; gap: 0.9rem; margin-top: 1rem; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));",
                for r in rejected.iter() {
                    div { style: "display: flex; flex-direction: column; gap: 0.45rem; padding: 0.95rem; border: 1px solid rgba(148,163,184,0.16); border-radius: 10px; background: rgba(2,6,23,0.35);",
                        div { style: "display: flex; justify-content: space-between; align-items: baseline; gap: 0.6rem;",
                            h4 { style: "margin: 0; font-size: 0.95rem; color: var(--text-primary);", "{r.name}" }
                            span { style: "padding: 0.15rem 0.5rem; border-radius: 999px; font-size: 0.68rem; font-weight: 800; letter-spacing: 0.05em; color: #ef4444; border: 1px solid rgba(239,68,68,0.45); background: rgba(239,68,68,0.1); white-space: nowrap;",
                                "REJECTED" }
                        }
                        p { style: "margin: 0; font-size: 0.82rem; color: var(--text-secondary); line-height: 1.5;", "{r.reason}" }
                        p { style: "margin: 0; font-size: 0.76rem; color: var(--text-muted); line-height: 1.45;",
                            span { style: "font-weight: 700;", "Evidence: " }
                            "{r.evidence}"
                        }
                        if let Some(pivot) = r.pivot.as_ref() {
                            p { style: "margin: 0; font-size: 0.76rem; color: #4ade80; line-height: 1.45;",
                                span { style: "font-weight: 700;", "Where it led: " }
                                "{pivot}"
                            }
                        }
                        span { style: "font-size: 0.7rem; color: var(--text-muted);", "Study concluded {r.tested_at}" }
                    }
                }
            }
        }
    }
}

// ─────────────────────────── research log ───────────────────────────

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct ResearchLogEntryDto {
    run_id: String,
    strategy_id: String,
    strategy_name: String,
    #[serde(default)]
    strategy_status: String,
    kind: String,
    verdict: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    timeframe: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct ResearchLogResponse {
    #[serde(default)]
    entries: Vec<ResearchLogEntryDto>,
    #[serde(default)]
    truncated: bool,
}

#[cfg(target_arch = "wasm32")]
async fn fetch_research_log(query: String) -> ResearchLogResponse {
    let path = if query.trim().is_empty() {
        "/api/research-log".to_string()
    } else {
        format!(
            "/api/research-log?q={}",
            String::from(js_sys::encode_uri_component(query.trim()))
        )
    };
    crate::utils::grpc_proxy::grpc_json::<ResearchLogResponse>("GET", &path, None)
        .await
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_research_log(_query: String) -> ResearchLogResponse {
    ResearchLogResponse::default()
}

/// The user's searchable research log: every stored validation run across
/// their strategies, kept-or-killed alike. Hidden entirely when the user has
/// no strategy runs yet (or isn't signed in).
#[component]
fn ResearchLogSection(lang: Language) -> Element {
    let mut query = use_signal(String::new);
    let log = use_resource(move || {
        let q = query.read().clone();
        async move { fetch_research_log(q).await }
    });
    let data = log.read().clone().unwrap_or_default();
    let has_any = !data.entries.is_empty() || !query.read().is_empty();
    if !has_any {
        return rsx! {};
    }
    rsx! {
        section { style: "margin-top: 1.4rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.45); padding: 1rem 1.1rem;",
            div { style: "display: flex; justify-content: space-between; align-items: center; gap: 0.8rem; flex-wrap: wrap;",
                div {
                    h3 { style: "margin: 0; font-size: 1.05rem; color: var(--text-primary);", "Research log" }
                    p { style: "margin: 0.2rem 0 0; color: var(--text-muted); font-size: 0.82rem;",
                        "Every validation run across your strategies — rejections included. Nothing here is ever deleted."
                    }
                }
                input {
                    style: "max-width: 240px; padding: 0.45rem 0.7rem; border-radius: 8px; border: 1px solid rgba(148,163,184,0.3); background: rgba(2,6,23,0.5); color: var(--text-primary); font-size: 0.85rem;",
                    placeholder: "Search name, verdict, symbol…",
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
            }
            if data.entries.is_empty() {
                p { style: "color: var(--text-muted); font-size: 0.84rem; margin: 0.8rem 0 0;", "No runs match." }
            } else {
                div { style: "display: flex; flex-direction: column; gap: 0.45rem; margin-top: 0.9rem;",
                    for e in data.entries.iter().take(30) {
                        div { style: "display: flex; justify-content: space-between; gap: 0.7rem; align-items: baseline; padding: 0.55rem 0.7rem; border-radius: 9px; background: rgba(2,6,23,0.35); font-size: 0.82rem;",
                            div { style: "display: flex; flex-direction: column; gap: 0.1rem; min-width: 0;",
                                span { style: "color: var(--text-primary); font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                                    "{e.strategy_name}"
                                }
                                span { style: "color: var(--text-muted); font-size: 0.74rem;",
                                    { format!("{} · {} {} · {}", e.kind.replace('_', "-"), e.symbol, e.timeframe, e.created_at.chars().take(10).collect::<String>()) }
                                }
                            }
                            span {
                                style: match e.verdict.as_str() {
                                    "APPROVED" | "Validated" => "color: #4ade80; font-weight: 800; white-space: nowrap;",
                                    "REJECTED" | "Likely no edge" => "color: #ef4444; font-weight: 800; white-space: nowrap;",
                                    _ => "color: #eab308; font-weight: 800; white-space: nowrap;",
                                },
                                "{e.verdict}"
                            }
                        }
                    }
                }
                if data.truncated {
                    p { style: "color: var(--text-muted); font-size: 0.74rem; margin: 0.5rem 0 0;",
                        "Log truncated — narrow the search to see older runs."
                    }
                }
            }
        }
    }
}
