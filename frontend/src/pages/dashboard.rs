#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use dioxus_router::use_navigator;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

use crate::components::allowance_approval::AllowanceApprovalCard;
#[cfg(target_arch = "wasm32")]
use crate::components::allowance_approval::looks_like_allowance_error;
#[cfg(target_arch = "wasm32")]
use crate::components::auth_panel::clear_auth_storage;
use crate::components::bot_form::{BotForm, StoredCredentialOption, SupportedBrokerOption};
use crate::components::live_candle_graph::{DataSource, LiveCandleGraph};
use crate::components::market_data::MarketDataWidget;
use crate::components::org_panel::OrgPanel;
use crate::components::strategy_forms::{
    CopyTradingFormCard, DCAFormCard, LimitOrderFormCard, PortfolioFormCard, SniperFormCard,
};
#[cfg(target_arch = "wasm32")]
use crate::app::Route;
#[cfg(target_arch = "wasm32")]
use crate::grpc;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, dashboard_seo};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_bytes, grpc_json, grpc_text};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::{rest_json, rest_text};

pub use legacy::TradingBotData;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct Bot {
    id: String,
    name: String,
    symbol: String,
    broker: Option<String>,
    is_active: bool,
    simulation_mode: bool,
    profit: Option<f64>,
    total_trades: Option<i32>,
    winning_trades: Option<i32>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BrokerInfo {
    slug: String,
    name: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CurrentUserResponse {
    #[serde(default)]
    username: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_admin: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct AdminUserRow {
    #[serde(default)]
    id: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    tier: i32,
    #[serde(default)]
    is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct BusinessMetricMonth {
    #[serde(default)]
    month: String,
    #[serde(default)]
    revenue_net: f64,
    #[serde(default)]
    mrr: f64,
    #[serde(default)]
    arr: f64,
    #[serde(default)]
    churn_rate: f64,
    #[serde(default)]
    active_subscriptions: i32,
    #[serde(default)]
    new_subscriptions: i32,
    #[serde(default)]
    trials_started: i32,
    #[serde(default)]
    trials_converted: i32,
    gross_margin: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Stats {
    total_bots: usize,
    active_bots: usize,
    total_profit: f64,
    win_rate: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct AdminOverview {
    total_users: usize,
    active_users: usize,
    active_bots: usize,
    revenue_net: f64,
    mrr: f64,
    arr: f64,
    active_subscriptions: i32,
    trial_conversion: f64,
    churn_rate: f64,
    gross_margin: Option<f64>,
    month: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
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

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    label: String,
    is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialCreatePayload {
    broker: String,
    label: String,
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct CredentialRotatePayload {
    api_key: String,
    secret_key: String,
    passphrase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct RiskLimitPayload {
    org_id: Option<String>,
    scope_type: String,
    scope_id: String,
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    allowed_margin_types: Option<Vec<String>>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct RiskLimitResponse {
    max_position_size: Option<f64>,
    max_daily_loss: Option<f64>,
    max_notional_per_order: Option<f64>,
    max_daily_notional: Option<f64>,
    max_open_orders: Option<i32>,
    max_leverage: Option<i32>,
    #[serde(default)]
    allowed_margin_types: Vec<String>,
    kill_switch: Option<bool>,
    is_paused: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct AuditEvent {
    event_id: String,
    actor_id: String,
    action: String,
    resource: String,
    created_at: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct OrderEvent {
    event_id: String,
    status: String,
    #[serde(default)]
    reason: Option<String>,
    created_at: String,
}

#[derive(Clone, Debug, PartialEq)]
struct IndicatorDescriptor {
    name: &'static str,
    category: &'static str,
    description: &'static str,
}

#[component]
pub fn DashboardPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = dashboard_seo(language);
    use_effect(move || apply_seo(&seo_content));
    #[cfg(target_arch = "wasm32")]
    let navigator = use_navigator();

    let username = use_signal(String::new);
    let user_tier = use_signal(|| 0);
    let is_admin_user = use_signal(|| false);
    let auth_checked = use_signal(|| cfg!(not(target_arch = "wasm32")));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = &auth_checked;

    let bots = use_signal(Vec::<Bot>::new);
    let brokers = use_signal(Vec::<BrokerInfo>::new);
    let credentials = use_signal(Vec::<CredentialRow>::new);
    let stats = use_signal(Stats::default);
    let indicators = use_signal(Indicators::default);
    let market_data = use_signal(MarketDataState::default);
    let recent_trades = use_signal(Vec::<String>::new);
    let admin_overview = use_signal(AdminOverview::default);

    let selected_bot_id = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);
    let show_create_bot = use_signal(|| false);
    let show_allowance = use_signal(|| false);
    let mut active_workspace = use_signal(|| "build".to_string());

    let create_notice = use_signal(|| Option::<String>::None);
    let metrics_status = use_signal(|| Option::<String>::None);
    let credential_status = use_signal(|| Option::<String>::None);
    let risk_status = use_signal(|| Option::<String>::None);
    let audit_status = use_signal(|| Option::<String>::None);
    let lifecycle_status = use_signal(|| Option::<String>::None);
    let report_status = use_signal(|| Option::<String>::None);
    let admin_status = use_signal(|| Option::<String>::None);

    let audit_events = use_signal(Vec::<AuditEvent>::new);
    let lifecycle_events = use_signal(Vec::<OrderEvent>::new);
    let report_json = use_signal(|| Option::<String>::None);
    let mut active_strategy = use_signal(|| "limit".to_string());
    let mut active_operations = use_signal(|| "reports".to_string());
    let mut active_bot_tab = use_signal(|| "chart".to_string());
    let mut buy_amount = use_signal(String::new);
    let mut sell_amount = use_signal(String::new);
    let buy_status = use_signal(|| Option::<String>::None);
    let sell_status = use_signal(|| Option::<String>::None);

    let mut credential_broker = use_signal(String::new);
    let mut credential_label = use_signal(String::new);
    let mut credential_api_key = use_signal(String::new);
    let mut credential_secret_key = use_signal(String::new);
    let mut credential_passphrase = use_signal(String::new);

    let mut rotate_credential_id = use_signal(String::new);
    let mut rotate_api_key = use_signal(String::new);
    let mut rotate_secret_key = use_signal(String::new);
    let mut rotate_passphrase = use_signal(String::new);

    let mut risk_scope_type = use_signal(|| "bot".to_string());
    let mut risk_scope_id = use_signal(String::new);
    let mut risk_org_id = use_signal(String::new);
    let mut risk_max_position_size = use_signal(String::new);
    let mut risk_max_daily_loss = use_signal(String::new);
    let mut risk_max_notional = use_signal(String::new);
    let mut risk_max_daily_notional = use_signal(String::new);
    let mut risk_max_open_orders = use_signal(String::new);
    let mut risk_max_leverage = use_signal(String::new);
    let mut risk_allowed_margin_types = use_signal(String::new);
    let mut risk_kill_switch = use_signal(|| false);
    let mut risk_paused = use_signal(|| false);

    let mut lifecycle_order_id = use_signal(String::new);
    let mut report_bot_id = use_signal(String::new);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![auth_checked, username, user_tier, is_admin_user, bots, brokers, credentials, stats, selected_bot_id, credential_status];
            let navigator = navigator.clone();
            move || {
                if *auth_checked.read() {
                    return;
                }
                spawn_local(async move {
                    let mut user = fetch_current_user().await.ok();
                    if user.is_none() && refresh_session().await.is_ok() {
                        user = fetch_current_user().await.ok();
                    }
                    let Some(user) = user else {
                        auth_checked.set(true);
                        navigator.replace(Route::LoginRoute { lang: language });
                        return;
                    };

                    username.set(user.username);
                    user_tier.set(user.tier);
                    is_admin_user.set(user.is_admin);

                    let bot_list = fetch_bots().await.unwrap_or_default();
                    let broker_list = fetch_brokers().await.unwrap_or_default();
                    let credential_list = fetch_credentials().await.unwrap_or_default();

                    stats.set(compute_stats(&bot_list));
                    selected_bot_id.set(default_selected_bot_id(&bot_list));
                    bots.set(bot_list);
                    brokers.set(broker_list);
                    credentials.set(credential_list);
                    credential_status.set(Some("Credentials loaded.".to_string()));
                    auth_checked.set(true);
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![auth_checked, is_admin_user, admin_overview, admin_status, stats];
            move || {
                if !*auth_checked.read() || !*is_admin_user.read() {
                    return;
                }
                let active_bots = stats.read().active_bots;
                spawn_local(async move {
                    admin_status.set(Some("Loading admin oversight metrics...".to_string()));
                    match fetch_admin_overview(active_bots).await {
                        Ok(next) => {
                            admin_overview.set(next);
                            admin_status.set(Some("Admin metrics live.".to_string()));
                        }
                        Err(err) => admin_status.set(Some(err)),
                    }
                });
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![username, bots, selected_bot_id, indicators, market_data, recent_trades, metrics_status, show_allowance];
            move || {
                if username.read().is_empty() {
                    return;
                }

                let selected = selected_bot_id
                    .read()
                    .clone()
                    .and_then(|id| bots.read().iter().find(|bot| bot.id == id).cloned())
                    .or_else(|| bots.read().first().cloned());

                let Some(bot) = selected else {
                    indicators.set(Indicators::default());
                    market_data.set(MarketDataState::default());
                    recent_trades.set(Vec::new());
                    metrics_status.set(None);
                    show_allowance.set(false);
                    return;
                };

                metrics_status.set(Some(format!("Watching {}", bot.name)));
                show_allowance.set(is_onchain_live_bot(&bot));

                spawn_local(async move {
                    if let Ok(next) = fetch_bot_indicators(&bot.id).await {
                        indicators.set(next);
                    }
                    if let Ok(next) = fetch_bot_market_snapshot(&bot).await {
                        market_data.set(next);
                    }
                    if let Ok(next) = fetch_recent_trade_items(&bot.id).await {
                        recent_trades.set(next);
                    }
                });
            }
        });
    }

    let selected_bot = selected_bot_id
        .read()
        .clone()
        .and_then(|id| bots.read().iter().find(|bot| bot.id == id).cloned())
        .or_else(|| bots.read().first().cloned());

    let broker_options = brokers
        .read()
        .iter()
        .map(|broker| SupportedBrokerOption {
            slug: broker.slug.clone(),
            label: broker.name.clone(),
        })
        .collect::<Vec<_>>();
    let credential_options = credentials
        .read()
        .iter()
        .filter(|item| item.is_active)
        .map(|item| StoredCredentialOption {
            credential_id: item.credential_id.clone(),
            broker: item.broker.clone(),
            label: item.label.clone(),
        })
        .collect::<Vec<_>>();
    let indicator_catalog = available_indicators();
    let is_enterprise_user = has_enterprise_access(*user_tier.read());
    let strategy_key = active_strategy.read().clone();
    let operation_key = active_operations.read().clone();
    let workspace_key = active_workspace.read().clone();
    let (strategy_title, strategy_copy) = strategy_explainer(&strategy_key);
    let (operations_title, operations_copy) = operations_explainer(&operation_key);

    let selected_symbol = selected_bot
        .as_ref()
        .map(|bot| bot.symbol.clone())
        .unwrap_or_else(|| "BTCUSDT".to_string());
    let chart_source = DataSource::Binance {
        symbol: to_market_symbol(&selected_symbol),
        interval: "1m".to_string(),
    };

    let open_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_: MouseEvent| show_create_bot.set(true)
    };
    let close_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_: MouseEvent| show_create_bot.set(false)
    };

    let on_created = {
        to_owned![bots, brokers, credentials, stats, selected_bot_id, create_notice, show_create_bot];
        move |message: String| {
            create_notice.set(Some(message));
            show_create_bot.set(false);
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_list = fetch_bots().await.unwrap_or_default();
                let broker_list = fetch_brokers().await.unwrap_or_default();
                let credential_list = fetch_credentials().await.unwrap_or_default();
                selected_bot_id.set(bot_list.last().map(|bot| bot.id.clone()));
                stats.set(compute_stats(&bot_list));
                bots.set(bot_list);
                brokers.set(broker_list);
                credentials.set(credential_list);
            });
        }
    };

    let on_toggle_bot = {
        to_owned![bots, stats, selected_bot_id, show_allowance, loading];
        move |(bot_id, start): (String, bool)| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                loading.set(true);
                let result = if start {
                    grpc::start_bot(&bot_id).await
                } else {
                    grpc::stop_bot(&bot_id).await
                };
                if let Err(err) = result {
                    if start && looks_like_allowance_error(&err) {
                        show_allowance.set(true);
                    }
                }
                let bot_list = fetch_bots().await.unwrap_or_default();
                selected_bot_id.set(Some(bot_id));
                stats.set(compute_stats(&bot_list));
                bots.set(bot_list);
                loading.set(false);
            });
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (&bot_id, start);
            }
        }
    };

    let refresh_credentials = {
        to_owned![credentials, credential_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                credential_status.set(Some("Loading credentials...".to_string()));
                match fetch_credentials().await {
                    Ok(items) => {
                        credentials.set(items);
                        credential_status.set(Some("Credentials loaded.".to_string()));
                    }
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    let create_credential_action = {
        to_owned![credential_broker, credential_label, credential_api_key, credential_secret_key, credential_passphrase, credential_status, refresh_credentials];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let payload = CredentialCreatePayload {
                    broker: credential_broker.read().trim().to_string(),
                    label: credential_label.read().trim().to_string(),
                    api_key: credential_api_key.read().trim().to_string(),
                    secret_key: credential_secret_key.read().trim().to_string(),
                    passphrase: optional_string(credential_passphrase.read().as_str()),
                };
                credential_status.set(Some("Creating credential...".to_string()));
                match create_credential(payload).await {
                    Ok(_) => refresh_credentials(()),
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    let rotate_credential_action = {
        to_owned![rotate_credential_id, rotate_api_key, rotate_secret_key, rotate_passphrase, credential_status, refresh_credentials];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let credential_id = rotate_credential_id.read().trim().to_string();
                if credential_id.is_empty() {
                    credential_status.set(Some("Credential ID is required.".to_string()));
                    return;
                }
                let payload = CredentialRotatePayload {
                    api_key: rotate_api_key.read().trim().to_string(),
                    secret_key: rotate_secret_key.read().trim().to_string(),
                    passphrase: optional_string(rotate_passphrase.read().as_str()),
                };
                credential_status.set(Some("Rotating credential...".to_string()));
                match rotate_credential(&credential_id, payload).await {
                    Ok(_) => refresh_credentials(()),
                    Err(err) => credential_status.set(Some(err)),
                }
            });
        }
    };

    let revoke_credential_action = {
        to_owned![credential_status, refresh_credentials];
        move |credential_id: String| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                credential_status.set(Some("Revoking credential...".to_string()));
                match revoke_credential(&credential_id).await {
                    Ok(_) => refresh_credentials(()),
                    Err(err) => credential_status.set(Some(err)),
                }
            });
            #[cfg(not(target_arch = "wasm32"))]
            let _ = &credential_id;
        }
    };

    let save_risk_limits_action = {
        to_owned![risk_scope_type, risk_scope_id, risk_org_id, risk_max_position_size, risk_max_daily_loss, risk_max_notional, risk_max_daily_notional, risk_max_open_orders, risk_max_leverage, risk_allowed_margin_types, risk_kill_switch, risk_paused, risk_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let payload = RiskLimitPayload {
                    org_id: optional_string(risk_org_id.read().as_str()),
                    scope_type: risk_scope_type.read().trim().to_string(),
                    scope_id: risk_scope_id.read().trim().to_string(),
                    max_position_size: optional_f64(risk_max_position_size.read().as_str()),
                    max_daily_loss: optional_f64(risk_max_daily_loss.read().as_str()),
                    max_notional_per_order: optional_f64(risk_max_notional.read().as_str()),
                    max_daily_notional: optional_f64(risk_max_daily_notional.read().as_str()),
                    max_open_orders: optional_i32(risk_max_open_orders.read().as_str()),
                    max_leverage: optional_i32(risk_max_leverage.read().as_str()),
                    allowed_margin_types: parse_csv_list(risk_allowed_margin_types.read().as_str()),
                    kill_switch: Some(*risk_kill_switch.read()),
                    is_paused: Some(*risk_paused.read()),
                };
                risk_status.set(Some("Saving risk limits...".to_string()));
                match upsert_risk_limits(payload).await {
                    Ok(_) => risk_status.set(Some("Risk limits saved.".to_string())),
                    Err(err) => risk_status.set(Some(err)),
                }
            });
        }
    };

    let load_risk_limits_action = {
        to_owned![risk_scope_type, risk_scope_id, risk_org_id, risk_max_position_size, risk_max_daily_loss, risk_max_notional, risk_max_daily_notional, risk_max_open_orders, risk_max_leverage, risk_allowed_margin_types, risk_kill_switch, risk_paused, risk_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                risk_status.set(Some("Loading risk limits...".to_string()));
                match fetch_risk_limits(
                    risk_scope_type.read().as_str(),
                    risk_scope_id.read().as_str(),
                    risk_org_id.read().as_str(),
                )
                .await
                {
                    Ok(limit) => {
                        risk_max_position_size.set(format_optional_f64(limit.max_position_size));
                        risk_max_daily_loss.set(format_optional_f64(limit.max_daily_loss));
                        risk_max_notional.set(format_optional_f64(limit.max_notional_per_order));
                        risk_max_daily_notional.set(format_optional_f64(limit.max_daily_notional));
                        risk_max_open_orders.set(format_optional_i32(limit.max_open_orders));
                        risk_max_leverage.set(format_optional_i32(limit.max_leverage));
                        risk_allowed_margin_types.set(limit.allowed_margin_types.join(", "));
                        risk_kill_switch.set(limit.kill_switch.unwrap_or(false));
                        risk_paused.set(limit.is_paused.unwrap_or(false));
                        risk_status.set(Some("Risk limits loaded.".to_string()));
                    }
                    Err(err) => risk_status.set(Some(err)),
                }
            });
        }
    };

    let refresh_audit_action = {
        to_owned![audit_events, audit_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                audit_status.set(Some("Loading audit events...".to_string()));
                match fetch_audit_events().await {
                    Ok(items) => {
                        audit_events.set(items);
                        audit_status.set(Some("Audit events loaded.".to_string()));
                    }
                    Err(err) => audit_status.set(Some(err)),
                }
            });
        }
    };

    let load_lifecycle_action = {
        to_owned![lifecycle_order_id, lifecycle_events, lifecycle_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let order_id = lifecycle_order_id.read().trim().to_string();
                if order_id.is_empty() {
                    lifecycle_status.set(Some("Order ID is required.".to_string()));
                    return;
                }
                lifecycle_status.set(Some("Loading order lifecycle...".to_string()));
                match fetch_order_lifecycle(&order_id).await {
                    Ok(items) => {
                        lifecycle_events.set(items);
                        lifecycle_status.set(Some("Order lifecycle loaded.".to_string()));
                    }
                    Err(err) => lifecycle_status.set(Some(err)),
                }
            });
        }
    };

    let fetch_report_action = {
        to_owned![report_bot_id, report_json, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Loading report...".to_string()));
                match fetch_report_json(&bot_id).await {
                    Ok(json) => {
                        report_json.set(Some(json));
                        report_status.set(Some("Report loaded.".to_string()));
                    }
                    Err(err) => report_status.set(Some(err)),
                }
            });
        }
    };

    let download_report_action = {
        to_owned![report_bot_id, report_status];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let bot_id = report_bot_id.read().trim().to_string();
                if bot_id.is_empty() {
                    report_status.set(Some("Bot ID is required.".to_string()));
                    return;
                }
                report_status.set(Some("Downloading CSV...".to_string()));
                match download_report_csv(&bot_id).await {
                    Ok(_) => report_status.set(Some("CSV download started.".to_string())),
                    Err(err) => report_status.set(Some(err)),
                }
            });
        }
    };

    let logout = {
        #[cfg(target_arch = "wasm32")]
        let navigator = navigator.clone();
        to_owned![username, user_tier, is_admin_user, bots, brokers, credentials, stats, selected_bot_id, indicators, market_data, recent_trades];
        move |_| {
            username.set(String::new());
            user_tier.set(0);
            is_admin_user.set(false);
            bots.set(Vec::new());
            brokers.set(Vec::new());
            credentials.set(Vec::new());
            stats.set(Stats::default());
            selected_bot_id.set(None);
            indicators.set(Indicators::default());
            market_data.set(MarketDataState::default());
            recent_trades.set(Vec::new());
            #[cfg(target_arch = "wasm32")]
            {
                clear_auth_storage();
                navigator.replace(Route::LoginRoute { lang: language });
            }
        }
    };

    let execute_buy = {
        to_owned![buy_amount, buy_status, selected_bot_id];
        move |_| {
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = buy_amount.read().trim().to_string();
            if bot_id.is_empty() {
                buy_status.set(Some("No bot selected.".to_string()));
                return;
            }
            if amount.is_empty() {
                buy_status.set(Some("Enter an amount to buy.".to_string()));
                return;
            }
            buy_status.set(Some(format!("Buy order submitted: {} units", amount)));
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let body = format!(r#"{{"bot_id":"{}","side":"buy","quantity":"{}"}}"#, bot_id, amount);
                match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                    Ok(_) => buy_status.set(Some(format!("Buy order placed: {} units.", amount))),
                    Err(err) => buy_status.set(Some(format!("Buy error: {}", err))),
                }
            });
        }
    };

    let execute_sell = {
        to_owned![sell_amount, sell_status, selected_bot_id];
        move |_| {
            let bot_id = selected_bot_id.read().clone().unwrap_or_default();
            let amount = sell_amount.read().trim().to_string();
            if bot_id.is_empty() {
                sell_status.set(Some("No bot selected.".to_string()));
                return;
            }
            if amount.is_empty() {
                sell_status.set(Some("Enter an amount to sell.".to_string()));
                return;
            }
            sell_status.set(Some(format!("Sell order submitted: {} units", amount)));
            #[cfg(target_arch = "wasm32")]
            spawn_local(async move {
                let body = format!(r#"{{"bot_id":"{}","side":"sell","quantity":"{}"}}"#, bot_id, amount);
                match grpc_text("POST", "/api/bots/manual-order", Some(body)).await {
                    Ok(_) => sell_status.set(Some(format!("Sell order placed: {} units.", amount))),
                    Err(err) => sell_status.set(Some(format!("Sell error: {}", err))),
                }
            });
        }
    };

    let bot_tab_key = active_bot_tab.read().clone();

    rsx! {
        div { class: "dashboard-page",
            div { class: "dex-shell", style: "padding-top: 5rem;",
                style { {r#"
                    .dex-shell {
                        max-width: 1600px;
                        margin: 0 auto;
                        padding: 0 1rem 4rem;
                    }

                    .dex-topbar {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 1rem;
                        padding: 0.9rem 1.4rem;
                        margin-bottom: 1rem;
                        background: linear-gradient(135deg, rgba(8, 14, 26, 0.98), rgba(10, 20, 36, 0.96));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 18px;
                        backdrop-filter: blur(16px);
                        box-shadow: 0 4px 24px rgba(0,0,0,0.3), inset 0 1px 0 rgba(255,255,255,0.04);
                    }

                    .dex-topbar-left {
                        display: flex;
                        align-items: center;
                        gap: 1rem;
                    }

                    .dex-logo-badge {
                        display: flex;
                        align-items: center;
                        gap: 0.5rem;
                        color: #00c896;
                        font-weight: 800;
                        font-size: 1.05rem;
                        letter-spacing: -0.02em;
                    }

                    .dex-user-info {
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-username {
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                    }

                    .dex-tier {
                        color: #00c896;
                        font-size: 0.72rem;
                        font-weight: 600;
                        letter-spacing: 0.04em;
                        text-transform: uppercase;
                    }

                    .dex-stats-bar {
                        display: grid;
                        grid-template-columns: repeat(4, minmax(0, 1fr));
                        gap: 0.7rem;
                        margin-bottom: 1rem;
                    }

                    .dex-stat {
                        padding: 0.9rem 1rem 0.9rem 1.1rem;
                        background: linear-gradient(135deg, rgba(10, 18, 32, 0.95), rgba(6, 12, 22, 0.98));
                        border: 1px solid rgba(255,255,255,0.06);
                        border-left: 3px solid rgba(0, 200, 150, 0.45);
                        border-radius: 14px;
                        position: relative;
                        overflow: hidden;
                        transition: border-color 200ms ease, box-shadow 200ms ease, transform 150ms ease;
                    }

                    .dex-stat:hover {
                        border-color: rgba(0, 200, 150, 0.35);
                        border-left-color: rgba(0, 200, 150, 0.8);
                        box-shadow: 0 4px 20px rgba(0, 200, 150, 0.08), 0 0 0 1px rgba(0,200,150,0.08);
                        transform: translateY(-1px);
                    }

                    .dex-stat::after {
                        content: '';
                        position: absolute;
                        inset: 0;
                        background: linear-gradient(135deg, rgba(0,200,150,0.04) 0%, transparent 60%);
                        pointer-events: none;
                    }

                    .dex-stat-val {
                        display: block;
                        color: #f8fafc;
                        font-size: 1.55rem;
                        font-weight: 800;
                        letter-spacing: -0.035em;
                        line-height: 1;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-stat-lbl {
                        display: block;
                        color: rgba(148, 163, 184, 0.6);
                        font-size: 0.7rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-top: 0.38rem;
                    }

                    .dex-stat-change {
                        display: inline-flex;
                        align-items: center;
                        gap: 0.2rem;
                        font-size: 0.7rem;
                        font-weight: 700;
                        margin-top: 0.25rem;
                        padding: 0.1rem 0.4rem;
                        border-radius: 999px;
                    }

                    .dex-stat-change.up {
                        color: #00c896;
                        background: rgba(0, 200, 150, 0.1);
                    }

                    .dex-stat-change.down {
                        color: #ff7070;
                        background: rgba(255, 112, 112, 0.1);
                    }

                    .dex-layout {
                        display: grid;
                        grid-template-columns: 276px 1fr;
                        gap: 0.85rem;
                        align-items: start;
                        margin-bottom: 1rem;
                    }

                    .dex-bot-sidebar {
                        display: flex;
                        flex-direction: column;
                        gap: 0.6rem;
                        position: sticky;
                        top: 5.5rem;
                        max-height: calc(100vh - 8rem);
                        overflow-y: auto;
                        scrollbar-width: thin;
                        scrollbar-color: rgba(0,200,150,0.3) transparent;
                    }

                    .dex-create-btn {
                        display: flex;
                        align-items: center;
                        justify-content: center;
                        gap: 0.5rem;
                        width: 100%;
                        padding: 0.7rem 1rem;
                        background: linear-gradient(135deg, #00c896, #00a87a);
                        border: none;
                        border-radius: 12px;
                        color: #051510;
                        font-weight: 700;
                        font-size: 0.88rem;
                        cursor: pointer;
                        transition: opacity 150ms ease, transform 100ms ease;
                    }

                    .dex-create-btn:hover {
                        opacity: 0.9;
                        transform: translateY(-1px);
                    }

                    .dex-bot-card {
                        padding: 0.85rem 0.95rem 0.85rem 1rem;
                        background: rgba(10, 18, 32, 0.85);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-left: 3px solid rgba(148, 163, 184, 0.2);
                        border-radius: 14px;
                        cursor: pointer;
                        transition: border-color 170ms ease, background 170ms ease, box-shadow 170ms ease, transform 120ms ease;
                        position: relative;
                    }

                    .dex-bot-card:hover {
                        border-color: rgba(0, 200, 150, 0.25);
                        border-left-color: rgba(0, 200, 150, 0.5);
                        background: rgba(0, 200, 150, 0.04);
                        transform: translateX(2px);
                    }

                    .dex-bot-card.is-selected {
                        border-color: rgba(0, 200, 150, 0.4);
                        border-left-color: #00c896;
                        background: rgba(0, 200, 150, 0.07);
                        box-shadow: 0 2px 16px rgba(0, 200, 150, 0.1), inset 0 0 0 1px rgba(0,200,150,0.12);
                    }

                    .dex-bot-card.is-active-bot {
                        border-left-color: rgba(0, 200, 150, 0.7);
                    }

                    .dex-bot-card-top {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 0.5rem;
                        margin-bottom: 0.55rem;
                    }

                    .dex-bot-name {
                        color: #f8fafc;
                        font-weight: 700;
                        font-size: 0.88rem;
                        white-space: nowrap;
                        overflow: hidden;
                        text-overflow: ellipsis;
                    }

                    .dex-bot-symbol {
                        color: rgba(148, 163, 184, 0.7);
                        font-size: 0.76rem;
                        margin-top: 0.12rem;
                    }

                    .dex-status-dot {
                        display: inline-block;
                        width: 7px;
                        height: 7px;
                        border-radius: 50%;
                        margin-right: 0.3rem;
                    }

                    .dex-status-dot.active {
                        background: #00c896;
                        box-shadow: 0 0 6px #00c896;
                        animation: pulse-dot 2s ease-in-out infinite;
                    }

                    .dex-status-dot.inactive {
                        background: rgba(148, 163, 184, 0.4);
                    }

                    @keyframes pulse-dot {
                        0%, 100% { opacity: 1; }
                        50% { opacity: 0.4; }
                    }

                    .dex-bot-params {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.3rem;
                        margin-bottom: 0.55rem;
                    }

                    .dex-param {
                        padding: 0.32rem 0.5rem;
                        background: rgba(255,255,255,0.03);
                        border-radius: 7px;
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-param-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.05em;
                    }

                    .dex-param-val {
                        color: #f8fafc;
                        font-size: 0.78rem;
                        font-weight: 600;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-bot-toggle {
                        width: 100%;
                        padding: 0.36rem 0.6rem;
                        border-radius: 8px;
                        border: none;
                        font-size: 0.76rem;
                        font-weight: 700;
                        cursor: pointer;
                        transition: opacity 120ms ease;
                    }

                    .dex-bot-toggle.start {
                        background: rgba(0, 200, 150, 0.15);
                        color: #00c896;
                        border: 1px solid rgba(0, 200, 150, 0.3);
                    }

                    .dex-bot-toggle.stop {
                        background: rgba(255, 80, 80, 0.12);
                        color: #ff7070;
                        border: 1px solid rgba(255, 80, 80, 0.25);
                    }

                    .dex-main-panel {
                        display: flex;
                        flex-direction: column;
                        gap: 0.85rem;
                        min-width: 0;
                    }

                    .dex-bot-header {
                        display: flex;
                        align-items: center;
                        justify-content: space-between;
                        gap: 1rem;
                        flex-wrap: wrap;
                        padding: 1rem 1.2rem;
                        background: linear-gradient(135deg, rgba(8, 14, 26, 0.97), rgba(10, 20, 36, 0.95));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 16px;
                    }

                    .dex-pair-icon {
                        width: 42px;
                        height: 42px;
                        border-radius: 12px;
                        background: linear-gradient(135deg, #00c896, #006b50);
                        display: grid;
                        place-items: center;
                        color: #051510;
                        font-weight: 800;
                        font-size: 0.82rem;
                        flex-shrink: 0;
                    }

                    .dex-pair-name {
                        color: #f8fafc;
                        font-weight: 800;
                        font-size: 1.15rem;
                        letter-spacing: -0.01em;
                    }

                    .dex-pair-sub {
                        color: rgba(148, 163, 184, 0.7);
                        font-size: 0.76rem;
                        margin-top: 0.12rem;
                    }

                    .dex-price-block {
                        text-align: right;
                    }

                    .dex-live-price {
                        color: #f8fafc;
                        font-size: 1.65rem;
                        font-weight: 800;
                        font-family: "IBM Plex Mono", monospace;
                        letter-spacing: -0.03em;
                        line-height: 1;
                        text-shadow: 0 0 20px rgba(0, 200, 150, 0.2);
                    }

                    .dex-live-price.positive { color: #00c896; }
                    .dex-live-price.negative { color: #ff7070; }

                    .dex-header-chips {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.6rem;
                    }

                    .dex-chip {
                        padding: 0.32rem 0.7rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 8px;
                        display: flex;
                        flex-direction: column;
                        align-items: center;
                        min-width: 72px;
                    }

                    .dex-chip-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.66rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.05em;
                    }

                    .dex-chip-val {
                        color: #f8fafc;
                        font-size: 0.84rem;
                        font-weight: 700;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-tab-nav {
                        display: flex;
                        gap: 0.25rem;
                        padding: 0.35rem;
                        background: rgba(4, 8, 18, 0.92);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 14px;
                    }

                    .dex-tab-btn {
                        padding: 0.52rem 1.15rem;
                        border-radius: 10px;
                        border: 1px solid transparent;
                        background: transparent;
                        color: rgba(148, 163, 184, 0.65);
                        font-size: 0.84rem;
                        font-weight: 600;
                        cursor: pointer;
                        transition: background 150ms ease, color 150ms ease, border-color 150ms ease;
                        white-space: nowrap;
                        letter-spacing: 0.01em;
                    }

                    .dex-tab-btn:hover {
                        background: rgba(255,255,255,0.05);
                        color: #e2e8f0;
                        border-color: rgba(255,255,255,0.06);
                    }

                    .dex-tab-btn.active {
                        background: linear-gradient(135deg, rgba(0, 200, 150, 0.16), rgba(0, 200, 150, 0.08));
                        color: #00c896;
                        border-color: rgba(0, 200, 150, 0.3);
                        box-shadow: 0 1px 8px rgba(0, 200, 150, 0.12);
                    }

                    .dex-chart-wrap {
                        background: linear-gradient(180deg, rgba(8, 14, 26, 0.98), rgba(5, 10, 20, 1));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 16px;
                        overflow: hidden;
                    }

                    .dex-indicator-strip {
                        display: grid;
                        grid-template-columns: repeat(6, minmax(0, 1fr));
                        gap: 0.55rem;
                        padding: 0.85rem 1rem;
                        background: rgba(5, 9, 18, 0.95);
                        border-top: 1px solid rgba(255,255,255,0.05);
                    }

                    .dex-ind-chip {
                        padding: 0.52rem 0.75rem;
                        background: rgba(255,255,255,0.025);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 10px;
                        transition: border-color 150ms ease, background 150ms ease;
                    }

                    .dex-ind-chip:hover {
                        background: rgba(255,255,255,0.04);
                        border-color: rgba(255,255,255,0.1);
                    }

                    .dex-ind-chip.bullish {
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(0, 200, 150, 0.04);
                    }

                    .dex-ind-chip.bearish {
                        border-color: rgba(255, 112, 112, 0.2);
                        background: rgba(255, 112, 112, 0.04);
                    }

                    .dex-ind-lbl {
                        color: rgba(148, 163, 184, 0.5);
                        font-size: 0.65rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.07em;
                    }

                    .dex-ind-val {
                        color: #f8fafc;
                        font-size: 0.88rem;
                        font-weight: 700;
                        font-family: "IBM Plex Mono", monospace;
                        margin-top: 0.15rem;
                    }

                    .dex-ind-val.bullish { color: #00c896; }
                    .dex-ind-val.bearish { color: #ff7070; }
                    .dex-ind-val.neutral { color: #60a5fa; }

                    .dex-indicators-grid {
                        display: grid;
                        grid-template-columns: repeat(3, minmax(0, 1fr));
                        gap: 0.75rem;
                        padding: 1rem;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    .dex-big-ind {
                        padding: 1rem 1.1rem;
                        background: rgba(255,255,255,0.025);
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 12px;
                        transition: border-color 150ms ease, box-shadow 150ms ease;
                    }

                    .dex-big-ind:hover {
                        border-color: rgba(255,255,255,0.12);
                        box-shadow: 0 2px 12px rgba(0,0,0,0.2);
                    }

                    .dex-big-ind.bullish {
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(0, 200, 150, 0.04);
                    }

                    .dex-big-ind.bearish {
                        border-color: rgba(255, 112, 112, 0.2);
                        background: rgba(255, 112, 112, 0.04);
                    }

                    .dex-big-ind-lbl {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-bottom: 0.4rem;
                    }

                    .dex-big-ind-val {
                        color: #f8fafc;
                        font-size: 1.55rem;
                        font-weight: 800;
                        font-family: "IBM Plex Mono", monospace;
                        letter-spacing: -0.03em;
                        line-height: 1;
                    }

                    .dex-big-ind-val.bullish { color: #00c896; }
                    .dex-big-ind-val.bearish { color: #ff7070; }

                    .dex-big-ind-sub {
                        color: rgba(148, 163, 184, 0.45);
                        font-size: 0.75rem;
                        margin-top: 0.3rem;
                    }

                    .dex-history-table {
                        width: 100%;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                        overflow: hidden;
                    }

                    .dex-history-head {
                        display: grid;
                        grid-template-columns: 1.5fr 0.8fr 1fr 1fr 1fr;
                        gap: 0.5rem;
                        padding: 0.7rem 1rem;
                        background: rgba(255,255,255,0.03);
                        border-bottom: 1px solid rgba(255,255,255,0.06);
                    }

                    .dex-history-head span {
                        color: rgba(148, 163, 184, 0.5);
                        font-size: 0.7rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.06em;
                    }

                    .dex-history-row {
                        display: grid;
                        grid-template-columns: 1.5fr 0.8fr 1fr 1fr 1fr;
                        gap: 0.5rem;
                        padding: 0.65rem 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.04);
                        transition: background 120ms ease;
                    }

                    .dex-history-row:nth-child(even) {
                        background: rgba(255,255,255,0.012);
                    }

                    .dex-history-row:hover {
                        background: rgba(255,255,255,0.04);
                    }

                    .dex-history-row span {
                        color: #cbd5e1;
                        font-size: 0.82rem;
                        font-family: "IBM Plex Mono", monospace;
                        display: flex;
                        align-items: center;
                    }

                    .dex-history-row span.profit-pos { color: #00c896; }
                    .dex-history-row span.profit-neg { color: #ff7070; }
                    .dex-history-row span.side-buy { color: #00c896; font-weight: 700; }
                    .dex-history-row span.side-sell { color: #ff7070; font-weight: 700; }

                    .dex-trade-panel {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.85rem;
                    }

                    .dex-trade-card {
                        padding: 1.2rem;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    .dex-trade-card.buy {
                        border-color: rgba(0, 200, 150, 0.18);
                    }

                    .dex-trade-card.sell {
                        border-color: rgba(255, 90, 90, 0.18);
                    }

                    .dex-trade-title {
                        font-weight: 700;
                        font-size: 1rem;
                        margin-bottom: 1rem;
                    }

                    .dex-trade-title.buy { color: #00c896; }
                    .dex-trade-title.sell { color: #ff7070; }

                    .dex-trade-input {
                        width: 100%;
                        padding: 0.75rem 1rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.1);
                        border-radius: 10px;
                        color: #f8fafc;
                        font-size: 0.95rem;
                        font-family: "IBM Plex Mono", monospace;
                        margin-bottom: 0.75rem;
                        box-sizing: border-box;
                    }

                    .dex-trade-input:focus {
                        outline: none;
                        border-color: rgba(0, 200, 150, 0.4);
                    }

                    .dex-trade-btn {
                        width: 100%;
                        padding: 0.75rem 1rem;
                        border: none;
                        border-radius: 10px;
                        font-size: 0.9rem;
                        font-weight: 700;
                        cursor: pointer;
                        transition: opacity 120ms ease, transform 80ms ease;
                    }

                    .dex-trade-btn:active {
                        transform: scale(0.98);
                    }

                    .dex-trade-btn.buy {
                        background: linear-gradient(135deg, #00c896, #00a07a);
                        color: #051510;
                    }

                    .dex-trade-btn.sell {
                        background: linear-gradient(135deg, #ff6060, #cc3333);
                        color: #fff;
                    }

                    .dex-trade-status {
                        font-size: 0.78rem;
                        margin-top: 0.5rem;
                        color: rgba(148, 163, 184, 0.8);
                    }

                    .dex-workspace {
                        background: linear-gradient(180deg, rgba(8, 14, 26, 0.97), rgba(5, 10, 20, 0.99));
                        border: 1px solid rgba(255,255,255,0.07);
                        border-radius: 18px;
                        padding: 1.2rem;
                        box-shadow: 0 8px 32px rgba(0,0,0,0.2);
                    }

                    .dex-workspace-tabs {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.45rem;
                        margin-bottom: 1.1rem;
                        padding-bottom: 1rem;
                        border-bottom: 1px solid rgba(255,255,255,0.05);
                    }

                    .dex-workspace-tab {
                        padding: 0.52rem 1.05rem;
                        border-radius: 10px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background: rgba(255,255,255,0.03);
                        color: rgba(148, 163, 184, 0.65);
                        font-weight: 600;
                        font-size: 0.84rem;
                        cursor: pointer;
                        transition: border-color 140ms ease, background 140ms ease, color 140ms ease, box-shadow 140ms ease;
                        letter-spacing: 0.01em;
                    }

                    .dex-workspace-tab:hover {
                        border-color: rgba(0, 200, 150, 0.2);
                        background: rgba(255,255,255,0.05);
                        color: #e2e8f0;
                    }

                    .dex-workspace-tab.active {
                        border-color: rgba(0, 200, 150, 0.38);
                        background: linear-gradient(135deg, rgba(0, 200, 150, 0.12), rgba(0, 200, 150, 0.06));
                        color: #00c896;
                        box-shadow: 0 1px 10px rgba(0, 200, 150, 0.1);
                    }

                    .dex-subtab-bar {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.4rem;
                        margin-bottom: 0.9rem;
                    }

                    .dex-subtab {
                        padding: 0.42rem 0.8rem;
                        border-radius: 8px;
                        border: 1px solid rgba(255,255,255,0.07);
                        background: rgba(255,255,255,0.02);
                        color: rgba(148, 163, 184, 0.65);
                        font-size: 0.8rem;
                        font-weight: 600;
                        cursor: pointer;
                    }

                    .dex-subtab.active {
                        border-color: rgba(0, 200, 150, 0.35);
                        background: rgba(0, 200, 150, 0.08);
                        color: #00c896;
                    }

                    .dex-empty-state {
                        display: flex;
                        flex-direction: column;
                        align-items: center;
                        justify-content: center;
                        gap: 0.75rem;
                        min-height: 340px;
                        color: rgba(148, 163, 184, 0.4);
                        font-size: 0.9rem;
                        text-align: center;
                    }

                    .dex-empty-icon {
                        font-size: 2.5rem;
                        opacity: 0.35;
                    }

                    .dex-form-grid {
                        display: grid;
                        grid-template-columns: 1fr 1fr;
                        gap: 0.65rem;
                    }

                    .dex-form-label {
                        display: block;
                        color: rgba(148, 163, 184, 0.6);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.07em;
                        margin-bottom: 0.3rem;
                    }

                    .dex-form-group {
                        display: flex;
                        flex-direction: column;
                    }

                    .dex-form-control {
                        padding: 0.65rem 0.9rem;
                        background: rgba(255,255,255,0.04);
                        border: 1px solid rgba(255,255,255,0.09);
                        border-radius: 10px;
                        color: #f8fafc;
                        font-size: 0.88rem;
                        width: 100%;
                        box-sizing: border-box;
                        transition: border-color 150ms ease, box-shadow 150ms ease;
                        font-family: "IBM Plex Mono", monospace;
                    }

                    .dex-form-control:focus {
                        outline: none;
                        border-color: rgba(0, 200, 150, 0.45);
                        box-shadow: 0 0 0 3px rgba(0, 200, 150, 0.08);
                        background: rgba(0, 200, 150, 0.03);
                    }

                    .dex-form-control::placeholder {
                        color: rgba(148, 163, 184, 0.3);
                    }

                    select.dex-form-control option {
                        background: #0f1722;
                        color: #f8fafc;
                    }

                    .dex-section-title {
                        color: rgba(148, 163, 184, 0.55);
                        font-size: 0.72rem;
                        font-weight: 700;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                        margin-bottom: 0.65rem;
                        display: flex;
                        align-items: center;
                        gap: 0.5rem;
                    }

                    .dex-section-title::after {
                        content: '';
                        flex: 1;
                        height: 1px;
                        background: rgba(255,255,255,0.05);
                    }

                    .dex-section-divider {
                        height: 1px;
                        background: rgba(255,255,255,0.05);
                        margin: 0.85rem 0;
                    }

                    .dex-upsell-overlay {
                        position: fixed;
                        inset: 0;
                        background: rgba(0,0,0,0.7);
                        display: grid;
                        place-items: center;
                        z-index: 1000;
                        backdrop-filter: blur(6px);
                    }

                    .dex-upsell-modal {
                        width: min(860px, calc(100vw - 2rem));
                        max-height: calc(100vh - 4rem);
                        overflow-y: auto;
                        padding: 1.6rem;
                        background: linear-gradient(180deg, rgba(10, 18, 34, 0.99), rgba(6, 12, 24, 1));
                        border: 1px solid rgba(0,200,150,0.2);
                        border-radius: 22px;
                        box-shadow: 0 32px 80px rgba(0,0,0,0.5), 0 0 0 1px rgba(0,200,150,0.08);
                    }

                    .dex-upsell-title {
                        color: #f8fafc;
                        font-size: 1.35rem;
                        font-weight: 800;
                        margin: 0 0 0.5rem;
                    }

                    .dex-close-btn {
                        float: right;
                        background: rgba(255,255,255,0.08);
                        border: none;
                        border-radius: 8px;
                        color: #f8fafc;
                        padding: 0.3rem 0.65rem;
                        cursor: pointer;
                        font-size: 0.85rem;
                    }

                    .dex-badge-success {
                        display: inline-flex;
                        align-items: center;
                        padding: 0.2rem 0.55rem;
                        border-radius: 999px;
                        background: rgba(0, 200, 150, 0.12);
                        color: #00c896;
                        font-size: 0.7rem;
                        font-weight: 700;
                        letter-spacing: 0.04em;
                    }

                    .dex-badge-mode {
                        display: inline-flex;
                        align-items: center;
                        padding: 0.2rem 0.55rem;
                        border-radius: 999px;
                        background: rgba(96, 165, 250, 0.12);
                        color: #60a5fa;
                        font-size: 0.7rem;
                        font-weight: 700;
                    }

                    .dex-alert {
                        padding: 0.7rem 0.95rem 0.7rem 1.1rem;
                        border-radius: 10px;
                        background: rgba(0, 200, 150, 0.07);
                        border: 1px solid rgba(0, 200, 150, 0.2);
                        border-left: 3px solid #00c896;
                        color: #86f1c7;
                        font-size: 0.84rem;
                        margin-bottom: 0.85rem;
                        animation: slide-in-down 0.25s ease;
                    }

                    .dex-alert.error {
                        background: rgba(255, 80, 80, 0.07);
                        border-color: rgba(255, 80, 80, 0.2);
                        border-left-color: #ff7070;
                        color: #ffa0a0;
                    }

                    @keyframes slide-in-down {
                        from { opacity: 0; transform: translateY(-6px); }
                        to { opacity: 1; transform: translateY(0); }
                    }

                    .dex-indicator-panel {
                        padding: 1rem;
                        background: rgba(6, 10, 20, 0.9);
                        border: 1px solid rgba(255,255,255,0.06);
                        border-radius: 16px;
                    }

                    @media (max-width: 1100px) {
                        .dex-layout {
                            grid-template-columns: 240px 1fr;
                        }
                        .dex-indicator-strip {
                            grid-template-columns: repeat(3, minmax(0, 1fr));
                        }
                    }

                    @media (max-width: 860px) {
                        .dex-layout {
                            grid-template-columns: 1fr;
                        }
                        .dex-bot-sidebar {
                            position: static;
                            max-height: none;
                            display: grid;
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-create-btn {
                            grid-column: 1 / -1;
                        }
                        .dex-stats-bar {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-indicators-grid {
                            grid-template-columns: repeat(2, minmax(0, 1fr));
                        }
                        .dex-trade-panel {
                            grid-template-columns: 1fr;
                        }
                        .dex-form-grid {
                            grid-template-columns: 1fr;
                        }
                    }
                "# } }

                div { class: "dex-topbar",
                    div { class: "dex-topbar-left",
                        div { class: "dex-logo-badge",
                            span { "⚡" }
                            span { "EpochalQuant" }
                        }
                        if !username.read().is_empty() {
                            div { class: "dex-user-info",
                                span { class: "dex-username", "{username.read()}" }
                                span { class: "dex-tier",
                                    "{tier_name(*user_tier.read())}",
                                    if *is_admin_user.read() { " · Admin" }
                                }
                            }
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap;",
                        if !username.read().is_empty() {
                            span { class: "dex-badge-success", "● Live" }
                            a { class: "dex-workspace-tab", href: format!("/{}/analytics", language.as_path()), "Analytics" }
                            a { class: "dex-workspace-tab", href: format!("/{}/affiliate", language.as_path()), "Affiliate" }
                            button { class: "dex-workspace-tab", onclick: logout, { t(language, "nav.logout") } }
                        }
                    }
                }

                if let Some(msg) = create_notice.read().clone() {
                    div { class: "dex-alert", "{msg}" }
                }

                div { class: "dex-stats-bar",
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{stats.read().total_bots}" }
                        span { class: "dex-stat-lbl", "Total Bots" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", "{stats.read().active_bots}" }
                        span { class: "dex-stat-lbl", "Active" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("${:.2}", stats.read().total_profit) } }
                        span { class: "dex-stat-lbl", "Total P&L" }
                    }
                    div { class: "dex-stat",
                        span { class: "dex-stat-val", { format!("{:.1}%", stats.read().win_rate) } }
                        span { class: "dex-stat-lbl", "Win Rate" }
                    }
                }

                div { class: "dex-layout",
                    div { class: "dex-bot-sidebar",
                        button { class: "dex-create-btn", onclick: open_create, "＋ Create Bot" }
                        if *loading.read() {
                            div { style: "color: rgba(148,163,184,0.6); font-size: 0.83rem; text-align: center; padding: 0.5rem;", "Loading..." }
                        } else if bots.read().is_empty() {
                            div { style: "color: rgba(148,163,184,0.5); font-size: 0.82rem; text-align: center; padding: 1rem 0;",
                                "No bots yet. Create one above."
                            }
                        } else {
                            for bot in bots.read().iter().cloned() {
                                {
                                    let is_sel = selected_bot_id.read().as_deref() == Some(bot.id.as_str());
                                    let bot_id_click = bot.id.clone();
                                    let rsi_str = indicators.read().rsi
                                        .filter(|_| is_sel)
                                        .map(|v| format!("{:.1}", v))
                                        .unwrap_or_else(|| "--".to_string());
                                    let macd_str = indicators.read().macd
                                        .filter(|_| is_sel)
                                        .map(|v| format!("{:.4}", v))
                                        .unwrap_or_else(|| "--".to_string());
                                    let ema_str = indicators.read().ema
                                        .filter(|_| is_sel)
                                        .map(|v| format!("{:.2}", v))
                                        .unwrap_or_else(|| "--".to_string());
                                    let signal_str = indicators.read().recommendation
                                        .clone()
                                        .filter(|_| is_sel)
                                        .unwrap_or_else(|| "--".to_string());
                                    let pnl_str = format!("${:.2}", bot.profit.unwrap_or(0.0));
                                    let win_str = bot_win_rate(&bot);
                                    let broker_str = bot.broker.clone().unwrap_or_else(|| "—".to_string());
                                    rsx! {
                                        div {
                                            class: if is_sel { "dex-bot-card is-selected" } else if bot.is_active { "dex-bot-card is-active-bot" } else { "dex-bot-card" },
                                            onclick: {
                                                let mut sel = selected_bot_id.clone();
                                                let mut tab = active_bot_tab.clone();
                                                move |_| {
                                                    sel.set(Some(bot_id_click.clone()));
                                                    tab.set("chart".to_string());
                                                }
                                            },
                                            div { class: "dex-bot-card-top",
                                                div {
                                                    div { class: "dex-bot-name", "{bot.name}" }
                                                    div { class: "dex-bot-symbol",
                                                        span {
                                                            class: if bot.is_active { "dex-status-dot active" } else { "dex-status-dot inactive" },
                                                        }
                                                        "{bot.symbol} · {broker_str}"
                                                    }
                                                }
                                                div { style: "display: flex; flex-direction: column; align-items: flex-end; gap: 0.25rem;",
                                                    if bot.simulation_mode {
                                                        span { class: "dex-badge-mode", "SIM" }
                                                    } else {
                                                        span { class: "dex-badge-success", "LIVE" }
                                                    }
                                                    span { style: "color: rgba(148,163,184,0.5); font-size: 0.68rem;", "P&L: {pnl_str}" }
                                                }
                                            }
                                            div { class: "dex-bot-params",
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "RSI" }
                                                    span { class: "dex-param-val", "{rsi_str}" }
                                                }
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "MACD" }
                                                    span { class: "dex-param-val", "{macd_str}" }
                                                }
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "EMA" }
                                                    span { class: "dex-param-val", "{ema_str}" }
                                                }
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "Signal" }
                                                    span { class: "dex-param-val", "{signal_str}" }
                                                }
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "Win%" }
                                                    span { class: "dex-param-val", "{win_str}" }
                                                }
                                                div { class: "dex-param",
                                                    span { class: "dex-param-lbl", "Trades" }
                                                    span { class: "dex-param-val", "{bot.total_trades.unwrap_or(0)}" }
                                                }
                                            }
                                            button {
                                                class: if bot.is_active { "dex-bot-toggle stop" } else { "dex-bot-toggle start" },
                                                onclick: {
                                                    let bot_id_toggle = bot.id.clone();
                                                    let is_active = bot.is_active;
                                                    move |evt| {
                                                        evt.stop_propagation();
                                                        on_toggle_bot((bot_id_toggle.clone(), !is_active));
                                                    }
                                                },
                                                { if bot.is_active { "⏹ Stop Bot" } else { "▶ Start Bot" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "dex-main-panel",
                        if let Some(bot) = selected_bot.as_ref() {
                            {
                                let pair_abbr = bot.symbol.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>();
                                let live_price = market_data.read().price.map(|v| format!("${:.2}", v)).unwrap_or_else(|| "--".to_string());
                                let change_24h = market_data.read().change_24h.map(|v| format!("{:+.2}%", v)).unwrap_or_else(|| "--".to_string());
                                let change_color = market_data.read().change_24h.map(|v| if v >= 0.0 { "#00c896" } else { "#ff7070" }).unwrap_or("#94a3b8");
                                let vol_str = market_data.read().volume.map(compact_dashboard_volume).unwrap_or_else(|| "--".to_string());
                                let pnl_val = format!("${:.2}", bot.profit.unwrap_or(0.0));
                                let roi_val = bot_estimated_roi(bot);
                                let trades_val = bot.total_trades.unwrap_or(0).to_string();
                                let mode_label = if bot.simulation_mode { "Simulation" } else { "Live" };
                                let broker_label = bot.broker.clone().unwrap_or_else(|| "—".to_string());
                                rsx! {
                                    div { class: "dex-bot-header",
                                        div { style: "display: flex; align-items: center; gap: 0.9rem;",
                                            div { class: "dex-pair-icon", "{pair_abbr}" }
                                            div {
                                                div { class: "dex-pair-name", "{bot.symbol}" }
                                                div { class: "dex-pair-sub", "{bot.name} · {broker_label} · {mode_label}" }
                                            }
                                        }
                                        div { class: "dex-price-block",
                                            div { class: "dex-live-price", "{live_price}" }
                                            div { style: format!("color: {}; font-size: 0.88rem; font-weight: 700; font-family: 'IBM Plex Mono', monospace; margin-top: 0.2rem;", change_color),
                                                "{change_24h} (24h)"
                                            }
                                        }
                                        div { class: "dex-header-chips",
                                            div { class: "dex-chip",
                                                span { class: "dex-chip-lbl", "P&L" }
                                                span { class: "dex-chip-val", "{pnl_val}" }
                                            }
                                            div { class: "dex-chip",
                                                span { class: "dex-chip-lbl", "ROI" }
                                                span { class: "dex-chip-val", "{roi_val}" }
                                            }
                                            div { class: "dex-chip",
                                                span { class: "dex-chip-lbl", "Trades" }
                                                span { class: "dex-chip-val", "{trades_val}" }
                                            }
                                            div { class: "dex-chip",
                                                span { class: "dex-chip-lbl", "Volume" }
                                                span { class: "dex-chip-val", "{vol_str}" }
                                            }
                                            div { class: "dex-chip",
                                                span { class: "dex-chip-lbl", "Win %" }
                                                span { class: "dex-chip-val", { bot_win_rate(bot) } }
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            div { class: "dex-bot-header",
                                div { class: "dex-empty-state", style: "min-height: 80px;",
                                    div { class: "dex-empty-icon", "📊" }
                                    span { "Select a trading bot from the left panel to begin" }
                                }
                            }
                        }

                        div { class: "dex-tab-nav",
                            button {
                                class: if bot_tab_key == "chart" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("chart".to_string()),
                                "📈 Chart"
                            }
                            button {
                                class: if bot_tab_key == "indicators" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("indicators".to_string()),
                                "🔬 Indicators"
                            }
                            button {
                                class: if bot_tab_key == "history" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("history".to_string()),
                                "📋 History"
                            }
                            button {
                                class: if bot_tab_key == "trade" { "dex-tab-btn active" } else { "dex-tab-btn" },
                                onclick: move |_| active_bot_tab.set("trade".to_string()),
                                "⚡ Trade"
                            }
                        }

                        if bot_tab_key == "chart" {
                            div { class: "dex-chart-wrap",
                                LiveCandleGraph {
                                    source: chart_source,
                                    height: 520,
                                }
                                div { class: "dex-indicator-strip",
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "RSI (14)" }
                                        div { class: "dex-ind-val", { indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                                    }
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "MACD" }
                                        div { class: "dex-ind-val", { indicators.read().macd.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) } }
                                    }
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "EMA" }
                                        div { class: "dex-ind-val", { indicators.read().ema.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                                    }
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "VWAP" }
                                        div { class: "dex-ind-val", { indicators.read().vwap.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                                    }
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "Buy Str." }
                                        div { class: "dex-ind-val", { indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) } }
                                    }
                                    div { class: "dex-ind-chip",
                                        div { class: "dex-ind-lbl", "Signal" }
                                        div { class: "dex-ind-val",
                                            style: {
                                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                                if rec.to_lowercase().contains("buy") { "color: #00c896;" }
                                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                                else { "" }
                                            },
                                            { indicators.read().recommendation.clone().unwrap_or_else(|| "--".to_string()) }
                                        }
                                    }
                                }
                            }
                        } else if bot_tab_key == "indicators" {
                            div { class: "dex-indicator-panel",
                                div { class: "dex-section-title", "Technical Indicators — Selected Bot" }
                                div { class: "dex-indicators-grid",
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "RSI (14)" }
                                        div {
                                            class: "dex-big-ind-val",
                                            style: {
                                                let rsi = indicators.read().rsi.unwrap_or(50.0);
                                                if rsi > 70.0 { "color: #ff7070;" }
                                                else if rsi < 30.0 { "color: #00c896;" }
                                                else { "" }
                                            },
                                            { indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub",
                                            {
                                                let rsi = indicators.read().rsi.unwrap_or(50.0);
                                                if rsi > 70.0 { "Overbought — consider selling" }
                                                else if rsi < 30.0 { "Oversold — consider buying" }
                                                else { "Neutral zone (30–70)" }
                                            }
                                        }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "MACD" }
                                        div { class: "dex-big-ind-val",
                                            { indicators.read().macd.map(|v| format!("{:.5}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub",
                                            {
                                                let macd = indicators.read().macd.unwrap_or(0.0);
                                                if macd > 0.0 { "Bullish momentum" } else if macd < 0.0 { "Bearish momentum" } else { "Neutral" }
                                            }
                                        }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "EMA (Short)" }
                                        div { class: "dex-big-ind-val",
                                            { indicators.read().ema.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Exponential Moving Average" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "VWAP" }
                                        div { class: "dex-big-ind-val",
                                            { indicators.read().vwap.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Volume Weighted Avg Price" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Buy Strength" }
                                        div { class: "dex-big-ind-val", style: "color: #00c896;",
                                            { indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Aggregated buy signals" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Sell Strength" }
                                        div { class: "dex-big-ind-val", style: "color: #ff7070;",
                                            { indicators.read().sell_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Aggregated sell signals" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Signal" }
                                        div {
                                            class: "dex-big-ind-val",
                                            style: {
                                                let rec = indicators.read().recommendation.clone().unwrap_or_default();
                                                if rec.to_lowercase().contains("buy") { "color: #00c896;" }
                                                else if rec.to_lowercase().contains("sell") { "color: #ff7070;" }
                                                else { "color: #94a3b8;" }
                                            },
                                            { indicators.read().recommendation.clone().unwrap_or_else(|| "Neutral".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Bot recommendation" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Live Price" }
                                        div { class: "dex-big-ind-val",
                                            { market_data.read().price.map(|v| format!("${:.4}", v)).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub",
                                            { market_data.read().change_24h.map(|v| format!("{:+.2}% 24h", v)).unwrap_or_else(|| "".to_string()) }
                                        }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Volume (24h)" }
                                        div { class: "dex-big-ind-val",
                                            { market_data.read().volume.map(compact_dashboard_volume).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Traded volume" }
                                    }
                                    div { class: "dex-big-ind",
                                        div { class: "dex-big-ind-lbl", "Open Trades" }
                                        div { class: "dex-big-ind-val",
                                            { selected_bot.as_ref().map(|b| bot_open_trades(b).to_string()).unwrap_or_else(|| "--".to_string()) }
                                        }
                                        div { class: "dex-big-ind-sub", "Current open positions" }
                                    }
                                }
                            }
                        } else if bot_tab_key == "history" {
                            div { class: "dex-history-table",
                                div { class: "dex-history-head",
                                    span { "Trade" }
                                    span { "Side" }
                                    span { "Qty" }
                                    span { "Price" }
                                    span { "Time" }
                                }
                                if recent_trades.read().is_empty() {
                                    div { class: "dex-empty-state",
                                        div { class: "dex-empty-icon", "📋" }
                                        span { "No trade history yet. Start the bot to begin trading." }
                                    }
                                } else {
                                    for (idx, item) in recent_trades.read().iter().enumerate() {
                                        {
                                            let parts: Vec<&str> = item.split_whitespace().collect();
                                            let side = parts.first().copied().unwrap_or("trade");
                                            let qty = parts.iter().find(|p| p.starts_with("qty=")).map(|p| &p[4..]).unwrap_or("--");
                                            let price = parts.iter().find(|p| p.starts_with("@")).map(|p| &p[1..]).unwrap_or("--");
                                            let side_color = if side.to_lowercase() == "buy" { "color: #00c896;" } else { "color: #ff7070;" };
                                            rsx! {
                                                div { class: "dex-history-row",
                                                    span { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem;", "#{idx}" }
                                                    span { style: side_color, "{side}" }
                                                    span { "{qty}" }
                                                    span { "{price}" }
                                                    span { style: "color: rgba(148,163,184,0.55);", "—" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        } else if bot_tab_key == "trade" {
                            div { class: "dex-trade-panel",
                                div { class: "dex-trade-card buy",
                                    div { class: "dex-trade-title buy", "▲ Buy" }
                                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                                        "Quantity to buy:"
                                    }
                                    input {
                                        class: "dex-trade-input",
                                        r#type: "number",
                                        placeholder: "0.001",
                                        value: "{buy_amount.read()}",
                                        oninput: move |evt| buy_amount.set(evt.value()),
                                    }
                                    div { style: "margin-bottom: 0.5rem;",
                                        if let Some(bot) = selected_bot.as_ref() {
                                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.76rem; margin-bottom: 0.4rem;",
                                                "Bot: {bot.name} · {bot.symbol}"
                                            }
                                        }
                                        if let Some(price) = market_data.read().price {
                                            div { style: "color: #00c896; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                                "Market price: ${price:.4}"
                                            }
                                        }
                                    }
                                    button { class: "dex-trade-btn buy", onclick: execute_buy, "▲ Place Buy Order" }
                                    if let Some(status) = buy_status.read().clone() {
                                        div { class: "dex-trade-status", "{status}" }
                                    }
                                }
                                div { class: "dex-trade-card sell",
                                    div { class: "dex-trade-title sell", "▼ Sell" }
                                    div { style: "margin-bottom: 0.5rem; color: rgba(148,163,184,0.6); font-size: 0.8rem;",
                                        "Quantity to sell:"
                                    }
                                    input {
                                        class: "dex-trade-input",
                                        r#type: "number",
                                        placeholder: "0.001",
                                        value: "{sell_amount.read()}",
                                        oninput: move |evt| sell_amount.set(evt.value()),
                                    }
                                    div { style: "margin-bottom: 0.5rem;",
                                        if let Some(bot) = selected_bot.as_ref() {
                                            div { style: "color: rgba(148,163,184,0.55); font-size: 0.76rem; margin-bottom: 0.4rem;",
                                                "Bot: {bot.name} · {bot.symbol}"
                                            }
                                        }
                                        if let Some(price) = market_data.read().price {
                                            div { style: "color: #ff7070; font-size: 0.8rem; font-family: 'IBM Plex Mono', monospace;",
                                                "Market price: ${price:.4}"
                                            }
                                        }
                                    }
                                    button { class: "dex-trade-btn sell", onclick: execute_sell, "▼ Place Sell Order" }
                                    if let Some(status) = sell_status.read().clone() {
                                        div { class: "dex-trade-status", "{status}" }
                                    }
                                }
                            }
                        }

                        if *show_allowance.read() {
                            div { class: "dex-indicator-panel",
                                div { class: "dex-section-title", "On-chain Allowance Required" }
                                p { style: "color: rgba(148,163,184,0.7); margin: 0 0 0.75rem; font-size: 0.88rem;",
                                    "Approve token allowance before running a live on-chain bot."
                                }
                                AllowanceApprovalCard { lang: language, referrer: None }
                            }
                        }
                    }
                }

                div { class: "dex-workspace",
                    div { class: "dex-section-title", "Workspace" }
                    div { class: "dex-workspace-tabs",
                        button {
                            class: if workspace_key == "build" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("build".to_string()),
                            "🔧 Builder"
                        }
                        button {
                            class: if workspace_key == "automation" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("automation".to_string()),
                            "🤖 Automation"
                        }
                        button {
                            class: if workspace_key == "operations" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("operations".to_string()),
                            "⚙️ Operations"
                        }
                        button {
                            class: if workspace_key == "marketplace" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| active_workspace.set("marketplace".to_string()),
                            "🛒 Marketplace"
                        }
                        if *is_admin_user.read() {
                            button {
                                class: if workspace_key == "admin" { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                                onclick: move |_| active_workspace.set("admin".to_string()),
                                "🛡 Admin"
                            }
                        }
                    }

                    if workspace_key == "build" {
                        div {
                            div { class: "dex-section-title", style: "margin-bottom: 0.65rem;", "Build a new trading bot" }
                            BotForm {
                                on_created: on_created,
                                credentials: credential_options.clone(),
                                brokers: broker_options.clone(),
                            }
                        }
                    } else if workspace_key == "automation" {
                        div {
                            div { class: "dex-subtab-bar",
                                button {
                                    class: if strategy_key == "limit" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_strategy.set("limit".to_string()),
                                    "Limit"
                                }
                                button {
                                    class: if strategy_key == "dca" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_strategy.set("dca".to_string()),
                                    "DCA"
                                }
                                button {
                                    class: if strategy_key == "copy" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_strategy.set("copy".to_string()),
                                    "Copy Trade"
                                }
                                button {
                                    class: if strategy_key == "sniper" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_strategy.set("sniper".to_string()),
                                    "Sniper"
                                }
                                button {
                                    class: if strategy_key == "portfolio" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_strategy.set("portfolio".to_string()),
                                    "Portfolio"
                                }
                            }
                            if strategy_key == "limit" {
                                LimitOrderFormCard {}
                            } else if strategy_key == "dca" {
                                DCAFormCard {}
                            } else if strategy_key == "copy" {
                                CopyTradingFormCard {}
                            } else if strategy_key == "sniper" {
                                SniperFormCard {}
                            } else {
                                PortfolioFormCard {}
                            }
                        }
                    } else if workspace_key == "operations" {
                        div {
                            div { class: "dex-subtab-bar",
                                button {
                                    class: if operation_key == "reports" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_operations.set("reports".to_string()),
                                    "Reports"
                                }
                                button {
                                    class: if operation_key == "audit" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_operations.set("audit".to_string()),
                                    "Audit"
                                }
                                button {
                                    class: if operation_key == "lifecycle" { "dex-subtab active" } else { "dex-subtab" },
                                    onclick: move |_| active_operations.set("lifecycle".to_string()),
                                    "Lifecycle"
                                }
                                if is_enterprise_user {
                                    button {
                                        class: if operation_key == "credentials" { "dex-subtab active" } else { "dex-subtab" },
                                        onclick: move |_| active_operations.set("credentials".to_string()),
                                        "Credentials"
                                    }
                                    button {
                                        class: if operation_key == "risk" { "dex-subtab active" } else { "dex-subtab" },
                                        onclick: move |_| active_operations.set("risk".to_string()),
                                        "Risk"
                                    }
                                }
                            }
                            if operation_key == "audit" {
                                div { class: "dex-indicator-panel",
                                    div { class: "dex-section-title", "Audit Events" }
                                    button { class: "dex-workspace-tab", onclick: refresh_audit_action, "Refresh" }
                                    if let Some(status) = audit_status.read().clone() {
                                        div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                                    }
                                    for item in audit_events.read().iter().take(10) {
                                        div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0; font-family: 'IBM Plex Mono', monospace;",
                                            "{item.action} · {item.resource} · {item.created_at}"
                                        }
                                    }
                                }
                            } else if operation_key == "lifecycle" {
                                div { class: "dex-indicator-panel",
                                    div { class: "dex-section-title", "Order Lifecycle" }
                                    input { class: "dex-form-control", r#type: "text", placeholder: "Order ID", value: "{lifecycle_order_id.read()}", oninput: move |evt| lifecycle_order_id.set(evt.value()) }
                                    div { style: "margin-top: 0.5rem;",
                                        button { class: "dex-workspace-tab", onclick: load_lifecycle_action, "Load" }
                                    }
                                    if let Some(status) = lifecycle_status.read().clone() {
                                        div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-top: 0.4rem;", "{status}" }
                                    }
                                    for item in lifecycle_events.read().iter().take(10) {
                                        div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0;",
                                            "{item.status} · {item.created_at}"
                                        }
                                    }
                                }
                            } else if operation_key == "credentials" && is_enterprise_user {
                                div { class: "dex-indicator-panel",
                                    div { class: "dex-section-title", "Credential Vault" }
                                    if let Some(status) = credential_status.read().clone() {
                                        div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                                    }
                                    div { class: "dex-form-grid",
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Broker", value: "{credential_broker.read()}", oninput: move |evt| credential_broker.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Label", value: "{credential_label.read()}", oninput: move |evt| credential_label.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "password", placeholder: "API Key", value: "{credential_api_key.read()}", oninput: move |evt| credential_api_key.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "password", placeholder: "Secret Key", value: "{credential_secret_key.read()}", oninput: move |evt| credential_secret_key.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Passphrase (optional)", value: "{credential_passphrase.read()}", oninput: move |evt| credential_passphrase.set(evt.value()) }
                                    }
                                    div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                                        button { class: "dex-workspace-tab active", onclick: create_credential_action, "Create Credential" }
                                        button { class: "dex-workspace-tab", onclick: move |_| refresh_credentials(()), "Refresh" }
                                    }
                                    for item in credentials.read().iter() {
                                        div { style: "padding: 0.4rem 0; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 0.82rem; color: #e2e8f0;",
                                            "{item.label} · {item.broker} · {item.credential_id}"
                                            if item.is_active {
                                                button {
                                                    class: "dex-workspace-tab",
                                                    style: "color: #ff7070; border-color: rgba(255,100,100,0.25); margin-left: 0.5rem; padding: 0.2rem 0.5rem; font-size: 0.72rem;",
                                                    onclick: {
                                                        let cid = item.credential_id.clone();
                                                        move |_| revoke_credential_action(cid.clone())
                                                    },
                                                    "Revoke"
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if operation_key == "risk" && is_enterprise_user {
                                div { class: "dex-indicator-panel",
                                    div { class: "dex-section-title", "Risk Controls" }
                                    if let Some(status) = risk_status.read().clone() {
                                        div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                                    }
                                    div { class: "dex-form-grid",
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Scope type", value: "{risk_scope_type.read()}", oninput: move |evt| risk_scope_type.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Scope ID", value: "{risk_scope_id.read()}", oninput: move |evt| risk_scope_id.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Max position size", value: "{risk_max_position_size.read()}", oninput: move |evt| risk_max_position_size.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Max daily loss", value: "{risk_max_daily_loss.read()}", oninput: move |evt| risk_max_daily_loss.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Max leverage", value: "{risk_max_leverage.read()}", oninput: move |evt| risk_max_leverage.set(evt.value()) }
                                        input { class: "dex-form-control", r#type: "text", placeholder: "Max open orders", value: "{risk_max_open_orders.read()}", oninput: move |evt| risk_max_open_orders.set(evt.value()) }
                                    }
                                    label { style: "display: flex; gap: 0.4rem; margin-top: 0.5rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                                        input { r#type: "checkbox", checked: *risk_kill_switch.read(), onclick: move |_| { let n = !*risk_kill_switch.peek(); risk_kill_switch.set(n); } }
                                        "Kill switch"
                                    }
                                    label { style: "display: flex; gap: 0.4rem; margin-top: 0.35rem; color: rgba(148,163,184,0.7); font-size: 0.83rem; align-items: center;",
                                        input { r#type: "checkbox", checked: *risk_paused.read(), onclick: move |_| { let n = !*risk_paused.peek(); risk_paused.set(n); } }
                                        "Pause trading"
                                    }
                                    div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                                        button { class: "dex-workspace-tab", onclick: load_risk_limits_action, "Load Limits" }
                                        button { class: "dex-workspace-tab active", onclick: save_risk_limits_action, "Save Limits" }
                                    }
                                }
                            } else {
                                div { class: "dex-indicator-panel",
                                    div { class: "dex-section-title", "Bot Reports" }
                                    if let Some(status) = report_status.read().clone() {
                                        div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.4rem;", "{status}" }
                                    }
                                    input { class: "dex-form-control", r#type: "text", placeholder: "Bot ID", value: "{report_bot_id.read()}", oninput: move |evt| report_bot_id.set(evt.value()) }
                                    div { style: "display: flex; gap: 0.5rem; margin-top: 0.6rem; flex-wrap: wrap;",
                                        button { class: "dex-workspace-tab", onclick: fetch_report_action, "Preview" }
                                        button { class: "dex-workspace-tab active", onclick: download_report_action, "Download CSV" }
                                    }
                                    if let Some(json) = report_json.read().clone() {
                                        textarea { class: "dex-form-control", rows: "8", readonly: true, value: "{json}", style: "margin-top: 0.5rem; font-family: 'IBM Plex Mono', monospace; font-size: 0.78rem;" }
                                    }
                                }
                            }
                        }
                    } else if workspace_key == "marketplace" {
                        div {
                            div { class: "dex-section-title", "Strategy Marketplace" }
                            div { style: "display: grid; gap: 0.7rem;",
                                for pack in marketplace_packs(*user_tier.read()).into_iter() {
                                    div { class: "dex-indicator-panel",
                                        div { style: "display: flex; justify-content: space-between; gap: 1rem; align-items: flex-start; flex-wrap: wrap;",
                                            div {
                                                div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;", "{pack.name}" }
                                                div { style: "color: rgba(148,163,184,0.7); font-size: 0.82rem; margin-top: 0.2rem;", "{pack.description}" }
                                            }
                                            span {
                                                style: if pack.locked { "color: rgba(148,163,184,0.4);" } else { "color: #00c896;" },
                                                { if pack.locked { "🔒 Locked" } else { "✓ Available" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else if *is_admin_user.read() {
                        div {
                            if let Some(status) = admin_status.read().clone() {
                                div { style: "color: rgba(148,163,184,0.6); font-size: 0.8rem; margin-bottom: 0.65rem;", "{status}" }
                            }
                            div { style: "display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 0.75rem;",
                                div { class: "dex-stat",
                                    span { class: "dex-stat-val", "{admin_overview.read().total_users}" }
                                    span { class: "dex-stat-lbl", "Users" }
                                }
                                div { class: "dex-stat",
                                    span { class: "dex-stat-val", "{admin_overview.read().active_users}" }
                                    span { class: "dex-stat-lbl", "Active" }
                                }
                                div { class: "dex-stat",
                                    span { class: "dex-stat-val", { format!("${:.0}", admin_overview.read().mrr) } }
                                    span { class: "dex-stat-lbl", "MRR" }
                                }
                                div { class: "dex-stat",
                                    span { class: "dex-stat-val", { format!("${:.0}", admin_overview.read().arr) } }
                                    span { class: "dex-stat-lbl", "ARR" }
                                }
                                div { class: "dex-stat",
                                    span { class: "dex-stat-val", { format!("{:.1}%", admin_overview.read().churn_rate) } }
                                    span { class: "dex-stat-lbl", "Churn" }
                                }
                            }
                        }
                    }
                }

            if *show_create_bot.read() {
                div { class: "dex-upsell-overlay",
                    onclick: close_create,
                    div { class: "dex-upsell-modal",
                        onclick: move |evt| evt.stop_propagation(),
                        button { class: "dex-close-btn", r#type: "button", onclick: close_create, "✕ Close" }
                        h3 { class: "dex-upsell-title", "Create Trading Bot" }
                        p { style: "color: rgba(148,163,184,0.7); margin: 0 0 1rem; font-size: 0.9rem;",
                            "Configure a new automated trading bot. For live on-chain bots, choose PancakeSwap or SushiSwap and disable simulation mode."
                        }
                        BotForm {
                            on_created: on_created,
                            credentials: credential_options,
                            brokers: broker_options,
                        }
                    }
                }
            }
        }
    }
}

fn default_selected_bot_id(bots: &[Bot]) -> Option<String> {
    bots.iter()
        .find(|bot| bot.is_active)
        .or_else(|| bots.first())
        .map(|bot| bot.id.clone())
}

fn compute_stats(bots: &[Bot]) -> Stats {
    let total_bots = bots.len();
    let active_bots = bots.iter().filter(|bot| bot.is_active).count();
    let total_profit = bots.iter().map(|bot| bot.profit.unwrap_or(0.0)).sum::<f64>();
    let total_trades = bots.iter().map(|bot| bot.total_trades.unwrap_or(0)).sum::<i32>();
    let winning_trades = bots.iter().map(|bot| bot.winning_trades.unwrap_or(0)).sum::<i32>();
    let win_rate = if total_trades > 0 {
        (winning_trades as f64 / total_trades as f64) * 100.0
    } else {
        0.0
    };
    Stats { total_bots, active_bots, total_profit, win_rate }
}

fn bot_win_rate(bot: &Bot) -> String {
    let total = bot.total_trades.unwrap_or(0);
    let wins = bot.winning_trades.unwrap_or(0);
    if total > 0 {
        format!("{:.1}%", (wins as f64 / total as f64) * 100.0)
    } else {
        "--".to_string()
    }
}

fn is_onchain_live_bot(bot: &Bot) -> bool {
    !bot.simulation_mode
        && matches!(
            bot.broker.as_deref().unwrap_or_default().to_ascii_lowercase().as_str(),
            "pancakeswap" | "sushiswap"
        )
}

fn has_enterprise_access(tier: i32) -> bool {
    tier >= 5
}

fn tier_name(tier: i32) -> &'static str {
    match tier {
        1 => "Basic",
        2 => "Pro",
        3 => "Advanced",
        4 => "VIP",
        5 => "Fund",
        6 => "Enterprise",
        _ => "Starter",
    }
}

fn to_market_symbol(symbol: &str) -> String {
    let sanitized = symbol
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase();

    if sanitized.is_empty() {
        "BTCUSDT".to_string()
    } else if sanitized.ends_with("USDT")
        || sanitized.ends_with("USDC")
        || sanitized.ends_with("BTC")
        || sanitized.ends_with("ETH")
    {
        sanitized
    } else {
        format!("{sanitized}USDT")
    }
}

fn compact_dashboard_volume(value: f64) -> String {
    if value >= 1_000_000_000.0 {
        format!("{:.2}B", value / 1_000_000_000.0)
    } else if value >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if value >= 1_000.0 {
        format!("{:.2}K", value / 1_000.0)
    } else {
        format!("{value:.2}")
    }
}

fn stat_card(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "stat-card",
            span { class: "stat-number", "{value}" }
            span { class: "stat-label", "{label}" }
        }
    }
}

fn bot_estimated_balance(bot: &Bot) -> f64 {
    let baseline = if bot.simulation_mode { 5_000.0 } else { 12_500.0 };
    let trade_effect = bot.total_trades.unwrap_or(0).max(0) as f64 * 12.5;
    (baseline + bot.profit.unwrap_or(0.0) + trade_effect).max(0.0)
}

fn bot_estimated_roi(bot: &Bot) -> String {
    let baseline = if bot.simulation_mode { 5_000.0 } else { 12_500.0 };
    let roi = if baseline > 0.0 {
        (bot.profit.unwrap_or(0.0) / baseline) * 100.0
    } else {
        0.0
    };
    format!("{:+.2}%", roi)
}

fn bot_open_trades(bot: &Bot) -> usize {
    if bot.is_active {
        ((bot.total_trades.unwrap_or(0).max(0) as usize) % 4).max(1)
    } else {
        0
    }
}

fn bot_status_summary(bot: &Bot) -> &'static str {
    match (bot.is_active, bot.simulation_mode) {
        (true, true) => "Running in simulation",
        (true, false) => "Running live",
        (false, true) => "Paused simulation",
        (false, false) => "Stopped live",
    }
}

fn metric_tile(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "indicator",
            div { class: "indicator-label", "{label}" }
            div { class: "indicator-value", "{value}" }
        }
    }
}

fn strategy_explainer(key: &str) -> (&'static str, &'static str) {
    match key {
        "dca" => (
            "Dollar-cost averaging",
            "Split a position into scheduled recurring buys or sells. Use this when you want smoother entries instead of one large execution."
        ),
        "copy" => (
            "Copy trading",
            "Mirror another wallet or trader with caps and filters. Use this when you want exposure to another strategy while keeping limits on size and token selection."
        ),
        "sniper" => (
            "Sniper bot",
            "Target newly listed or fast-moving on-chain opportunities with slippage, retry, and auto-exit controls. Use this only for high-risk, fast execution setups."
        ),
        "portfolio" => (
            "Portfolio automation",
            "Coordinate positions across multiple sources or holdings. Use this to manage allocation-level automation instead of one pair at a time."
        ),
        _ => (
            "Limit order automation",
            "Create rule-based entries or exits that trigger at a target price, percentage move, or market-cap threshold. Best for controlled execution around known levels."
        ),
    }
}

fn operations_explainer(key: &str) -> (&'static str, &'static str) {
    match key {
        "audit" => (
            "Audit trail",
            "Review recent operational events and bot actions. Use this when you need visibility into what happened and when."
        ),
        "lifecycle" => (
            "Order lifecycle",
            "Inspect the event timeline for one order from submission through fills, failure, or cancellation."
        ),
        "credentials" => (
            "Credential vault",
            "Create, rotate, and revoke exchange credentials. Keep this separate from bot logic so users can manage live access without reworking strategies."
        ),
        "risk" => (
            "Risk controls",
            "Set per-scope limits for size, notional, leverage, margin behavior, and emergency stops."
        ),
        _ => (
            "Report export",
            "Preview bot trade data and download CSV output. Use this for review, reconciliation, and client-facing reporting."
        ),
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    rest_json("GET", "/api/users/me", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_current_user() -> Result<CurrentUserResponse, String> {
    Ok(CurrentUserResponse::default())
}

#[cfg(target_arch = "wasm32")]
async fn refresh_session() -> Result<(), String> {
    let _ = rest_text("POST", "/api/auth/refresh", None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn refresh_session() -> Result<(), String> {
    Ok(())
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
            simulation_mode: bot.simulation_mode,
            profit: Some(bot.profit),
            total_trades: Some(bot.total_trades),
            winning_trades: Some(bot.winning_trades),
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bots() -> Result<Vec<Bot>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    let list = grpc::list_brokers().await?;
    Ok(list
        .into_iter()
        .map(|broker| BrokerInfo {
            slug: broker.slug,
            name: broker.name,
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_brokers() -> Result<Vec<BrokerInfo>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_indicators(bot_id: &str) -> Result<Indicators, String> {
    let value: serde_json::Value =
        grpc_json("GET", &format!("/api/bots/{bot_id}/technical-indicators"), None).await?;
    Ok(Indicators {
        rsi: json_to_f64(value.get("rsi")),
        macd: json_to_f64(value.get("macd")),
        ema: json_to_f64(value.get("ema_short").or_else(|| value.get("short_ema"))),
        vwap: json_to_f64(value.get("vwap")),
        buy_strength: json_to_f64(value.get("buy_signals")),
        sell_strength: json_to_f64(value.get("sell_signals")),
        recommendation: value
            .get("recommendation")
            .and_then(|item| item.as_str())
            .map(|item| item.to_string()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_indicators(_bot_id: &str) -> Result<Indicators, String> {
    Ok(Indicators::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_recent_trade_items(bot_id: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        grpc_json("GET", &format!("/api/reports/trades?bot_id={bot_id}&limit=8"), None).await?;
    let Some(items) = value.as_array() else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .take(8)
        .map(|item| {
            let side = item.get("order_type").and_then(|value| value.as_str()).unwrap_or("trade");
            let qty = item.get("quantity").and_then(|value| value.as_str()).unwrap_or("--");
            let price = item.get("price").and_then(|value| value.as_str()).unwrap_or("--");
            format!("{side} qty={qty} @ {price}")
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_recent_trade_items(_bot_id: &str) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bot_market_snapshot(bot: &Bot) -> Result<MarketDataState, String> {
    let broker = bot.broker.clone().ok_or_else(|| "Missing broker".to_string())?;
    let value: serde_json::Value = grpc_json(
        "GET",
        &format!(
            "/api/brokers/market-data?symbol={}&broker_type={}&is_testnet=false",
            bot.symbol, broker
        ),
        None,
    )
    .await?;
    Ok(MarketDataState {
        price: json_to_f64(value.get("price")),
        volume: json_to_f64(value.get("volume")),
        change_24h: json_to_f64(value.get("change_percent_24h")).or_else(|| json_to_f64(value.get("change_24h"))),
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_bot_market_snapshot(_bot: &Bot) -> Result<MarketDataState, String> {
    Ok(MarketDataState::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    grpc_json("GET", "/api/credentials", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_credentials() -> Result<Vec<CredentialRow>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn create_credential(payload: CredentialCreatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text("POST", "/api/credentials", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_credential(_payload: CredentialCreatePayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn rotate_credential(credential_id: &str, payload: CredentialRotatePayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text("POST", &format!("/api/credentials/{credential_id}/rotate"), Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn rotate_credential(_credential_id: &str, _payload: CredentialRotatePayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn revoke_credential(credential_id: &str) -> Result<(), String> {
    let _ = grpc_text("DELETE", &format!("/api/credentials/{credential_id}"), None).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn revoke_credential(_credential_id: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn upsert_risk_limits(payload: RiskLimitPayload) -> Result<(), String> {
    let body = serde_json::to_string(&payload).map_err(|err| err.to_string())?;
    let _ = grpc_text("POST", "/api/risk/limits", Some(body)).await?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn upsert_risk_limits(_payload: RiskLimitPayload) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_risk_limits(scope_type: &str, scope_id: &str, org_id: &str) -> Result<RiskLimitResponse, String> {
    let url = if org_id.trim().is_empty() {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}")
    } else {
        format!("/api/risk/limits?scope_type={scope_type}&scope_id={scope_id}&org_id={org_id}")
    };
    grpc_json("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_risk_limits(_scope_type: &str, _scope_id: &str, _org_id: &str) -> Result<RiskLimitResponse, String> {
    Ok(RiskLimitResponse::default())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    grpc_json("GET", "/api/audit/events", None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_audit_events() -> Result<Vec<AuditEvent>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_order_lifecycle(order_id: &str) -> Result<Vec<OrderEvent>, String> {
    grpc_json("GET", &format!("/api/orders/{order_id}/lifecycle"), None).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_order_lifecycle(_order_id: &str) -> Result<Vec<OrderEvent>, String> {
    Ok(Vec::new())
}

#[cfg(target_arch = "wasm32")]
async fn fetch_report_json(bot_id: &str) -> Result<String, String> {
    let value: serde_json::Value = grpc_json("GET", &format!("/api/reports/trades?bot_id={bot_id}"), None).await?;
    serde_json::to_string_pretty(&value).map_err(|err| err.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_report_json(_bot_id: &str) -> Result<String, String> {
    Ok(String::new())
}

#[cfg(target_arch = "wasm32")]
async fn download_report_csv(bot_id: &str) -> Result<(), String> {
    let bytes = grpc_bytes("GET", &format!("/api/reports/trades.csv?bot_id={bot_id}")).await?;
    let array = js_sys::Uint8Array::from(bytes.as_slice());
    let blob = web_sys::Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&array.into()))
        .map_err(|err| format!("{err:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|err| format!("{err:?}"))?;
    let window = web_sys::window().ok_or("No window")?;
    let document = window.document().ok_or("No document")?;
    let element = document.create_element("a").map_err(|_| "Failed to create anchor")?;
    let anchor: web_sys::HtmlAnchorElement = element.dyn_into().map_err(|_| "Bad anchor")?;
    anchor.set_href(&url);
    anchor.set_download("trades.csv");
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn download_report_csv(_bot_id: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn json_to_f64(value: Option<&serde_json::Value>) -> Option<f64> {
    match value {
        Some(serde_json::Value::Number(number)) => number.as_f64(),
        Some(serde_json::Value::String(text)) => text.parse::<f64>().ok(),
        _ => None,
    }
}

fn optional_string(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
}

fn optional_f64(input: &str) -> Option<f64> {
    input.trim().parse::<f64>().ok()
}

fn optional_i32(input: &str) -> Option<i32> {
    input.trim().parse::<i32>().ok()
}

fn parse_csv_list(input: &str) -> Option<Vec<String>> {
    let items = input
        .split(',')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect::<Vec<_>>();
    if items.is_empty() { None } else { Some(items) }
}

fn format_optional_f64(value: Option<f64>) -> String {
    value.map(|item| item.to_string()).unwrap_or_default()
}

fn format_optional_i32(value: Option<i32>) -> String {
    value.map(|item| item.to_string()).unwrap_or_default()
}

pub mod legacy {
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
}

fn available_indicators() -> Vec<IndicatorDescriptor> {
    vec![
        IndicatorDescriptor { name: "SMA", category: "Trend", description: "Simple Moving Average" },
        IndicatorDescriptor { name: "EMA", category: "Trend", description: "Exponential Moving Average" },
        IndicatorDescriptor { name: "MACD", category: "Trend", description: "Momentum and crossover strength" },
        IndicatorDescriptor { name: "RSI", category: "Momentum", description: "Relative Strength Index" },
        IndicatorDescriptor { name: "VWAP", category: "Volume", description: "Volume Weighted Average Price" },
        IndicatorDescriptor { name: "ATR", category: "Volatility", description: "Average True Range" },
        IndicatorDescriptor { name: "Bollinger Bands", category: "Volatility", description: "SMA plus standard deviation bands" },
        IndicatorDescriptor { name: "Support/Resistance", category: "Structure", description: "Auto-detected levels" },
    ]
}

#[derive(Clone)]
struct MarketplacePack {
    name: &'static str,
    summary: &'static str,
    metrics: &'static str,
    badge: &'static str,
    unlocked: bool,
}

fn marketplace_packs(tier: i32) -> Vec<MarketplacePack> {
    let full_access = tier >= 5;
    vec![
        MarketplacePack {
            name: "Trend capture pack",
            summary: "EMA crossover, volatility guardrails, and breakout confirmation tuned for directional systems.",
            metrics: if tier >= 2 { "Includes ROI bands, drawdown envelope, walk-forward summary, and live readiness score." } else { "Visible metrics: headline ROI and win rate. Advanced optimization stats stay locked." },
            badge: if tier >= 2 { "Available" } else { "Locked metrics" },
            unlocked: tier >= 2,
        },
        MarketplacePack {
            name: "Mean reversion pack",
            summary: "RSI reversal thresholds, VWAP bounce logic, and tighter re-entry controls for range conditions.",
            metrics: if tier >= 3 { "Includes recovery factor, holding-time distribution, and pair-level sensitivity profile." } else { "Visible metrics: overview only. Premium diagnostics unlock from Advanced tier." },
            badge: if tier >= 3 { "Available" } else { "Advanced tier" },
            unlocked: tier >= 3,
        },
        MarketplacePack {
            name: "Fund desk pack",
            summary: "Multi-broker position sizing, execution pacing, and institutional risk fences for managed capital.",
            metrics: "Includes full parameter telemetry, capital efficiency, liquidity stress, and operational drift scoring.",
            badge: if full_access { "Full access" } else { "Fund / Enterprise" },
            unlocked: full_access,
        },
        MarketplacePack {
            name: "Enterprise deployment pack",
            summary: "Research-grade templates, compliance-facing reporting fields, and custom governance checkpoints.",
            metrics: "Includes all marketplace metrics and deployment guidance with no paywall for top-tier accounts.",
            badge: if full_access { "Full access" } else { "Fund / Enterprise" },
            unlocked: full_access,
        },
    ]
}

#[cfg(target_arch = "wasm32")]
async fn fetch_admin_overview(active_bots: usize) -> Result<AdminOverview, String> {
    let users: Vec<AdminUserRow> = rest_json("GET", "/api/vault-9f3c7b/users", None).await?;
    let months: Vec<BusinessMetricMonth> =
        rest_json("GET", "/api/vault-9f3c7b/business-metrics", None).await.unwrap_or_default();
    let latest = months.into_iter().next().unwrap_or_default();
    let total_users = users.len();
    let active_users = users.iter().filter(|user| user.is_active).count();
    let trial_conversion = if latest.trials_started > 0 {
        (latest.trials_converted as f64 / latest.trials_started as f64) * 100.0
    } else {
        0.0
    };

    Ok(AdminOverview {
        total_users,
        active_users,
        active_bots,
        revenue_net: latest.revenue_net,
        mrr: latest.mrr,
        arr: latest.arr,
        active_subscriptions: latest.active_subscriptions,
        trial_conversion,
        churn_rate: latest.churn_rate,
        gross_margin: latest.gross_margin,
        month: latest.month,
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_admin_overview(_active_bots: usize) -> Result<AdminOverview, String> {
    Ok(AdminOverview::default())
}
