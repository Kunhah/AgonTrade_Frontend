#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use std::collections::{HashMap, HashSet};
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use js_sys::Date;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use futures::future::{AbortHandle, Abortable};

use crate::i18n::{t, Language};
use crate::components::allowance_approval::AllowanceApprovalCard;
#[cfg(target_arch = "wasm32")]
use crate::components::allowance_approval::looks_like_allowance_error;
use crate::components::candle_graph::{CandleGraph, Candle};
use crate::components::auth_panel::{AuthPanel, AuthSession};
#[cfg(target_arch = "wasm32")]
use crate::components::auth_panel::clear_auth_storage;
use crate::components::bot_form::BotForm;
use crate::components::strategy_forms::{CopyTradingFormCard, DCAFormCard, PortfolioFormCard, SniperFormCard};
use crate::components::org_panel::OrgPanel;
use crate::seo::{apply_seo, dashboard_seo};
#[cfg(target_arch = "wasm32")]
use crate::grpc;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

pub use legacy::TradingBotData;

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Bot {
    id: String,
    name: String,
    symbol: String,
    broker: Option<String>,
    is_active: bool,
    profit: Option<f64>,
    total_trades: Option<i32>,
    winning_trades: Option<i32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct BrokerInfo {
    slug: String,
    broker_type: String,
    name: String,
    supports_futures: bool,
    supports_leverage: bool,
    leverage_limits: Option<(u32, u32)>,
    required_fields: Vec<String>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, Deserialize, Default, PartialEq)]
struct CurrentUserResponse {
    #[serde(default)]
    is_admin: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Stats {
    total_bots: usize,
    active_bots: usize,
    total_profit: f64,
    win_rate: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Indicators {
    rsi: Option<f64>,
    macd: Option<f64>,
    ema: Option<f64>,
    vwap: Option<f64>,
    buy_strength: Option<f64>,
    sell_strength: Option<f64>,
    recommendation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MarketDataState {
    price: Option<f64>,
    volume: Option<f64>,
    change_24h: Option<f64>,
}

#[cfg(target_arch = "wasm32")]
struct StreamHandle {
    abort: AbortHandle,
}

#[component]
pub fn DashboardPage(lang: Language) -> Element {
    let language = lang;
    let lang_path = language.as_path().to_string();
    let seo_content = dashboard_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let username = use_signal(String::new);
    let bots = use_signal(Vec::<Bot>::new);
    let bots_loading = use_signal(|| false);
    let stats = use_signal(Stats::default);
    let indicators = use_signal(Indicators::default);
    let market_data = use_signal(MarketDataState::default);
    let recent_trades = use_signal(Vec::<String>::new);
    let brokers = use_signal(Vec::<BrokerInfo>::new);
    let candle_series = use_signal(HashMap::<String, Vec<Candle>>::new);
    let ws_failed = use_signal(HashSet::<String>::new);
    let show_create_bot = use_signal(|| false);
    let create_bot_notice = use_signal(|| Option::<String>::None);
    let show_allowance_prompt = use_signal(|| false);
    let is_admin_user = use_signal(|| false);

#[cfg(target_arch = "wasm32")]
let ws_handles = use_signal(HashMap::<String, StreamHandle>::new);

    // Keep streams in sync with active bots.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![bots, username];
            let ws_handles = ws_handles.clone();
            move || {
                if !username.read().is_empty() {
                    let active: Vec<String> = bots
                        .read()
                        .iter()
                        .filter(|b| b.is_active)
                        .map(|b| b.id.clone())
                        .collect();
                    synchronize_streams(
                        active,
                        indicators,
                        market_data,
                        recent_trades,
                        ws_handles.clone(),
                        candle_series.clone(),
                        ws_failed.clone(),
                    );
                }
            }
        });
    }

    let is_authed = !username.read().is_empty();
    let is_admin = *is_admin_user.read();
    let bot_items = bots.read().clone();
    let stats_state = stats.read().clone();
    let indicator_state = indicators.read().clone();
    let market_state = market_data.read().clone();
    let recent_items = recent_trades.read().clone();
    let broker_list = brokers.read().clone();
    let candle_map = candle_series.read().clone();
    let (chart_pair, chart_data) = {
        let selected = bot_items
            .iter()
            .find(|b| b.is_active)
            .or_else(|| bot_items.first());
        if let Some(bot) = selected {
            let label = format!("{} • {}", bot.symbol, bot.broker.clone().unwrap_or_default());
            let data = candle_map
                .get(&bot.id)
                .cloned()
                .unwrap_or_default();
            (label, data)
        } else {
            ("Live price".to_string(), Vec::new())
        }
    };

    let handle_auth = {
        to_owned![bots_loading, bots, stats, username, indicators, market_data, recent_trades, brokers, candle_series, is_admin_user];
        move |session: AuthSession| {
            username.set(session.username);
            load_dashboard_data(
                bots_loading,
                bots,
                stats,
                indicators,
                market_data,
                recent_trades,
                brokers,
                candle_series,
            );
            #[cfg(target_arch = "wasm32")]
            {
                let mut is_admin_user = is_admin_user.clone();
                spawn_local(async move {
                    let is_admin = fetch_current_user()
                        .await
                        .map(|user| user.is_admin)
                        .unwrap_or(false);
                    is_admin_user.set(is_admin);
                });
            }
        }
    };

    let open_create_bot = {
        let mut show_create_bot = show_create_bot.clone();
        move |_| {
            show_create_bot.set(true);
        }
    };

