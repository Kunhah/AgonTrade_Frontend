#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::Language;
use crate::seo::{apply_seo, copy_trading_seo};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;
#[cfg(target_arch = "wasm32")]
use serde_json::json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

/// A real-exchange lead trader surfaced by `/api/copy-trading/leaders`.
/// Mirrors the backend `LeaderResponse` struct. Decimal fields the backend
/// emits as JSON numbers deserialize straight into `f64`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Leader {
    #[serde(default)]
    exchange: String,
    #[serde(default)]
    uid: String,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    instrument_type: String,
    #[serde(default)]
    roi_pct: f64,
    #[serde(default)]
    pnl_usd: f64,
    #[serde(default)]
    win_rate_pct: f64,
    #[serde(default)]
    aum_usd: f64,
    #[serde(default)]
    followers: i64,
    #[serde(default)]
    trade_days: i64,
    #[serde(default)]
    max_drawdown_pct: f64,
    #[serde(default)]
    symbols: Vec<String>,
    #[serde(default)]
    profile_url: Option<String>,
    #[serde(default)]
    score: f64,
    #[serde(default)]
    snapshot_at: Option<String>,
}

/// One of the user's active copy subscriptions from
/// `/api/copy-trading/subscriptions`. Mirrors `CopySubscriptionResponse`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CopySubscription {
    #[serde(default)]
    sub_id: String,
    #[serde(default)]
    exchange: String,
    #[serde(default)]
    leader_uid: String,
    #[serde(default)]
    leader_name: String,
    #[serde(default)]
    follower_credential_id: Option<String>,
    #[serde(default)]
    follower_broker: String,
    #[serde(default)]
    copy_mode: String,
    #[serde(default)]
    allocation: f64,
    #[serde(default)]
    max_notional_per_trade: f64,
    #[serde(default)]
    max_open_positions: i32,
    #[serde(default)]
    leverage_cap: Option<i32>,
    #[serde(default)]
    include_symbols: Vec<String>,
    #[serde(default)]
    exclude_symbols: Vec<String>,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    total_mirrored: i32,
    #[serde(default)]
    successful_mirrors: i32,
    #[serde(default)]
    failed_mirrors: i32,
    #[serde(default)]
    total_profit_loss: f64,
    #[serde(default)]
    last_mirrored_at: Option<String>,
    #[serde(default)]
    created_at: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExchangeFilter {
    All,
    Okx,
    Bitget,
}

