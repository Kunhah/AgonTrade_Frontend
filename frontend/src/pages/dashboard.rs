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
use crate::components::candle_graph::{Candle, CandleGraph};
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

#[derive(Clone, Debug, Default, PartialEq)]
struct Stats {
    total_bots: usize,
    active_bots: usize,
    total_profit: f64,
    win_rate: f64,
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

    let selected_bot_id = use_signal(|| Option::<String>::None);
    let loading = use_signal(|| false);
    let show_create_bot = use_signal(|| false);
    let show_allowance = use_signal(|| false);

    let create_notice = use_signal(|| Option::<String>::None);
    let metrics_status = use_signal(|| Option::<String>::None);
    let credential_status = use_signal(|| Option::<String>::None);
    let risk_status = use_signal(|| Option::<String>::None);
    let audit_status = use_signal(|| Option::<String>::None);
    let lifecycle_status = use_signal(|| Option::<String>::None);
    let report_status = use_signal(|| Option::<String>::None);

    let audit_events = use_signal(Vec::<AuditEvent>::new);
    let lifecycle_events = use_signal(Vec::<OrderEvent>::new);
    let report_json = use_signal(|| Option::<String>::None);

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

    let chart_data = build_chart_data(&selected_bot, &market_data.read());

    let open_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_| show_create_bot.set(true)
    };
    let close_create = {
        let mut show_create_bot = show_create_bot.clone();
        move |_| show_create_bot.set(false)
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

    rsx! {
        div { class: "dashboard-page",
            div { class: "container dashboard-console", style: "padding: 7.5rem 0 3rem;",
                style { {r#"
                    .dashboard-console {
                        position: relative;
                        padding-bottom: 4rem;
                        scroll-margin-top: 6rem;
                    }

                    .dashboard-console::before {
                        content: "";
                        position: absolute;
                        inset: 0 0 auto 0;
                        height: 22rem;
                        border-radius: 32px;
                        background:
                            radial-gradient(circle at top left, rgba(45, 212, 191, 0.16), transparent 34%),
                            radial-gradient(circle at top right, rgba(96, 165, 250, 0.14), transparent 30%);
                        pointer-events: none;
                        z-index: 0;
                    }

                    .dashboard-console > * {
                        position: relative;
                        z-index: 1;
                    }

                    .dashboard-console #dashboard-bots,
                    .dashboard-console #dashboard-metrics,
                    .dashboard-console #dashboard-setup,
                    .dashboard-console #dashboard-automation,
                    .dashboard-console #dashboard-operations,
                    .dashboard-console #dashboard-market {
                        scroll-margin-top: 8rem;
                    }

                    .dashboard-shell-header {
                        display: flex;
                        align-items: flex-start;
                        justify-content: space-between;
                        gap: 1rem;
                        margin-bottom: 1rem;
                        padding: 1.4rem 1.5rem;
                        border: 1px solid rgba(148, 163, 184, 0.14);
                        border-radius: 24px;
                        background: linear-gradient(145deg, rgba(10, 18, 34, 0.94), rgba(14, 24, 44, 0.9));
                        box-shadow: 0 24px 60px rgba(0, 0, 0, 0.22);
                    }

                    .dashboard-shell-badges,
                    .dashboard-jumpbar {
                        display: flex;
                        flex-wrap: wrap;
                        gap: 0.6rem;
                    }

                    .dashboard-jumpbar {
                        position: sticky;
                        top: 6rem;
                        z-index: 5;
                        margin-bottom: 1.25rem;
                        padding: 0.85rem 1rem;
                        border: 1px solid rgba(148, 163, 184, 0.14);
                        border-radius: 18px;
                        background: rgba(7, 12, 24, 0.82);
                        backdrop-filter: blur(14px);
                        box-shadow: 0 18px 40px rgba(0, 0, 0, 0.18);
                    }

                    .dashboard-jumpbar a {
                        color: var(--text-light);
                        font-size: 0.84rem;
                        font-weight: 600;
                        letter-spacing: 0.01em;
                        text-decoration: none;
                        padding: 0.48rem 0.8rem;
                        border: 1px solid rgba(148, 163, 184, 0.16);
                        border-radius: 999px;
                        background: rgba(255, 255, 255, 0.03);
                    }

                    .dashboard-jumpbar a:hover {
                        border-color: rgba(45, 212, 191, 0.36);
                        background: rgba(45, 212, 191, 0.08);
                    }

                    .dashboard-hero {
                        display: flex;
                        justify-content: space-between;
                        align-items: flex-start;
                        gap: 1rem;
                        padding: 1.55rem 1.6rem;
                        border: 1px solid rgba(148, 163, 184, 0.14);
                        border-radius: 26px;
                        background: linear-gradient(145deg, rgba(5, 18, 20, 0.98), rgba(15, 20, 34, 0.95));
                        box-shadow: 0 24px 60px rgba(0, 0, 0, 0.18);
                    }

                    .dashboard-eyebrow {
                        color: var(--accent-green);
                        font-size: 0.78rem;
                        font-weight: 700;
                        letter-spacing: 0.09em;
                        text-transform: uppercase;
                    }

                    .dashboard-hero-title {
                        color: var(--text-light);
                        font-size: clamp(2rem, 3vw, 2.85rem);
                        font-weight: 800;
                        letter-spacing: -0.03em;
                    }

                    .dashboard-section-card,
                    .dashboard-stat-card {
                        border: 1px solid rgba(148, 163, 184, 0.14) !important;
                        background: linear-gradient(180deg, rgba(13, 20, 37, 0.95), rgba(8, 14, 28, 0.97)) !important;
                        box-shadow: 0 18px 48px rgba(0, 0, 0, 0.16);
                    }

                    .dashboard-section-card {
                        padding: 1.15rem !important;
                        border-radius: 22px;
                    }

                    .dashboard-stat-card {
                        min-height: 100%;
                        padding: 1.15rem !important;
                        border-radius: 20px;
                    }

                    .dashboard-console .card-header {
                        display: flex;
                        align-items: flex-start;
                        justify-content: space-between;
                        gap: 1rem;
                        margin-bottom: 0.95rem;
                    }

                    .dashboard-console .card-title {
                        color: #f8fafc;
                        margin: 0;
                        font-size: 1.02rem;
                        letter-spacing: 0.01em;
                    }

                    .dashboard-console .form-control,
                    .dashboard-console select,
                    .dashboard-console textarea {
                        min-height: 44px;
                        color: var(--text-light);
                        background: rgba(6, 11, 22, 0.94);
                        border: 1px solid rgba(148, 163, 184, 0.18);
                        border-radius: 12px;
                        box-shadow: none;
                    }

                    .dashboard-console .form-control:focus,
                    .dashboard-console select:focus,
                    .dashboard-console textarea:focus {
                        border-color: rgba(45, 212, 191, 0.45);
                        box-shadow: 0 0 0 0.2rem rgba(45, 212, 191, 0.12);
                        background: rgba(7, 14, 27, 0.98);
                    }

                    .dashboard-console .btn {
                        border-radius: 999px;
                        font-weight: 600;
                        letter-spacing: 0.01em;
                    }

                    .dashboard-console .alert {
                        border-radius: 14px;
                        border: 1px solid rgba(148, 163, 184, 0.16);
                        background: rgba(255, 255, 255, 0.04);
                        color: var(--text-light);
                    }

                    .dashboard-console .stats-overview {
                        display: grid;
                        grid-template-columns: repeat(4, minmax(0, 1fr));
                        gap: 0.95rem;
                    }

                    .dashboard-console .stat-number {
                        display: block;
                        color: #f8fafc;
                        font-size: 1.55rem;
                        font-weight: 800;
                        letter-spacing: -0.03em;
                    }

                    .dashboard-console .stat-label {
                        display: block;
                        color: var(--text-muted);
                        margin-top: 0.2rem;
                        font-size: 0.82rem;
                        text-transform: uppercase;
                        letter-spacing: 0.08em;
                    }

                    .dashboard-console .dashboard-grid {
                        display: grid;
                        grid-template-columns: minmax(0, 1.6fr) minmax(300px, 0.95fr);
                        gap: 1rem;
                        align-items: start;
                    }

                    .dashboard-console .main-panel,
                    .dashboard-console .sidebar {
                        display: grid;
                        gap: 1rem;
                    }

                    .dashboard-console .bot-item {
                        display: flex;
                        justify-content: space-between;
                        align-items: center;
                        gap: 1rem;
                        padding: 0.95rem 1rem;
                        margin-bottom: 0.7rem;
                        border: 1px solid rgba(148, 163, 184, 0.12);
                        border-radius: 16px;
                        background: rgba(255, 255, 255, 0.025);
                        cursor: pointer;
                        transition: transform 120ms ease, border-color 120ms ease, background 120ms ease;
                    }

                    .dashboard-console .bot-item:hover {
                        transform: translateY(-1px);
                        border-color: rgba(45, 212, 191, 0.28);
                        background: rgba(45, 212, 191, 0.06);
                    }

                    .dashboard-console .bot-name {
                        color: #f8fafc;
                        font-weight: 700;
                    }

                    .dashboard-console .bot-symbol {
                        color: var(--text-muted);
                        font-size: 0.84rem;
                        margin-top: 0.18rem;
                    }

                    .dashboard-console .bot-status {
                        display: flex;
                        align-items: center;
                        gap: 0.5rem;
                        flex-wrap: wrap;
                    }

                    .dashboard-console .indicator {
                        padding: 0.9rem 1rem;
                        border: 1px solid rgba(148, 163, 184, 0.12);
                        border-radius: 16px;
                        background: rgba(255, 255, 255, 0.025);
                    }

                    .dashboard-console .indicator-grid {
                        display: grid;
                        grid-template-columns: repeat(3, minmax(0, 1fr));
                        gap: 0.8rem;
                    }

                    .dashboard-console .indicator-label {
                        color: var(--text-muted);
                        font-size: 0.78rem;
                        font-weight: 700;
                        letter-spacing: 0.04em;
                        text-transform: uppercase;
                    }

                    .dashboard-console .indicator-value {
                        color: #f8fafc;
                        font-size: 0.96rem;
                        font-weight: 600;
                        margin-top: 0.22rem;
                    }

                    .dashboard-console .upsell-modal {
                        width: min(980px, calc(100vw - 2rem));
                        max-height: calc(100vh - 4rem);
                        overflow-y: auto;
                        padding: 1.4rem;
                        border: 1px solid rgba(148, 163, 184, 0.16);
                        background: linear-gradient(180deg, rgba(13, 20, 37, 0.98), rgba(8, 14, 28, 0.99));
                        box-shadow: 0 30px 80px rgba(0, 0, 0, 0.28);
                    }

                    @media (max-width: 991px) {
                        .dashboard-console .dashboard-grid,
                        .dashboard-console .stats-overview,
                        .dashboard-console .indicator-grid {
                            grid-template-columns: 1fr;
                        }

                        .dashboard-shell-header,
                        .dashboard-hero,
                        .dashboard-console .bot-item {
                            flex-direction: column;
                            align-items: stretch;
                        }

                        .dashboard-jumpbar {
                            top: 5.1rem;
                        }
                    }
                "# } }
                div { class: "dashboard-shell-header",
                    div {
                        if !username.read().is_empty() {
                            div { class: "dashboard-eyebrow", "Workspace access" }
                            p { style: "margin: 0.2rem 0 0; color: var(--text-light); font-weight: 700; font-size: 1.1rem;", "Signed in as {username.read()}" }
                            p { style: "margin: 0.25rem 0 0; color: var(--text-muted);",
                                "Tier: {tier_name(*user_tier.read())}",
                                if *is_admin_user.read() { " • Admin access" }
                            }
                        }
                    }
                    if !username.read().is_empty() {
                        div { class: "dashboard-shell-badges",
                            span { class: "badge badge-success", "Metrics live" }
                            span { class: "badge badge-warning", "Allowance aware" }
                            button { class: "btn btn-outline-custom", onclick: logout, { t(language, "nav.logout") } }
                        }
                    }
                }

                div { class: "dashboard-hero", style: "margin-bottom: 1.5rem;",
                    div {
                        div { class: "dashboard-eyebrow", "Trading workspace" }
                        h1 { class: "dashboard-hero-title", style: "margin: 0.2rem 0 0.4rem;", { t(language, "dashboard.title") } }
                        p { class: "dashboard-hero-copy", style: "margin: 0; color: var(--text-muted);",
                            "Create bots, watch metrics, run on-chain bots with allowance approval, and manage operations from one dashboard."
                        }
                    }
                }

                div { style: "display: flex; justify-content: space-between; align-items: center; gap: 1rem; margin-bottom: 1.5rem; flex-wrap: wrap;",
                    div {
                        h2 { style: "margin: 0; color: var(--text-light);", "Control center" }
                        p { style: "margin: 0.4rem 0 0; color: var(--text-muted);", "Bots, automation, credentials, risk controls, and reporting." }
                    }
                    button { class: "btn btn-primary-custom", onclick: open_create, { t(language, "dashboard.create_new_bot") } }
                }

                div { class: "dashboard-jumpbar", style: "margin-bottom: 1rem;",
                    a { href: "#dashboard-bots", "Bots" }
                    a { href: "#dashboard-metrics", "Metrics" }
                    a { href: "#dashboard-setup", "Setup" }
                    a { href: "#dashboard-automation", "Automation" }
                    a { href: "#dashboard-operations", "Operations" }
                    a { href: "#dashboard-market", "Market" }
                }

                if let Some(message) = create_notice.read().clone() {
                    div { class: "alert alert-success", style: "margin-bottom: 1rem;", "{message}" }
                }

                div { class: "stats-overview", style: "margin-bottom: 1.5rem;",
                    { stat_card("Total Bots", stats.read().total_bots.to_string()) }
                    { stat_card("Active Bots", stats.read().active_bots.to_string()) }
                    { stat_card("Total Profit", format!("${:.2}", stats.read().total_profit)) }
                    { stat_card("Win Rate", format!("{:.1}%", stats.read().win_rate)) }
                }

                div { class: "card dashboard-section-card", id: "dashboard-setup", style: "margin-bottom: 1.5rem;",
                    div { class: "card-header",
                        h3 { class: "card-title", "Bot setup checklist" }
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", "Everything a user needs to get from zero to a running bot" }
                    }
                    div { style: "display: grid; gap: 0.75rem;",
                        div { class: "indicator",
                            div { class: "indicator-label", "1. Create the bot" }
                            div { class: "indicator-value", "Use Create New Bot. Pick a broker, symbol, quantity, and strategy inputs." }
                        }
                        div { class: "indicator",
                            div { class: "indicator-label", "2. For live exchange or on-chain trading" }
                            div { class: "indicator-value", "Disable simulation mode and provide stored credentials or inline keys if the broker requires them." }
                        }
                        div { class: "indicator",
                            div { class: "indicator-label", "3. For live on-chain bots" }
                            div { class: "indicator-value", "Choose PancakeSwap or SushiSwap, create the bot, then approve token allowance for the smart contract before starting it." }
                        }
                        div { style: "display: flex; gap: 0.75rem; flex-wrap: wrap; margin-top: 0.25rem;",
                            button { class: "btn btn-primary-custom", onclick: open_create, "Create bot now" }
                            a { class: "btn btn-outline-custom", href: "#dashboard-metrics", "Watch metrics" }
                            a { class: "btn btn-outline-custom", href: "#dashboard-operations", "Manage credentials" }
                        }
                    }
                }

                div { class: "dashboard-grid",
                    div { class: "main-panel",
                        div { class: "card dashboard-section-card", id: "dashboard-bots",
                            div { class: "card-header",
                                h3 { class: "card-title", "Bots" }
                                span { style: "color: var(--text-muted); font-size: 0.9rem;", "Create, start, stop, and inspect trading bots" }
                            }
                            if *loading.read() {
                                div { class: "loading", { t(language, "dashboard.loading_short") } }
                            } else if bots.read().is_empty() {
                                p { style: "color: var(--text-muted); margin: 0;", { t(language, "dashboard.no_bots") } }
                            } else {
                                for bot in bots.read().iter().cloned() {
                                    div {
                                        class: "bot-item",
                                        onclick: {
                                            let bot_id = bot.id.clone();
                                            let mut selected_bot_id = selected_bot_id.clone();
                                            move |_| selected_bot_id.set(Some(bot_id.clone()))
                                        },
                                        div { class: "bot-info",
                                            div { class: "bot-name", "{bot.name}" }
                                            div { class: "bot-symbol", "{bot.symbol} • {bot.broker.clone().unwrap_or_else(|| \"broker\".to_string())}" }
                                        }
                                        div { class: "bot-status",
                                            span { style: "margin-right: 0.75rem; color: var(--text-muted);",
                                                { if bot.simulation_mode { "Simulation" } else { "Live" } }
                                            }
                                            button {
                                                class: if bot.is_active { "btn btn-danger" } else { "btn btn-success" },
                                                onclick: {
                                                    let bot_id = bot.id.clone();
                                                    move |evt| {
                                                        evt.stop_propagation();
                                                        on_toggle_bot((bot_id.clone(), !bot.is_active));
                                                    }
                                                },
                                                { if bot.is_active { t(language, "bot.stop") } else { t(language, "bot.start") } }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "card dashboard-section-card", id: "dashboard-metrics",
                            div { class: "card-header",
                                h3 { class: "card-title", "Selected bot metrics" }
                                if let Some(status) = metrics_status.read().clone() {
                                    span { style: "color: var(--text-muted); font-size: 0.9rem;", "{status}" }
                                }
                            }
                            if let Some(bot) = selected_bot.as_ref() {
                                div { class: "stats-overview", style: "grid-template-columns: repeat(3, minmax(0, 1fr)); margin-bottom: 1rem;",
                                    { stat_card("PnL", format!("${:.2}", bot.profit.unwrap_or(0.0))) }
                                    { stat_card("Trades", bot.total_trades.unwrap_or(0).to_string()) }
                                    { stat_card("Win Rate", bot_win_rate(bot)) }
                                }
                            }
                            div { class: "indicator-grid",
                                { metric_tile("Price", market_data.read().price.map(|v| format!("${:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("RSI", indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("MACD", indicators.read().macd.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("EMA", indicators.read().ema.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("VWAP", indicators.read().vwap.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("Signal", indicators.read().recommendation.clone().unwrap_or_else(|| "--".to_string())) }
                            }
                        }

                        if *show_allowance.read() {
                            div { class: "card dashboard-section-card",
                                div { class: "card-header",
                                    h3 { class: "card-title", "On-chain allowance" }
                                }
                                p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Approve allowance for the trading smart contract before running a live on-chain bot." }
                                if let Some(bot) = selected_bot.as_ref() {
                                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem;", "Selected bot: {bot.name} • {bot.symbol} • {bot.broker.clone().unwrap_or_else(|| \"on-chain\".to_string())}" }
                                }
                                AllowanceApprovalCard { lang: language, referrer: None }
                            }
                        }

                        div { class: "card dashboard-section-card", id: "dashboard-automation",
                            div { class: "card-header",
                                h3 { class: "card-title", "Automation tools" }
                                span { style: "color: var(--text-muted); font-size: 0.9rem;", "Build strategies on top of your selected bot setup" }
                            }
                            LimitOrderFormCard {}
                            DCAFormCard {}
                            CopyTradingFormCard {}
                            SniperFormCard {}
                            PortfolioFormCard {}
                        }

                        div { class: "card dashboard-section-card", id: "dashboard-operations",
                            div { class: "card-header",
                                h3 { class: "card-title", "Operations workspace" }
                                span { style: "color: var(--text-muted); font-size: 0.9rem;", "Audit, lifecycle, credentials, risk, and reporting" }
                            }

                            div { style: "display: grid; gap: 1rem;",
                                div { class: "indicator",
                                    div { class: "indicator-label", style: "margin-bottom: 0.5rem;", "Audit events" }
                                    button { class: "btn btn-secondary", onclick: refresh_audit_action, "Refresh audit" }
                                    if let Some(status) = audit_status.read().clone() {
                                        div { class: "indicator-label", style: "margin-top: 0.4rem;", "{status}" }
                                    }
                                    for item in audit_events.read().iter().take(5) {
                                        div { class: "indicator-value", style: "margin-top: 0.35rem;", "{item.action} • {item.resource} • {item.created_at}" }
                                    }
                                }

                                div { class: "indicator",
                                    div { class: "indicator-label", style: "margin-bottom: 0.5rem;", "Order lifecycle" }
                                    input { class: "form-control", r#type: "text", placeholder: "Order ID", value: "{lifecycle_order_id.read()}", oninput: move |evt| lifecycle_order_id.set(evt.value()) }
                                    div { style: "margin-top: 0.5rem;",
                                        button { class: "btn btn-secondary", onclick: load_lifecycle_action, "Load lifecycle" }
                                    }
                                    if let Some(status) = lifecycle_status.read().clone() {
                                        div { class: "indicator-label", style: "margin-top: 0.4rem;", "{status}" }
                                    }
                                    for item in lifecycle_events.read().iter().take(5) {
                                        div { class: "indicator-value", style: "margin-top: 0.35rem;", "{item.status} • {item.created_at}" }
                                    }
                                }

                                if is_enterprise_user {
                                    div { class: "indicator",
                                        div { class: "indicator-label", style: "margin-bottom: 0.5rem;", "Credentials" }
                                        if let Some(status) = credential_status.read().clone() {
                                            div { class: "indicator-label", style: "margin: 0.35rem 0;", "{status}" }
                                        }
                                        div { class: "form-grid",
                                            input { class: "form-control", r#type: "text", placeholder: "Broker", value: "{credential_broker.read()}", oninput: move |evt| credential_broker.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Label", value: "{credential_label.read()}", oninput: move |evt| credential_label.set(evt.value()) }
                                            input { class: "form-control", r#type: "password", placeholder: "API key", value: "{credential_api_key.read()}", oninput: move |evt| credential_api_key.set(evt.value()) }
                                            input { class: "form-control", r#type: "password", placeholder: "Secret key", value: "{credential_secret_key.read()}", oninput: move |evt| credential_secret_key.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Passphrase", value: "{credential_passphrase.read()}", oninput: move |evt| credential_passphrase.set(evt.value()) }
                                        }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.5rem;",
                                            button { class: "btn btn-secondary", onclick: create_credential_action, "Create credential" }
                                            button { class: "btn btn-secondary", onclick: move |_| refresh_credentials(()), "Refresh credentials" }
                                        }
                                        for item in credentials.read().iter() {
                                            div { class: "indicator-value", style: "margin-top: 0.35rem;", "{item.label} • {item.broker} • {item.credential_id}" }
                                            if item.is_active {
                                                button {
                                                    class: "btn btn-danger",
                                                    style: "margin-top: 0.25rem;",
                                                    onclick: {
                                                        let credential_id = item.credential_id.clone();
                                                        move |_| revoke_credential_action(credential_id.clone())
                                                    },
                                                    "Revoke"
                                                }
                                            }
                                        }
                                        div { class: "form-grid", style: "margin-top: 0.75rem;",
                                            input { class: "form-control", r#type: "text", placeholder: "Credential ID", value: "{rotate_credential_id.read()}", oninput: move |evt| rotate_credential_id.set(evt.value()) }
                                            input { class: "form-control", r#type: "password", placeholder: "New API key", value: "{rotate_api_key.read()}", oninput: move |evt| rotate_api_key.set(evt.value()) }
                                            input { class: "form-control", r#type: "password", placeholder: "New secret key", value: "{rotate_secret_key.read()}", oninput: move |evt| rotate_secret_key.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "New passphrase", value: "{rotate_passphrase.read()}", oninput: move |evt| rotate_passphrase.set(evt.value()) }
                                        }
                                        button { class: "btn btn-secondary", style: "margin-top: 0.5rem;", onclick: rotate_credential_action, "Rotate credential" }
                                    }

                                    div { class: "indicator",
                                        div { class: "indicator-label", style: "margin-bottom: 0.5rem;", "Risk controls" }
                                        if let Some(status) = risk_status.read().clone() {
                                            div { class: "indicator-label", style: "margin: 0.35rem 0;", "{status}" }
                                        }
                                        div { class: "form-grid",
                                            input { class: "form-control", r#type: "text", placeholder: "Scope type", value: "{risk_scope_type.read()}", oninput: move |evt| risk_scope_type.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Scope ID", value: "{risk_scope_id.read()}", oninput: move |evt| risk_scope_id.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Org ID", value: "{risk_org_id.read()}", oninput: move |evt| risk_org_id.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max position size", value: "{risk_max_position_size.read()}", oninput: move |evt| risk_max_position_size.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max daily loss", value: "{risk_max_daily_loss.read()}", oninput: move |evt| risk_max_daily_loss.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max notional/order", value: "{risk_max_notional.read()}", oninput: move |evt| risk_max_notional.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max daily notional", value: "{risk_max_daily_notional.read()}", oninput: move |evt| risk_max_daily_notional.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max open orders", value: "{risk_max_open_orders.read()}", oninput: move |evt| risk_max_open_orders.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Max leverage", value: "{risk_max_leverage.read()}", oninput: move |evt| risk_max_leverage.set(evt.value()) }
                                            input { class: "form-control", r#type: "text", placeholder: "Allowed margin types", value: "{risk_allowed_margin_types.read()}", oninput: move |evt| risk_allowed_margin_types.set(evt.value()) }
                                        }
                                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.5rem; color: var(--text-muted);",
                                            input {
                                                r#type: "checkbox",
                                                checked: *risk_kill_switch.read(),
                                                onclick: move |_| {
                                                    let next = !*risk_kill_switch.peek();
                                                    risk_kill_switch.set(next);
                                                }
                                            }
                                            "Kill switch"
                                        }
                                        label { style: "display: flex; gap: 0.4rem; margin-top: 0.35rem; color: var(--text-muted);",
                                            input {
                                                r#type: "checkbox",
                                                checked: *risk_paused.read(),
                                                onclick: move |_| {
                                                    let next = !*risk_paused.peek();
                                                    risk_paused.set(next);
                                                }
                                            }
                                            "Pause trading"
                                        }
                                        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.5rem;",
                                            button { class: "btn btn-secondary", onclick: load_risk_limits_action, "Load limits" }
                                            button { class: "btn btn-secondary", onclick: save_risk_limits_action, "Save limits" }
                                        }
                                    }
                                }

                                div { class: "indicator",
                                    div { class: "indicator-label", style: "margin-bottom: 0.5rem;", "Bot reports" }
                                    if let Some(status) = report_status.read().clone() {
                                        div { class: "indicator-label", style: "margin: 0.35rem 0;", "{status}" }
                                    }
                                    input { class: "form-control", r#type: "text", placeholder: "Bot ID", value: "{report_bot_id.read()}", oninput: move |evt| report_bot_id.set(evt.value()) }
                                    div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.5rem;",
                                        button { class: "btn btn-secondary", onclick: fetch_report_action, "Preview report" }
                                        button { class: "btn btn-secondary", onclick: download_report_action, "Download CSV" }
                                    }
                                    if let Some(json) = report_json.read().clone() {
                                        textarea { class: "form-control", rows: "8", readonly: true, value: "{json}", style: "margin-top: 0.5rem;" }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "sidebar",
                        div { id: "dashboard-market",
                            MarketDataWidget {}
                        }

                        div { class: "card dashboard-section-card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Live price" }
                                if let Some(bot) = selected_bot.as_ref() {
                                    span { style: "color: var(--text-muted); font-size: 0.9rem;", "{bot.symbol}" }
                                }
                            }
                            CandleGraph {
                                pair: selected_bot.as_ref().map(|bot| bot.symbol.clone()).unwrap_or_else(|| "Market".to_string()),
                                timeframe: "1m".to_string(),
                                data: chart_data,
                                height: 260,
                            }
                        }

                        div { class: "card dashboard-section-card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Quick actions" }
                            }
                            div { style: "display: flex; flex-direction: column; gap: 0.6rem;",
                                a { class: "btn btn-primary-custom", href: format!("/{}/analytics", language.as_path()), "Open analytics" }
                                a { class: "btn btn-outline-custom", href: format!("/{}/business/request", language.as_path()), "Enterprise access" }
                                a { class: "btn btn-outline-custom", href: format!("/{}/affiliate", language.as_path()), "Affiliate tools" }
                            }
                        }

                        OrgPanel {}

                        div { class: "card dashboard-section-card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Supported brokers" }
                            }
                            for item in brokers.read().iter() {
                                div { class: "indicator",
                                    div { class: "indicator-label", "{item.name}" }
                                    div { class: "indicator-value", "{item.slug}" }
                                }
                            }
                        }

                        div { class: "card dashboard-section-card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Supported indicators" }
                            }
                            div { style: "display: grid; gap: 0.55rem;",
                                for item in indicator_catalog.iter() {
                                    div { class: "indicator",
                                        div { class: "indicator-label", "{item.name}" }
                                        div { class: "indicator-value", style: "font-size: 0.9rem;", "{item.category}" }
                                        div { class: "indicator-label", style: "color: var(--text-muted);", "{item.description}" }
                                    }
                                }
                            }
                        }

                        div { class: "card dashboard-section-card",
                            div { class: "card-header",
                                h3 { class: "card-title", "Live indicators" }
                            }
                            div { class: "indicator-grid",
                                { metric_tile("RSI", indicators.read().rsi.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("MACD", indicators.read().macd.map(|v| format!("{:.4}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("EMA", indicators.read().ema.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("VWAP", indicators.read().vwap.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("Buy strength", indicators.read().buy_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                                { metric_tile("Sell strength", indicators.read().sell_strength.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "--".to_string())) }
                            }
                        }

                        div { class: "card",
                            div { class: "card-header",
                                h3 { class: "card-title", { t(language, "dashboard.recent_trades") } }
                            }
                            if recent_trades.read().is_empty() {
                                div { class: "loading", { t(language, "dashboard.loading") } }
                            } else {
                                for item in recent_trades.read().iter() {
                                    div { class: "indicator",
                                        div { class: "indicator-value", "{item}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if *show_create_bot.read() {
                div { class: "upsell-overlay",
                    onclick: close_create,
                    div { class: "upsell-modal glass-card",
                        onclick: move |evt| evt.stop_propagation(),
                        button { class: "upsell-close", r#type: "button", onclick: close_create, "X" }
                        h3 { class: "upsell-title", "Create Trading Bot" }
                        p { class: "upsell-copy", "Create a regular or on-chain bot, then track its metrics and operations here." }
                        div { class: "indicator", style: "margin-bottom: 0.85rem;",
                            div { class: "indicator-label", "For live on-chain bots" }
                            div { class: "indicator-value", "Choose PancakeSwap or SushiSwap, disable simulation mode, submit the bot, then approve allowance in the dashboard before starting it." }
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

fn build_chart_data(selected_bot: &Option<Bot>, market_data: &MarketDataState) -> Vec<Candle> {
    let Some(bot) = selected_bot else {
        return Vec::new();
    };
    let Some(price) = market_data.price else {
        return Vec::new();
    };
    vec![Candle {
        time: bot.symbol.clone(),
        open: price,
        high: price,
        low: price,
        close: price,
        volume: market_data.volume.unwrap_or(0.0),
    }]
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
        5 => "Enterprise",
        _ => "Starter",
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

fn metric_tile(label: &'static str, value: String) -> Element {
    rsx! {
        div { class: "indicator",
            div { class: "indicator-label", "{label}" }
            div { class: "indicator-value", "{value}" }
        }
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
