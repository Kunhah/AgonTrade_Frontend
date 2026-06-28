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
    components::charts::{
        BarChartSvg, BarDatum, DrawdownChartSvg, HeatCell, HeatmapSvg, LineChartSvg,
    },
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

/// Envelope for the bot decision journal (`/api/bots/{id}/decisions`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotDecisionsResponse {
    #[serde(default)]
    decisions: Vec<BotDecisionItem>,
}

/// One row of the bot's activity feed. Numeric fields arrive as strings (or
/// null) from the bot service, so they stay `Option<String>` for display.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotDecisionItem {
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    action: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    recommendation: Option<String>,
    #[serde(default)]
    confidence: Option<String>,
    #[serde(default)]
    rsi: Option<String>,
    #[serde(default)]
    price: Option<String>,
    #[serde(default)]
    trend_ma: Option<String>,
}

/// Rich performance metrics — shape shared by the bot service
/// (`/api/account/performance`) and the arbitrage service
/// (`/api/arbitrage/api/v1/metrics`). Unknown fields (e.g. arbitrage's extra
/// `volume`) are ignored by serde.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct PerfMetrics {
    #[serde(default)]
    total_realized_pnl: f64,
    #[serde(default)]
    gross_profit: f64,
    #[serde(default)]
    gross_loss: f64,
    #[serde(default)]
    total_fees: f64,
    #[serde(default)]
    closed_trades: i64,
    #[serde(default)]
    winning_trades: i64,
    #[serde(default)]
    losing_trades: i64,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    profit_factor: Option<f64>,
    #[serde(default)]
    expectancy: f64,
    #[serde(default)]
    best_trade: f64,
    #[serde(default)]
    worst_trade: f64,
    #[serde(default)]
    max_drawdown: f64,
    #[serde(default)]
    max_drawdown_pct: Option<f64>,
    #[serde(default)]
    sharpe_ratio: Option<f64>,
    #[serde(default)]
    sortino_ratio: Option<f64>,
    #[serde(default)]
    capital_base: Option<f64>,
    #[serde(default)]
    return_pct: Option<f64>,
    #[serde(default)]
    annualized_return_pct: Option<f64>,
    #[serde(default)]
    monthly: Vec<PeriodReturn>,
    #[serde(default)]
    annual: Vec<PeriodReturn>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct PeriodReturn {
    #[serde(default)]
    period: String,
    #[serde(default)]
    realized_pnl: f64,
    #[serde(default)]
    trades: i64,
    #[serde(default)]
    return_pct: Option<f64>,
}

