#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

#[cfg(target_arch = "wasm32")]
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::components::auth_panel::redirect_to_login;
#[cfg(target_arch = "wasm32")]
use crate::grpc;
use crate::{
    components::live_candle_graph::{BotRealtimeSnapshot, DataSource, LiveCandleGraph},
    i18n::{t, Language},
    seo::{analytics_seo, apply_seo},
};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AnalyticsBot {
    id: String,
    name: String,
    symbol: String,
    #[serde(default)]
    broker: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    simulation_mode: bool,
    #[serde(default)]
    profit: f64,
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    winning_trades: i32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AnalyticsPerformanceResponse {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    performance: AnalyticsPerformance,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AnalyticsPerformance {
    #[serde(default)]
    total_trades: i32,
    #[serde(default)]
    winning_trades: i32,
    #[serde(default)]
    losing_trades: i32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    total_profit_loss: f64,
    #[serde(default)]
    average_profit_loss: f64,
    #[serde(default)]
    best_trade: f64,
    #[serde(default)]
    worst_trade: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AnalyticsTradeItem {
    #[serde(default)]
    id: String,
    #[serde(default)]
    order_type: String,
    #[serde(default, deserialize_with = "de_f64")]
    quantity: f64,
    #[serde(default, deserialize_with = "de_f64")]
    price: f64,
    #[serde(default, deserialize_with = "de_f64")]
    total_amount: f64,
    #[serde(default, deserialize_with = "de_opt_f64")]
    profit_loss: Option<f64>,
    #[serde(default)]
    timestamp: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AnalyticsIndicators {
    #[serde(default, deserialize_with = "de_opt_f64")]
    rsi: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64")]
    macd: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64", alias = "short_ema")]
    ema_short: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64", alias = "long_ema")]
    ema_long: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64")]
    vwap: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64")]
    signal: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64")]
    bollinger_upper: Option<f64>,
    #[serde(default, deserialize_with = "de_opt_f64")]
    bollinger_lower: Option<f64>,
    #[serde(default)]
    recommendation: Option<String>,
}

fn analytics_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "loading" => "Loading your bot analytics...",
            "eyebrow" => "Per-bot analytics",
            "subtitle" => "Drill into each of your trading bots: live candles, technical indicators, realized performance, and full trade history so you can judge and tune the bot.",
            "active" => "Active",
            "paused" => "Paused",
            "simulation" => "Simulation",
            "live" => "Live",
            "empty.title" => "No bots yet",
            "empty.body" => "Create or follow a bot from the dashboard to see detailed analytics here.",
            "select_bot" => "Select a bot",
            "perf.title" => "Performance summary",
            "derived.title" => "Derived metrics",
            "history.title" => "Trade history",
            "history.empty" => "No recorded trades yet for this bot.",
            "history.count_suffix" => "recorded trades",
            "history.open" => "Open",
            _ => key,
        },
        Language::PtBr => match key {
            "loading" => "Carregando as analises do seu bot...",
            "eyebrow" => "Analises por bot",
            "subtitle" => "Aprofunde em cada um dos seus bots de trading: candles ao vivo, indicadores tecnicos, performance realizada e historico completo para avaliar e ajustar o bot.",
            "active" => "Ativo",
            "paused" => "Pausado",
            "simulation" => "Simulacao",
            "live" => "Ao vivo",
            "empty.title" => "Ainda nao ha bots",
            "empty.body" => "Crie ou siga um bot no painel para ver analises detalhadas aqui.",
            "select_bot" => "Selecione um bot",
            "perf.title" => "Resumo de performance",
            "derived.title" => "Metricas derivadas",
            "history.title" => "Historico de trades",
            "history.empty" => "Ainda nao ha trades registrados para este bot.",
            "history.count_suffix" => "trades registrados",
            "history.open" => "Aberto",
            _ => analytics_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "loading" => "Cargando la analitica de tu bot...",
            "eyebrow" => "Analitica por bot",
            "subtitle" => "Profundiza en cada uno de tus bots de trading: velas en vivo, indicadores tecnicos, rendimiento realizado e historial completo para evaluar y ajustar el bot.",
            "active" => "Activo",
            "paused" => "Pausado",
            "simulation" => "Simulacion",
            "live" => "En vivo",
            "empty.title" => "Aun no hay bots",
            "empty.body" => "Crea o sigue un bot desde el panel para ver aqui la analitica detallada.",
            "select_bot" => "Selecciona un bot",
            "perf.title" => "Resumen de rendimiento",
            "derived.title" => "Metricas derivadas",
            "history.title" => "Historial de operaciones",
            "history.empty" => "Todavia no hay operaciones registradas para este bot.",
            "history.count_suffix" => "operaciones registradas",
            "history.open" => "Abierta",
            _ => analytics_text(Language::EnUs, key),
        },
    }
}

fn de_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    })
}