impl ExchangeFilter {
    fn query_suffix(self) -> &'static str {
        match self {
            ExchangeFilter::All => "",
            ExchangeFilter::Okx => "?exchange=okx",
            ExchangeFilter::Bitget => "?exchange=bitget",
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_leaders(filter: ExchangeFilter) -> Option<Vec<Leader>> {
    let path = format!("/api/copy-trading/leaders{}", filter.query_suffix());
    grpc_json("GET", &path, None).await.ok()
}

#[cfg(target_arch = "wasm32")]
async fn fetch_subscriptions() -> Option<Vec<CopySubscription>> {
    grpc_json("GET", "/api/copy-trading/subscriptions", None)
        .await
        .ok()
}

fn format_signed_pct(pct: f64) -> String {
    if pct >= 0.0 {
        format!("+{pct:.1}%")
    } else {
        format!("{pct:.1}%")
    }
}

fn format_usd(value: f64) -> String {
    if value.abs() >= 1_000_000.0 {
        format!("${:.1}M", value / 1_000_000.0)
    } else if value.abs() >= 1_000.0 {
        format!("${:.1}K", value / 1_000.0)
    } else {
        format!("${value:.0}")
    }
}

fn copy_trading_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "hero.eyebrow" => "Copy Trading",
            "hero.title" => "Copy real top traders",
            "hero.intro" => "Mirror live lead traders from real exchanges (OKX / Bitget) straight into your own account. Your funds stay on your exchange — we never custody money. Copies are polling-based (not millisecond-latency HFT), and every new copy starts in simulation by default so you can watch it before going live.",
            "disclaimer" => "\u{26a0} Copy trading involves real risk and past performance does not guarantee future results. Bitget live execution is not yet available (simulation only) — only OKX supports live mirroring today.",
            "filter.all" => "All",
            "leaders.loading" => "Loading lead traders...",
            "leaders.empty" => "No lead traders available right now. Try a different exchange filter.",
            "leader.view_profile" => "View profile \u{2197}",
            "leader.roi" => "ROI",
            "leader.win_rate" => "Win rate",
            "leader.max_dd" => "Max DD",
            "leader.aum" => "AUM",
            "leader.followers" => "Followers",
            "leader.trade_days" => "Trade days",
            "leader.score" => "Score",
            "leader.markets" => "Markets: ",
            "leader.copy" => "Copy this trader",
            "subs.title" => "Your copy subscriptions",
            "subs.empty" => "You're not copying any traders yet. Pick a lead trader above and click \u{201c}Copy this trader\u{201d}.",
            "dialog.intro_suffix" => ". Trades from this leader will mirror into your account based on the settings below.",
            "dialog.copy_mode" => "Copy mode",
            "dialog.mode.fixed" => "Fixed notional (USD per position)",
            "dialog.mode.proportional" => "Proportional (multiplier)",
            "dialog.alloc.multiplier" => "Multiplier (e.g. 0.01)",
            "dialog.alloc.usd" => "USD per position",
            "dialog.max_notional" => "Max notional / trade",
            "dialog.leverage_cap" => "Leverage cap",
            "dialog.max_open" => "Max open positions",
            "dialog.optional" => "optional",
            "dialog.sim_mode" => "Simulation mode (recommended) — no real orders are placed",
            "dialog.live_mode" => "Live mode — real orders will be placed on your exchange",
            "dialog.credential_label" => "Exchange credential ID (UUID, same venue as leader)",
            "dialog.credential_placeholder" => "e.g. 123e4567-e89b-12d3-a456-426614174000",
            "dialog.credential_hint" => "Live mirroring requires a stored exchange credential on the same venue as this leader. Bitget live execution is not yet available.",
            "dialog.cancel" => "Cancel",
            "dialog.start" => "Start copying",
            "dialog.need_credential" => "Live mode needs a stored exchange credential ID (UUID).",
            "dialog.submitting" => "Submitting...",
            "dialog.created" => "Copy subscription created. See it below.",
            "dialog.failed_prefix" => "Failed: ",
            "row.remove_failed_prefix" => "Remove failed: ",
            "row.remove" => "Remove",
            "row.removing" => "Removing...",
            "row.mirrored" => "mirrored",
            _ => key,
        },
        Language::PtBr => match key {
            "hero.eyebrow" => "Copy Trading",
            "hero.title" => "Copie os melhores traders reais",
            "hero.intro" => "Espelhe traders lideres ao vivo de corretoras reais (OKX / Bitget) diretamente na sua propria conta. Seus fundos permanecem na sua corretora — nunca custodiamos dinheiro. As copias sao baseadas em polling (nao HFT de latencia em milissegundos), e toda nova copia comeca em simulacao por padrao para que voce possa observar antes de ir ao vivo.",
            "disclaimer" => "\u{26a0} O copy trading envolve risco real e o desempenho passado nao garante resultados futuros. A execucao ao vivo da Bitget ainda nao esta disponivel (apenas simulacao) — somente a OKX suporta espelhamento ao vivo hoje.",
            "filter.all" => "Todas",
            "leaders.loading" => "Carregando traders lideres...",
            "leaders.empty" => "Nenhum trader lider disponivel no momento. Tente outro filtro de corretora.",
            "leader.view_profile" => "Ver perfil \u{2197}",
            "leader.roi" => "ROI",
            "leader.win_rate" => "Taxa de acerto",
            "leader.max_dd" => "Drawdown max.",
            "leader.aum" => "AUM",
            "leader.followers" => "Seguidores",
            "leader.trade_days" => "Dias operando",
            "leader.score" => "Pontuacao",
            "leader.markets" => "Mercados: ",
            "leader.copy" => "Copiar este trader",
            "subs.title" => "Suas assinaturas de copia",
            "subs.empty" => "Voce ainda nao esta copiando nenhum trader. Escolha um trader lider acima e clique em \u{201c}Copiar este trader\u{201d}.",
            "dialog.intro_suffix" => ". As operacoes deste lider serao espelhadas na sua conta com base nas configuracoes abaixo.",
            "dialog.copy_mode" => "Modo de copia",
            "dialog.mode.fixed" => "Notional fixo (USD por posicao)",
            "dialog.mode.proportional" => "Proporcional (multiplicador)",
            "dialog.alloc.multiplier" => "Multiplicador (ex.: 0,01)",
            "dialog.alloc.usd" => "USD por posicao",
            "dialog.max_notional" => "Notional max. / operacao",
            "dialog.leverage_cap" => "Limite de alavancagem",
            "dialog.max_open" => "Posicoes abertas max.",
            "dialog.optional" => "opcional",
            "dialog.sim_mode" => "Modo simulacao (recomendado) — nenhuma ordem real e enviada",
            "dialog.live_mode" => "Modo ao vivo — ordens reais serao enviadas na sua corretora",
            "dialog.credential_label" => "ID de credencial da corretora (UUID, mesma corretora do lider)",
            "dialog.credential_placeholder" => "ex.: 123e4567-e89b-12d3-a456-426614174000",
            "dialog.credential_hint" => "O espelhamento ao vivo exige uma credencial de corretora armazenada na mesma corretora deste lider. A execucao ao vivo da Bitget ainda nao esta disponivel.",
            "dialog.cancel" => "Cancelar",
            "dialog.start" => "Comecar a copiar",
            "dialog.need_credential" => "O modo ao vivo precisa de um ID de credencial da corretora armazenado (UUID).",
            "dialog.submitting" => "Enviando...",
            "dialog.created" => "Assinatura de copia criada. Veja abaixo.",
            "dialog.failed_prefix" => "Falhou: ",
            "row.remove_failed_prefix" => "Falha ao remover: ",
            "row.remove" => "Remover",
            "row.removing" => "Removendo...",
            "row.mirrored" => "espelhadas",
            _ => copy_trading_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "hero.eyebrow" => "Copy Trading",
            "hero.title" => "Copia a los mejores traders reales",
            "hero.intro" => "Replica traders lideres en vivo de exchanges reales (OKX / Bitget) directamente en tu propia cuenta. Tus fondos permanecen en tu exchange — nunca custodiamos dinero. Las copias se basan en sondeo (no HFT de latencia de milisegundos), y cada nueva copia empieza en simulacion por defecto para que puedas observarla antes de pasar a vivo.",
            "disclaimer" => "\u{26a0} El copy trading implica riesgo real y el rendimiento pasado no garantiza resultados futuros. La ejecucion en vivo de Bitget aun no esta disponible (solo simulacion) — solo OKX admite replica en vivo hoy.",
            "filter.all" => "Todos",
            "leaders.loading" => "Cargando traders lideres...",
            "leaders.empty" => "No hay traders lideres disponibles ahora mismo. Prueba con otro filtro de exchange.",
            "leader.view_profile" => "Ver perfil \u{2197}",
            "leader.roi" => "ROI",
            "leader.win_rate" => "Tasa de acierto",
            "leader.max_dd" => "Drawdown max.",
            "leader.aum" => "AUM",
            "leader.followers" => "Seguidores",
            "leader.trade_days" => "Dias operando",
            "leader.score" => "Puntuacion",
            "leader.markets" => "Mercados: ",
            "leader.copy" => "Copiar a este trader",
            "subs.title" => "Tus suscripciones de copia",
            "subs.empty" => "Aun no estas copiando a ningun trader. Elige un trader lider arriba y haz clic en \u{201c}Copiar a este trader\u{201d}.",
            "dialog.intro_suffix" => ". Las operaciones de este lider se replicaran en tu cuenta segun la configuracion de abajo.",
            "dialog.copy_mode" => "Modo de copia",
            "dialog.mode.fixed" => "Notional fijo (USD por posicion)",
            "dialog.mode.proportional" => "Proporcional (multiplicador)",
            "dialog.alloc.multiplier" => "Multiplicador (p. ej. 0,01)",
            "dialog.alloc.usd" => "USD por posicion",
            "dialog.max_notional" => "Notional max. / operacion",
            "dialog.leverage_cap" => "Limite de apalancamiento",
            "dialog.max_open" => "Posiciones abiertas max.",
            "dialog.optional" => "opcional",
            "dialog.sim_mode" => "Modo simulacion (recomendado) — no se envian ordenes reales",
            "dialog.live_mode" => "Modo en vivo — se enviaran ordenes reales en tu exchange",
            "dialog.credential_label" => "ID de credencial del exchange (UUID, mismo exchange que el lider)",
            "dialog.credential_placeholder" => "p. ej. 123e4567-e89b-12d3-a456-426614174000",
            "dialog.credential_hint" => "La replica en vivo requiere una credencial de exchange almacenada en el mismo exchange que este lider. La ejecucion en vivo de Bitget aun no esta disponible.",
            "dialog.cancel" => "Cancelar",
            "dialog.start" => "Empezar a copiar",
            "dialog.need_credential" => "El modo en vivo necesita un ID de credencial del exchange almacenado (UUID).",
            "dialog.submitting" => "Enviando...",
            "dialog.created" => "Suscripcion de copia creada. Mirala abajo.",
            "dialog.failed_prefix" => "Fallo: ",
            "row.remove_failed_prefix" => "Fallo al eliminar: ",
            "row.remove" => "Eliminar",
            "row.removing" => "Eliminando...",
            "row.mirrored" => "replicadas",
            _ => copy_trading_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn CopyTradingPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = copy_trading_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });
    let mut filter = use_signal(|| ExchangeFilter::All);
    let mut leaders = use_signal(Vec::<Leader>::new);
    let mut subscriptions = use_signal(Vec::<CopySubscription>::new);
    let mut loading = use_signal(|| true);
    let mut copy_target = use_signal(|| Option::<Leader>::None);
    // Bumped after a successful subscribe/remove to re-trigger the subscriptions fetch.
    let refresh_subs = use_signal(|| 0u32);

    let active_filter = *filter.read();

    // Fetch leaders whenever the exchange filter changes. In non-wasm (SSG)
    // builds we render an empty placeholder — no live API dependency.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![leaders, loading];
            move || {
                let f = active_filter;
                spawn_local(async move {
                    loading.set(true);
                    if let Some(items) = fetch_leaders(f).await {
                        leaders.set(items);
                    }
                    loading.set(false);
                });
            }
        });
        use_effect({
            to_owned![subscriptions, refresh_subs];
            move || {
                let _ = *refresh_subs.read();
                spawn_local(async move {
                    if let Some(items) = fetch_subscriptions().await {
                        subscriptions.set(items);
                    }
                });
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        loading.set(false);
    }

    let is_loading = *loading.read();
    let leader_list = leaders.read().clone();
    let sub_list = subscriptions.read().clone();

    rsx! {
        main { style: "max-width: 1200px; margin: 0 auto; padding: 2rem 1.25rem 4rem;",
            // Hero
            div { style: "margin-bottom: 1.5rem;",
                span { style: "display: inline-block; padding: 0.25rem 0.65rem; border: 1px solid rgba(0,182,133,0.45); color: #9ef8c7; border-radius: 999px; font-size: 0.75rem; letter-spacing: 0.04em; text-transform: uppercase;",
                    { copy_trading_text(language, "hero.eyebrow") }
                }
                h1 { style: "margin: 0.5rem 0 0.25rem; font-size: 1.85rem;", { copy_trading_text(language, "hero.title") } }
                p { style: "margin: 0; color: var(--text-muted); max-width: 65ch; line-height: 1.6;",
                    { copy_trading_text(language, "hero.intro") }
                }
            }

            // Disclaimer
            div { style: "margin-bottom: 1.5rem; padding: 0.85rem 1rem; border-radius: 10px; border: 1px solid rgba(251,191,36,0.32); background: rgba(251,191,36,0.08); color: #fde68a; font-size: 0.84rem; line-height: 1.55;",
                { copy_trading_text(language, "disclaimer") }
            }

            // Exchange filter
            div { style: "display: flex; gap: 0.5rem; margin: 1rem 0; flex-wrap: wrap;",
                FilterButton { label: copy_trading_text(language, "filter.all").to_string(), active: active_filter == ExchangeFilter::All, on_click: move |_| filter.set(ExchangeFilter::All) }
                FilterButton { label: "OKX", active: active_filter == ExchangeFilter::Okx, on_click: move |_| filter.set(ExchangeFilter::Okx) }
                FilterButton { label: "Bitget", active: active_filter == ExchangeFilter::Bitget, on_click: move |_| filter.set(ExchangeFilter::Bitget) }
            }

            // Leader grid
            section { style: "display: grid; gap: 1rem; grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));",
                if is_loading {
                    div { style: "grid-column: 1 / -1; color: var(--text-muted); padding: 2rem; text-align: center;",
                        { copy_trading_text(language, "leaders.loading") }
                    }
                } else if leader_list.is_empty() {
                    div { style: "grid-column: 1 / -1; color: var(--text-muted); padding: 2rem; text-align: center;",
                        { copy_trading_text(language, "leaders.empty") }
                    }
                } else {
                    for leader in leader_list.iter() {
                        LeaderCard {
                            lang: language,
                            leader: leader.clone(),
                            on_copy: {
                                let l = leader.clone();
                                move |_| copy_target.set(Some(l.clone()))
                            }
                        }
                    }
                }
            }

            // Copy dialog
            {
                let target = copy_target.read().clone();
                if let Some(leader) = target {
                    rsx! {
                        CopyDialog {
                            lang: language,
                            leader: leader,
                            refresh_subs: refresh_subs,
                            on_close: move |_| copy_target.set(None),
                        }
                    }
                } else {
                    rsx! {}
                }
            }

            // Subscriptions section
            section { style: "margin-top: 2.5rem;",
                h2 { style: "margin: 0 0 0.75rem; font-size: 1.25rem;", { copy_trading_text(language, "subs.title") } }
                if sub_list.is_empty() {
                    div { style: "padding: 1.25rem; border: 1px dashed rgba(148,163,184,0.25); border-radius: 12px; color: var(--text-muted); font-size: 0.9rem;",
                        { copy_trading_text(language, "subs.empty") }
                    }
                } else {
                    div { style: "display: flex; flex-direction: column; gap: 0.75rem;",
                        for sub in sub_list.iter() {
                            SubscriptionRow {
                                lang: language,
                                sub: sub.clone(),
                                refresh_subs: refresh_subs,
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn FilterButton(label: String, active: bool, on_click: EventHandler<MouseEvent>) -> Element {
    let bg = if active { "#00b685" } else { "transparent" };
    let color = if active { "#02110b" } else { "var(--text-primary)" };
    let border = if active { "#00b685" } else { "rgba(148,163,184,0.35)" };
    rsx! {
        button {
            r#type: "button",
            style: "appearance: none; cursor: pointer; padding: 0.5rem 1rem; border-radius: 999px; background: {bg}; color: {color}; border: 1px solid {border}; font-weight: 600; font-size: 0.88rem;",
            onclick: move |evt| on_click.call(evt),
            "{label}"
        }
    }
}

#[component]
fn LeaderCard(lang: Language, leader: Leader, on_copy: EventHandler<MouseEvent>) -> Element {
    let roi_str = format_signed_pct(leader.roi_pct);
    let roi_color = if leader.roi_pct >= 0.0 { "#9ef8c7" } else { "#fca5a5" };
    let win_str = format!("{:.1}%", leader.win_rate_pct);
    let dd_str = format!("{:.1}%", leader.max_drawdown_pct);
    let aum_str = format_usd(leader.aum_usd);
    let exchange_label = leader.exchange.to_uppercase();
    let symbols_preview: String = leader
        .symbols
        .iter()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");

    rsx! {
        div { style: "display: flex; flex-direction: column; gap: 0.55rem; padding: 1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            // Header: name + exchange/instrument badges
            div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 0.5rem;",
                div { style: "min-width: 0;",
                    div { style: "color: var(--text-primary); font-weight: 700; font-size: 0.98rem; line-height: 1.2; overflow: hidden; text-overflow: ellipsis;", "{leader.display_name}" }
                    if let Some(url) = leader.profile_url.as_ref() {
                        a { href: "{url}", target: "_blank", rel: "noopener noreferrer", style: "color: rgba(147,197,253,0.85); font-size: 0.72rem; text-decoration: none;", { copy_trading_text(lang, "leader.view_profile") } }
                    }
                }
                div { style: "display: flex; flex-direction: column; gap: 0.25rem; align-items: flex-end; flex-shrink: 0;",
                    span { style: "font-size: 0.68rem; padding: 0.16rem 0.5rem; border-radius: 999px; border: 1px solid rgba(0,182,133,0.4); color: #9ef8c7;",
                        "{exchange_label}"
                    }
                    if !leader.instrument_type.is_empty() {
                        span { style: "font-size: 0.66rem; padding: 0.14rem 0.5rem; border-radius: 999px; border: 1px solid rgba(148,163,184,0.35); color: rgba(203,213,225,0.85);",
                            "{leader.instrument_type}"
                        }
                    }
                }
            }
            // ROI headline
            div { style: "display: flex; align-items: baseline; gap: 0.45rem;",
                span { style: "color: {roi_color}; font-size: 1.4rem; font-weight: 700; line-height: 1;", "{roi_str}" }
                span { style: "color: rgba(148,163,184,0.65); font-size: 0.78rem;", { copy_trading_text(lang, "leader.roi") } }
            }
            // Stats grid
            div { style: "display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.4rem; padding: 0.55rem 0.6rem; border-radius: 8px; background: rgba(148,163,184,0.06); border: 1px solid rgba(148,163,184,0.15);",
                StatCell { label: copy_trading_text(lang, "leader.win_rate").to_string(), value: win_str }
                StatCell { label: copy_trading_text(lang, "leader.max_dd").to_string(), value: dd_str }
                StatCell { label: copy_trading_text(lang, "leader.aum").to_string(), value: aum_str }
                StatCell { label: copy_trading_text(lang, "leader.followers").to_string(), value: leader.followers.to_string() }
                StatCell { label: copy_trading_text(lang, "leader.trade_days").to_string(), value: leader.trade_days.to_string() }
                StatCell { label: copy_trading_text(lang, "leader.score").to_string(), value: format!("{:.0}", leader.score) }
            }
            if !symbols_preview.is_empty() {
                div { style: "color: rgba(148,163,184,0.72); font-size: 0.72rem; line-height: 1.4;",
                    { copy_trading_text(lang, "leader.markets") } span { style: "color: rgba(203,213,225,0.9);", "{symbols_preview}" }
                }
            }
            button {
                r#type: "button",
                style: "appearance: none; cursor: pointer; border: none; display: block; width: 100%; text-align: center; margin-top: auto; padding: 0.6rem 0.7rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; font-size: 0.88rem;",
                onclick: move |evt| on_copy.call(evt),
                { copy_trading_text(lang, "leader.copy") }
            }
        }
    }
}

#[component]
fn StatCell(label: String, value: String) -> Element {
    rsx! {
        div { style: "display: flex; flex-direction: column;",
            span { style: "color: rgba(148,163,184,0.6); font-size: 0.62rem; text-transform: uppercase; letter-spacing: 0.04em;", "{label}" }
            span { style: "color: var(--text-primary); font-size: 0.88rem; font-weight: 600;", "{value}" }
        }
    }
}

#[component]
fn CopyDialog(
    lang: Language,
    leader: Leader,
    refresh_subs: Signal<u32>,
    on_close: EventHandler<MouseEvent>,
) -> Element {
    let mut copy_mode = use_signal(|| "fixed_notional".to_string());
    let mut allocation = use_signal(|| "100".to_string());
    let mut max_notional = use_signal(String::new);
    let mut leverage_cap = use_signal(String::new);
    let mut max_open_positions = use_signal(String::new);
    let mut simulation_mode = use_signal(|| true);
    let mut credential_id = use_signal(String::new);
    let mut status = use_signal(|| Option::<String>::None);
    let mut submitting = use_signal(|| false);

    let mode_now = copy_mode.read().clone();
    let is_sim = *simulation_mode.read();
    let alloc_label = if mode_now == "proportional" {
        copy_trading_text(lang, "dialog.alloc.multiplier")
    } else {
        copy_trading_text(lang, "dialog.alloc.usd")
    };
    let leader_name = leader.display_name.clone();
    let close_evt = on_close.clone();

    rsx! {
        div { style: "position: fixed; inset: 0; background: rgba(2,6,14,0.78); z-index: 9000; display: flex; align-items: center; justify-content: center; padding: 1.5rem;",
            onclick: move |evt| close_evt.call(evt),
            div { style: "max-width: 540px; width: 100%; max-height: 90vh; overflow-y: auto; background: #0b1220; border: 1px solid rgba(0,182,133,0.35); border-radius: 12px; padding: 1.5rem;",
                onclick: move |evt| { evt.stop_propagation(); },
                h2 { style: "margin: 0 0 0.25rem; font-size: 1.2rem;", { copy_trading_text(lang, "leader.copy") } ": {leader_name}" }
                p { style: "margin: 0 0 1rem; color: var(--text-muted); font-size: 0.86rem;",
                    "{leader.exchange.to_uppercase()} \u{00b7} {leader.instrument_type}" { copy_trading_text(lang, "dialog.intro_suffix") }
                }

                // Copy mode
                label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                    span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { copy_trading_text(lang, "dialog.copy_mode") } }
                    select {
                        style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                        value: "{mode_now}",
                        onchange: move |evt| copy_mode.set(evt.value()),
                        option { value: "fixed_notional", { copy_trading_text(lang, "dialog.mode.fixed") } }
                        option { value: "proportional", { copy_trading_text(lang, "dialog.mode.proportional") } }
                    }
                }

                // Allocation
                label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                    span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", "{alloc_label}" }
                    input {
                        r#type: "number",
                        value: "{allocation.read()}",
                        min: "0",
                        step: "any",
                        style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                        oninput: move |evt| allocation.set(evt.value()),
                    }
                }

                // Optional risk caps
                div { style: "display: grid; grid-template-columns: repeat(2, 1fr); gap: 0.6rem; margin-bottom: 0.85rem;",
                    label { style: "font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { copy_trading_text(lang, "dialog.max_notional") } }
                        input {
                            r#type: "number",
                            value: "{max_notional.read()}",
                            min: "0",
                            step: "any",
                            placeholder: copy_trading_text(lang, "dialog.optional"),
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| max_notional.set(evt.value()),
                        }
                    }
                    label { style: "font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { copy_trading_text(lang, "dialog.leverage_cap") } }
                        input {
                            r#type: "number",
                            value: "{leverage_cap.read()}",
                            min: "1",
                            step: "1",
                            placeholder: copy_trading_text(lang, "dialog.optional"),
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| leverage_cap.set(evt.value()),
                        }
                    }
                }
                label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                    span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { copy_trading_text(lang, "dialog.max_open") } }
                    input {
                        r#type: "number",
                        value: "{max_open_positions.read()}",
                        min: "1",
                        step: "1",
                        placeholder: copy_trading_text(lang, "dialog.optional"),
                        style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                        oninput: move |evt| max_open_positions.set(evt.value()),
                    }
                }

                // Simulation / Live toggle
                label { style: "display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.85rem; font-size: 0.88rem; color: var(--text-secondary);",
                    input {
                        r#type: "checkbox",
                        checked: is_sim,
                        onchange: move |_| {
                            let cur = *simulation_mode.read();
                            simulation_mode.set(!cur);
                        },
                    }
                    if is_sim {
                        { copy_trading_text(lang, "dialog.sim_mode") }
                    } else {
                        { copy_trading_text(lang, "dialog.live_mode") }
                    }
                }

                // Credential id (only required in Live mode)
                if !is_sim {
                    label { style: "display: block; margin-bottom: 0.85rem; font-size: 0.88rem;",
                        span { style: "display: block; margin-bottom: 0.25rem; color: var(--text-secondary);", { copy_trading_text(lang, "dialog.credential_label") } }
                        input {
                            r#type: "text",
                            value: "{credential_id.read()}",
                            placeholder: copy_trading_text(lang, "dialog.credential_placeholder"),
                            style: "width: 100%; padding: 0.55rem 0.7rem; background: #02080f; border: 1px solid rgba(148,163,184,0.3); color: var(--text-primary); border-radius: 8px;",
                            oninput: move |evt| credential_id.set(evt.value()),
                        }
                        span { style: "display: block; margin-top: 0.3rem; color: rgba(148,163,184,0.65); font-size: 0.74rem;",
                            { copy_trading_text(lang, "dialog.credential_hint") }
                        }
                    }
                }

                if let Some(msg) = status.read().as_ref() {
                    div { style: "margin-bottom: 0.85rem; padding: 0.6rem 0.75rem; border-radius: 8px; background: rgba(148,163,184,0.1); color: var(--text-primary); font-size: 0.82rem;",
                        "{msg}"
                    }
                }

                div { style: "display: flex; gap: 0.5rem; margin-top: 0.5rem; justify-content: flex-end;",
                    button {
                        r#type: "button",
                        style: "appearance: none; cursor: pointer; padding: 0.55rem 1rem; border-radius: 8px; background: transparent; color: var(--text-primary); border: 1px solid rgba(148,163,184,0.4);",
                        onclick: move |evt| on_close.call(evt),
                        { copy_trading_text(lang, "dialog.cancel") }
                    }
                    button {
                        r#type: "button",
                        disabled: *submitting.read(),
                        style: "appearance: none; cursor: pointer; padding: 0.55rem 1.1rem; border-radius: 8px; background: #00b685; color: #02110b; font-weight: 700; border: none;",
                        onclick: {
                            to_owned![
                                copy_mode,
                                allocation,
                                max_notional,
                                leverage_cap,
                                max_open_positions,
                                simulation_mode,
                                credential_id,
                                status,
                                submitting,
                                refresh_subs
                            ];
                            let leader = leader.clone();
                            move |_| {
                                #[cfg(target_arch = "wasm32")]
                                {
                                    if *submitting.read() {
                                        return;
                                    }
                                    let sim = *simulation_mode.read();
                                    let cred = credential_id.read().trim().to_string();
                                    if !sim && cred.is_empty() {
                                        status.set(Some(
                                            copy_trading_text(lang, "dialog.need_credential").to_string(),
                                        ));
                                        return;
                                    }
                                    let alloc: f64 = allocation.read().trim().parse().unwrap_or(0.0);
                                    let mode = copy_mode.read().clone();
                                    let max_not: Option<f64> =
                                        max_notional.read().trim().parse().ok();
                                    let lev_cap: Option<i32> =
                                        leverage_cap.read().trim().parse().ok();
                                    let max_open: Option<i32> =
                                        max_open_positions.read().trim().parse().ok();
                                    let cred_opt = if sim || cred.is_empty() {
                                        None
                                    } else {
                                        Some(cred)
                                    };
                                    let exchange = leader.exchange.clone();
                                    let leader_uid = leader.uid.clone();
                                    let body = json!({
                                        "exchange": exchange,
                                        "leader_uid": leader_uid,
                                        "follower_credential_id": cred_opt,
                                        "copy_mode": mode,
                                        "allocation": alloc,
                                        "max_notional_per_trade": max_not,
                                        "max_open_positions": max_open,
                                        "leverage_cap": lev_cap,
                                        "include_symbols": Vec::<String>::new(),
                                        "exclude_symbols": Vec::<String>::new(),
                                        "simulation_mode": sim,
                                    })
                                    .to_string();
                                    submitting.set(true);
                                    status.set(Some(copy_trading_text(lang, "dialog.submitting").to_string()));
                                    to_owned![status, submitting, refresh_subs];
                                    spawn_local(async move {
                                        match grpc_json::<CopySubscription>(
                                            "POST",
                                            "/api/copy-trading/subscriptions",
                                            Some(body),
                                        )
                                        .await
                                        {
                                            Ok(_) => {
                                                status.set(Some(
                                                    copy_trading_text(lang, "dialog.created")
                                                        .to_string(),
                                                ));
                                                let cur = *refresh_subs.read();
                                                refresh_subs.set(cur + 1);
                                            }
                                            Err(e) => {
                                                status.set(Some(format!(
                                                    "{}{e}",
                                                    copy_trading_text(lang, "dialog.failed_prefix")
                                                )));
                                            }
                                        }
                                        submitting.set(false);
                                    });
                                }
                            }
                        },
                        { copy_trading_text(lang, "dialog.start") }
                    }
                }
            }
        }
    }
}

#[component]
fn SubscriptionRow(lang: Language, sub: CopySubscription, refresh_subs: Signal<u32>) -> Element {
    let mut removing = use_signal(|| false);
    let mut row_status = use_signal(|| Option::<String>::None);
    let (mode_label, mode_color) = if sub.simulation_mode {
        ("SIM", "#fde68a")
    } else {
        ("LIVE", "#9ef8c7")
    };
    let alloc_str = if sub.copy_mode == "proportional" {
        format!("x{:.4}", sub.allocation)
    } else {
        format!("${:.2}", sub.allocation)
    };

    rsx! {
        div { style: "display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; padding: 0.85rem 1rem; border: 1px solid rgba(148,163,184,0.18); border-radius: 12px; background: rgba(15,23,42,0.55);",
            div { style: "display: flex; flex-direction: column; gap: 0.25rem; min-width: 0;",
                div { style: "display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap;",
                    span { style: "color: var(--text-primary); font-weight: 700; font-size: 0.95rem;", "{sub.leader_name}" }
                    span { style: "font-size: 0.66rem; padding: 0.14rem 0.5rem; border-radius: 999px; border: 1px solid rgba(0,182,133,0.4); color: #9ef8c7;", "{sub.exchange.to_uppercase()}" }
                    span { style: "font-size: 0.66rem; padding: 0.14rem 0.5rem; border-radius: 999px; border: 1px solid {mode_color}; color: {mode_color};", "{mode_label}" }
                }
                div { style: "color: rgba(148,163,184,0.78); font-size: 0.78rem;",
                    "{sub.copy_mode} \u{00b7} {alloc_str} \u{00b7} " { copy_trading_text(lang, "row.mirrored") } " {sub.total_mirrored} (\u{2713} {sub.successful_mirrors} / \u{2717} {sub.failed_mirrors})"
                }
                if let Some(msg) = row_status.read().as_ref() {
                    div { style: "color: #fca5a5; font-size: 0.74rem;", "{msg}" }
                }
            }
            button {
                r#type: "button",
                disabled: *removing.read(),
                style: "appearance: none; cursor: pointer; padding: 0.5rem 0.9rem; border-radius: 8px; background: transparent; color: #fca5a5; border: 1px solid rgba(252,165,165,0.4); font-weight: 600; font-size: 0.82rem; flex-shrink: 0;",
                onclick: {
                    to_owned![removing, row_status, refresh_subs];
                    let sub_id = sub.sub_id.clone();
                    move |_| {
                        #[cfg(target_arch = "wasm32")]
                        {
                            if *removing.read() {
                                return;
                            }
                            removing.set(true);
                            row_status.set(None);
                            let path = format!("/api/copy-trading/subscriptions/{sub_id}");
                            to_owned![removing, row_status, refresh_subs];
                            spawn_local(async move {
                                match grpc_json::<serde_json::Value>("DELETE", &path, None).await {
                                    Ok(_) => {
                                        let cur = *refresh_subs.read();
                                        refresh_subs.set(cur + 1);
                                    }
                                    Err(e) => {
                                        row_status.set(Some(format!(
                                            "{}{e}",
                                            copy_trading_text(lang, "row.remove_failed_prefix")
                                        )));
                                        removing.set(false);
                                    }
                                }
                            });
                        }
                    }
                },
                if *removing.read() { { copy_trading_text(lang, "row.removing") } } else { { copy_trading_text(lang, "row.remove") } }
            }
        }
    }
}
