use dioxus::prelude::*;
use std::collections::HashMap;
use serde::Deserialize;

#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use js_sys::Date;
#[cfg(target_arch = "wasm32")]
use js_sys::encode_uri_component;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{spawn_local, JsFuture};
#[cfg(target_arch = "wasm32")]
use web_sys::{Event, Headers, MessageEvent, Request, RequestInit, RequestMode, Response, WebSocket};

use crate::i18n::{t, Language};
use crate::components::candle_graph::{CandleGraph, Candle};
use crate::components::strategy_forms::{CopyTradingFormCard, DCAFormCard, PortfolioFormCard, SniperFormCard};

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
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MarketDataState {
    price: Option<f64>,
    volume: Option<f64>,
    change_24h: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LoginState {
    username_input: String,
    email_input: String,
    password_input: String,
    error: Option<String>,
    info: Option<String>,
    is_registering: bool,
}

#[cfg(target_arch = "wasm32")]
struct WsHandle {
    socket: web_sys::WebSocket,
    _on_message: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::MessageEvent)>,
    _on_close: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
}

#[component]
pub fn DashboardPage(lang: Language) -> Element {
    let language = lang;
    let lang_path = language.as_path().to_string();

    let token = use_signal(|| Option::<String>::None);
    let username = use_signal(String::new);
    let mut login = use_signal(LoginState::default);
    let bots = use_signal(Vec::<Bot>::new);
    let bots_loading = use_signal(|| false);
    let stats = use_signal(Stats::default);
    let indicators = use_signal(Indicators::default);
    let market_data = use_signal(MarketDataState::default);
    let recent_trades = use_signal(Vec::<String>::new);
    let brokers = use_signal(Vec::<BrokerInfo>::new);
    let candle_series = use_signal(HashMap::<String, Vec<Candle>>::new);

#[cfg(target_arch = "wasm32")]
let ws_handles = use_signal(HashMap::<String, WsHandle>::new);

    // On mount, attempt to restore token and load dashboard.
    use_effect({
        move || {}
    });

    // Keep WebSockets in sync with active bots.
    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![bots, token];
            let ws_handles = ws_handles.clone();
            move || {
                if let Some(tok) = token.read().clone() {
                    let active: Vec<String> = bots
                        .read()
                        .iter()
                        .filter(|b| b.is_active)
                        .map(|b| b.id.clone())
                        .collect();
                    synchronize_websockets(active, tok, indicators, market_data, recent_trades, ws_handles.clone(), candle_series.clone());
                }
            }
        });
    }

    let is_authed = token.read().is_some();
    let token_value = token.read().clone().unwrap_or_default();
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

    let handle_login = {
        to_owned![login, token, bots_loading, bots, stats, username, indicators, market_data, recent_trades, brokers];
        move |evt: FormEvent| {
            evt.prevent_default();
            #[cfg(target_arch = "wasm32")]
            {
                let form = login.read().clone();
                if form.is_registering {
                    spawn_local({
                        let form = form.clone();
                        to_owned![login];
                        async move {
                            match perform_register(&form.username_input, &form.email_input, &form.password_input).await {
                                Ok(message) => {
                                    login.set(LoginState {
                                        username_input: form.username_input,
                                        email_input: form.email_input,
                                        password_input: String::new(),
                                        error: None,
                                        info: Some(format!("{message} Once confirmed, sign in below.")),
                                        is_registering: false,
                                    });
                                }
                                Err(err) => {
                                    login.write().error = Some(err);
                                    login.write().info = None;
                                }
                            }
                        }
                    });
                    return;
                }
                bots_loading.set(true);
                spawn_local({
                    let form = form.clone();
                    to_owned![token, bots_loading, bots, stats, username, indicators, market_data, recent_trades, login];
                    let ws_handles = ws_handles.clone();
                    async move {
                        match perform_login(&form.username_input, &form.password_input).await {
                            Ok((tok, user)) => {
                                username.set(user);
                                token.set(Some(tok.clone()));
                                login.set(LoginState {
                                    error: None,
                                    info: None,
                                    username_input: String::new(),
                                    email_input: String::new(),
                                    password_input: String::new(),
                                    is_registering: false,
                                });
                                load_dashboard_data(
                                    tok,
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
                            Err(err) => {
                                bots_loading.set(false);
                                login.write().error = Some(err);
                                login.write().info = None;
                            }
                        }
                    }
                });
            }
        }
    };

    let logout = {
        to_owned![token, bots, stats, username, indicators, market_data, recent_trades, login, brokers, candle_series];
        #[cfg(target_arch = "wasm32")]
        let mut ws_handles = ws_handles.clone();
        move |_| {
            token.set(None);
            username.set(String::new());
            bots.set(Vec::new());
            stats.set(Stats::default());
            indicators.set(Indicators::default());
            market_data.set(MarketDataState::default());
            recent_trades.set(Vec::new());
            brokers.set(Vec::new());
            candle_series.set(HashMap::new());
            login.set(LoginState::default());
            #[cfg(target_arch = "wasm32")]
            {
                let mut map = ws_handles.write();
                for (_id, handle) in map.drain() {
                    let _ = handle.socket.close();
                }
            }
        }
    };

    rsx! {
        div { class: "dashboard-page",
            header { class: "header",
                nav { class: "nav container",
                    div { class: "nav-brand",
                        img { src: "/images/KairosLogoV2.svg", alt: "Kairos Trading Bot", style: "height: 40px; width: auto;" }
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
                            button { id: "login-toggle", class: "btn btn-primary", onclick: move |_| {}, { t(language, "nav.login") } }
                        }
                    }
                }
            }

            main { class: "main-content",
                div { class: "container",
                    div { id: "auth-section", class: if is_authed { "hidden" } else { "" },
                        div { class: "auth-form",
                            h2 { style: "color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;", { t(language, "dashboard.auth.title") } }
                            form { id: "login-form", onsubmit: handle_login,
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "username", { t(language, "dashboard.auth.username") } }
                                    input {
                                        r#type: "text",
                                        id: "username",
                                        name: "username",
                                        class: "form-input",
                                        required: true,
                                        value: "{login.read().username_input}",
                                        oninput: move |e| login.write().username_input = e.value(),
                                    }
                                }
                                if login.read().is_registering {
                                    div { class: "form-group",
                                        label { class: "form-label", r#for: "email", "Email" }
                                        input {
                                            r#type: "email",
                                            id: "email",
                                            name: "email",
                                            class: "form-input",
                                            required: true,
                                            value: "{login.read().email_input}",
                                            oninput: move |e| login.write().email_input = e.value(),
                                        }
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "form-label", r#for: "password", { t(language, "dashboard.auth.password") } }
                                    input {
                                        r#type: "password",
                                        id: "password",
                                        name: "password",
                                        class: "form-input",
                                        required: true,
                                        value: "{login.read().password_input}",
                                        oninput: move |e| login.write().password_input = e.value(),
                                    }
                                }
                                div { class: "form-group",
                                    button { r#type: "submit", class: "btn btn-primary", style: "width: 100%;",
                                        { if login.read().is_registering { "Create account" } else { t(language, "dashboard.auth.login_button") } }
                                    }
                                }
                                div { class: "form-group", style: "text-align: center; margin-top: 0.5rem;",
                                    button {
                                        r#type: "button",
                                        class: "btn btn-secondary",
                                        style: "width: 100%;",
                                        onclick: move |_| {
                                            let mut state = login.write();
                                            state.is_registering = !state.is_registering;
                                            state.error = None;
                                            state.info = None;
                                        },
                                        { if login.read().is_registering { "Back to login" } else { "Create account" } }
                                    }
                                }
                                if let Some(info) = &login.read().info {
                                    div { class: "info-message", style: "color: var(--accent-green); margin-top: 0.75rem; text-align: center;", "{info}" }
                                }
                                if let Some(err) = &login.read().error {
                                    div { id: "auth-error", class: "error-message", "{err}" }
                                } else {
                                    div { id: "auth-error", class: "error-message hidden" }
                                }
                            }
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
                                        button { class: "btn btn-primary", { t(language, "dashboard.create_new_bot") } }
                                    }
                                    div { id: "bot-list", class: "bot-list",
                                        if *bots_loading.read() {
                                            div { class: "loading", { t(language, "dashboard.loading_short") } }
                                        } else if bot_items.is_empty() {
                                            div { class: "loading", { t(language, "dashboard.no_bots") } }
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
                                                            if let Some(tok) = token.read().clone() {
                                                                if bot.is_active {
                                                                    button {
                                                                        class: "btn btn-danger",
                                                                        onclick: move |_| start_bot_action(false, tok.clone(), bot.id.clone(), bots_loading, bots, stats, indicators, market_data, recent_trades),
                                                                        { t(language, "bot.stop") }
                                                                    }
                                                                } else {
                                                                    button {
                                                                        class: "btn btn-success",
                                                                        onclick: move |_| start_bot_action(true, tok.clone(), bot.id.clone(), bots_loading, bots, stats, indicators, market_data, recent_trades),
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
                                    if token_value.is_empty() {
                                        div { class: "loading", "Sign in to use DCA, sniper, copy trading, and portfolio tools." }
                                    }
                                    DCAFormCard { token: token_value.clone() }
                                    CopyTradingFormCard { token: token_value.clone() }
                                    SniperFormCard { token: token_value.clone() }
                                    PortfolioFormCard { token: token_value.clone() }
                                }
                            }

                            div { class: "sidebar",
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
async fn perform_register(username: &str, email: &str, password: &str) -> Result<String, String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = serde_json::json!({ "username": username, "email": email, "password": password });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/auth/register", &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    let text = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
        .await
        .ok()
        .and_then(|t| t.as_string())
        .unwrap_or_else(|| "Unexpected server response".into());

    if resp.ok() {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
                return Ok(msg.to_string());
            }
        }
        return Ok(text);
    }

    Err(text)
}

#[cfg(target_arch = "wasm32")]
async fn perform_login(username: &str, password: &str) -> Result<(String, String), String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let body = serde_json::json!({ "username": username, "password": password });
    opts.set_body(&JsValue::from_str(&body.to_string()));

    let request = Request::new_with_str_and_init("/api/auth/login", &opts).map_err(|e| format!("{e:?}"))?;
    let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
    headers.append("Content-Type", "application/json").ok();
    request.headers().set("Content-Type", "application/json").ok();

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        let text = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
            .await
            .ok()
            .and_then(|t| t.as_string())
            .unwrap_or_else(|| "Invalid credentials".into());
        return Err(text);
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    let token = value
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or("Missing token")?
        .to_string();
    let user = value
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((token, user))
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bots(token: &str) -> Result<Vec<Bot>, String> {
    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/bots", &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let bots: Vec<Bot> = json.into_serde().map_err(|e| format!("{e:?}"))?;
    Ok(bots)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers(token: &str) -> Result<Vec<BrokerInfo>, String> {
    let mut opts = RequestInit::new();
    opts.set_method("GET");
    opts.set_mode(RequestMode::Cors);

    let request = Request::new_with_str_and_init("/api/brokers", &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let json: JsValue = JsFuture::from(resp.json().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let value: Value = json.into_serde().map_err(|e| format!("{e:?}"))?;
    let brokers = value
        .get("brokers")
        .ok_or("Missing brokers field")?
        .clone();
    let list: Vec<BrokerInfo> = serde_json::from_value(brokers).map_err(|e| format!("{e:?}"))?;
    Ok(list)
}

#[cfg(target_arch = "wasm32")]
async fn start_stop_bot(token: &str, bot_id: &str, start: bool) -> Result<(), String> {
    let mut opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);

    let endpoint = if start { "start" } else { "stop" };
    let url = format!("/api/bots/{bot_id}/{endpoint}");
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request
        .headers()
        .set("Authorization", &format!("Bearer {token}"))
        .map_err(|e| format!("{e:?}"))?;

    let window = web_sys::window().ok_or("No window")?;
    let resp_value: JsValue = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp_value.dyn_into().map_err(|_| "Bad response")?;

    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn load_dashboard_data(
    token: String,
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
        match fetch_bots(&token).await {
            Ok(list) => {
                let computed = compute_stats(&list);
                bots.set(list);
                stats.set(computed);
            }
            Err(_err) => {}
        }
        if let Ok(list) = fetch_brokers(&token).await {
            brokers.set(list);
        }
        candle_series.set(HashMap::new());
        bots_loading.set(false);
        // WebSockets are handled by effect on bots.
        // Reset indicator values when reloading.
        indicators.set(Indicators::default());
        market_data.set(MarketDataState::default());
        recent_trades.set(Vec::new());
    });
}

#[cfg(target_arch = "wasm32")]
fn synchronize_websockets(
    active_bot_ids: Vec<String>,
    token: String,
    indicators: Signal<Indicators>,
    market_data: Signal<MarketDataState>,
    recent_trades: Signal<Vec<String>>,
    handles: Signal<HashMap<String, WsHandle>>,
    candle_series: Signal<HashMap<String, Vec<Candle>>>,
) {
    let mut handles = handles;
    let mut map = handles.write();
    // Close sockets for inactive bots.
    map.retain(|bot_id, handle| {
        if active_bot_ids.contains(bot_id) {
            true
        } else {
            let _ = handle.socket.close();
            false
        }
    });

    for bot_id in active_bot_ids {
        if map.contains_key(&bot_id) {
            continue;
        }
        if let Some(ws) = connect_websocket(
            &bot_id,
            &token,
            indicators.clone(),
            market_data.clone(),
            recent_trades.clone(),
            candle_series.clone(),
        ) {
            map.insert(bot_id, ws);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn connect_websocket(
    bot_id: &str,
    token: &str,
    mut indicators: Signal<Indicators>,
    mut market_data: Signal<MarketDataState>,
    mut recent_trades: Signal<Vec<String>>,
    mut candle_series: Signal<HashMap<String, Vec<Candle>>>,
) -> Option<WsHandle> {
    let window = web_sys::window()?;
    let location = window.location();
    let protocol = if location.protocol().ok()?.contains("https") { "wss" } else { "ws" };
    let host = location.host().ok()?;
    let token_param = encode_uri_component(token).as_string().unwrap_or_else(|| token.to_string());
    let url = format!("{protocol}://{host}/ws/{bot_id}?token={token_param}");
    let ws = WebSocket::new(&url).ok()?;

    let on_message = {
        let mut indicators = indicators.clone();
        let mut market_data = market_data.clone();
        let mut recent_trades = recent_trades.clone();
        let bot_id_owned = bot_id.to_string();
        let mut candles = candle_series.clone();
        Closure::wrap(Box::new(move |event: MessageEvent| {
            if let Some(text) = event.data().as_string() {
                if let Ok(value) = serde_json::from_str::<Value>(&text) {
                    if let Some(kind) = value.get("type").and_then(|v| v.as_str()) {
                        match kind {
                            "technical_indicators" => {
                                if let Some(data) = value.get("data") {
                                    let mut ind = indicators.write();
                                    ind.rsi = data.get("rsi").and_then(|v| v.as_f64());
                                    ind.macd = data.get("macd").and_then(|v| v.as_f64());
                                    ind.ema = data.get("ema_short").and_then(|v| v.as_f64());
                                    ind.vwap = data.get("vwap").and_then(|v| v.as_f64());
                                }
                            }
                            "market_data" => {
                                if let Some(data) = value.get("data") {
                                    let mut md = market_data.write();
                                    md.price = data.get("price").and_then(|v| v.as_f64());
                                    md.volume = data.get("volume").and_then(|v| v.as_f64());
                                    md.change_24h = data.get("change_percent_24h").and_then(|v| v.as_f64());

                                    if let Some(price) = md.price {
                                        let vol = md.volume.unwrap_or(0.0);
                                        push_price_candle(&bot_id_owned, price, vol, candles.clone());
                                    }
                                }
                            }
                            "trade_execution" => {
                                let desc = value
                                    .get("data")
                                    .and_then(|d| d.get("symbol").and_then(|s| s.as_str()))
                                    .map(|s| format!("Trade executed: {s}"))
                                    .unwrap_or_else(|| "Trade executed".into());
                                let mut list = recent_trades.write();
                                list.push(desc);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }) as Box<dyn FnMut(_)>)
    };
    ws.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let on_close = Closure::wrap(Box::new(move |_event: Event| {
        // Let effect recreate if still active.
    }) as Box<dyn FnMut(_)>);
    ws.set_onclose(Some(on_close.as_ref().unchecked_ref()));

    Some(WsHandle {
        socket: ws,
        _on_message: on_message,
        _on_close: on_close,
    })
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

fn start_bot_action(
    _start: bool,
    _token: String,
    _bot_id: String,
    _bots_loading: Signal<bool>,
    _bots: Signal<Vec<Bot>>,
    _stats: Signal<Stats>,
    _indicators: Signal<Indicators>,
    _market_data: Signal<MarketDataState>,
    _recent_trades: Signal<Vec<String>>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        let start = _start;
        let token = _token;
        let bot_id = _bot_id;
        let mut bots_loading = _bots_loading;
        let mut bots = _bots;
        let mut stats = _stats;
        let mut indicators = _indicators;
        let mut market_data = _market_data;
        let mut recent_trades = _recent_trades;
        bots_loading.set(true);
        spawn_local(async move {
            let _ = start_stop_bot(&token, &bot_id, start).await;
            match fetch_bots(&token).await {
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
            BotForm {}
        }

        LimitOrderFormCard {}

        DCAFormCard { token: String::new() }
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