    let close_create_bot = {
        let mut show_create_bot = show_create_bot.clone();
        move |_| {
            show_create_bot.set(false);
        }
    };

    let on_bot_created = {
        to_owned![bots_loading, bots, stats, indicators, market_data, recent_trades, brokers, candle_series, create_bot_notice];
        move |message: String| {
            create_bot_notice.set(Some(message));
            load_dashboard_data(
                bots_loading,
                bots,
                stats,
                indicators,
                market_data,
                recent_trades,
                brokers,
                candle_series,
            );
        }
    };

    let dismiss_notice = {
        let mut create_bot_notice = create_bot_notice.clone();
        move |_| {
            create_bot_notice.set(None);
        }
    };

    let logout = {
        to_owned![bots, stats, username, indicators, market_data, recent_trades, brokers, candle_series, is_admin_user];
        #[cfg(target_arch = "wasm32")]
        let mut ws_handles = ws_handles.clone();
        move |_| {
            username.set(String::new());
            is_admin_user.set(false);
            #[cfg(target_arch = "wasm32")]
            {
                clear_auth_storage();
            }
            bots.set(Vec::new());
            stats.set(Stats::default());
            indicators.set(Indicators::default());
            market_data.set(MarketDataState::default());
            recent_trades.set(Vec::new());
            brokers.set(Vec::new());
            candle_series.set(HashMap::new());
            #[cfg(target_arch = "wasm32")]
            {
                let mut map = ws_handles.write();
                for (_id, handle) in map.drain() {
                    handle.abort.abort();
                }
            }
        }
    };

