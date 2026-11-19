// Agon risk desk panel (dashboard → Operations → Risk management, and the
// Arbitrage page's account section).
//
// Everything the user can choose about Agon lives here:
//   GET/PUT    /api/agon/prefs        on/off, shadow, ceiling, sizes, kinds, sources, products
//   GET/PUT/DELETE /api/agon/alerts   Discord / Slack / Telegram alert channel
//   POST       /api/agon/alerts/test  send a test message
//   GET        /api/agon/events       recent events with evidence, debate and "your ruling"
//   GET        /api/agon/reductions   level 4–5 actions on the user's bots (live or shadow)
//   GET        /api/agon/scorecard    whether position actions are unlocked, and why not
//
// Text is local to this component (en / pt-br / es) so the shared i18n tables
// are untouched.

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::i18n::Language;
use crate::utils::http::{rest_json, rest_text};

fn tx(lang: Language, en: &'static str, pt: &'static str, es: &'static str) -> &'static str {
    match lang {
        Language::EnUs => en,
        Language::PtBr => pt,
        Language::Es => es,
    }
}

const LEVELS: [&str; 5] = ["alert", "cut_size", "block_entries", "reduce_positions", "flatten"];
const KINDS: [&str; 11] = [
    "withdrawals_halted", "deposits_halted", "exchange_outage", "stablecoin_depeg", "exploit", "delisting",
    "regulatory_action", "insolvency_rumor", "token_unlock", "governance_proposal", "other",
];
const SOURCES: [&str; 8] = [
    "exchange_api", "order_book", "on_chain", "exchange_announcement", "status_page", "governance", "news_wire", "social",
];

fn level_label(lang: Language, l: &str) -> &'static str {
    match l {
        "alert" => tx(lang, "1 · Alert only", "1 · Só avisar", "1 · Solo avisar"),
        "cut_size" => tx(lang, "2 · Smaller new entries", "2 · Entradas novas menores", "2 · Entradas nuevas más pequeñas"),
        "block_entries" => tx(lang, "3 · Hold new entries", "3 · Segurar entradas novas", "3 · Retener entradas nuevas"),
        "reduce_positions" => tx(lang, "4 · Close part of positions", "4 · Fechar parte das posições", "4 · Cerrar parte de las posiciones"),
        "flatten" => tx(lang, "5 · Close positions", "5 · Fechar posições", "5 · Cerrar posiciones"),
        _ => "—",
    }
}

fn kind_label(lang: Language, k: &str) -> &'static str {
    match k {
        "withdrawals_halted" => tx(lang, "Withdrawals halted", "Saques suspensos", "Retiros suspendidos"),
        "deposits_halted" => tx(lang, "Deposits halted", "Depósitos suspensos", "Depósitos suspendidos"),
        "exchange_outage" => tx(lang, "Exchange outage", "Corretora fora do ar", "Exchange caído"),
        "stablecoin_depeg" => tx(lang, "Stablecoin off peg", "Stablecoin fora da paridade", "Stablecoin fuera de paridad"),
        "exploit" => tx(lang, "Hack or exploit", "Hack ou exploit", "Hackeo o exploit"),
        "delisting" => tx(lang, "Delisting", "Deslistagem", "Exclusión de listado"),
        "regulatory_action" => tx(lang, "Regulatory action", "Ação regulatória", "Acción regulatoria"),
        "insolvency_rumor" => tx(lang, "Insolvency concerns", "Suspeita de insolvência", "Sospecha de insolvencia"),
        "token_unlock" => tx(lang, "Token unlock", "Desbloqueio de tokens", "Desbloqueo de tokens"),
        "governance_proposal" => tx(lang, "Governance vote", "Votação de governança", "Votación de gobernanza"),
        _ => tx(lang, "Other", "Outro", "Otro"),
    }
}

fn source_label(lang: Language, s: &str) -> &'static str {
    match s {
        "exchange_api" => tx(lang, "Exchange API (hard)", "API da corretora (forte)", "API del exchange (fuerte)"),
        "order_book" => tx(lang, "Order-book prices (hard)", "Preços do livro (forte)", "Precios del libro (fuerte)"),
        "on_chain" => tx(lang, "On-chain data (hard)", "Dados on-chain (forte)", "Datos on-chain (fuerte)"),
        "exchange_announcement" => tx(lang, "Exchange announcements (hard)", "Anúncios da corretora (forte)", "Anuncios del exchange (fuerte)"),
        "status_page" => tx(lang, "Status pages (hard)", "Páginas de status (forte)", "Páginas de estado (fuerte)"),
        "governance" => tx(lang, "Governance forums (soft)", "Fóruns de governança (fraca)", "Foros de gobernanza (débil)"),
        "news_wire" => tx(lang, "News sites (soft)", "Sites de notícias (fraca)", "Sitios de noticias (débil)"),
        "social" => tx(lang, "X / social posts (soft)", "X / redes sociais (fraca)", "X / redes sociales (débil)"),
        _ => "—",
    }
}