/// All-time totals straight from the never-expiring counter tables.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct LifetimeTotals {
    #[serde(default)]
    total_pnl: f64,
    #[serde(default)]
    total_trades: i64,
    #[serde(default)]
    winning_trades: i64,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    best_trade: f64,
    #[serde(default)]
    worst_trade: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AccountPerformanceResponse {
    #[serde(default)]
    bot_count: i64,
    #[serde(default)]
    active_bots: i64,
    #[serde(default)]
    lifetime: LifetimeTotals,
    #[serde(default)]
    metrics: PerfMetrics,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct ArbMetricsResponse {
    #[serde(default)]
    metrics: PerfMetrics,
}

// ---------------------------------------------------------------------------
// Rich analytics endpoints: /api/bots/{id}/analytics + /api/account/analytics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct EquityPoint {
    #[serde(default)]
    t: i64,
    #[serde(default)]
    equity: f64,
    #[serde(default)]
    drawdown_pct: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct VolumePoint {
    #[serde(default)]
    t: i64,
    #[serde(default)]
    volume: f64,
    #[serde(default)]
    trades: u32,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct HourBucket {
    #[serde(default)]
    hour: u8,
    #[serde(default)]
    trades: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    net_pnl: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct DowBucket {
    #[serde(default)]
    dow: u8,
    #[serde(default)]
    label: String,
    #[serde(default)]
    trades: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    net_pnl: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct TimeHeatCell {
    #[serde(default)]
    hour: u8,
    #[serde(default)]
    dow: u8,
    #[serde(default)]
    trades: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    net_pnl: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BotAnalyticsResponse {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    equity_curve: Vec<EquityPoint>,
    #[serde(default)]
    volume_series: Vec<VolumePoint>,
    #[serde(default)]
    hour_of_day: Vec<HourBucket>,
    #[serde(default)]
    day_of_week: Vec<DowBucket>,
    #[serde(default)]
    time_heatmap: Vec<TimeHeatCell>,
    #[serde(default)]
    best_hour: Option<u8>,
    #[serde(default)]
    worst_hour: Option<u8>,
    #[serde(default)]
    best_dow: Option<u8>,
    #[serde(default)]
    worst_dow: Option<u8>,
    #[serde(default)]
    metrics: PerfMetrics,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AccountBotAnalytics {
    #[serde(default)]
    bot_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    net_pnl: f64,
    #[serde(default)]
    return_pct: Option<f64>,
    #[serde(default)]
    win_rate: f64,
    #[serde(default)]
    max_drawdown_pct: Option<f64>,
    #[serde(default)]
    trades: u32,
    #[serde(default)]
    best_hour: Option<u8>,
    #[serde(default)]
    best_dow: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AccountAnalyticsResponse {
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    bots: Vec<AccountBotAnalytics>,
    #[serde(default)]
    equity_curve: Vec<EquityPoint>,
    #[serde(default)]
    hour_of_day: Vec<HourBucket>,
    #[serde(default)]
    day_of_week: Vec<DowBucket>,
    #[serde(default)]
    time_heatmap: Vec<TimeHeatCell>,
    #[serde(default)]
    best_bot: Option<String>,
    #[serde(default)]
    worst_bot: Option<String>,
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
    let decisions = use_signal(Vec::<BotDecisionItem>::new);
    let indicators = use_signal(AnalyticsIndicators::default);
    let status = use_signal(|| Option::<String>::None);
    let snapshot = use_signal(BotRealtimeSnapshot::default);
    // Account-wide performance (all bots aggregated) + arbitrage performance.
    let account = use_signal(|| Option::<AccountPerformanceResponse>::None);
    let arb = use_signal(|| Option::<PerfMetrics>::None);
    // Rich analytics: per-bot time/equity analytics + account-wide bot ranking.
    let bot_analytics = use_signal(|| Option::<BotAnalyticsResponse>::None);
    let account_analytics = use_signal(|| Option::<AccountAnalyticsResponse>::None);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![auth_checked, bots, selected_bot_id, status, account, arb, account_analytics];
            let navigator = navigator.clone();
            move || {
                if *auth_checked.read() {
                    return;
                }
                spawn_local({
                    to_owned![auth_checked, bots, selected_bot_id, status, account, arb, account_analytics];
                    let navigator = navigator.clone();
                    async move {
                        // Account-wide + arbitrage performance load in parallel
                        // with the bot list; failures leave the panel empty.
                        if let Ok(acc) = fetch_account_performance().await {
                            account.set(Some(acc));
                        }
                        if let Ok(m) = fetch_arbitrage_metrics().await {
                            arb.set(Some(m));
                        }
                        if let Ok(aa) = fetch_account_analytics().await {
                            account_analytics.set(Some(aa));
                        }
                        let list = fetch_analytics_bots().await;
                        match list {
                            Ok(items) => {
                                if items.is_empty() {
                                    status.set(Some(
                                        t(language, "analytics.status_no_bots").to_string(),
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
            to_owned![selected_bot_id, performance, trade_history, decisions, indicators, snapshot, status, bot_analytics];
            move || {
                let Some(id) = selected_bot_id.read().clone() else {
                    return;
                };
                spawn_local({
                    to_owned![performance, trade_history, decisions, indicators, snapshot, status, bot_analytics];
                    async move {
                        snapshot.set(BotRealtimeSnapshot::default());
                        bot_analytics.set(None);
                        match fetch_analytics_performance(&id).await {
                            Ok(resp) => performance.set(Some(resp.performance)),
                            Err(err) => status.set(Some(err)),
                        }
                        match fetch_analytics_trades(&id, 60).await {
                            Ok(items) => trade_history.set(items),
                            Err(_) => trade_history.set(Vec::new()),
                        }
                        match fetch_bot_decisions(&id).await {
                            Ok(items) => decisions.set(items),
                            Err(_) => decisions.set(Vec::new()),
                        }
                        if let Ok(values) = fetch_analytics_indicators(&id).await {
                            indicators.set(values);
                        }
                        match fetch_bot_analytics(&id).await {
                            Ok(a) => bot_analytics.set(Some(a)),
                            Err(_) => bot_analytics.set(None),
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
                { t(language, "analytics.loading") }
            }
        };
    }

    rsx! {
        div { class: "container", style: "padding: 7.25rem 0 3rem;",
            div {
                style: "display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; margin-bottom: 1.25rem;",
                div {
                    p { style: "margin: 0; color: var(--accent-green); font-size: 0.8rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", { t(language, "analytics.eyebrow") } }
                    h1 { style: "margin: 0.35rem 0 0; color: var(--text-light); font-size: clamp(2rem, 3vw, 2.8rem);", { t(language, "analytics.title") } }
                    p { style: "margin: 0.55rem 0 0; color: var(--text-muted); max-width: 52rem;", { t(language, "analytics.subtitle") } }
                }
                div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap;",
                    if let Some(bot) = selected.as_ref() {
                        span { class: if bot.is_active { "badge badge-success" } else { "badge badge-warning" },
                            { if bot.is_active { t(language, "analytics.status_active") } else { t(language, "analytics.status_paused") } }
                        }
                        if bot.simulation_mode {
                            span { class: "badge badge-info", { t(language, "analytics.status_simulation") } }
                        } else {
                            span { class: "badge badge-dark", { t(language, "analytics.status_live") } }
                        }
                    }
                }
            }

            { account_section(language, account.read().clone(), arb.read().clone()) }

            if let Some(aa) = account_analytics.read().clone() {
                { account_analytics_section(language, &aa) }
            }

            if let Some(status_msg) = status.read().clone() {
                div { style: "margin-bottom: 1rem; padding: 0.75rem 1rem; border-radius: 14px; background: rgba(255, 255, 255, 0.04); color: var(--text-muted); border: 1px solid rgba(255,255,255,0.08);",
                    "{status_msg}"
                }
            }

            if bots.read().is_empty() {
                div { class: "card", style: "padding: 2rem; text-align: center; border-radius: 22px; background: rgba(255, 255, 255, 0.02); border: 1px dashed rgba(255, 255, 255, 0.12);",
                    h3 { style: "color: var(--text-light); margin: 0 0 0.5rem;", { t(language, "analytics.empty_title") } }
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "analytics.empty_body") } }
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
                                    { if let Some(bot) = selected.as_ref() { bot.name.clone() } else { t(language, "analytics.select_bot").to_string() } }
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
                                    { tiny_metric(t(language, "analytics.metric_price"), format_optional_number(live.price, 4)) }
                                    { tiny_metric(t(language, "analytics.metric_volume"), format_optional_number(live.volume, 2)) }
                                    { tiny_metric(t(language, "analytics.metric_rsi"), format_optional_metric(live.rsi.or(indicator_snapshot.rsi), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_macd"), format_optional_metric(live.macd.or(indicator_snapshot.macd), 4)) }
                                    { tiny_metric(t(language, "analytics.metric_ema_short"), format_optional_metric(live.ema_short.or(indicator_snapshot.ema_short), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_ema_long"), format_optional_metric(live.ema_long.or(indicator_snapshot.ema_long), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_vwap"), format_optional_metric(live.vwap.or(indicator_snapshot.vwap), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_bollinger_upper"), format_optional_metric(live.bollinger_upper.or(indicator_snapshot.bollinger_upper), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_bollinger_lower"), format_optional_metric(live.bollinger_lower.or(indicator_snapshot.bollinger_lower), 2)) }
                                    { tiny_metric(t(language, "analytics.metric_signal"), format_optional_metric(live.signal.or(indicator_snapshot.signal), 2)) }
                                }
                            }
                        }
                    }

                    div { style: "display: grid; gap: 1rem;",
                        div {
                            class: "card",
                            style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                            h3 { style: "margin: 0 0 0.9rem; color: var(--text-light);", { t(language, "analytics.perf_title") } }
                            div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 0.55rem;",
                                { big_metric(t(language, "analytics.perf_total_trades"), format!("{}", perf.total_trades), "") }
                                { big_metric(t(language, "analytics.perf_win_rate"), format!("{:.2}%", perf.win_rate), "") }
                                { big_metric(t(language, "analytics.perf_wins"), format!("{}", perf.winning_trades), "positive-ok") }
                                { big_metric(t(language, "analytics.perf_losses"), format!("{}", perf.losing_trades), "negative-ok") }
                                { signed_metric(t(language, "analytics.perf_total_pnl"), perf.total_profit_loss) }
                                { signed_metric(t(language, "analytics.perf_average_trade"), perf.average_profit_loss) }
                                { signed_metric(t(language, "analytics.perf_best_trade"), perf.best_trade) }
                                { signed_metric(t(language, "analytics.perf_worst_trade"), perf.worst_trade) }
                            }
                        }

                        div {
                            class: "card",
                            style: "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                            h3 { style: "margin: 0 0 0.9rem; color: var(--text-light);", { t(language, "analytics.derived_title") } }
                            div { style: "display: grid; gap: 0.55rem;",
                                { big_metric(t(language, "analytics.derived_profit_factor"), profit_factor_label(profit_factor), "") }
                                { big_metric(t(language, "analytics.derived_avg_notional"), format!("${:.2}", avg_trade_amount), "") }
                                { big_metric(t(language, "analytics.derived_recommendation"), indicator_snapshot.recommendation.clone().unwrap_or_else(|| "--".to_string()), "") }
                                { big_metric(t(language, "analytics.derived_last_trade"), last_trade_ts, "") }
                            }
                            p { style: "margin: 0.9rem 0 0; color: rgba(148,163,184,0.68); font-size: 0.82rem;", { t(language, "analytics.derived_pf_note") } }
                        }
                    }
                }

                div {
                    class: "card",
                    style: "margin-top: 1rem; border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                    div { style: "display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 0.85rem; gap: 0.75rem; flex-wrap: wrap;",
                        h3 { style: "margin: 0; color: var(--text-light);", { t(language, "analytics.history_title") } }
                        span { style: "color: var(--text-muted); font-size: 0.82rem;", { format!("{} {}", trade_history.read().len(), t(language, "analytics.history_count_suffix")) } }
                    }
                    if trade_history.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "analytics.history_empty") } }
                    } else {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; min-width: 640px;",
                                thead {
                                    tr {
                                        {history_th(t(language, "analytics.th_num"))}
                                        {history_th(t(language, "analytics.th_side"))}
                                        {history_th(t(language, "analytics.th_qty"))}
                                        {history_th(t(language, "analytics.th_price"))}
                                        {history_th(t(language, "analytics.th_total"))}
                                        {history_th(t(language, "analytics.th_pnl"))}
                                        {history_th(t(language, "analytics.th_time"))}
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
                                                        { item.profit_loss.map(signed_money).unwrap_or_else(|| t(language, "analytics.history_open").to_string()) }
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

                div {
                    class: "card",
                    style: "margin-top: 1rem; border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));",
                    div { style: "display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 0.35rem; gap: 0.75rem; flex-wrap: wrap;",
                        h3 { style: "margin: 0; color: var(--text-light);", { t(language, "analytics.activity_title") } }
                        span { style: "color: var(--text-muted); font-size: 0.82rem;", { format!("{} {}", decisions.read().len(), t(language, "analytics.activity_count_suffix")) } }
                    }
                    p { style: "margin: 0 0 0.85rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;", { t(language, "analytics.activity_note") } }
                    if decisions.read().is_empty() {
                        p { style: "color: var(--text-muted); margin: 0;", { t(language, "analytics.activity_empty") } }
                    } else {
                        div { style: "overflow-x: auto;",
                            table { style: "width: 100%; border-collapse: collapse; min-width: 640px;",
                                thead {
                                    tr {
                                        {history_th(t(language, "analytics.th_time"))}
                                        {history_th(t(language, "analytics.th_action"))}
                                        {history_th(t(language, "analytics.th_detail"))}
                                        {history_th(t(language, "analytics.th_context"))}
                                    }
                                }
                                tbody {
                                    for item in decisions.read().iter() {
                                        {
                                            let badge = decision_badge_style(&item.action);
                                            let context = decision_context(item);
                                            rsx! {
                                                tr { style: "border-top: 1px solid rgba(148, 163, 184, 0.08);",
                                                    td { style: "padding: 0.6rem 0.65rem; color: rgba(148,163,184,0.68); white-space: nowrap; font-size: 0.78rem;", "{short_timestamp(&item.timestamp)}" }
                                                    td { style: "padding: 0.6rem 0.65rem;",
                                                        span { style: format!("display: inline-block; padding: 0.15rem 0.55rem; border-radius: 999px; font-size: 0.7rem; font-weight: 700; letter-spacing: 0.02em; {}", badge), "{item.action}" }
                                                    }
                                                    td { style: "padding: 0.6rem 0.65rem; color: var(--text-light); font-size: 0.85rem;", "{item.reason}" }
                                                    td { style: "padding: 0.6rem 0.65rem; color: rgba(148,163,184,0.7); font-size: 0.78rem; white-space: nowrap;", "{context}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(ba) = bot_analytics.read().clone() {
                    { bot_analytics_section(language, &ba) }
                }
            }
        }
    }
}

const PANEL_STYLE: &str = "border-radius: 24px; border: 1px solid rgba(148, 163, 184, 0.14); background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97));";

/// Merge two period (month or year) lists into one, summing PnL + trades by key.
/// `return_pct` is recomputed against `capital_base` when available.
fn merge_periods(a: &[PeriodReturn], b: &[PeriodReturn], capital_base: Option<f64>) -> Vec<PeriodReturn> {
    use std::collections::BTreeMap;
    let mut map: BTreeMap<String, (f64, i64)> = BTreeMap::new();
    for p in a.iter().chain(b.iter()) {
        let e = map.entry(p.period.clone()).or_insert((0.0, 0));
        e.0 += p.realized_pnl;
        e.1 += p.trades;
    }
    map.into_iter()
        .map(|(period, (pnl, trades))| PeriodReturn {
            period,
            realized_pnl: pnl,
            trades,
            return_pct: capital_base.and_then(|cb| (cb > 0.0).then_some(pnl / cb * 100.0)),
        })
        .collect()
}

fn fmt_opt_pct(value: Option<f64>) -> String {
    value.map(|v| format!("{:+.2}%", v)).unwrap_or_else(|| "--".to_string())
}

fn fmt_opt_ratio(value: Option<f64>) -> String {
    value.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())
}

/// A KPI tile with a colored value and a muted meta line.
fn kpi_tile(label: &'static str, value: String, color: &str, meta: String) -> Element {
    rsx! {
        div { style: "padding: 0.8rem 0.9rem; border-radius: 16px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255,255,255,0.025);",
            div { style: "color: var(--text-muted); font-size: 0.72rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
            div { style: format!("margin-top: 0.3rem; font-weight: 800; font-size: 1.25rem; color: {};", color), "{value}" }
            div { style: "margin-top: 0.2rem; color: rgba(148,163,184,0.6); font-size: 0.72rem;", "{meta}" }
        }
    }
}

/// One row in the period-returns table.
fn period_row(p: &PeriodReturn) -> Element {
    let pnl_color = if p.realized_pnl >= 0.0 { "#00c896" } else { "#ff7070" };
    let pnl = signed_money(p.realized_pnl);
    let ret = fmt_opt_pct(p.return_pct);
    let ret_color = match p.return_pct {
        Some(v) if v >= 0.0 => "#00c896",
        Some(_) => "#ff7070",
        None => "rgba(148,163,184,0.6)",
    };
    let period = p.period.clone();
    let trades = p.trades;
    rsx! {
        tr { style: "border-top: 1px solid rgba(148, 163, 184, 0.08);",
            td { style: "padding: 0.5rem 0.65rem; color: var(--text-light);", "{period}" }
            td { style: format!("padding: 0.5rem 0.65rem; text-align: right; font-weight: 700; color: {};", pnl_color), "{pnl}" }
            td { style: format!("padding: 0.5rem 0.65rem; text-align: right; color: {};", ret_color), "{ret}" }
            td { style: "padding: 0.5rem 0.65rem; text-align: right; color: rgba(148,163,184,0.7);", "{trades}" }
        }
    }
}

fn period_table(language: Language, title: &'static str, periods: Vec<PeriodReturn>) -> Element {
    rsx! {
        div { class: "card", style: format!("flex: 1 1 320px; min-width: 280px; {}", PANEL_STYLE),
            h4 { style: "margin: 0 0 0.7rem; color: var(--text-light); font-size: 0.95rem;", "{title}" }
            if periods.is_empty() {
                p { style: "color: var(--text-muted); margin: 0; font-size: 0.85rem;", { t(language, "analytics.period_empty") } }
            } else {
                {
                    // Visualize returns per period as signed bars (green/red) above the table.
                    let bars: Vec<BarDatum> = periods
                        .iter()
                        .map(|p| BarDatum {
                            label: p.period.clone(),
                            value: p.return_pct.unwrap_or(0.0),
                        })
                        .collect();
                    rsx! { BarChartSvg { bars, title: None, height: Some(170) } }
                }
                div { style: "overflow-x: auto; margin-top: 0.6rem;",
                    table { style: "width: 100%; border-collapse: collapse;",
                        thead {
                            tr {
                                th { style: "text-align: left; padding: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.7rem; text-transform: uppercase;", { t(language, "analytics.period_th_period") } }
                                th { style: "text-align: right; padding: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.7rem; text-transform: uppercase;", { t(language, "analytics.period_th_pnl") } }
                                th { style: "text-align: right; padding: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.7rem; text-transform: uppercase;", { t(language, "analytics.period_th_return") } }
                                th { style: "text-align: right; padding: 0.45rem 0.65rem; color: var(--text-muted); font-size: 0.7rem; text-transform: uppercase;", { t(language, "analytics.period_th_trades") } }
                            }
                        }
                        tbody {
                            for p in periods.iter() {
                                { period_row(p) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Compact source summary card (bots vs arbitrage).
fn source_card(language: Language, label: &'static str, pnl: f64, trades: i64, win_rate: f64) -> Element {
    let color = if pnl >= 0.0 { "#00c896" } else { "#ff7070" };
    let pnl_str = signed_money(pnl);
    let meta = format!(
        "{} {} · {:.1}% {}",
        trades,
        t(language, "analytics.source_trades"),
        win_rate,
        t(language, "analytics.source_win")
    );
    rsx! {
        div { style: "flex: 1 1 200px; min-width: 180px; padding: 0.85rem 1rem; border-radius: 16px; border: 1px solid rgba(148, 163, 184, 0.12); background: rgba(255,255,255,0.02);",
            div { style: "color: var(--text-muted); font-size: 0.74rem; letter-spacing: 0.05em; text-transform: uppercase;", "{label}" }
            div { style: format!("margin-top: 0.3rem; font-weight: 800; font-size: 1.1rem; color: {};", color), "{pnl_str}" }
            div { style: "margin-top: 0.25rem; color: rgba(148,163,184,0.7); font-size: 0.78rem;", "{meta}" }
        }
    }
}

/// Account-wide performance overview: combines all the user's trading bots
/// (all-time totals + windowed returns) with the arbitrage engine into one
/// headline, a per-source split, and monthly / annual return tables.
fn account_section(
    language: Language,
    account: Option<AccountPerformanceResponse>,
    arb: Option<PerfMetrics>,
) -> Element {
    if account.is_none() && arb.is_none() {
        return rsx! {
            div { class: "card", style: format!("margin-bottom: 1.1rem; padding: 1rem 1.25rem; {}", PANEL_STYLE),
                p { style: "margin: 0; color: var(--text-muted);", { t(language, "analytics.account_loading") } }
            }
        };
    }

    let acc = account.unwrap_or_default();
    let arb = arb.unwrap_or_default();

    // All-time P&L: bot counters never expire and arbitrage PnL is Postgres-
    // backed (also all-time), so this is a true lifetime figure.
    let bots_pnl = acc.lifetime.total_pnl;
    let arb_pnl = arb.total_realized_pnl;
    let combined_pnl = bots_pnl + arb_pnl;
    let pnl_color = if combined_pnl >= 0.0 { "#00c896" } else { "#ff7070" };

    // Combined all-time trades + win rate.
    let total_trades = acc.lifetime.total_trades + arb.closed_trades;
    let total_wins = acc.lifetime.winning_trades + arb.winning_trades;
    let combined_win_rate = if total_trades > 0 {
        total_wins as f64 / total_trades as f64 * 100.0
    } else {
        0.0
    };

    // Return on capital (windowed): sum windowed PnL over summed capital bases.
    let bot_cap = acc.metrics.capital_base.unwrap_or(0.0);
    let arb_cap = arb.capital_base.unwrap_or(0.0);
    let combined_cap = bot_cap + arb_cap;
    let combined_window_pnl = acc.metrics.total_realized_pnl + arb_pnl;
    let combined_return = (combined_cap > 0.0).then(|| combined_window_pnl / combined_cap * 100.0);

    // Drawdown is an additive upper bound across independent sleeves.
    let combined_dd = acc.metrics.max_drawdown + arb.max_drawdown;
    let combined_dd_pct = (combined_cap > 0.0).then(|| combined_dd / combined_cap * 100.0);

    let monthly = {
        let mut m = merge_periods(&acc.metrics.monthly, &arb.monthly, Some(combined_cap));
        // Most recent 12 months, newest first.
        m.reverse();
        m.truncate(12);
        m
    };
    let annual = {
        let mut a = merge_periods(&acc.metrics.annual, &arb.annual, Some(combined_cap));
        a.reverse();
        a
    };

    let active_bots = acc.active_bots;
    let bot_count = acc.bot_count;
    let sharpe = acc.metrics.sharpe_ratio;

    rsx! {
        div { class: "card", style: format!("margin-bottom: 1.25rem; padding: 1.1rem 1.25rem; {}", PANEL_STYLE),
            div { style: "display: flex; justify-content: space-between; align-items: baseline; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.9rem;",
                div {
                    p { style: "margin: 0; color: var(--accent-green); font-size: 0.74rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", { t(language, "analytics.account_eyebrow") } }
                    h2 { style: "margin: 0.3rem 0 0; color: var(--text-light); font-size: clamp(1.4rem, 2.4vw, 1.9rem);", { t(language, "analytics.account_headline") } }
                    p { style: "margin: 0.35rem 0 0; color: var(--text-muted); font-size: 0.86rem; max-width: 46rem;", { t(language, "analytics.account_subtitle") } }
                }
            }

            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.6rem;",
                { kpi_tile(t(language, "analytics.kpi_total_pnl"), signed_money(combined_pnl), pnl_color, format!("{} {}", bot_count, t(language, "analytics.kpi_total_pnl_meta"))) }
                { kpi_tile(t(language, "analytics.kpi_return_capital"), fmt_opt_pct(combined_return), if combined_return.unwrap_or(0.0) >= 0.0 { "#00c896" } else { "#ff7070" }, format!("{} {}", t(language, "analytics.kpi_annualized"), fmt_opt_pct(acc.metrics.annualized_return_pct))) }
                { kpi_tile(t(language, "analytics.kpi_win_rate"), format!("{:.1}%", combined_win_rate), "var(--text-light)", format!("{} {} {} {}", total_wins, t(language, "analytics.kpi_of"), total_trades, t(language, "analytics.kpi_trades"))) }
                { kpi_tile(t(language, "analytics.kpi_sharpe"), fmt_opt_ratio(sharpe), "var(--text-light)", t(language, "analytics.kpi_sharpe_meta").to_string()) }
                { kpi_tile(t(language, "analytics.kpi_max_drawdown"), signed_money(-combined_dd), "#ff7070", fmt_opt_pct(combined_dd_pct.map(|v| -v))) }
                { kpi_tile(t(language, "analytics.kpi_active_bots"), format!("{}/{}", active_bots, bot_count), "var(--text-light)", t(language, "analytics.kpi_running_now").to_string()) }
            }

            div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-top: 0.85rem;",
                { source_card(language, t(language, "analytics.source_trading_bots"), bots_pnl, acc.lifetime.total_trades, acc.lifetime.win_rate) }
                { source_card(language, t(language, "analytics.source_arbitrage"), arb_pnl, arb.closed_trades, arb.win_rate) }
            }

            div { style: "display: flex; gap: 0.85rem; flex-wrap: wrap; margin-top: 0.95rem;",
                { period_table(language, t(language, "analytics.monthly_returns"), monthly) }
                { period_table(language, t(language, "analytics.annual_returns"), annual) }
            }

            if combined_cap > 0.0 {
                p { style: "margin: 0.85rem 0 0; color: rgba(148,163,184,0.6); font-size: 0.76rem;",
                    { format!("{} ${:.0} {}", t(language, "analytics.capital_note_pre"), combined_cap, t(language, "analytics.capital_note_post")) } }
            }
        }
    }
}

/// Short "MM-DD" (or "MM-DD HH:MM") label from an epoch-millisecond timestamp,
/// computed with plain arithmetic (no chrono dependency on this page).
fn short_date_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    // days since 1970-01-01 -> civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let _y = if m <= 2 { y + 1 } else { y };
    format!("{:02}-{:02}", m, d)
}

const DOW_LABELS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn hour_label(h: Option<u8>) -> String {
    h.map(|v| format!("{:02}:00", v)).unwrap_or_else(|| "--".to_string())
}

fn dow_label(d: Option<u8>) -> String {
    d.and_then(|v| DOW_LABELS.get(v as usize).copied())
        .unwrap_or("--")
        .to_string()
}

/// Rich per-bot analytics block: equity, drawdown, volume, hour/day PnL,
/// time-of-week heatmap, and best/worst-time callouts.
fn bot_analytics_section(language: Language, data: &BotAnalyticsResponse) -> Element {
    let equity_pts: Vec<(f64, f64)> = data
        .equity_curve
        .iter()
        .map(|p| (p.t as f64, p.equity))
        .collect();
    let dd_pts: Vec<(f64, f64)> = data
        .equity_curve
        .iter()
        .map(|p| (p.t as f64, p.drawdown_pct))
        .collect();
    let vol_bars: Vec<BarDatum> = data
        .volume_series
        .iter()
        .map(|v| BarDatum {
            label: short_date_from_ms(v.t),
            value: v.volume,
        })
        .collect();
    let hour_bars: Vec<BarDatum> = data
        .hour_of_day
        .iter()
        .map(|h| BarDatum {
            label: format!("{:02}", h.hour),
            value: h.net_pnl,
        })
        .collect();
    let dow_bars: Vec<BarDatum> = data
        .day_of_week
        .iter()
        .map(|d| BarDatum {
            label: if d.label.is_empty() {
                DOW_LABELS.get(d.dow as usize).copied().unwrap_or("?").to_string()
            } else {
                d.label.clone()
            },
            value: d.net_pnl,
        })
        .collect();
    let heat_cells: Vec<HeatCell> = data
        .time_heatmap
        .iter()
        .map(|c| HeatCell {
            x: c.hour as u32,
            y: c.dow as u32,
            value: c.net_pnl,
            label: Some(format!("{:.0}", c.win_rate)),
        })
        .collect();
    let x_labels: Vec<String> = (0..24).map(|h| format!("{:02}", h)).collect();
    let y_labels: Vec<String> = DOW_LABELS.iter().map(|s| s.to_string()).collect();

    rsx! {
        div { class: "card", style: format!("margin-top: 1rem; padding: 1.1rem 1.25rem; {}", PANEL_STYLE),
            h3 { style: "margin: 0 0 0.2rem; color: var(--text-light);", { t(language, "analytics.title") } }
            p { style: "margin: 0 0 0.85rem; color: rgba(148,163,184,0.7); font-size: 0.82rem;", "Equity, drawdown, and when this bot trades (UTC)." }

            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0.85rem;",
                LineChartSvg { points: equity_pts, title: Some("Equity curve".to_string()), color: None, height: Some(220), fill_area: Some(true) }
                DrawdownChartSvg { points: dd_pts, title: Some("Drawdown (underwater)".to_string()), height: Some(200) }
                BarChartSvg { bars: vol_bars, title: Some("Volume over time".to_string()), height: Some(200) }
                BarChartSvg { bars: hour_bars, title: Some("Net P&L by hour (UTC)".to_string()), height: Some(200) }
                BarChartSvg { bars: dow_bars, title: Some("Net P&L by weekday".to_string()), height: Some(200) }
            }

            div { style: "margin-top: 0.85rem;",
                HeatmapSvg {
                    cells: heat_cells,
                    x_labels: x_labels,
                    y_labels: y_labels,
                    title: Some("When this bot profits (UTC)".to_string()),
                    height: Some(220),
                }
            }

            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 0.5rem; margin-top: 0.85rem;",
                { tiny_metric("Best hour", hour_label(data.best_hour)) }
                { tiny_metric("Worst hour", hour_label(data.worst_hour)) }
                { tiny_metric("Best day", dow_label(data.best_dow)) }
                { tiny_metric("Worst day", dow_label(data.worst_dow)) }
            }
        }
    }
}

/// Account-wide "which bots performed better" block from /api/account/analytics.
fn account_analytics_section(language: Language, data: &AccountAnalyticsResponse) -> Element {
    if data.bots.is_empty() {
        return rsx! {};
    }
    let pnl_bars: Vec<BarDatum> = data
        .bots
        .iter()
        .map(|b| BarDatum {
            label: if b.name.trim().is_empty() { b.symbol.clone() } else { b.name.clone() },
            value: b.net_pnl,
        })
        .collect();
    let best = data.best_bot.clone();
    let worst = data.worst_bot.clone();
    let rows = data.bots.clone();

    rsx! {
        div { class: "card", style: format!("margin-top: 1rem; padding: 1.1rem 1.25rem; {}", PANEL_STYLE),
            h3 { style: "margin: 0 0 0.2rem; color: var(--text-light);", "Which bots performed better" }
            div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin: 0.4rem 0 0.85rem;",
                if let Some(b) = best.clone() {
                    span { class: "badge badge-success", "Best: {b}" }
                }
                if let Some(w) = worst.clone() {
                    span { class: "badge badge-warning", "Worst: {w}" }
                }
            }

            BarChartSvg { bars: pnl_bars, title: Some("Net P&L by bot".to_string()), height: Some(220) }

            div { style: "overflow-x: auto; margin-top: 0.85rem;",
                table { style: "width: 100%; border-collapse: collapse; min-width: 620px;",
                    thead {
                        tr {
                            {history_th("Bot")}
                            {history_th("Net P&L")}
                            {history_th("Return")}
                            {history_th("Win rate")}
                            {history_th("Max DD")}
                            {history_th("Trades")}
                            {history_th("Best hour")}
                            {history_th("Best day")}
                        }
                    }
                    tbody {
                        for b in rows.iter() {
                            {
                                let name = if b.name.trim().is_empty() { b.symbol.clone() } else { b.name.clone() };
                                let is_best = best.as_deref() == Some(name.as_str());
                                let is_worst = worst.as_deref() == Some(name.as_str());
                                let row_bg = if is_best {
                                    "background: rgba(0,200,150,0.07);"
                                } else if is_worst {
                                    "background: rgba(255,112,112,0.06);"
                                } else {
                                    ""
                                };
                                let pnl_color = if b.net_pnl >= 0.0 { "#00c896" } else { "#ff7070" };
                                let pnl = signed_money(b.net_pnl);
                                let ret = fmt_opt_pct(b.return_pct);
                                let dd = b.max_drawdown_pct.map(|v| format!("{:.1}%", -v.abs())).unwrap_or_else(|| "--".to_string());
                                rsx! {
                                    tr { style: format!("border-top: 1px solid rgba(148, 163, 184, 0.08); {}", row_bg),
                                        td { style: "padding: 0.55rem 0.65rem; color: var(--text-light);", "{name}" }
                                        td { style: format!("padding: 0.55rem 0.65rem; font-weight: 700; color: {};", pnl_color), "{pnl}" }
                                        td { style: "padding: 0.55rem 0.65rem; color: rgba(148,163,184,0.85);", "{ret}" }
                                        td { style: "padding: 0.55rem 0.65rem; color: rgba(148,163,184,0.85);", {format!("{:.1}%", b.win_rate)} }
                                        td { style: "padding: 0.55rem 0.65rem; color: #ff7070;", "{dd}" }
                                        td { style: "padding: 0.55rem 0.65rem; color: rgba(148,163,184,0.7);", "{b.trades}" }
                                        td { style: "padding: 0.55rem 0.65rem; color: rgba(148,163,184,0.7);", { hour_label(b.best_hour) } }
                                        td { style: "padding: 0.55rem 0.65rem; color: rgba(148,163,184,0.7);", { dow_label(b.best_dow) } }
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

/// Pill colour for a decision action in the activity log. Greens for getting
/// into the market, reds for getting out / errors, neutral grey for the resting
/// states (hold / warmup / suppressed) so they don't read as alarming.
fn decision_badge_style(action: &str) -> &'static str {
    match action {
        "TRADE" | "ENTER" => "background: rgba(0,200,150,0.15); color: #00c896;",
        "EXIT" => "background: rgba(255,112,112,0.15); color: #ff7070;",
        "REBALANCE" => "background: rgba(96,165,250,0.16); color: #60a5fa;",
        "WARMUP" => "background: rgba(250,204,21,0.14); color: #facc15;",
        "ERROR" => "background: rgba(255,112,112,0.22); color: #ff8a8a;",
        // HOLD / SUPPRESSED / REGIME_HOLD / NO_SIGNAL and anything new.
        _ => "background: rgba(148,163,184,0.14); color: rgba(203,213,225,0.9);",
    }
}

/// Trim a full-precision decimal string to something readable: 2 decimals for
/// values ≥ 1, more for sub-dollar coins; pass through if it isn't a number.
fn trim_num(s: &str) -> String {
    match s.parse::<f64>() {
        Ok(v) if v.abs() >= 1.0 => format!("{v:.2}"),
        Ok(v) => format!("{v:.6}"),
        Err(_) => s.to_string(),
    }
}

/// Compact "read" column for a decision row — the price/indicator/trend context
/// behind the call, joined into one short string.
fn decision_context(item: &BotDecisionItem) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(p) = item.price.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("${}", trim_num(p)));
    }
    if let Some(r) = item.rsi.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("RSI {}", trim_num(r)));
    }
    if let Some(m) = item.trend_ma.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("MA {}", trim_num(m)));
    }
    if let Some(c) = item.confidence.as_ref().filter(|s| !s.is_empty()) {
        parts.push(format!("conf {}", trim_num(c)));
    }
    if parts.is_empty() {
        "--".to_string()
    } else {
        parts.join(" · ")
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
async fn fetch_account_performance() -> Result<AccountPerformanceResponse, String> {
    rest_json("GET", "/api/account/performance", None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_arbitrage_metrics() -> Result<PerfMetrics, String> {
    // Reverse-proxied to the arbitrage container's /api/v1/metrics.
    let resp: ArbMetricsResponse =
        rest_json("GET", "/api/arbitrage/api/v1/metrics", None).await?;
    Ok(resp.metrics)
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

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_decisions(bot_id: &str) -> Result<Vec<BotDecisionItem>, String> {
    let resp: BotDecisionsResponse =
        rest_json("GET", &format!("/api/bots/{bot_id}/decisions"), None).await?;
    Ok(resp.decisions)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_analytics(bot_id: &str) -> Result<BotAnalyticsResponse, String> {
    rest_json("GET", &format!("/api/bots/{bot_id}/analytics"), None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_account_analytics() -> Result<AccountAnalyticsResponse, String> {
    rest_json("GET", "/api/account/analytics", None).await
}