    rsx! {
        div { class: "dashboard-page",
            header { class: "header",
                nav { class: "nav container",
                    div { class: "nav-brand",
                        img { src: "/images/EpochalQuantLogoV2.svg", alt: "EpochalQuant Trading Bot", style: "height: 40px; width: auto;" }
                        span { style: "margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);", { t(language, "brand.name") } }
                    }
                    ul { class: "nav-links",
                        li { a { href: format!("/{}", lang_path), { t(language, "nav.home") } } }
                        li { a { class: "active", href: format!("/{}/dashboard", lang_path), { t(language, "dashboard.title") } } }
                        li { a { href: format!("/{}/analytics", lang_path), { t(language, "analytics.title") } } }
                        li { a { href: format!("/{}/blog", lang_path), { t(language, "nav.blog") } } }
                        li { id: "user-menu", class: if is_authed { "" } else { "hidden" },
                            span { id: "username", "{username.read()}" }
                            button { id: "logout-btn", class: "btn btn-secondary", onclick: logout, { t(language, "nav.logout") } }
                        }
                        li { id: "login-link", class: if is_authed { "hidden" } else { "" },
                            a { id: "login-toggle", class: "btn btn-primary", href: format!("/{}/login", lang_path), { t(language, "nav.login") } }
                        }
                    }
                }
            }

            main { class: "main-content",
                div { class: "container",
                    if let Some(message) = create_bot_notice.read().clone() {
                        div { class: "alert alert-success", style: "margin-bottom: 1rem; display: flex; justify-content: space-between; align-items: center;",
                            span { "{message}" }
                            button {
                                class: "btn btn-secondary",
                                style: "margin-left: 1rem;",
                                onclick: dismiss_notice,
                                "Dismiss"
                            }
                        }
                    }
                    div { id: "auth-section", class: if is_authed { "hidden" } else { "" },
                        AuthPanel {
                            lang: language,
                            allow_register: true,
                            on_login: handle_auth,
                        }
                    }

                    div { id: "dashboard-content", class: if is_authed { "" } else { "hidden" },
                        div { class: "stats-overview",
                            div { class: "stat-card",
                                span { class: "stat-number", id: "total-bots", "{stats_state.total_bots}" }
                                span { class: "stat-label", { t(language, "dashboard.stat.total_bots") } }
                            }
                            div { class: "stat-card",
                                span { class: "stat-number", id: "active-bots", "{stats_state.active_bots}" }
                                span { class: "stat-label", { t(language, "dashboard.stat.active_bots") } }
                            }
                            div { class: "stat-card",
                                span { class: "stat-number", id: "total-profit", { format!("${:.2}", stats_state.total_profit) } }
                                span { class: "stat-label", { t(language, "dashboard.stat.total_profit") } }
                            }
                            div { class: "stat-card",
                                span { class: "stat-number", id: "win-rate", { format!("{:.1}%", stats_state.win_rate) } }
                                span { class: "stat-label", { t(language, "dashboard.stat.win_rate") } }
                            }
                        }

                        div { class: "dashboard-grid",
                            div { class: "main-panel",
                                div { class: "card",
                                div { class: "card-header",
                                    h3 { class: "card-title", { t(language, "dashboard.trading_bots") } }
                                    button { class: "btn btn-primary", onclick: open_create_bot, { t(language, "dashboard.create_new_bot") } }
                                }
                                div { id: "bot-list", class: "bot-list",
                                    if *bots_loading.read() {
                                        div { class: "loading", { t(language, "dashboard.loading_short") } }
                                    } else if bot_items.is_empty() {
                                        div { class: "loading", { t(language, "dashboard.no_bots") } }
                                        button {
                                            class: "btn btn-primary",
                                            style: "margin-top: 0.75rem;",
                                            onclick: open_create_bot,
                                            { t(language, "dashboard.create_first_bot") }
                                        }
                                    } else {
                                        for bot in bot_items.iter().cloned() {
                                            div { class: "bot-item",
                                                    div { class: "bot-info",
                                                        div { class: "bot-name", "{bot.name}" }
                                                        div { class: "bot-symbol", { format!("{} • {}", bot.symbol, bot.broker.clone().unwrap_or_default()) } }
                                                        div { style: "font-size: 0.8rem; color: var(--text-muted); margin-top: 0.25rem;",
                                                            "Profit: $",
                                                            { format!("{:.2}", bot.profit.unwrap_or(0.0)) },
                                                            " • Trades: ",
                                                            { bot.total_trades.unwrap_or(0).to_string() }
                                                        }
                                                    }
                                                    div { class: "bot-status",
                                                        div { class: format!("status-indicator {}", if bot.is_active { "status-active" } else { "status-inactive" }) }
                                                        span { style: "font-size: 0.9rem; margin-right: 1rem;", { if bot.is_active { "Active" } else { "Inactive" } } }
                                                        div { class: "bot-controls",
                                                            if is_authed {
                                                                if bot.is_active {
                                                                    button {
                                                                        class: "btn btn-danger",
                                                                        onclick: move |_| start_bot_action(false, bot.id.clone(), bots_loading, bots, stats, indicators, market_data, recent_trades, show_allowance_prompt),
                                                                        { t(language, "bot.stop") }
                                                                    }
                                                                } else {
                                                                    button {
                                                                        class: "btn btn-success",
                                                                        onclick: move |_| start_bot_action(true, bot.id.clone(), bots_loading, bots, stats, indicators, market_data, recent_trades, show_allowance_prompt),
                                                                        { t(language, "bot.start") }
                                                                    }
                                                                }
                                                            }
                                                            button { class: "btn btn-secondary", onclick: move |_| {}, { t(language, "bot.actions.view_details") } }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                if *show_allowance_prompt.read() {
                                    AllowanceApprovalCard {
                                        lang: language,
                                        referrer: None,
                                    }
                                }

                                div { class: "card",
                                    div { class: "card-header",
                                        h3 { class: "card-title", "Live price" }
                                        span { style: "color: var(--text-muted); font-size: 0.9rem;", "{chart_pair.clone()}" }
                                    }
                                    div { style: "margin-bottom: 0.5rem;",
                                        CandleGraph {
                                            pair: chart_pair.clone(),
                                            timeframe: "1m".to_string(),
                                            data: chart_data.clone(),
                                            height: 260,
                                        }
                                    }
                                }

                                div { class: "card",
                                    div { class: "card-header",
                                        h3 { class: "card-title", { t(language, "dashboard.market_data") } }
                                    }
                                    div { id: "market-data", class: "real-time-data",
                                        if let Some(price) = market_state.price {
                                            div { class: "indicator-grid",
                                                div { class: "indicator",
                                                    div { class: "indicator-label", "Price" }
                                                    div { class: "indicator-value", { format!("${:.2}", price) } }
                                                }
                                                div { class: "indicator",
                                                    div { class: "indicator-label", "Volume" }
                                                    div { class: "indicator-value", { format!("{:.0}", market_state.volume.unwrap_or(0.0)) } }
                                                }
                                                div { class: "indicator",
                                                    div { class: "indicator-label", "24h Change" }
                                                    div { class: "indicator-value", style: format!("color: {}", if market_state.change_24h.unwrap_or(0.0) >= 0.0 { "var(--success-color)" } else { "var(--warning-color)" }),
                                                        { if let Some(change) = market_state.change_24h { format!("{:.2}%", change) } else { "--".to_string() } }
                                                    }
                                                }
                                            }
                                        } else {
                                            div { class: "loading", { t(language, "dashboard.connecting_market") } }
                                        }
                                    }
                                }

                                div { class: "card",
                                    div { class: "card-header",
                                        h3 { class: "card-title", "Automation tools" }
                                    }
                                    if !is_authed {
                                        div { class: "loading", "Sign in to use DCA, sniper, copy trading, and portfolio tools." }
                                    }
                                    if is_authed {
                                        DCAFormCard {}
                                        CopyTradingFormCard {}
                                        SniperFormCard {}
                                        PortfolioFormCard {}
                                    }
                                }

                                div { class: "card",
                                    div { class: "card-header",
                                        h3 { class: "card-title", "Risk & Compliance Tools" }
                                    }
                                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;",
                                        "Configure risk limits, manage API credentials, and export reports for your bots."
                                    }
                                    if !is_authed {
                                        div { class: "loading", "Sign in to access risk, audit, and reporting tools." }
                                    }
                                    if is_authed && is_admin {
                                        a {
                                            class: "btn btn-outline-custom",
                                            href: format!("/{}/vault-9f3c7b", lang_path),
                                            "Open control center"
                                        }
                                    }
                                    if is_authed && !is_admin {
                                        div { class: "loading", "Admin-only controls are hidden." }
                                    }
                                }
                            }

                            div { class: "sidebar",
                                div { class: "card affiliate-card",
                                    div { class: "card-header",
                                        h3 { class: "card-title", "Earn by referring traders" }
                                        span { style: "color: var(--text-muted);", "Activate your affiliate link in one click." }
                                    }
                                    p { style: "margin: 0 0 1rem; color: var(--text-muted);",
                                        "Share your code and earn 60%, 10%, and 5% recurring commissions."
                                    }
                                    a { class: "btn btn-primary-custom", href: format!("/{}/affiliate", lang_path), "Become an affiliate" }
                                }
                                OrgPanel {}
                                div { class: "card-header",
                                    h3 { class: "card-title", "Supported brokers" }
                                }
                                div { class: "indicator-grid",
                                    if broker_list.is_empty() {
                                        div { class: "loading", "Sign in to load brokers" }
                                    } else {
                                        for broker in broker_list.iter() {
                                            {
                                                let caps = {
                                                    let mut items = Vec::new();
                                                    if broker.supports_futures { items.push("futures"); }
                                                    if broker.supports_leverage { items.push("leverage"); }
                                                    if items.is_empty() { "spot only".to_string() } else { items.join(" • ") }
                                                };
                                                let requirements = if broker.required_fields.is_empty() {
                                                    "Public endpoints".to_string()
                                                } else {
                                                    format!("Keys: {}", broker.required_fields.join(", "))
                                                };
                                                rsx! {
                                                    div { class: "indicator",
                                                        div { class: "indicator-label", "{broker.name}" }
                                                        div { class: "indicator-value", { format!("{} • {}", broker.slug, caps) } }
                                                        div { class: "indicator-label", style: "color: var(--text-muted); font-size: 0.8rem;", "{requirements}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                div { class: "card-header",
                                    h3 { class: "card-title", { t(language, "dashboard.live_indicators") } }
                                }
                                div { id: "live-indicators",
                                    div { class: "indicator-grid",
                                        div { class: "indicator",
                                            div { class: "indicator-label", "RSI" }
                                            div { class: "indicator-value", id: "rsi-value",
                                                { indicator_state.rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "MACD" }
                                            div { class: "indicator-value", id: "macd-value",
                                                { indicator_state.macd.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "EMA" }
                                            div { class: "indicator-value", id: "ema-value",
                                                { indicator_state.ema.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "VWAP" }
                                            div { class: "indicator-value", id: "vwap-value",
                                                { indicator_state.vwap.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "Buy strength" }
                                            div { class: "indicator-value",
                                                { indicator_state.buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "Sell strength" }
                                            div { class: "indicator-value",
                                                { indicator_state.sell_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".into()) }
                                            }
                                        }
                                        div { class: "indicator",
                                            div { class: "indicator-label", "Recommendation" }
                                            div {
                                                class: "indicator-value",
                                                style: format!(
                                                    "color: {};",
                                                    match indicator_state.recommendation.as_deref() {
                                                        Some("STRONG_BUY" | "BUY" | "WEAK_BUY") => "var(--success-color)",
                                                        Some("STRONG_SELL" | "SELL" | "WEAK_SELL") => "var(--warning-color)",
                                                        _ => "var(--text-light)",
                                                    }
                                                ),
                                                { indicator_state.recommendation.clone().unwrap_or_else(|| "--".to_string()) }
                                            }
                                        }
                                    }
                                }

                                div { style: "margin-top: 2rem;",
                                    div { class: "card-header",
                                        h3 { class: "card-title", { t(language, "dashboard.recent_trades") } }
                                    }
                                    div { id: "recent-trades",
                                        if recent_items.is_empty() {
                                            div { class: "loading", { t(language, "dashboard.loading") } }
                                        } else {
                                            for trade in recent_items.iter().rev() {
                                                div { class: "indicator",
                                                    div { class: "indicator-value", "{trade}" }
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

            if *show_create_bot.read() {
                div { class: "upsell-overlay",
                    onclick: close_create_bot,
                    div {
                        class: "upsell-modal glass-card",
                        onclick: move |evt| evt.stop_propagation(),
                        button {
                            class: "upsell-close",
                            r#type: "button",
                            onclick: close_create_bot,
                            "X"
                        }
                        h3 { class: "upsell-title", "Create Trading Bot" }
                        p { class: "upsell-copy",
                            "Start with a minimal bot and tune advanced fields when you are ready."
                        }
                        BotForm { on_created: on_bot_created }
                    }
                }
            }
        }
    }
}

fn compute_stats(bots: &[Bot]) -> Stats {
    let total_bots = bots.len();
    let active_bots = bots.iter().filter(|b| b.is_active).count();
    let total_profit: f64 = bots.iter().map(|b| b.profit.unwrap_or(0.0)).sum();
    let total_trades: i32 = bots.iter().map(|b| b.total_trades.unwrap_or(0)).sum();
    let winning_trades: i32 = bots.iter().map(|b| b.winning_trades.unwrap_or(0)).sum();
    let win_rate = if total_trades > 0 {
        (winning_trades as f64 / total_trades as f64) * 100.0
    } else {
        0.0
    };
    Stats { total_bots, active_bots, total_profit, win_rate }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    let list = grpc::list_bots().await?;
    Ok(list
        .into_iter()
        .map(|bot| Bot {
            id: bot.id,
            name: bot.name,
            symbol: bot.symbol,
            broker: if bot.broker.is_empty() { None } else { Some(bot.broker) },
            is_active: bot.is_active,
            profit: Some(bot.profit),
            total_trades: Some(bot.total_trades),
            winning_trades: Some(bot.winning_trades),
        })
        .collect())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    let list = grpc::list_brokers().await?;
    Ok(list
        .into_iter()
        .map(|broker| BrokerInfo {
            slug: broker.slug,
            broker_type: broker.broker_type,
            name: broker.name,
            supports_futures: broker.supports_futures,
            supports_leverage: broker.supports_leverage,
            leverage_limits: if broker.leverage_min == 0 && broker.leverage_max == 0 {
                None
            } else {
                Some((broker.leverage_min, broker.leverage_max))
            },
            required_fields: broker.required_fields,
        })
        .collect())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_dashboard_snapshot() -> Result<(Vec<Bot>, Vec<BrokerInfo>, Stats), String> {
    let snapshot = grpc::get_dashboard_snapshot().await?;
    let bots = snapshot
        .bots
        .into_iter()
        .map(|bot| Bot {
            id: bot.id,
            name: bot.name,
            symbol: bot.symbol,
            broker: if bot.broker.is_empty() { None } else { Some(bot.broker) },
            is_active: bot.is_active,
            profit: Some(bot.profit),
            total_trades: Some(bot.total_trades),
            winning_trades: Some(bot.winning_trades),
        })
        .collect();
    let brokers = snapshot
        .brokers
        .into_iter()
        .map(|broker| BrokerInfo {
            slug: broker.slug,
            broker_type: broker.broker_type,
            name: broker.name,
            supports_futures: broker.supports_futures,
            supports_leverage: broker.supports_leverage,
            leverage_limits: if broker.leverage_min == 0 && broker.leverage_max == 0 {
                None
            } else {
                Some((broker.leverage_min, broker.leverage_max))
            },
            required_fields: broker.required_fields,
        })
        .collect();
    let stats = snapshot.stats.map_or_else(Stats::default, |stats| Stats {
        total_bots: stats.total_bots.max(0) as usize,
        active_bots: stats.active_bots.max(0) as usize,
        total_profit: stats.total_profit,
        win_rate: stats.win_rate,
    });
    Ok((bots, brokers, stats))
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    grpc_json("GET", "/api/users/me", None).await
}

#[cfg(target_arch = "wasm32")]
async fn start_stop_bot(bot_id: &str, start: bool) -> Result<(), String> {
    if start {
        grpc::start_bot(bot_id).await
    } else {
        grpc::stop_bot(bot_id).await
    }
}

#[cfg(target_arch = "wasm32")]
fn load_dashboard_data(
    mut bots_loading: Signal<bool>,
    mut bots: Signal<Vec<Bot>>,
    mut stats: Signal<Stats>,
    mut indicators: Signal<Indicators>,
    mut market_data: Signal<MarketDataState>,
    mut recent_trades: Signal<Vec<String>>,
    mut brokers: Signal<Vec<BrokerInfo>>,
    mut candle_series: Signal<HashMap<String, Vec<Candle>>>,
) {
    bots_loading.set(true);
    spawn_local(async move {
        match fetch_dashboard_snapshot().await {
            Ok((list, broker_list, computed)) => {
                bots.set(list);
                brokers.set(broker_list);
                stats.set(computed);
            }
            Err(_err) => {}
        }
        candle_series.set(HashMap::new());
        bots_loading.set(false);
        // Streams are handled by effect on bots.
        // Reset indicator values when reloading.
        indicators.set(Indicators::default());
        market_data.set(MarketDataState::default());
        recent_trades.set(Vec::new());
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn load_dashboard_data(
    mut bots_loading: Signal<bool>,
    mut bots: Signal<Vec<Bot>>,
    mut stats: Signal<Stats>,
    mut indicators: Signal<Indicators>,
    mut market_data: Signal<MarketDataState>,
    mut recent_trades: Signal<Vec<String>>,
    mut brokers: Signal<Vec<BrokerInfo>>,
    mut candle_series: Signal<HashMap<String, Vec<Candle>>>,
) {
    bots_loading.set(false);
    bots.set(Vec::new());
    stats.set(Stats::default());
    indicators.set(Indicators::default());
    market_data.set(MarketDataState::default());
    recent_trades.set(Vec::new());
    brokers.set(Vec::new());
    candle_series.set(HashMap::new());
}

#[cfg(target_arch = "wasm32")]
fn synchronize_streams(
    active_bot_ids: Vec<String>,
    indicators: Signal<Indicators>,
    market_data: Signal<MarketDataState>,
    recent_trades: Signal<Vec<String>>,
    handles: Signal<HashMap<String, StreamHandle>>,
    candle_series: Signal<HashMap<String, Vec<Candle>>>,
    mut failed: Signal<HashSet<String>>,
) {
    let mut handles = handles;
    let mut map = handles.write();
    // Close streams for inactive bots.
    map.retain(|bot_id, handle| {
        if active_bot_ids.contains(bot_id) {
            true
        } else {
            handle.abort.abort();
            false
        }
    });

    let existing: HashSet<String> = map.keys().cloned().collect();
    drop(map);

    for bot_id in active_bot_ids {
        if failed.read().contains(&bot_id) || existing.contains(&bot_id) {
            continue;
        }
        if let Some(handle) = connect_bot_stream(
            &bot_id,
            indicators.clone(),
            market_data.clone(),
            recent_trades.clone(),
            candle_series.clone(),
            handles.clone(),
            failed.clone(),
        ) {
            handles.write().insert(bot_id, handle);
        } else {
            failed.write().insert(bot_id);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn connect_bot_stream(
    bot_id: &str,
    mut indicators: Signal<Indicators>,
    mut market_data: Signal<MarketDataState>,
    mut recent_trades: Signal<Vec<String>>,
    mut candle_series: Signal<HashMap<String, Vec<Candle>>>,
    mut handles: Signal<HashMap<String, StreamHandle>>,
    mut failed: Signal<HashSet<String>>,
) -> Option<StreamHandle> {
    let bot_id_owned = bot_id.to_string();
    let (abort_handle, abort_reg) = AbortHandle::new_pair();

    let task = async move {
        let result = grpc::stream_bot_events(&bot_id_owned).await;
        let mut stream = match result {
            Ok(stream) => stream,
            Err(_) => {
                failed.write().insert(bot_id_owned.clone());
                let mut map = handles.write();
                map.remove(&bot_id_owned);
                return;
            }
        };

        loop {
            match stream.message().await {
                Ok(Some(event)) => {
                    if let Ok(value) = serde_json::from_str::<Value>(&event.json) {
                        if let Some(kind) = value.get("type").and_then(|v| v.as_str()) {
                            match kind {
                                "technical_indicators" => apply_technical_event(&mut indicators, &value),
                                "market_data" => {
                                    apply_market_event(
                                        &mut market_data,
                                        &value,
                                        &bot_id_owned,
                                        candle_series.clone(),
                                    );
                                }
                                "trade_execution" => {
                                    let desc = format_trade_execution(&value);
                                    let mut list = recent_trades.write();
                                    list.push(desc);
                                }
                                "bot_signal" => {
                                    let desc = format_bot_signal(&value);
                                    let mut list = recent_trades.write();
                                    list.push(desc);
                                }
                                _ => {}
                            }
                        } else {
                            // Backend can emit flat payloads (without `type`) for technical indicators.
                            if value.get("recommendation").is_some() || value.get("buy_signals").is_some() {
                                apply_technical_event(&mut indicators, &value);
                            }
                            if value.get("price").is_some() && value.get("symbol").is_some() {
                                apply_market_event(
                                    &mut market_data,
                                    &value,
                                    &bot_id_owned,
                                    candle_series.clone(),
                                );
                            }
                        }
                    }
                }
                Ok(None) => {
                    break;
                }
                Err(_) => {
                    break;
                }
            }
        }

        failed.write().insert(bot_id_owned.clone());
        let mut map = handles.write();
        map.remove(&bot_id_owned);
    };

    spawn_local(async move {
        let _ = Abortable::new(task, abort_reg).await;
    });

    Some(StreamHandle { abort: abort_handle })
}

#[cfg(target_arch = "wasm32")]
fn push_price_candle(
    bot_id: &str,
    price: f64,
    volume: f64,
    mut candle_series: Signal<HashMap<String, Vec<Candle>>>,
) {
    let now = Date::new_0().get_time();
    let label = {
        let date = Date::new(&JsValue::from_f64(now));
        format!("{:02}:{:02}", date.get_hours(), date.get_minutes())
    };

    let mut map = candle_series.write();
    let entry = map.entry(bot_id.to_string()).or_insert_with(Vec::new);
    if let Some(last) = entry.last_mut() {
        if last.time == label {
            last.high = last.high.max(price);
            last.low = last.low.min(price);
            last.close = price;
            last.volume += volume;
            return;
        }
    }

    entry.push(Candle {
        time: label,
        open: price,
        high: price,
        low: price,
        close: price,
        volume,
    });

    // Keep recent window small for rendering
    if entry.len() > 120 {
        let excess = entry.len() - 120;
        entry.drain(0..excess);
    }
}

#[cfg(target_arch = "wasm32")]
fn json_to_f64(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_technical_event(indicators: &mut Signal<Indicators>, value: &Value) {
    let data = value.get("data").unwrap_or(value);
    let signals = data.get("signals");
    let mut ind = indicators.write();
    ind.rsi = json_to_f64(data.get("rsi"));
    ind.macd = json_to_f64(data.get("macd"));
    ind.ema = json_to_f64(data.get("ema_short").or_else(|| data.get("short_ema")));
    ind.vwap = json_to_f64(data.get("vwap"));
    ind.buy_strength = json_to_f64(
        signals
            .and_then(|s| s.get("buy_strength"))
            .or_else(|| data.get("buy_signals"))
            .or_else(|| value.get("buy_signals")),
    );
    ind.sell_strength = json_to_f64(
        signals
            .and_then(|s| s.get("sell_strength"))
            .or_else(|| data.get("sell_signals"))
            .or_else(|| value.get("sell_signals")),
    );
    ind.recommendation = signals
        .and_then(|s| s.get("recommendation").and_then(|v| v.as_str()))
        .or_else(|| data.get("recommendation").and_then(|v| v.as_str()))
        .or_else(|| value.get("recommendation").and_then(|v| v.as_str()))
        .map(|s| s.to_string());
}

#[cfg(target_arch = "wasm32")]
fn apply_market_event(
    market_data: &mut Signal<MarketDataState>,
    value: &Value,
    bot_id: &str,
    candle_series: Signal<HashMap<String, Vec<Candle>>>,
) {
    let data = value.get("data").unwrap_or(value);
    let mut md = market_data.write();
    md.price = json_to_f64(data.get("price"));
    md.volume = json_to_f64(data.get("volume"));
    md.change_24h = json_to_f64(data.get("change_percent_24h").or_else(|| data.get("change_24h")));
    if let Some(price) = md.price {
        let vol = md.volume.unwrap_or(0.0);
        push_price_candle(bot_id, price, vol, candle_series);
    }
}

#[cfg(target_arch = "wasm32")]
fn format_trade_execution(value: &Value) -> String {
    let data = value.get("data").unwrap_or(value);
    let side = data
        .get("trade_type")
        .and_then(|v| v.as_str())
        .unwrap_or("trade")
        .to_uppercase();
    let qty = json_to_f64(data.get("quantity"))
        .map(|v| format!("{:.6}", v))
        .unwrap_or_else(|| "--".to_string());
    let price = json_to_f64(data.get("price"))
        .map(|v| format!("{:.4}", v))
        .unwrap_or_else(|| "--".to_string());
    let pnl = json_to_f64(data.get("profit_loss"))
        .map(|v| format!("{:.4}", v))
        .unwrap_or_else(|| "--".to_string());
    format!("{side} qty={qty} @ {price} (PnL {pnl})")
}

#[cfg(target_arch = "wasm32")]
fn format_bot_signal(value: &Value) -> String {
    let recommendation = value
        .get("recommendation")
        .and_then(|v| v.as_str())
        .unwrap_or("HOLD");
    let strength = json_to_f64(value.get("strength"))
        .map(|v| format!("{:.2}", v))
        .unwrap_or_else(|| "--".to_string());
    format!("Signal: {recommendation} (strength {strength})")
}

fn start_bot_action(
    _start: bool,
    _bot_id: String,
    _bots_loading: Signal<bool>,
    _bots: Signal<Vec<Bot>>,
    _stats: Signal<Stats>,
    _indicators: Signal<Indicators>,
    _market_data: Signal<MarketDataState>,
    _recent_trades: Signal<Vec<String>>,
    _show_allowance_prompt: Signal<bool>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let start = _start;
        let bot_id = _bot_id;
        let mut bots_loading = _bots_loading;
        let mut bots = _bots;
        let mut stats = _stats;
        let mut indicators = _indicators;
        let mut market_data = _market_data;
        let mut recent_trades = _recent_trades;
        let mut show_allowance_prompt = _show_allowance_prompt;
        bots_loading.set(true);
        spawn_local(async move {
            if let Err(err) = start_stop_bot(&bot_id, start).await {
                if start && looks_like_allowance_error(&err) {
                    show_allowance_prompt.set(true);
                }
            }
            match fetch_bots().await {
                Ok(list) => {
                    stats.set(compute_stats(&list));
                    bots.set(list);
                }
                Err(_err) => {}
            }
            bots_loading.set(false);
            indicators.set(Indicators::default());
            market_data.set(MarketDataState::default());
            recent_trades.set(Vec::new());
        });
    }
}

pub mod legacy {
    use crate::components::bot_form::BotForm;
    use crate::components::market_data::MarketDataWidget;
    use crate::components::strategy_forms::{DCAFormCard, LimitOrderFormCard};
    use crate::components::trading_bot::TradingBotCard;
    use crate::i18n::{t, Language};
    use dioxus::prelude::*;

    #[derive(Clone, Debug, PartialEq)]
    pub struct IndicatorDescriptor {
        pub name: &'static str,
        pub category: &'static str,
        pub description: &'static str,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct TradingBotData {
        pub id: String,
        pub name: String,
        pub symbol: String,
        pub is_active: bool,
        pub profit: f64,
        pub total_trades: i32,
        pub win_rate: f64,
    }

    #[component]
    pub fn LegacyDashboardPage(lang: Language) -> Element {
        let language = lang;
        let mut bots = use_signal(|| Vec::<TradingBotData>::new());
        let mut is_loading = use_signal(|| true);
        let mut selected_bot = use_signal(|| None::<String>);
        let indicators: Vec<IndicatorDescriptor> = available_indicators();

        use_effect(move || {
            spawn(async move {
                let mock_bots = vec![
                    TradingBotData {
                        id: "bot-1".to_string(),
                        name: "BTC/USDT Bot".to_string(),
                        symbol: "BTCUSDT".to_string(),
                        is_active: true,
                        profit: 125.50,
                        total_trades: 45,
                        win_rate: 78.2,
                    },
                    TradingBotData {
                        id: "bot-2".to_string(),
                        name: "ETH/USDT Bot".to_string(),
                        symbol: "ETHUSDT".to_string(),
                        is_active: false,
                        profit: -23.10,
                        total_trades: 12,
                        win_rate: 41.7,
                    },
                ];
                bots.set(mock_bots);
                is_loading.set(false);
            });
        });

        rsx! {
            div { class: "container",
                style: "padding: 2rem 0;",

                div {
                    style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 2rem;",
                    h1 {
                        style: "color: var(--text-light); font-size: 2.5rem; font-weight: 700;",
                        { t(language, "dashboard.title") }
                    }
                    button {
                        class: "btn-primary",
                        onclick: move |_| {},
                        { t(language, "dashboard.create_new_bot") }
                    }
                }

                div { class: "stats-grid",
                    style: "margin-bottom: 3rem;",
                    div { class: "stat-card",
                        span { class: "stat-number", "2" }
                        span { class: "stat-label", { t(language, "dashboard.stat.active_bots") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "$102.40" }
                        span { class: "stat-label", { t(language, "dashboard.stat.total_profit") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "57" }
                        span { class: "stat-label", { t(language, "dashboard.stat.total_trades") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "68.4%" }
                        span { class: "stat-label", { t(language, "dashboard.stat.win_rate") } }
                    }
                }

                div {
                    style: "display: grid; grid-template-columns: 1fr 300px; gap: 2rem;",

                    div {
                        h2 {
                            style: "color: var(--accent-green); margin-bottom: 1.5rem; font-size: 1.8rem;",
                            { t(language, "dashboard.your_bots") }
                        }

                        if is_loading.read().clone() {
                            div {
                                style: "text-align: center; padding: 3rem; color: var(--text-muted);",
                                { t(language, "dashboard.loading") }
                            }
                        } else if bots.read().is_empty() {
                            div { class: "card",
                                style: "text-align: center; padding: 3rem;",
                                h3 {
                                    style: "color: var(--text-muted); margin-bottom: 1rem;",
                                    { t(language, "dashboard.no_bots") }
                                }
                                p {
                                    style: "color: var(--text-muted); margin-bottom: 2rem;",
                                    { t(language, "dashboard.no_bots_helper") }
                                }
                                button {
                                    class: "btn-primary",
                                    { t(language, "dashboard.create_first_bot") }
                                }
                            }
                        } else {
                            div {
                                for bot in bots.read().iter() {
                                    TradingBotCard {
                                        bot: bot.clone(),
                                        on_select: move |bot_id: String| {
                                            selected_bot.set(Some(bot_id));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div {
                        MarketDataWidget {}

                        div { class: "card",
                            style: "margin-top: 1rem;",
                            h3 {
                                style: "color: var(--accent-green); margin-bottom: 1rem;",
                                { t(language, "dashboard.quick_actions") }
                            }
                            div {
                                style: "display: flex; flex-direction: column; gap: 0.5rem;",
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; justify-content: center;",
                                    { t(language, "dashboard.quick.view_analytics") }
                                }
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                    { t(language, "dashboard.quick.download_reports") }
                                }
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                    { t(language, "dashboard.quick.api_docs") }
                                }
                            }
                        }

                        div { class: "card",
                            style: "margin-top: 1rem;",
                            h3 {
                                style: "color: var(--accent-green); margin-bottom: 1rem;",
                                { t(language, "dashboard.supported_indicators") }
                            }
                            for ind in indicators.iter() {
                                div { class: "indicator-row",
                                    style: "margin-bottom: 0.75rem;",
                                    div { style: "font-weight: 600; color: var(--text-light);", "{ind.name}" }
                                    div { style: "color: var(--text-muted); font-size: 0.9rem;", "{ind.category} · {ind.description}" }
                                }
                            }
                        }

        div { class: "card", style: "margin-top: 1rem;",
            BotForm { on_created: move |_message: String| {} }
        }

        LimitOrderFormCard {}

        DCAFormCard {}
                    }
                }
            }
        }
    }

    pub fn available_indicators() -> Vec<IndicatorDescriptor> {
        vec![
            IndicatorDescriptor { name: "SMA", category: "Trend", description: "Simple Moving Average" },
            IndicatorDescriptor { name: "EMA", category: "Trend", description: "Exponential Moving Average" },
            IndicatorDescriptor { name: "WMA", category: "Trend", description: "Weighted Moving Average" },
            IndicatorDescriptor { name: "HMA", category: "Trend", description: "Hull Moving Average" },
            IndicatorDescriptor { name: "VWMA", category: "Trend", description: "Volume Weighted Moving Average" },
            IndicatorDescriptor { name: "MACD", category: "Trend", description: "Moving Average Convergence Divergence" },
            IndicatorDescriptor { name: "ADX/DMI", category: "Trend", description: "Average Directional Index / Directional Movement" },
            IndicatorDescriptor { name: "Parabolic SAR", category: "Trend", description: "Stop and Reverse" },
            IndicatorDescriptor { name: "Ichimoku Cloud", category: "Trend", description: "Multi-line cloud indicator" },
            IndicatorDescriptor { name: "Supertrend", category: "Trend", description: "ATR-based trailing bands" },
            IndicatorDescriptor { name: "RSI", category: "Momentum", description: "Relative Strength Index" },
            IndicatorDescriptor { name: "Stochastic RSI", category: "Momentum", description: "Stochastically scaled RSI" },
            IndicatorDescriptor { name: "MFI", category: "Momentum", description: "Money Flow Index" },
            IndicatorDescriptor { name: "CCI", category: "Momentum", description: "Commodity Channel Index" },
            IndicatorDescriptor { name: "MOM", category: "Momentum", description: "Momentum change" },
            IndicatorDescriptor { name: "ROC", category: "Momentum", description: "Rate of Change" },
            IndicatorDescriptor { name: "Bollinger Bands", category: "Volatility", description: "SMA ± StdDev bands" },
            IndicatorDescriptor { name: "ATR", category: "Volatility", description: "Average True Range" },
            IndicatorDescriptor { name: "Keltner Channels", category: "Volatility", description: "EMA ± ATR bands" },
            IndicatorDescriptor { name: "Donchian Channels", category: "Volatility", description: "High/Low channel" },
            IndicatorDescriptor { name: "OBV", category: "Volume", description: "On-Balance Volume" },
            IndicatorDescriptor { name: "VWAP", category: "Volume", description: "Volume Weighted Average Price" },
            IndicatorDescriptor { name: "Volume Oscillator", category: "Volume", description: "Short vs long volume" },
            IndicatorDescriptor { name: "Chaikin Money Flow", category: "Volume", description: "Accumulation/distribution flow" },
            IndicatorDescriptor { name: "Support/Resistance", category: "Market Structure", description: "Auto-detected levels" },
            IndicatorDescriptor { name: "Pivot Points", category: "Market Structure", description: "Classic floor pivots" },
            IndicatorDescriptor { name: "Fibonacci Retracements", category: "Market Structure", description: "Fib retracement levels" },
            IndicatorDescriptor { name: "Candle Patterns", category: "Market Structure", description: "Engulfing, hammer-like patterns" },
        ]
    }
}