// ---------------------------------------------------------------------------
// Wire types (loose where the backend sends decimals as strings)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
struct Prefs {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    shadow_only: bool,
    #[serde(default)]
    max_level: String,
    #[serde(default)]
    size_mult: Value,
    #[serde(default)]
    reduce_fraction: Value,
    #[serde(default)]
    default_ttl_minutes: i64,
    #[serde(default)]
    ignored_kinds: Vec<String>,
    #[serde(default)]
    ignored_sources: Vec<String>,
    #[serde(default)]
    apply_to_bots: bool,
    #[serde(default)]
    apply_to_arbitrage: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct PrefsView {
    saved: Prefs,
    #[serde(default)]
    effective_max_level: String,
    #[serde(default)]
    position_actions_unlocked: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct AlertView {
    #[serde(default)]
    configured: bool,
    #[serde(default)]
    channel: Option<String>,
    #[serde(default)]
    target_masked: Option<String>,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    min_level: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct EvidenceView {
    #[serde(default)]
    source: String,
    #[serde(default)]
    origin: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    observed_at: String,
    #[serde(default)]
    summary: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ProposalView {
    #[serde(default)]
    level: String,
    #[serde(default)]
    rationale: String,
    #[serde(default)]
    skeptic_case: Option<String>,
    #[serde(default)]
    proposer: String,
    #[serde(default)]
    decided_at: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct RulingView {
    #[serde(default)]
    granted: Option<String>,
    #[serde(default)]
    executed: bool,
    #[serde(default)]
    expires_at: String,
    #[serde(default)]
    reasons: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct EventView {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    first_observed_at: String,
    #[serde(default)]
    resolved_at: Option<String>,
    #[serde(default)]
    evidence: Vec<EvidenceView>,
    #[serde(default)]
    proposals: Vec<ProposalView>,
    #[serde(default)]
    your_ruling: Option<RulingView>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ReductionView {
    #[serde(default)]
    fraction: Value,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    at: String,
    #[serde(default)]
    title: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct HorizonStats {
    #[serde(default)]
    horizon_minutes: i64,
    #[serde(default)]
    settled: usize,
    #[serde(default)]
    helped: usize,
    #[serde(default)]
    hurt: usize,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct Scorecard {
    #[serde(default)]
    position_calls: Vec<HorizonStats>,
    #[serde(default)]
    min_samples: usize,
    #[serde(default)]
    position_actions_unlocked: bool,
    #[serde(default)]
    reasons: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ScorecardView {
    #[serde(default)]
    scorecard: Scorecard,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn frac_to_pct(v: &Value) -> String {
    let f = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }
    .unwrap_or(0.5);
    format!("{}", (f * 100.0).round())
}

fn pct_to_frac(s: &str) -> Result<String, ()> {
    let p: f64 = s.trim().parse().map_err(|_| ())?;
    if !(1.0..=100.0).contains(&p) {
        return Err(());
    }
    Ok(format!("{}", p / 100.0))
}

fn short_time(iso: &str) -> String {
    iso.get(0..16).map(|s| s.replace('T', " ")).unwrap_or_else(|| iso.to_string())
}

fn toggle(list: &mut Vec<String>, item: &str, include: bool) {
    list.retain(|x| x != item);
    if include {
        list.push(item.to_string());
    }
}

const MUTED: &str = "color: rgba(148,163,184,0.7); font-size: 0.8rem;";
const ROW: &str = "display: flex; gap: 0.5rem; align-items: center; margin: 0.35rem 0; color: rgba(226,232,240,0.9); font-size: 0.85rem;";
const BOX: &str = "border: 1px solid rgba(255,255,255,0.06); border-radius: 8px; padding: 0.75rem; margin-top: 0.8rem;";

#[component]
pub fn AgonRiskDeskPanel(lang: Language) -> Element {
    let language = lang;
    let mut prefs = use_signal(Prefs::default);
    let mut view = use_signal(PrefsView::default);
    let mut size_pct = use_signal(|| "50".to_string());
    let mut reduce_pct = use_signal(|| "50".to_string());
    let mut ttl = use_signal(|| "360".to_string());
    let mut status = use_signal(|| Option::<String>::None);
    let mut loaded = use_signal(|| false);

    let mut alert = use_signal(AlertView::default);
    let mut alert_channel = use_signal(|| "discord".to_string());
    let mut alert_target = use_signal(String::new);
    let mut alert_scope = use_signal(|| "my_markets".to_string());
    let mut alert_min = use_signal(|| "alert".to_string());
    let mut alert_status = use_signal(|| Option::<String>::None);

    let mut events = use_signal(Vec::<EventView>::new);
    let mut reductions = use_signal(Vec::<ReductionView>::new);
    let mut score = use_signal(ScorecardView::default);
    let mut open_event = use_signal(|| Option::<String>::None);

    let load_all = move || {
        spawn(async move {
            match rest_json::<PrefsView>("GET", "/api/agon/prefs", None).await {
                Ok(v) => {
                    size_pct.set(frac_to_pct(&v.saved.size_mult));
                    reduce_pct.set(frac_to_pct(&v.saved.reduce_fraction));
                    ttl.set(v.saved.default_ttl_minutes.to_string());
                    prefs.set(v.saved.clone());
                    view.set(v);
                    loaded.set(true);
                }
                Err(e) => status.set(Some(e)),
            }
            if let Ok(a) = rest_json::<AlertView>("GET", "/api/agon/alerts", None).await {
                if let Some(c) = &a.channel {
                    alert_channel.set(c.clone());
                }
                if !a.scope.is_empty() {
                    alert_scope.set(a.scope.clone());
                }
                if !a.min_level.is_empty() {
                    alert_min.set(a.min_level.clone());
                }
                alert.set(a);
            }
            if let Ok(ev) = rest_json::<Vec<EventView>>("GET", "/api/agon/events?days=7&limit=30", None).await {
                events.set(ev);
            }
            if let Ok(r) = rest_json::<Vec<ReductionView>>("GET", "/api/agon/reductions", None).await {
                reductions.set(r);
            }
            if let Ok(s) = rest_json::<ScorecardView>("GET", "/api/agon/scorecard", None).await {
                score.set(s);
            }
        });
    };

    use_effect(move || {
        let load_all = load_all;
        load_all();
    });

    let save = move |_| {
        let mut p = prefs.read().clone();
        let (Ok(size), Ok(reduce)) = (pct_to_frac(&size_pct.read()), pct_to_frac(&reduce_pct.read())) else {
            status.set(Some(tx(language, "Percentages must be between 1 and 100.", "As porcentagens devem ficar entre 1 e 100.", "Los porcentajes deben estar entre 1 y 100.").into()));
            return;
        };
        let Ok(minutes) = ttl.read().trim().parse::<i64>() else {
            status.set(Some(tx(language, "Duration must be a number of minutes.", "A duração deve ser em minutos.", "La duración debe ser en minutos.").into()));
            return;
        };
        p.size_mult = Value::String(size);
        p.reduce_fraction = Value::String(reduce);
        p.default_ttl_minutes = minutes.clamp(15, 1440);
        status.set(Some(tx(language, "Saving…", "Salvando…", "Guardando…").into()));
        spawn(async move {
            let body = serde_json::to_string(&p).unwrap_or_default();
            match rest_json::<PrefsView>("PUT", "/api/agon/prefs", Some(body)).await {
                Ok(v) => {
                    prefs.set(v.saved.clone());
                    view.set(v);
                    status.set(Some(tx(language, "Saved.", "Salvo.", "Guardado.").into()));
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let save_alert = move |_| {
        let body = json!({
            "channel": alert_channel.read().clone(),
            "target": alert_target.read().clone(),
            "scope": alert_scope.read().clone(),
            "min_level": alert_min.read().clone(),
        });
        alert_status.set(Some(tx(language, "Saving…", "Salvando…", "Guardando…").into()));
        spawn(async move {
            match rest_json::<AlertView>("PUT", "/api/agon/alerts", Some(body.to_string())).await {
                Ok(a) => {
                    alert.set(a);
                    alert_target.set(String::new());
                    alert_status.set(Some(tx(language, "Alert channel saved.", "Canal de alerta salvo.", "Canal de alertas guardado.").into()));
                }
                Err(e) => alert_status.set(Some(e)),
            }
        });
    };

    let test_alert = move |_| {
        alert_status.set(Some(tx(language, "Sending test…", "Enviando teste…", "Enviando prueba…").into()));
        spawn(async move {
            match rest_text("POST", "/api/agon/alerts/test", Some("{}".into())).await {
                Ok(_) => alert_status.set(Some(tx(language, "Test sent. Check your channel.", "Teste enviado. Confira seu canal.", "Prueba enviada. Revisa tu canal.").into())),
                Err(e) => alert_status.set(Some(e)),
            }
        });
    };

    let remove_alert = move |_| {
        spawn(async move {
            if rest_text("DELETE", "/api/agon/alerts", None).await.is_ok() {
                alert.set(AlertView::default());
                alert_status.set(Some(tx(language, "Alert channel removed.", "Canal de alerta removido.", "Canal de alertas eliminado.").into()));
            }
        });
    };

    let p = prefs.read().clone();
    let v = view.read().clone();
    let sc = score.read().scorecard.clone();
    let day = sc.position_calls.iter().find(|h| h.horizon_minutes == 1440).cloned().unwrap_or_default();
    let target_placeholder = match alert_channel.read().as_str() {
        "slack" => "https://hooks.slack.com/services/…",
        "telegram" => "123456:ABC…|chat id",
        _ => "https://discord.com/api/webhooks/…",
    };

    rsx! {
        div { class: "dex-indicator-panel",
            div { class: "dex-section-title", { tx(language, "Agon risk desk", "Mesa de risco Agon", "Mesa de riesgo Agon") } }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.83rem; margin: 0 0 0.6rem;",
                { tx(language,
                    "Agon watches exchanges, stablecoins, news, governance and X, and can only reduce your risk: it never opens, adds to or re-levers a position. Every call is scored later against doing nothing.",
                    "O Agon acompanha corretoras, stablecoins, notícias, governança e o X, e só pode reduzir o seu risco: nunca abre, aumenta ou alavanca uma posição. Cada decisão é avaliada depois contra não fazer nada.",
                    "Agon vigila exchanges, stablecoins, noticias, gobernanza y X, y solo puede reducir tu riesgo: nunca abre, aumenta ni apalanca una posición. Cada decisión se evalúa después contra no hacer nada.") }
            }

            if !*loaded.read() {
                div { style: MUTED, { tx(language, "Loading…", "Carregando…", "Cargando…") } }
            }

            // ---- Status ----
            div { style: "display: flex; flex-wrap: wrap; gap: 0.5rem; margin-bottom: 0.4rem;",
                span { class: "bot-form-chip",
                    if !p.enabled { { tx(language, "Off", "Desligado", "Apagado") } }
                    else if p.shadow_only { { tx(language, "Shadow mode: watching, not acting", "Modo sombra: observa, não age", "Modo sombra: observa, no actúa") } }
                    else { { tx(language, "Live", "Ativo", "Activo") } }
                }
                span { class: "bot-form-chip",
                    { tx(language, "Strongest action in force: ", "Ação mais forte em vigor: ", "Acción más fuerte vigente: ") }
                    { level_label(language, &v.effective_max_level) }
                }
            }
            if !v.position_actions_unlocked {
                p { style: MUTED,
                    { tx(language,
                        "Closing positions (levels 4–5) is locked for everyone until Agon's past calls prove sound. Progress: ",
                        "Fechar posições (níveis 4–5) está bloqueado para todos até as decisões passadas do Agon se provarem boas. Progresso: ",
                        "Cerrar posiciones (niveles 4–5) está bloqueado para todos hasta que las decisiones pasadas de Agon demuestren ser buenas. Progreso: ") }
                    "{day.settled} / {sc.min_samples} · ✓ {day.helped} · ✗ {day.hurt}"
                }
            }

            // ---- Settings ----
            div { style: BOX,
                div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "Your settings", "Suas configurações", "Tu configuración") } }
                label { style: ROW,
                    input { r#type: "checkbox", checked: p.enabled,
                        oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.enabled = c); } }
                    span { { tx(language, "Use Agon on my account", "Usar o Agon na minha conta", "Usar Agon en mi cuenta") } }
                }
                label { style: ROW,
                    input { r#type: "checkbox", checked: p.shadow_only,
                        oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.shadow_only = c); } }
                    span { { tx(language, "Shadow mode: only record what Agon would do", "Modo sombra: só registrar o que o Agon faria", "Modo sombra: solo registrar lo que Agon haría") } }
                }
                label { style: ROW,
                    input { r#type: "checkbox", checked: p.apply_to_bots,
                        oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.apply_to_bots = c); } }
                    span { { tx(language, "Apply to my trading bots", "Aplicar aos meus robôs", "Aplicar a mis bots") } }
                }
                label { style: ROW,
                    input { r#type: "checkbox", checked: p.apply_to_arbitrage,
                        oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.apply_to_arbitrage = c); } }
                    span { { tx(language, "Apply to my Arbitrage Terminal carry positions", "Aplicar às minhas posições de carry no Terminal de Arbitragem", "Aplicar a mis posiciones de carry en la Terminal de Arbitraje") } }
                }

                div { class: "dex-form-grid", style: "margin-top: 0.6rem;",
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Strongest action Agon may take", "Ação mais forte que o Agon pode tomar", "Acción más fuerte que Agon puede tomar") } }
                        select { class: "dex-form-control", value: "{p.max_level}",
                            onchange: move |e: FormEvent| { let v = e.value(); prefs.with_mut(|p| p.max_level = v); },
                            for l in LEVELS {
                                option { value: "{l}", selected: p.max_level == l, { level_label(language, l) } }
                            }
                        }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "New-entry size under level 2 (%)", "Tamanho da entrada no nível 2 (%)", "Tamaño de entrada en nivel 2 (%)") } }
                        input { class: "dex-form-control", r#type: "number", min: "1", max: "100", value: "{size_pct}",
                            oninput: move |e: FormEvent| size_pct.set(e.value()) }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Share closed under level 4 (%)", "Parte fechada no nível 4 (%)", "Parte cerrada en nivel 4 (%)") } }
                        input { class: "dex-form-control", r#type: "number", min: "1", max: "100", value: "{reduce_pct}",
                            oninput: move |e: FormEvent| reduce_pct.set(e.value()) }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "How long an action lasts (minutes, 15–1440)", "Quanto dura uma ação (minutos, 15–1440)", "Cuánto dura una acción (minutos, 15–1440)") } }
                        input { class: "dex-form-control", r#type: "number", min: "15", max: "1440", value: "{ttl}",
                            oninput: move |e: FormEvent| ttl.set(e.value()) }
                    }
                }

                div { style: "margin-top: 0.7rem;",
                    div { style: MUTED, { tx(language, "Act on these events:", "Agir nestes eventos:", "Actuar en estos eventos:") } }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 0 1rem;",
                        for k in KINDS {
                            label { style: ROW,
                                input { r#type: "checkbox", checked: !p.ignored_kinds.iter().any(|x| x == k),
                                    oninput: move |e: FormEvent| { let on = e.value() == "true"; prefs.with_mut(|p| toggle(&mut p.ignored_kinds, k, !on)); } }
                                span { { kind_label(language, k) } }
                            }
                        }
                    }
                }
                div { style: "margin-top: 0.5rem;",
                    div { style: MUTED, { tx(language, "Trust these sources (unticked ones never count toward your actions):", "Confiar nestas fontes (as desmarcadas nunca contam para suas ações):", "Confiar en estas fuentes (las desmarcadas nunca cuentan para tus acciones):") } }
                    div { style: "display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 0 1rem;",
                        for s in SOURCES {
                            label { style: ROW,
                                input { r#type: "checkbox", checked: !p.ignored_sources.iter().any(|x| x == s),
                                    oninput: move |e: FormEvent| { let on = e.value() == "true"; prefs.with_mut(|p| toggle(&mut p.ignored_sources, s, !on)); } }
                                span { { source_label(language, s) } }
                            }
                        }
                    }
                }
                div { style: "display: flex; gap: 0.6rem; align-items: center; margin-top: 0.7rem;",
                    button { r#type: "button", class: "dex-workspace-tab active", onclick: save,
                        { tx(language, "Save settings", "Salvar configurações", "Guardar configuración") } }
                    if let Some(msg) = status.read().clone() { span { style: MUTED, "{msg}" } }
                }
            }

            // ---- Alerts ----
            div { style: BOX,
                div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "Alerts", "Alertas", "Alertas") } }
                p { style: MUTED,
                    if let Some(m) = alert.read().target_masked.clone() {
                        { tx(language, "Sending to: ", "Enviando para: ", "Enviando a: ") } "{m}"
                    } else {
                        { tx(language, "No channel yet. Events still appear below.", "Nenhum canal ainda. Os eventos continuam aparecendo abaixo.", "Aún no hay canal. Los eventos siguen apareciendo abajo.") }
                    }
                }
                div { class: "dex-form-grid",
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Channel", "Canal", "Canal") } }
                        select { class: "dex-form-control", value: "{alert_channel}",
                            onchange: move |e: FormEvent| alert_channel.set(e.value()),
                            option { value: "discord", "Discord" }
                            option { value: "slack", "Slack" }
                            option { value: "telegram", "Telegram" }
                        }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Webhook URL, or Telegram bot token|chat id", "URL do webhook, ou token do bot do Telegram|chat id", "URL del webhook, o token del bot de Telegram|chat id") } }
                        input { class: "dex-form-control", r#type: "password", placeholder: "{target_placeholder}", value: "{alert_target}",
                            oninput: move |e: FormEvent| alert_target.set(e.value()) }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Which events", "Quais eventos", "Qué eventos") } }
                        select { class: "dex-form-control", value: "{alert_scope}",
                            onchange: move |e: FormEvent| alert_scope.set(e.value()),
                            option { value: "my_markets", { tx(language, "Only exchanges and coins my bots trade", "Só corretoras e moedas dos meus robôs", "Solo exchanges y monedas de mis bots") } }
                            option { value: "all", { tx(language, "Everything", "Tudo", "Todo") } }
                        }
                    }
                    label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                        span { style: MUTED, { tx(language, "Only when the action for me is at least", "Só quando a ação para mim for pelo menos", "Solo cuando la acción para mí sea al menos") } }
                        select { class: "dex-form-control", value: "{alert_min}",
                            onchange: move |e: FormEvent| alert_min.set(e.value()),
                            for l in LEVELS { option { value: "{l}", selected: *alert_min.read() == l, { level_label(language, l) } } }
                        }
                    }
                }
                div { style: "display: flex; gap: 0.6rem; align-items: center; margin-top: 0.6rem; flex-wrap: wrap;",
                    button { r#type: "button", class: "dex-workspace-tab active", onclick: save_alert,
                        { tx(language, "Save channel", "Salvar canal", "Guardar canal") } }
                    if alert.read().configured {
                        button { r#type: "button", class: "dex-workspace-tab", onclick: test_alert,
                            { tx(language, "Send test", "Enviar teste", "Enviar prueba") } }
                        button { r#type: "button", class: "dex-workspace-tab", onclick: remove_alert,
                            { tx(language, "Remove", "Remover", "Eliminar") } }
                    }
                    if let Some(msg) = alert_status.read().clone() { span { style: MUTED, "{msg}" } }
                }
            }

            AgonStrategistSection { lang: language }

            AgonTraderSection { lang: language }

            AgonValueSection { lang: language }

            // ---- Recent events ----
            div { style: BOX,
                div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "Last 7 days", "Últimos 7 dias", "Últimos 7 días") } }
                if events.read().is_empty() {
                    p { style: MUTED, { tx(language, "Nothing flagged.", "Nada sinalizado.", "Nada señalado.") } }
                }
                for ev in events.read().iter().cloned() {
                    {
                        let id = ev.id.clone();
                        let is_open = open_event.read().as_deref() == Some(id.as_str());
                        let ruling = ev.your_ruling.clone().unwrap_or_default();
                        let granted = ruling.granted.clone().unwrap_or_default();
                        rsx! {
                            div { key: "{id}", style: "padding: 0.5rem 0; border-bottom: 1px solid rgba(255,255,255,0.04);",
                                div { style: "display: flex; justify-content: space-between; gap: 0.5rem; cursor: pointer;",
                                    onclick: move |_| {
                                        let id = id.clone();
                                        open_event.with_mut(|o| *o = if o.as_deref() == Some(id.as_str()) { None } else { Some(id) });
                                    },
                                    span { style: "color: #e2e8f0; font-size: 0.86rem;",
                                        "{ev.title}"
                                        if ev.resolved_at.is_some() { span { style: MUTED, { tx(language, " · resolved", " · resolvido", " · resuelto") } } }
                                    }
                                    span { style: MUTED, { kind_label(language, &ev.kind) } " · " "{short_time(&ev.first_observed_at)}" }
                                }
                                div { style: MUTED,
                                    { tx(language, "For you: ", "Para você: ", "Para ti: ") }
                                    if granted.is_empty() { "—" } else { { level_label(language, &granted) } }
                                    if !granted.is_empty() && !ruling.executed { { tx(language, " (shadow, not applied)", " (sombra, não aplicado)", " (sombra, no aplicado)") } }
                                }
                                if is_open {
                                    div { style: "margin-top: 0.4rem; padding-left: 0.6rem; border-left: 2px solid rgba(255,255,255,0.08);",
                                        for r in ruling.reasons.iter() { div { style: MUTED, "· {r}" } }
                                        div { style: "margin-top: 0.3rem; color: rgba(226,232,240,0.85); font-size: 0.82rem;", { tx(language, "Evidence", "Evidências", "Evidencias") } }
                                        for x in ev.evidence.iter() {
                                            div { style: "font-size: 0.8rem; color: rgba(203,213,225,0.85); margin: 0.15rem 0;",
                                                "{source_label(language, &x.source)} · {x.origin} · {short_time(&x.observed_at)} — {x.summary} "
                                                if let Some(u) = x.url.clone() { a { href: "{u}", target: "_blank", rel: "noopener noreferrer", "↗" } }
                                            }
                                        }
                                        for pr in ev.proposals.iter() {
                                            div { style: "font-size: 0.8rem; color: rgba(203,213,225,0.85); margin-top: 0.3rem;",
                                                "{short_time(&pr.decided_at)} · {level_label(language, &pr.level)} · {pr.proposer}: {pr.rationale}"
                                            }
                                            if let Some(sk) = pr.skeptic_case.clone() {
                                                div { style: MUTED, { tx(language, "Skeptic: ", "Cético: ", "Escéptico: ") } "{sk}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---- Actions on my bots ----
            div { style: BOX,
                div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "Position actions on my bots", "Ações nas posições dos meus robôs", "Acciones en posiciones de mis bots") } }
                if reductions.read().is_empty() {
                    p { style: MUTED, { tx(language, "None yet.", "Nenhuma ainda.", "Ninguna aún.") } }
                }
                for r in reductions.read().iter().take(20) {
                    div { style: "font-size: 0.8rem; color: rgba(203,213,225,0.85); padding: 0.25rem 0;",
                        "{short_time(&r.at)} · {r.title} · {frac_to_pct(&r.fraction)}% · {r.mode}"
                        if !r.detail.is_empty() { span { style: MUTED, " — {r.detail}" } }
                    }
                }
            }
        }
    }
}


// ---------------------------------------------------------------------------
// AI strategist
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
struct StrategistPrefs {
    #[serde(default)]
    mode: String,
    #[serde(default)]
    auto_on_live: bool,
    #[serde(default)]
    review_hours: i64,
    #[serde(default)]
    cooldown_hours: i64,
    #[serde(default)]
    max_switches_30d: i64,
    #[serde(default)]
    confirmations: i64,
    #[serde(default)]
    allowed_templates: Vec<String>,
    #[serde(default)]
    excluded_bots: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct StrategistPrefsView {
    #[serde(default)]
    saved: StrategistPrefs,
    #[serde(default)]
    live_changes_enabled_by_operator: bool,
    #[serde(default)]
    record_passes: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct CatalogEntry {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    family: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct StrategyCallView {
    #[serde(default)]
    id: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    simulation: bool,
    #[serde(default)]
    from_template: Option<String>,
    #[serde(default)]
    to_template: String,
    #[serde(default)]
    conviction: String,
    #[serde(default)]
    rationale: String,
    #[serde(default)]
    change_mind: String,
    #[serde(default)]
    regime: Option<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    blocked_reason: Option<String>,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    effect_30d: Option<Value>,
    #[serde(default)]
    verdict_30d: Option<String>,
}

fn status_label(lang: Language, s: &str) -> &'static str {
    match s {
        "suggested" => tx(lang, "Waiting for you", "Aguardando você", "Esperando tu decisión"),
        "applied" => tx(lang, "Switched automatically", "Trocada automaticamente", "Cambiada automáticamente"),
        "accepted" => tx(lang, "Switched (you accepted)", "Trocada (você aceitou)", "Cambiada (aceptaste)"),
        "rejected" => tx(lang, "Rejected", "Rejeitada", "Rechazada"),
        "reverted" => tx(lang, "Undone", "Desfeita", "Deshecha"),
        _ => tx(lang, "Kept", "Mantida", "Mantenida"),
    }
}

#[component]
fn AgonStrategistSection(lang: Language) -> Element {
    let language = lang;
    let mut prefs = use_signal(StrategistPrefs::default);
    let mut view = use_signal(StrategistPrefsView::default);
    let mut catalog = use_signal(Vec::<CatalogEntry>::new);
    let mut calls = use_signal(Vec::<StrategyCallView>::new);
    let mut status = use_signal(|| Option::<String>::None);

    let reload = move || {
        spawn(async move {
            if let Ok(v) = rest_json::<StrategistPrefsView>("GET", "/api/agon/strategist/prefs", None).await {
                prefs.set(v.saved.clone());
                view.set(v);
            }
            if let Ok(c) = rest_json::<Vec<CatalogEntry>>("GET", "/api/agon/strategist/catalog", None).await {
                catalog.set(c);
            }
            if let Ok(c) = rest_json::<Vec<StrategyCallView>>("GET", "/api/agon/strategist/calls", None).await {
                calls.set(c);
            }
        });
    };
    use_effect(move || {
        let reload = reload;
        reload();
    });

    let save = move |_| {
        let p = prefs.read().clone();
        status.set(Some(tx(language, "Saving…", "Salvando…", "Guardando…").into()));
        spawn(async move {
            match rest_json::<StrategistPrefsView>("PUT", "/api/agon/strategist/prefs", Some(serde_json::to_string(&p).unwrap_or_default())).await {
                Ok(v) => {
                    prefs.set(v.saved.clone());
                    view.set(v);
                    status.set(Some(tx(language, "Saved.", "Salvo.", "Guardado.").into()));
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let act = move |id: String, action: &'static str| {
        status.set(Some(tx(language, "Working…", "Processando…", "Procesando…").into()));
        spawn(async move {
            let url = format!("/api/agon/strategist/calls/{id}/{action}");
            match rest_text("POST", &url, Some("{}".into())).await {
                Ok(_) => {
                    status.set(Some(tx(language, "Done.", "Feito.", "Hecho.").into()));
                    let reload = reload;
                    reload();
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let p = prefs.read().clone();
    let v = view.read().clone();
    let name_of = |id: &str| catalog.read().iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());

    rsx! {
        div { style: BOX,
            div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "AI strategist", "Estrategista de IA", "Estratega de IA") } }
            p { style: MUTED,
                { tx(language,
                    "Reviews each of your bots like a trader and picks the catalog strategy that fits the market now. It only chooses from the platform's strategy library, keeps your stop-loss and filters, and every switch is graded 30 days later against keeping the old strategy. Strategy switching has not passed validation on this platform yet: treat it as an experiment and test on paper first.",
                    "Revisa cada robô como um trader e escolhe a estratégia do catálogo que combina com o mercado agora. Só escolhe da biblioteca da plataforma, mantém seu stop-loss e filtros, e cada troca é avaliada 30 dias depois contra manter a estratégia antiga. A troca de estratégias ainda não passou na validação desta plataforma: trate como experimento e teste no papel primeiro.",
                    "Revisa cada bot como un trader y elige la estrategia del catálogo que encaja con el mercado ahora. Solo elige de la biblioteca de la plataforma, mantiene tu stop-loss y filtros, y cada cambio se evalúa 30 días después contra mantener la estrategia anterior. El cambio de estrategias aún no pasó la validación en esta plataforma: trátalo como un experimento y prueba en papel primero.") }
            }
            div { class: "dex-form-grid",
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Mode", "Modo", "Modo") } }
                    select { class: "dex-form-control", value: "{p.mode}",
                        onchange: move |e: FormEvent| { let v = e.value(); prefs.with_mut(|p| p.mode = v); },
                        option { value: "off", selected: p.mode == "off", { tx(language, "Off", "Desligado", "Apagado") } }
                        option { value: "suggest", selected: p.mode == "suggest", { tx(language, "Suggest: I decide", "Sugerir: eu decido", "Sugerir: yo decido") } }
                        option { value: "auto", selected: p.mode == "auto", { tx(language, "Auto: switch for me (with limits)", "Automático: troca por mim (com limites)", "Automático: cambia por mí (con límites)") } }
                    }
                }
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Review each bot every (hours)", "Revisar cada robô a cada (horas)", "Revisar cada bot cada (horas)") } }
                    input { class: "dex-form-control", r#type: "number", min: "6", max: "168", value: "{p.review_hours}",
                        oninput: move |e: FormEvent| { if let Ok(n) = e.value().parse() { prefs.with_mut(|p| p.review_hours = n); } } }
                }
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Minimum time between switches (hours)", "Tempo mínimo entre trocas (horas)", "Tiempo mínimo entre cambios (horas)") } }
                    input { class: "dex-form-control", r#type: "number", min: "24", max: "720", value: "{p.cooldown_hours}",
                        oninput: move |e: FormEvent| { if let Ok(n) = e.value().parse() { prefs.with_mut(|p| p.cooldown_hours = n); } } }
                }
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Most switches per bot in 30 days", "Máximo de trocas por robô em 30 dias", "Máximo de cambios por bot en 30 días") } }
                    input { class: "dex-form-control", r#type: "number", min: "1", max: "10", value: "{p.max_switches_30d}",
                        oninput: move |e: FormEvent| { if let Ok(n) = e.value().parse() { prefs.with_mut(|p| p.max_switches_30d = n); } } }
                }
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Same advice needed in a row before an auto switch", "Mesmo conselho seguido antes de trocar sozinho", "Mismo consejo seguido antes de cambiar solo") } }
                    input { class: "dex-form-control", r#type: "number", min: "1", max: "5", value: "{p.confirmations}",
                        oninput: move |e: FormEvent| { if let Ok(n) = e.value().parse() { prefs.with_mut(|p| p.confirmations = n); } } }
                }
            }
            label { style: ROW,
                input { r#type: "checkbox", checked: p.auto_on_live,
                    oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.auto_on_live = c); } }
                span { { tx(language, "Allow auto switches on live-money bots", "Permitir trocas automáticas em robôs com dinheiro real", "Permitir cambios automáticos en bots con dinero real") } }
            }
            if p.auto_on_live && !(v.live_changes_enabled_by_operator && v.record_passes) {
                p { style: MUTED,
                    { tx(language,
                        "Live bots stay on suggestions until the strategist's graded record passes and the platform enables live changes. Paper bots can switch automatically now.",
                        "Robôs reais ficam só em sugestões até o histórico avaliado do estrategista passar e a plataforma liberar trocas reais. Robôs no papel já podem trocar sozinhos.",
                        "Los bots reales quedan en sugerencias hasta que el historial evaluado del estratega apruebe y la plataforma habilite cambios reales. Los bots en papel ya pueden cambiar solos.") }
                }
            }
            div { style: "margin-top: 0.5rem;",
                div { style: MUTED, { tx(language, "Strategies it may choose (none ticked = all):", "Estratégias que pode escolher (nenhuma marcada = todas):", "Estrategias que puede elegir (ninguna marcada = todas):") } }
                div { style: "display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 0 1rem;",
                    for c in catalog.read().iter().cloned() {
                        {
                            let id = c.id.clone();
                            let checked = p.allowed_templates.iter().any(|x| x == &c.id);
                            rsx! {
                                label { key: "{c.id}", style: ROW,
                                    input { r#type: "checkbox", checked: checked,
                                        oninput: move |e: FormEvent| { let on = e.value() == "true"; let id = id.clone(); prefs.with_mut(|p| { p.allowed_templates.retain(|x| x != &id); if on { p.allowed_templates.push(id); } }); } }
                                    span { "{c.name} " span { style: MUTED, "· {c.family}" } }
                                }
                            }
                        }
                    }
                }
            }
            div { style: "display: flex; gap: 0.6rem; align-items: center; margin-top: 0.6rem;",
                button { r#type: "button", class: "dex-workspace-tab active", onclick: save,
                    { tx(language, "Save strategist settings", "Salvar estrategista", "Guardar estratega") } }
                if let Some(msg) = status.read().clone() { span { style: MUTED, "{msg}" } }
            }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.9rem;", { tx(language, "Suggestions and switches", "Sugestões e trocas", "Sugerencias y cambios") } }
            if calls.read().is_empty() {
                p { style: MUTED, { tx(language, "None yet.", "Nenhuma ainda.", "Ninguna aún.") } }
            }
            for c in calls.read().iter().take(30).cloned() {
                {
                    let id_a = c.id.clone();
                    let id_r = c.id.clone();
                    let id_u = c.id.clone();
                    let from = c.from_template.clone().map(|f| name_of(&f)).unwrap_or_else(|| tx(language, "your custom strategy", "sua estratégia própria", "tu estrategia propia").to_string());
                    let to = name_of(&c.to_template);
                    rsx! {
                        div { key: "{c.id}", style: "padding: 0.5rem 0; border-bottom: 1px solid rgba(255,255,255,0.04);",
                            div { style: "color: #e2e8f0; font-size: 0.86rem;",
                                "{c.symbol}: {from} → {to}"
                                span { style: MUTED, " · {status_label(language, &c.status)} · {short_time(&c.created_at)}" }
                                if !c.simulation { span { style: MUTED, { tx(language, " · live money", " · dinheiro real", " · dinero real") } } }
                            }
                            div { style: "font-size: 0.8rem; color: rgba(203,213,225,0.85); margin-top: 0.2rem;", "{c.rationale}" }
                            if !c.change_mind.is_empty() {
                                div { style: MUTED, { tx(language, "Would change its mind if: ", "Mudaria de ideia se: ", "Cambiaría de opinión si: ") } "{c.change_mind}" }
                            }
                            div { style: MUTED,
                                { tx(language, "Conviction: ", "Convicção: ", "Convicción: ") } "{c.conviction}"
                                if let Some(r) = c.regime.clone() { " · " { tx(language, "market: ", "mercado: ", "mercado: ") } "{r}" }
                                if let Some(b) = c.blocked_reason.clone() { " · " { tx(language, "not automatic because: ", "não automático porque: ", "no automático porque: ") } "{b}" }
                                if let Some(v) = c.verdict_30d.clone() { " · " { tx(language, "30 days later: ", "30 dias depois: ", "30 días después: ") } "{v} ({frac_to_pct(c.effect_30d.as_ref().unwrap_or(&Value::Null))}%)" }
                            }
                            div { style: "display: flex; gap: 0.5rem; margin-top: 0.3rem;",
                                if c.status == "suggested" {
                                    button { r#type: "button", class: "dex-workspace-tab active", onclick: move |_| { let mut act = act; act(id_a.clone(), "accept") },
                                        { tx(language, "Accept and switch", "Aceitar e trocar", "Aceptar y cambiar") } }
                                    button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| { let mut act = act; act(id_r.clone(), "reject") },
                                        { tx(language, "Reject", "Rejeitar", "Rechazar") } }
                                }
                                if c.status == "applied" || c.status == "accepted" {
                                    button { r#type: "button", class: "dex-workspace-tab", onclick: move |_| { let mut act = act; act(id_u.clone(), "revert") },
                                        { tx(language, "Undo switch", "Desfazer troca", "Deshacer cambio") } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}


// ---------------------------------------------------------------------------
// AI buy decisions: entry check (mode A) and AI trader (mode B)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
struct TraderPrefs {
    #[serde(default)]
    entry_check: String,
    #[serde(default)]
    entry_check_bots: Vec<String>,
    #[serde(default)]
    allow_live: bool,
    #[serde(default)]
    max_weight: f64,
    #[serde(default)]
    decision_hours: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ModeRecord {
    #[serde(default)]
    graded: usize,
    #[serde(default)]
    min_samples: usize,
    #[serde(default)]
    helped: usize,
    #[serde(default)]
    hurt: usize,
    #[serde(default)]
    passes: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct TraderScore {
    #[serde(default)]
    entry_check: ModeRecord,
    #[serde(default)]
    ai_trader: ModeRecord,
    #[serde(default)]
    operator_allows_live: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct TraderView {
    #[serde(default)]
    saved: TraderPrefs,
    #[serde(default)]
    scorecard: TraderScore,
    #[serde(default)]
    ai_bots: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct TraderLogRow {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    what: String,
    #[serde(default)]
    applied: bool,
    #[serde(default)]
    rationale: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    verdict: Option<String>,
    #[serde(default)]
    effect: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
struct BotRef {
    id: String,
    name: String,
    symbol: String,
    paper: bool,
}

#[component]
fn AgonTraderSection(lang: Language) -> Element {
    let language = lang;
    let mut prefs = use_signal(TraderPrefs::default);
    let mut view = use_signal(TraderView::default);
    let mut bots = use_signal(Vec::<BotRef>::new);
    let mut log = use_signal(Vec::<TraderLogRow>::new);
    let mut status = use_signal(|| Option::<String>::None);

    let reload = move || {
        spawn(async move {
            if let Ok(v) = rest_json::<TraderView>("GET", "/api/agon/trader", None).await {
                prefs.set(v.saved.clone());
                view.set(v);
            }
            if let Ok(list) = rest_json::<Vec<Value>>("GET", "/api/bots", None).await {
                bots.set(
                    list.iter()
                        .filter_map(|b| {
                            Some(BotRef {
                                id: b.get("id")?.as_str()?.to_string(),
                                name: b.get("name").and_then(|x| x.as_str()).unwrap_or("bot").to_string(),
                                symbol: b.get("symbol").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                paper: b.get("simulation_mode").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                        })
                        .collect(),
                );
            }
            if let Ok(l) = rest_json::<Vec<TraderLogRow>>("GET", "/api/agon/trader/log", None).await {
                log.set(l);
            }
        });
    };
    use_effect(move || {
        let reload = reload;
        reload();
    });

    let save = move |_| {
        let p = prefs.read().clone();
        status.set(Some(tx(language, "Saving…", "Salvando…", "Guardando…").into()));
        spawn(async move {
            match rest_json::<TraderView>("PUT", "/api/agon/trader", Some(serde_json::to_string(&p).unwrap_or_default())).await {
                Ok(v) => {
                    prefs.set(v.saved.clone());
                    view.set(v);
                    status.set(Some(tx(language, "Saved.", "Salvo.", "Guardado.").into()));
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let toggle_ai = move |id: String, on: bool| {
        status.set(Some(tx(language, "Working…", "Processando…", "Procesando…").into()));
        spawn(async move {
            let url = format!("/api/agon/trader/bots/{id}/{}", if on { "enable" } else { "disable" });
            match rest_text("POST", &url, Some("{}".into())).await {
                Ok(_) => {
                    status.set(Some(tx(language, "Done.", "Feito.", "Hecho.").into()));
                    let reload = reload;
                    reload();
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let p = prefs.read().clone();
    let v = view.read().clone();
    let sc = v.scorecard.clone();

    rsx! {
        div { style: BOX,
            div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "AI buy decisions", "Decisões de compra da IA", "Decisiones de compra de la IA") } }
            p { style: MUTED,
                { tx(language,
                    "Two ways to let the AI decide buys. Both act on paper bots now; on real-money bots they only record what they would have done until their graded record passes, the platform enables them and you allow it. AI buy decisions cannot be backtested honestly, so this record is the only proof.",
                    "Duas formas de deixar a IA decidir compras. As duas agem nos robôs no papel agora; nos robôs com dinheiro real só registram o que fariam até o histórico avaliado passar, a plataforma liberar e você permitir. Decisões de compra da IA não podem ser testadas no passado de forma honesta, então esse histórico é a única prova.",
                    "Dos formas de dejar que la IA decida compras. Ambas actúan en bots en papel ahora; en bots con dinero real solo registran lo que harían hasta que su historial evaluado apruebe, la plataforma lo habilite y tú lo permitas. Las decisiones de compra de la IA no pueden probarse en el pasado de forma honesta, así que este historial es la única prueba.") }
            }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.6rem;", { tx(language, "A · AI checks your strategy's buys", "A · A IA confere as compras da sua estratégia", "A · La IA revisa las compras de tu estrategia") } }
            p { style: MUTED, { tx(language, "Before an entry is sent, the AI lets it through, cuts it to half or a quarter, or skips it. It never adds a buy.", "Antes de enviar uma entrada, a IA deixa passar, corta pela metade ou um quarto, ou pula. Nunca adiciona compra.", "Antes de enviar una entrada, la IA la deja pasar, la reduce a la mitad o un cuarto, o la omite. Nunca añade compras.") } }
            label { style: "display: flex; flex-direction: column; gap: 0.3rem; max-width: 380px;",
                select { class: "dex-form-control", value: "{p.entry_check}",
                    onchange: move |e: FormEvent| { let v = e.value(); prefs.with_mut(|p| p.entry_check = v); },
                    option { value: "off", selected: p.entry_check == "off", { tx(language, "Off", "Desligado", "Apagado") } }
                    option { value: "all_bots", selected: p.entry_check == "all_bots", { tx(language, "All my bots", "Todos os meus robôs", "Todos mis bots") } }
                    option { value: "selected", selected: p.entry_check == "selected", { tx(language, "Selected bots", "Robôs selecionados", "Bots seleccionados") } }
                }
            }
            if p.entry_check == "selected" {
                for b in bots.read().iter().cloned() {
                    {
                        let id = b.id.clone();
                        let checked = p.entry_check_bots.iter().any(|x| x == &b.id);
                        rsx! {
                            label { key: "ec-{b.id}", style: ROW,
                                input { r#type: "checkbox", checked: checked,
                                    oninput: move |e: FormEvent| { let on = e.value() == "true"; let id = id.clone(); prefs.with_mut(|p| { p.entry_check_bots.retain(|x| x != &id); if on { p.entry_check_bots.push(id); } }); } }
                                span { "{b.name} · {b.symbol}" if b.paper { span { style: MUTED, { tx(language, " · paper", " · papel", " · papel") } } } }
                            }
                        }
                    }
                }
            }
            p { style: MUTED, { tx(language, "Record: ", "Histórico: ", "Historial: ") } "{sc.entry_check.graded} / {sc.entry_check.min_samples} · ✓ {sc.entry_check.helped} · ✗ {sc.entry_check.hurt}" }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.8rem;", { tx(language, "B · AI trader", "B · Trader de IA", "B · Trader de IA") } }
            p { style: MUTED, { tx(language, "The AI runs the bot itself: every few hours it decides how much of the budget to hold in the coin (0–100% in steps of 25), spot only, no leverage. Your stop-loss and the risk desk still apply. Switching a bot back restores its old strategy.", "A IA comanda o robô: a cada poucas horas decide quanto do orçamento manter na moeda (0–100% em passos de 25), só spot, sem alavancagem. Seu stop-loss e a mesa de risco continuam valendo. Desligar devolve a estratégia anterior.", "La IA maneja el bot: cada pocas horas decide cuánto del presupuesto mantener en la moneda (0–100% en pasos de 25), solo spot, sin apalancamiento. Tu stop-loss y la mesa de riesgo siguen activos. Desactivarlo restaura la estrategia anterior.") } }
            div { class: "dex-form-grid",
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Most of the budget it may hold", "Máximo do orçamento que pode manter", "Máximo del presupuesto que puede mantener") } }
                    select { class: "dex-form-control", value: "{p.max_weight}",
                        onchange: move |e: FormEvent| { if let Ok(w) = e.value().parse() { prefs.with_mut(|p| p.max_weight = w); } },
                        for w in [0.25_f64, 0.5, 0.75, 1.0] { option { value: "{w}", selected: (p.max_weight - w).abs() < 1e-9, "{(w * 100.0) as i64}%" } }
                    }
                }
                label { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                    span { style: MUTED, { tx(language, "Decide every (hours)", "Decidir a cada (horas)", "Decidir cada (horas)") } }
                    input { class: "dex-form-control", r#type: "number", min: "1", max: "24", value: "{p.decision_hours}",
                        oninput: move |e: FormEvent| { if let Ok(n) = e.value().parse() { prefs.with_mut(|p| p.decision_hours = n); } } }
                }
            }
            for b in bots.read().iter().cloned() {
                {
                    let on = v.ai_bots.iter().any(|x| x == &b.id);
                    let id = b.id.clone();
                    rsx! {
                        div { key: "ai-{b.id}", style: "display: flex; justify-content: space-between; align-items: center; padding: 0.3rem 0; border-bottom: 1px solid rgba(255,255,255,0.04);",
                            span { style: "color: #e2e8f0; font-size: 0.84rem;", "{b.name} · {b.symbol}" if b.paper { span { style: MUTED, { tx(language, " · paper", " · papel", " · papel") } } } else { span { style: MUTED, { tx(language, " · real money", " · dinheiro real", " · dinero real") } } } }
                            button { r#type: "button", class: if on { "dex-workspace-tab" } else { "dex-workspace-tab active" },
                                onclick: move |_| { let mut t = toggle_ai; t(id.clone(), !on) },
                                if on { { tx(language, "Give back to its strategy", "Devolver à estratégia", "Devolver a su estrategia") } } else { { tx(language, "Let the AI trade it", "Deixar a IA operar", "Dejar que la IA opere") } }
                            }
                        }
                    }
                }
            }
            p { style: MUTED, { tx(language, "Record: ", "Histórico: ", "Historial: ") } "{sc.ai_trader.graded} / {sc.ai_trader.min_samples} · ✓ {sc.ai_trader.helped} · ✗ {sc.ai_trader.hurt}" }

            label { style: ROW,
                input { r#type: "checkbox", checked: p.allow_live,
                    oninput: move |e: FormEvent| { let c = e.value() == "true"; prefs.with_mut(|p| p.allow_live = c); } }
                span { { tx(language, "Allow on real-money bots once unlocked", "Permitir em robôs com dinheiro real quando liberado", "Permitir en bots con dinero real cuando se habilite") } }
            }
            if !sc.operator_allows_live {
                p { style: MUTED, { tx(language, "Real-money use is not enabled on the platform yet.", "O uso com dinheiro real ainda não está liberado na plataforma.", "El uso con dinero real aún no está habilitado en la plataforma.") } }
            }
            div { style: "display: flex; gap: 0.6rem; align-items: center; margin-top: 0.6rem;",
                button { r#type: "button", class: "dex-workspace-tab active", onclick: save,
                    { tx(language, "Save buy settings", "Salvar compras", "Guardar compras") } }
                if let Some(msg) = status.read().clone() { span { style: MUTED, "{msg}" } }
            }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.9rem;", { tx(language, "Recent AI buy decisions", "Decisões de compra recentes", "Decisiones de compra recientes") } }
            if log.read().is_empty() {
                p { style: MUTED, { tx(language, "None yet.", "Nenhuma ainda.", "Ninguna aún.") } }
            }
            for r in log.read().iter().take(30).cloned() {
                div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04);",
                    div { style: "color: #e2e8f0; font-size: 0.84rem;",
                        "{r.symbol}: {r.what}"
                        span { style: MUTED, " · {short_time(&r.created_at)}" }
                        if !r.applied { span { style: MUTED, { tx(language, " · recorded only", " · só registrado", " · solo registrado") } } }
                        if let Some(v) = r.verdict.clone() { span { style: MUTED, " · 24h: {v} ({frac_to_pct(r.effect.as_ref().unwrap_or(&Value::Null))}%)" } }
                    }
                    div { style: "font-size: 0.8rem; color: rgba(203,213,225,0.85);", "{r.rationale}" }
                }
            }
        }
    }
}


// ---------------------------------------------------------------------------
// Agon effect: does the AI add value? (after fees and AI cost, vs twins)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct PathStatsV {
    #[serde(default)]
    return_pct: f64,
    #[serde(default)]
    max_drawdown_pct: f64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct BotReportV {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    days: i64,
    #[serde(default)]
    decisions: usize,
    #[serde(default)]
    changes: usize,
    #[serde(default)]
    ai: PathStatsV,
    #[serde(default)]
    buy_and_hold: PathStatsV,
    #[serde(default)]
    drawdown_shield: Option<PathStatsV>,
    #[serde(default)]
    ai_cost_usd: f64,
    #[serde(default)]
    ai_cost_pct: f64,
    #[serde(default)]
    net_vs_hold_pts: f64,
    #[serde(default)]
    net_vs_shield_pts: Option<f64>,
    #[serde(default)]
    label: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct EstimateV {
    #[serde(default)]
    n: usize,
    #[serde(default)]
    mean: f64,
    #[serde(default)]
    ci_low: f64,
    #[serde(default)]
    ci_high: f64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct RuleV {
    #[serde(default)]
    unit: String,
    #[serde(default)]
    compared_with: String,
    #[serde(default)]
    min_units: usize,
    #[serde(default)]
    min_days: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ModeStatusV {
    #[serde(default)]
    mode: String,
    #[serde(default)]
    verdict: String,
    #[serde(default)]
    estimate: Option<EstimateV>,
    #[serde(default)]
    days_covered: i64,
    #[serde(default)]
    rule: RuleV,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct EntryByBotV {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    checks: usize,
    #[serde(default)]
    changed: usize,
    #[serde(default)]
    graded: usize,
    #[serde(default)]
    helped: usize,
    #[serde(default)]
    hurt: usize,
    #[serde(default)]
    net_effect_pct: f64,
    #[serde(default)]
    ai_cost_usd: f64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
struct ValueSummaryV {
    #[serde(default)]
    rules_version: String,
    #[serde(default)]
    modes: Vec<ModeStatusV>,
    #[serde(default)]
    entry_check_by_bot: Vec<EntryByBotV>,
}

fn signed_pct(x: f64) -> String {
    format!("{x:+.2}%")
}

fn mode_label(lang: Language, m: &str) -> &'static str {
    match m {
        "ai_trader" => tx(lang, "AI trader", "Trader de IA", "Trader de IA"),
        "entry_check" => tx(lang, "AI checks on buys", "IA conferindo compras", "IA revisando compras"),
        _ => tx(lang, "AI strategist", "Estrategista de IA", "Estratega de IA"),
    }
}

/// Plain-words verdict for one mode.
fn verdict_text(lang: Language, m: &ModeStatusV) -> String {
    match m.verdict.as_str() {
        "adds_value" => {
            let e = m.estimate.clone().unwrap_or_default();
            format!(
                "{} {} ({} {} {} {})",
                tx(lang, "Adds value:", "Agrega valor:", "Aporta valor:"),
                signed_pct(e.mean * 100.0),
                tx(lang, "95% range", "faixa de 95%", "rango del 95%"),
                signed_pct(e.ci_low * 100.0),
                tx(lang, "to", "a", "a"),
                signed_pct(e.ci_high * 100.0)
            )
        }
        "no_value" => tx(lang, "No value found: it now only records", "Nenhum valor encontrado: agora só registra", "No se encontró valor: ahora solo registra").to_string(),
        _ => {
            let n = m.estimate.as_ref().map(|e| e.n).unwrap_or(0);
            format!(
                "{} {n} {} {}",
                tx(lang, "Collecting evidence:", "Coletando evidências:", "Recolectando evidencia:"),
                tx(lang, "of", "de", "de"),
                m.rule.min_units
            )
        }
    }
}

#[component]
fn AgonValueSection(lang: Language) -> Element {
    let language = lang;
    let mut bots = use_signal(Vec::<BotReportV>::new);
    let mut summary = use_signal(ValueSummaryV::default);

    use_effect(move || {
        spawn(async move {
            if let Ok(b) = rest_json::<Vec<BotReportV>>("GET", "/api/agon/value/bots", None).await {
                bots.set(b);
            }
            if let Ok(s) = rest_json::<ValueSummaryV>("GET", "/api/agon/value/summary", None).await {
                summary.set(s);
            }
        });
    });

    let sm = summary.read().clone();
    let cell = "padding: 0.2rem 0.6rem 0.2rem 0; font-size: 0.82rem; color: rgba(226,232,240,0.9);";

    rsx! {
        div { style: BOX,
            div { class: "dex-section-title", style: "font-size: 0.9rem;", { tx(language, "Agon effect", "Efeito do Agon", "Efecto de Agon") } }
            p { style: MUTED,
                { tx(language,
                    "Past paper results after fees and AI cost, not a forecast. The AI is compared with buy-and-hold and the Drawdown Shield on the same coin and dates.",
                    "Resultados passados no papel, depois das taxas e do custo da IA, não uma previsão. A IA é comparada com comprar e segurar e com o Drawdown Shield na mesma moeda e nas mesmas datas.",
                    "Resultados pasados en papel, después de comisiones y del costo de la IA, no un pronóstico. La IA se compara con comprar y mantener y con el Drawdown Shield en la misma moneda y fechas.") }
            }

            if bots.read().is_empty() {
                p { style: MUTED, { tx(language, "No AI trader bot has results yet.", "Nenhum robô do trader de IA tem resultados ainda.", "Ningún bot del trader de IA tiene resultados aún.") } }
            }
            for b in bots.read().iter().cloned() {
                {
                    let ai_net = b.ai.return_pct - b.ai_cost_pct;
                    let shield = b.drawdown_shield.clone();
                    rsx! {
                        div { key: "val-{b.bot_id}", style: "padding: 0.5rem 0; border-bottom: 1px solid rgba(255,255,255,0.04);",
                            div { style: "color: #e2e8f0; font-size: 0.86rem;",
                                "{b.symbol}"
                                span { style: MUTED, " · {b.days} " { tx(language, "days", "dias", "días") } " · {b.decisions} " { tx(language, "decisions", "decisões", "decisiones") } " · {b.changes} " { tx(language, "changes", "mudanças", "cambios") } }
                            }
                            table { style: "border-collapse: collapse; margin-top: 0.3rem;",
                                tr {
                                    th { style: "{cell} text-align: left;", "" }
                                    th { style: "{cell} text-align: right;", { tx(language, "Return", "Retorno", "Retorno") } }
                                    th { style: "{cell} text-align: right;", { tx(language, "Max drawdown", "Queda máxima", "Caída máxima") } }
                                }
                                tr {
                                    td { style: "{cell}", { tx(language, "AI (after AI cost)", "IA (após custo da IA)", "IA (tras costo de IA)") } }
                                    td { style: "{cell} text-align: right;", "{signed_pct(ai_net)}" }
                                    td { style: "{cell} text-align: right;", "{signed_pct(b.ai.max_drawdown_pct)}" }
                                }
                                tr {
                                    td { style: "{cell}", { tx(language, "Buy-and-hold", "Comprar e segurar", "Comprar y mantener") } }
                                    td { style: "{cell} text-align: right;", "{signed_pct(b.buy_and_hold.return_pct)}" }
                                    td { style: "{cell} text-align: right;", "{signed_pct(b.buy_and_hold.max_drawdown_pct)}" }
                                }
                                tr {
                                    td { style: "{cell}", "Drawdown Shield" }
                                    if let Some(s) = shield.clone() {
                                        td { style: "{cell} text-align: right;", "{signed_pct(s.return_pct)}" }
                                        td { style: "{cell} text-align: right;", "{signed_pct(s.max_drawdown_pct)}" }
                                    } else {
                                        td { style: "{cell} text-align: right;", "n/a" }
                                        td { style: "{cell} text-align: right;", "n/a" }
                                    }
                                }
                            }
                            div { style: "font-size: 0.82rem; color: rgba(203,213,225,0.9); margin-top: 0.25rem;",
                                { tx(language, "vs holding: ", "vs segurar: ", "vs mantener: ") } "{b.net_vs_hold_pts:+.2} pts · "
                                { tx(language, "vs Shield: ", "vs Shield: ", "vs Shield: ") }
                                if let Some(v) = b.net_vs_shield_pts { "{v:+.2} pts" } else { "n/a" }
                                " · " { tx(language, "AI cost: ", "Custo da IA: ", "Costo de IA: ") } "${b.ai_cost_usd:.2} ({b.ai_cost_pct:.3}% "
                                { tx(language, "of budget", "do orçamento", "del presupuesto") } ")"
                            }
                            if !b.label.is_empty() { div { style: MUTED, "{b.label}" } }
                        }
                    }
                }
            }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.8rem;", { tx(language, "AI checks on buys, per bot", "IA conferindo compras, por robô", "IA revisando compras, por bot") } }
            if sm.entry_check_by_bot.is_empty() {
                p { style: MUTED, { tx(language, "No checked entries yet.", "Nenhuma entrada conferida ainda.", "Ninguna entrada revisada aún.") } }
            }
            for e in sm.entry_check_by_bot.iter().cloned() {
                div { key: "ecv-{e.bot_id}", style: "font-size: 0.82rem; color: rgba(226,232,240,0.9); padding: 0.25rem 0;",
                    "{e.symbol}: {e.checks} " { tx(language, "checks", "conferências", "revisiones") }
                    " · {e.changed} " { tx(language, "changed", "alteradas", "cambiadas") }
                    " · {e.graded} " { tx(language, "graded", "avaliadas", "evaluadas") }
                    " · ✓ {e.helped} · ✗ {e.hurt} · "
                    { tx(language, "net effect ", "efeito líquido ", "efecto neto ") } "{signed_pct(e.net_effect_pct)} · "
                    { tx(language, "AI cost ", "custo da IA ", "costo de IA ") } "${e.ai_cost_usd:.2}"
                }
            }

            div { class: "dex-section-title", style: "font-size: 0.85rem; margin-top: 0.8rem;", { tx(language, "Is the AI adding value?", "A IA está agregando valor?", "¿La IA está aportando valor?") } }
            if sm.modes.is_empty() {
                p { style: MUTED, { tx(language, "No evaluation yet.", "Nenhuma avaliação ainda.", "Ninguna evaluación aún.") } }
            }
            for m in sm.modes.iter().cloned() {
                div { key: "mode-{m.mode}", style: "padding: 0.3rem 0;",
                    div { style: "color: #e2e8f0; font-size: 0.84rem;",
                        "{mode_label(language, &m.mode)}: {verdict_text(language, &m)}"
                    }
                    div { style: MUTED,
                        { tx(language, "Unit: ", "Unidade: ", "Unidad: ") } "{m.rule.unit} · "
                        { tx(language, "compared with ", "comparado com ", "comparado con ") } "{m.rule.compared_with} · "
                        "{m.days_covered}/{m.rule.min_days} " { tx(language, "days", "dias", "días") }
                    }
                }
            }
            if !sm.rules_version.is_empty() {
                p { style: MUTED, { tx(language, "Rules set in advance, version ", "Regras definidas antes, versão ", "Reglas fijadas de antemano, versión ") } "{sm.rules_version}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_conversion() {
        assert_eq!(frac_to_pct(&Value::String("0.5".into())), "50");
        assert_eq!(pct_to_frac("25"), Ok("0.25".into()));
        assert!(pct_to_frac("0").is_err());
        assert!(pct_to_frac("150").is_err());
    }

    #[test]
    fn toggling_lists() {
        let mut v = vec!["social".to_string()];
        toggle(&mut v, "social", false);
        assert!(v.is_empty());
        toggle(&mut v, "news_wire", true);
        assert_eq!(v, vec!["news_wire".to_string()]);
    }
}