fn de_opt_f64<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Null => None,
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    })
}

#[component]
pub fn AnalyticsPage(lang: Language) -> Element {
    let language = lang;
    let seo = analytics_seo(language);
    use_effect(move || apply_seo(&seo));

    #[cfg(target_arch = "wasm32")]
    let navigator = use_navigator();

    let auth_checked = use_signal(|| cfg!(not(target_arch = "wasm32")));
    let bots = use_signal(Vec::<AnalyticsBot>::new);
    let selected_bot_id = use_signal(|| Option::<String>::None);
    let performance = use_signal(|| Option::<AnalyticsPerformance>::None);
    let trade_history = use_signal(Vec::<AnalyticsTradeItem>::new);
    let indicators = use_signal(AnalyticsIndicators::default);
    let status = use_signal(|| Option::<String>::None);
    let snapshot = use_signal(BotRealtimeSnapshot::default);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![auth_checked, bots, selected_bot_id, status];
            let navigator = navigator.clone();
            move || {
                if *auth_checked.read() {
                    return;
                }
                spawn_local({
                    to_owned![auth_checked, bots, selected_bot_id, status];
                    let navigator = navigator.clone();
                    async move {
                        let list = fetch_analytics_bots().await;
                        match list {
                            Ok(items) => {
                                if items.is_empty() {
                                    status.set(Some(
                                        "No bots yet — create one from the dashboard to see detailed analytics."
                                            .to_string(),
                                    ));
                                }
                                if let Some(first) = items.first() {
                                    selected_bot_id.set(Some(first.id.clone()));
                                }
                                bots.set(items);
                                auth_checked.set(true);
                            }
                            Err(_) => {
                                auth_checked.set(true);
                                navigator.replace(Route::LoginRoute { lang: language });
                            }
                        }
                    }
                });
            }
        });

        use_effect({
            to_owned![selected_bot_id, performance, trade_history, indicators, snapshot, status];
            move || {
                let Some(id) = selected_bot_id.read().clone() else {
                    return;
                };
                spawn_local({
                    to_owned![performance, trade_history, indicators, snapshot, status];
                    async move {
                        snapshot.set(BotRealtimeSnapshot::default());
                        match fetch_analytics_performance(&id).await {
                            Ok(resp) => performance.set(Some(resp.performance)),
                            Err(err) => status.set(Some(err)),
                        }
                        match fetch_analytics_trades(&id, 60).await {
                            Ok(items) => trade_history.set(items),
                            Err(_) => trade_history.set(Vec::new()),
                        }
                        if let Ok(values) = fetch_analytics_indicators(&id).await {
                            indicators.set(values);
                        }
                    }
                });
            }
        });
    }

    let selected = selected_bot_id
        .read()
        .as_ref()
        .and_then(|id| bots.read().iter().find(|bot| &bot.id == id).cloned());

    let chart_source = selected
        .as_ref()
        .map(|bot| DataSource::TradingBot {
            bot_id: bot.id.clone(),
            ws_url: format!("/ws/{}", bot.id),
            symbol: Some(
                bot.symbol
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_ascii_uppercase(),
            ),
            interval: Some("5m".to_string()),
        })
        .unwrap_or(DataSource::Mock);

    let perf = performance.read().clone().unwrap_or_default();
    let indicator_snapshot = indicators.read().clone();
    let profit_factor = compute_profit_factor(&trade_history.read());
    let avg_trade_amount = compute_avg_trade_amount(&trade_history.read());
    let last_trade_ts = trade_history
        .read()
        .iter()
        .next()
        .map(|item| short_timestamp(&item.timestamp))
        .unwrap_or_else(|| "--".to_string());

    if !*auth_checked.read() {
        return rsx! {
            div { class: "container", style: "padding: 7rem 0 3rem; text-align: center; color: var(--text-muted);",
                { analytics_text(language, "loading") }
            }
        };
    }

    rsx! {
        div { class: "container", style: "padding: 7.25rem 0 3rem;",
            div {
                style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    p { style: "margin: 0; color: var(--accent-green); font-size: 0.8rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", { analytics_text(language, "eyebrow") } }
                    h1 { style: "margin: 0.35rem 0 0; color: var(--text-light); font-size: clamp(2rem, 3vw, 2.8rem);", { t(language, "analytics.title") } }
                    p { style: "margin: 0.55rem 0 0; color: var(--text-muted); max-width: 52rem;", { analytics_text(language, "subtitle") } }
                }
                div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap;",
                    if let Some(bot) = selected.as_ref() {
                        span { class: if bot.is_active { "badge badge-success" } else { "badge badge-warning" },
                            { if bot.is_active { analytics_text(language, "active") } else { analytics_text(language, "paused") } }
                        }
                        if bot.simulation_mode {
                            span { class: "badge badge-info", { analytics_text(language, "simulation") } }
                        } else {
                            span { class: "badge badge-dark", { analytics_text(language, "live") } }
                        }
                    }
                }
            }

            if let Some(status_msg) = status.read().clone() {
                div { style: "margin-bottom: 1rem; padding: 0.75rem 1rem; border-radius: 14px; background: rgba(255, 255, 255, 0.04); color: var(--text-muted); border: 1px solid rgba(255,255,255,0.08);",
                    "{status_msg}"
                }
            }

            if bots.read().is_empty() {
                div { class: "card", style: "padding: 2rem; text-align: center; border-radius: 22px; background: rgba(255, 255, 255, 0.02); border: 1px dashed rgba(255, 255, 255, 0.12);",
                    h3 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { analytics_text(language, "empty.title") } }
                    p { style: "color: var(--text-muted); margin: 0;", { analytics_text(language, "empty.body") } }
                }
            } else {
                div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-bottom: 1.1rem;",
                    for bot in bots.read().iter() {
                        {
                            let id = bot.id.clone();
                            let is_selected = selected_bot_id.read().as_deref() == Some(id.as_str());
                            let label = if bot.name.trim().is_empty() { bot.symbol.clone() } else { bot.name.clone() };
                            let symbol = bot.symbol.clone();
                            let mut selected_bot_id = selected_bot_id.clone();
                            rsx! {
                                button {
                                    class: if is_selected { "btn btn-primary-custom" } else { "btn btn-outline-custom" },
                                    style: "display: flex; gap: 0.45rem; align-items: center;",
                                    onclick: move |_| selected_bot_id.set(Some(id.clone())),
                                    span { "{label}" }
                                    span { style: "color: rgba(148,163,184,0.78); font-size: 0.78rem;", "{symbol}" }
                                }
                            }
                        }
                    }
                }

                div {
                    style: "display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(320px, 0.9fr); gap: 1rem; align-items: start;",

                    div {
                        class: "card",
                        style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                        div { style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; margin-bottom: 0.9rem; flex-wrap: wrap;",
                            div {
                                h3 { style: "margin: 0; color: var(--text-light);",
                                    { if let Some(bot) = selected.as_ref() { bot.name.clone() } else { analytics_text(language, "select_bot").to_string() } }
                                }
                                if let Some(bot) = selected.as_ref() {
                                    p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.88rem;", "{bot.symbol} · {bot.broker}" }
                                }
                            }
                        }
                        LiveCandleGraph {
                            lang: language,
                            source: chart_source,
                            height: 360,
                            on_bot_snapshot: {
                                let mut snapshot = snapshot.clone();
                                move |next: BotRealtimeSnapshot| snapshot.set(next)
                            },
                        }
                        {
                            let live = snapshot.read().clone();
                            rsx! {
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 0.45rem; margin-top: 0.75rem;",
                                    { tiny_metric("Price", format_optional_number(live.price, 4)) }
                                    { tiny_metric("Volume", format_optional_number(live.volume, 2)) }
                                    { tiny_metric("RSI", format_optional_metric(live.rsi.or(indicator_snapshot.rsi), 2)) }
                                    { tiny_metric("MACD", format_optional_metric(live.macd.or(indicator_snapshot.macd), 4)) }
                                    { tiny_metric("EMA short", format_optional_metric(live.ema_short.or(indicator_snapshot.ema_short), 2)) }
                                    { tiny_metric("EMA long", format_optional_metric(live.ema_long.or(indicator_snapshot.ema_long), 2)) }
                                    { tiny_metric("VWAP", format_optional_metric(live.vwap.or(indicator_snapshot.vwap), 2)) }
                                    { tiny_metric("Bollinger Upper", format_optional_metric(live.bollinger_upper.or(indicator_snapshot.bollinger_upper), 2)) }
                                    { tiny_metric("Bollinger Lower", format_optional_metric(live.bollinger_lower.or(indicator_snapshot.bollinger_lower), 2)) }
                                    { tiny_metric("Signal", format_optional_metric(live.signal.or(indicator_snapshot.signal), 2)) }
                                }
                            }
                        }
                    }

                    div { style: "display: grid; gap: 1rem;",
                        div {
                            class: "card",
                            style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                            h3 { style: "margin: 0 0 0.9rem; color: var(--text-light);", { analytics_text(language, "perf.title") } }
                            div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 0.55rem;",
                                { big_metric("Total trades", format!("{}", perf.total_trades), "") }
                                { big_metric("Win rate", format!("{:.2}%", perf.win_rate), "") }
                                { big_metric("Wins", format!("{}", perf.winning_trades), "positive-ok") }
                                { big_metric("Losses", format!("{}", perf.losing_trades), "negative-ok") }
                                { signed_metric("Total P&L", perf.total_profit_loss) }
                                { signed_metric("Average trade", perf.average_profit_loss) }
                                { signed_metric("Best trade", perf.best_trade) }
                                { signed_metric("Worst trade", perf.worst_trade) }
                            }
                        }

                        div {
                            class: "card",
                            style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                            h3 { style: "margin: 0 0 0.9rem; color: var(--text-light);", { analytics_text(language, "derived.title") } }
                            div { style: "display: grid; gap: 0.55rem;",
                                { big_metric("Profit factor", profit_factor_label(profit_factor), "") }
                                { big_metric("Avg notional per trade", format!("${:.2}", avg_trade_amount), "") }
                                { big_metric("Recommendation", indicator_snapshot.recommendation.clone().unwrap_or_else(|| "--".to_string()), "") }
                                { big_metric("Last trade", last_trade_ts, "") }
                            }
                            p { style: "margin: 0.9rem 0 0; color: rgba(148,163,184,0.68); font-size: 0.82rem;", "Profit factor = gross wins / gross losses on recent recorded trades." }
                        }
                    }
                }

                div {
                    class: "card",
                    style: "margin-top: 1rem; border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                    div { style: "display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 0.85rem; gap: 0.75rem; flex-wrap: wrap;",
                        h3 { style: "margin: 0; color: var(--text-light);", { analytics_text(language, "history.title") } }
                        span { style: "color: var(--text-muted); font-size: 0.82rem;", "{trade_history.read().len()} {analytics_text(language, \"history.count_suffix\")}" }
                    }
                    if trade_history.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { analytics_text(language, "history.empty") } }
                    } else {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; min-width: 640px;",
                                thead {
                                    tr {
                                        {history_th("#")}
                                        {history_th("Side")}
                                        {history_th("Qty")}
                                        {history_th("Price")}
                                        {history_th("Total")}
                                        {history_th("P&L")}
                                        {history_th("Time")}
                                    }
                                }
                                tbody {
                                    for (idx, item) in trade_history.read().iter().enumerate() {
                                        {
                                            let side = item.order_type.clone();
                                            let side_style = if side.eq_ignore_ascii_case("buy") { "color: #00c896; font-weight: 700;" } else { "color: #ff7070; font-weight: 700;" };
                                            let pnl_style = item.profit_loss.map(|value| if value >= 0.0 { "color: #00c896;" } else { "color: #ff7070;" }).unwrap_or("color: rgba(148,163,184,0.6);");
                                            rsx! {
                                                tr { style: "border-top: 1px solid rgba(148, 163, 184, 0.08);",
                                                    td { style: "padding: 0.6rem 0.65rem; color: rgba(148,163,184,0.65); font-size: 0.75rem;", "#{idx + 1}" }
                                                    td { style: format!("padding: 0.6rem 0.65rem; {}", side_style), "{side}" }
                                                    td { style: "padding: 0.6rem 0.65rem;", "{item.quantity:.4}" }
                                                    td { style: "padding: 0.6rem 0.65rem;", "${item.price:.4}" }
                                                    td { style: "padding: 0.6rem 0.65rem;", "${item.total_amount:.2}" }
                                                    td { style: format!("padding: 0.6rem 0.65rem; {}", pnl_style),
                                                        { item.profit_loss.map(signed_money).unwrap_or_else(|| analytics_text(language, "history.open").to_string()) }
                                                    }
                                                    td { style: "padding: 0.6rem 0.65rem; color: rgba(148,163,184,0.68);", "{short_timestamp(&item.timestamp)}" }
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
}

fn tiny_metric(label: &'static str, value: String) -> Element {
    rsx! {
        div {
            style: "padding: 0.55rem 0.7rem; border-radius: 12px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255,255,255,0.025);",
            div { style: "color: var(--text-muted); font-size: 0.7rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
            div { style: "margin-top: 0.2rem; color: var(--text-light); font-weight: 700;", "{value}" }
        }
    }
}

fn big_metric(label: &'static str, value: String, _color_hint: &'static str) -> Element {
    rsx! {
        div { style: "padding: 0.75rem 0.85rem; border-radius: 14px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255,255,255,0.025);",
            div { style: "color: var(--text-muted); font-size: 0.74rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
            div { style: "margin-top: 0.3rem; color: var(--text-light); font-weight: 800; font-size: 1.05rem;", "{value}" }
        }
    }
}

fn signed_metric(label: &'static str, value: f64) -> Element {
    let color = if value >= 0.0 { "#00c896" } else { "#ff7070" };
    let formatted = signed_money(value);
    rsx! {
        div { style: "padding: 0.75rem 0.85rem; border-radius: 14px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255,255,255,0.025);",
            div { style: "color: var(--text-muted); font-size: 0.74rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
            div { style: format!("margin-top: 0.3rem; font-weight: 800; font-size: 1.05rem; color: {};", color), "{formatted}" }
        }
    }
}

fn history_th(label: &'static str) -> Element {
    rsx! {
        th { style: "text-align: left; padding: 0.55rem 0.65rem; color: var(--text-muted); font-size: 0.72rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
    }
}

fn signed_money(value: f64) -> String {
    if value >= 0.0 {
        format!("+${:.2}", value)
    } else {
        format!("-${:.2}", value.abs())
    }
}

fn format_optional_number(value: Option<f64>, decimals: usize) -> String {
    value
        .map(|v| format!("{:.*}", decimals, v))
        .unwrap_or_else(|| "--".to_string())
}

fn format_optional_metric(value: Option<f64>, decimals: usize) -> String {
    format_optional_number(value, decimals)
}

fn compute_profit_factor(trades: &[AnalyticsTradeItem]) -> Option<f64> {
    let (wins, losses) = trades.iter().fold((0.0, 0.0), |(w, l), t| {
        match t.profit_loss {
            Some(value) if value > 0.0 => (w + value, l),
            Some(value) if value < 0.0 => (w, l + value.abs()),
            _ => (w, l),
        }
    });
    if losses == 0.0 {
        if wins > 0.0 {
            None
        } else {
            Some(0.0)
        }
    } else {
        Some(wins / losses)
    }
}

fn compute_avg_trade_amount(trades: &[AnalyticsTradeItem]) -> f64 {
    if trades.is_empty() {
        return 0.0;
    }
    let sum: f64 = trades.iter().map(|t| t.total_amount).sum();
    sum / trades.len() as f64
}

fn profit_factor_label(value: Option<f64>) -> String {
    match value {
        Some(v) if v > 0.0 => format!("{:.2}", v),
        Some(_) => "0.00".to_string(),
        None => "∞".to_string(),
    }
}

fn short_timestamp(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "--".to_string();
    }
    if let Some(t_idx) = raw.find('T') {
        let time_part = &raw[t_idx + 1..];
        let end = time_part.find('.').unwrap_or(time_part.len().min(8));
        format!("{} {}", &raw[..t_idx], &time_part[..end.min(time_part.len())])
    } else {
        raw.chars().take(19).collect()
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics_bots() -> Result<Vec<AnalyticsBot>, String> {
    let list = grpc::list_bots().await?;
    Ok(list
        .into_iter()
        .map(|bot| AnalyticsBot {
            id: bot.id,
            name: bot.name,
            symbol: bot.symbol,
            broker: bot.broker,
            is_active: bot.is_active,
            simulation_mode: bot.simulation_mode,
            profit: bot.profit,
            total_trades: bot.total_trades,
            winning_trades: bot.winning_trades,
        })
        .collect())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics_performance(bot_id: &str) -> Result<AnalyticsPerformanceResponse, String> {
    rest_json("GET", &format!("/api/bots/{bot_id}/performance"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics_trades(
    bot_id: &str,
    limit: usize,
) -> Result<Vec<AnalyticsTradeItem>, String> {
    rest_json(
        "GET",
        &format!("/api/trading/history/{bot_id}?limit={limit}"),
        None,
    )
    .await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_analytics_indicators(bot_id: &str) -> Result<AnalyticsIndicators, String> {
    rest_json(
        "GET",
        &format!("/api/bots/{bot_id}/technical-indicators"),
        None,
    )
    .await
}
