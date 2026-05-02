#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct LimitOrderForm {
    pub bot_id: String,
    pub symbol: String,
    pub trigger_type: String,
    pub trigger_price: String,
    pub trigger_percentage: String,
    pub trigger_market_cap: String,
    pub side: String,
    pub quantity: String,
    pub max_slippage: String,
    pub expires_at: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct DCAForm {
    pub bot_id: String,
    pub symbol: String,
    pub interval_type: String,
    pub interval_value: String,
    pub amount_per_execution: String,
    pub total_budget: String,
    pub expires_at: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct CopyTradingForm {
    pub bot_id: String,
    pub source_bot_id: String,
    pub wallet_address: String,
    pub chain: String,
    pub copy_percentage: String,
    pub max_amount_per_trade: String,
    pub min_amount_per_trade: String,
    pub include_tokens: String,
    pub exclude_tokens: String,
    pub slippage_tolerance: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct SniperForm {
    pub bot_id: String,
    pub chain: String,
    pub dex: String,
    pub buy_amount: String,
    pub max_slippage: String,
    pub gas_price_multiplier: String,
    pub auto_sell: String,
    pub take_profit_percentage: String,
    pub stop_loss_percentage: String,
    pub trailing_stop_percentage: String,
    pub max_retries: String,
    pub retry_delay_ms: String,
    pub snipe_delay_ms: String,
    pub max_market_cap: String,
    pub min_liquidity: String,
    pub max_buy_tax: String,
    pub max_sell_tax: String,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct PortfolioSourceForm {
    pub source_type: String,
    pub source_id: String,
    pub chain: String,
    pub wallet_address: String,
    pub exchange_name: String,
    pub protocol_name: String,
    pub api_key: String,
    pub api_secret: String,
}

#[component]
pub fn LimitOrderFormCard() -> Element {
    let form = use_signal(LimitOrderForm::default);
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.5rem;", "Create Limit Order" }
            div { class: "form-grid",
                {field("Bot ID", form, |f, v| f.bot_id = v)}
                {field("Symbol", form, |f, v| f.symbol = v)}
                {field("Trigger Type", form, |f, v| f.trigger_type = v)}
                {field("Trigger Price", form, |f, v| f.trigger_price = v)}
                {field("Trigger %", form, |f, v| f.trigger_percentage = v)}
                {field("Trigger MCap", form, |f, v| f.trigger_market_cap = v)}
                {field("Side", form, |f, v| f.side = v)}
                {field("Quantity", form, |f, v| f.quantity = v)}
                {field("Max Slippage", form, |f, v| f.max_slippage = v)}
                {field("Expires At (ISO)", form, |f, v| f.expires_at = v)}
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
            }
        }
    }
}

#[component]
pub fn DCAFormCard() -> Element {
    let mut form = use_signal(|| DCAForm {
        symbol: "BTCUSDT".to_string(),
        interval_type: "hour".to_string(),
        interval_value: "24".to_string(),
        amount_per_execution: "50".to_string(),
        total_budget: "1000".to_string(),
        ..DCAForm::default()
    });
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();
    let status = use_signal(|| None::<String>);
    let submit = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let form = form.read().clone();
            let mut status = status.clone();
            spawn_local(async move {
                match create_dca_strategy(&form).await {
                    Ok(message) => status.set(Some(message)),
                    Err(err) => status.set(Some(err)),
                }
            });
        }
    };

    rsx! {
        div { class: "card", style: "margin-top: 1rem; padding: 1rem;",
            h3 { style: "color: var(--accent-green); margin: 0 0 0.4rem;", "Dollar-Cost Average (DCA)" }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                "Buy a fixed amount on a schedule until your total budget is exhausted. Pick the bot that should execute the buys, the symbol, and the cadence."
            }
            div { class: "form-grid",
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Bot ID" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Bot id (from sidebar)",
                        value: "{form.read().bot_id}",
                        oninput: move |evt| form.with_mut(|f| f.bot_id = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", "Which of your bots will run the schedule." }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Symbol" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "e.g. BTCUSDT",
                        value: "{form.read().symbol}",
                        oninput: move |evt| form.with_mut(|f| f.symbol = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Interval Type" }
                    select {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().interval_type}",
                        onchange: move |evt| form.with_mut(|f| f.interval_type = evt.value()),
                        option { value: "minute", "Minutes" }
                        option { value: "hour", "Hours" }
                        option { value: "day", "Days" }
                        option { value: "week", "Weeks" }
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Interval Value" }
                    input {
                        r#type: "number",
                        min: "1",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().interval_value}",
                        oninput: move |evt| form.with_mut(|f| f.interval_value = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", "How many of the chosen units between each buy. Default: every 24 hours." }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Amount per execution" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "USD per buy",
                        value: "{form.read().amount_per_execution}",
                        oninput: move |evt| form.with_mut(|f| f.amount_per_execution = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Total budget" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Stops once spent",
                        value: "{form.read().total_budget}",
                        oninput: move |evt| form.with_mut(|f| f.total_budget = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Expires at (optional)" }
                    input {
                        r#type: "datetime-local",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().expires_at}",
                        oninput: move |evt| form.with_mut(|f| f.expires_at = evt.value()),
                    }
                }
            }
            button {
                r#type: "button",
                class: "btn btn-primary",
                onclick: submit,
                "Create DCA Strategy"
            }
            if let Some(message) = &status.read().clone() {
                div { style: "margin-top: 0.5rem; color: var(--text-muted); font-size: 0.88rem;", "{message}" }
            }
            details { style: "margin-top: 0.85rem;",
                summary { style: "color: var(--accent-green); cursor: pointer; font-weight: 700;", "Show payload" }
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{preview()}"
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PublicCopySourceCard {
    #[serde(default)]
    pub bot_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub broker: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub simulation_mode: bool,
    #[serde(default)]
    pub total_trades: i32,
    #[serde(default)]
    pub winning_trades: i32,
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    pub win_rate: f64,
    #[serde(default, deserialize_with = "deserialize_decimal_to_f64")]
    pub profit: f64,
}

fn deserialize_decimal_to_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::Null => 0.0,
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    })
}

#[component]
pub fn CopyTradingFormCard() -> Element {
    let mut sources = use_signal(Vec::<PublicCopySourceCard>::new);
    let mut sources_status = use_signal(|| Option::<String>::None);
    let mut selected_source_id = use_signal(String::new);
    let mut copy_percentage = use_signal(|| "100".to_string());
    let mut max_per_trade = use_signal(|| "100".to_string());
    let mut min_per_trade = use_signal(|| "10".to_string());
    let mut slippage_tolerance = use_signal(|| "0.5".to_string());
    let mut broker_slug = use_signal(|| "binance_spot".to_string());
    let mut credential_id = use_signal(String::new);
    let mut api_key = use_signal(String::new);
    let mut api_secret = use_signal(String::new);
    let mut api_passphrase = use_signal(String::new);
    let mut follow_status = use_signal(|| Option::<String>::None);
    let mut follow_pending = use_signal(|| false);

    #[cfg(target_arch = "wasm32")]
    {
        use_effect({
            to_owned![sources, sources_status, selected_source_id];
            move || {
                spawn_local(async move {
                    sources_status.set(Some("Loading public copy sources...".to_string()));
                    match fetch_public_copy_sources().await {
                        Ok(items) => {
                            if let Some(first) = items.first() {
                                if selected_source_id.peek().is_empty() {
                                    selected_source_id.set(first.bot_id.clone());
                                }
                            }
                            sources_status.set(if items.is_empty() {
                                Some("No public copy sources are available right now.".to_string())
                            } else {
                                Some(format!("{} public sources loaded.", items.len()))
                            });
                            sources.set(items);
                        }
                        Err(err) => sources_status.set(Some(format!("Failed to load sources: {err}"))),
                    }
                });
            }
        });
    }

    let follow_one_click = {
        to_owned![
            sources,
            selected_source_id,
            copy_percentage,
            max_per_trade,
            min_per_trade,
            slippage_tolerance,
            broker_slug,
            credential_id,
            api_key,
            api_secret,
            api_passphrase,
            follow_status,
            follow_pending
        ];
        move |_| {
            #[cfg(target_arch = "wasm32")]
            {
                let id = selected_source_id.read().trim().to_string();
                if id.is_empty() {
                    follow_status.set(Some("Pick a copy-trading source first.".to_string()));
                    return;
                }
                let stored_credential = credential_id.read().trim().to_string();
                let inline_key = api_key.read().trim().to_string();
                let inline_secret = api_secret.read().trim().to_string();
                let inline_passphrase = api_passphrase.read().trim().to_string();
                if stored_credential.is_empty() && (inline_key.is_empty() || inline_secret.is_empty()) {
                    follow_status.set(Some(
                        "Enter your broker API key + secret (or pick a stored credential) to follow live."
                            .to_string(),
                    ));
                    return;
                }
                let broker = broker_slug.read().trim().to_string();
                let copy_percentage = copy_percentage.read().trim().to_string();
                let max_per_trade = max_per_trade.read().trim().to_string();
                let min_per_trade = min_per_trade.read().trim().to_string();
                let slippage_tolerance = slippage_tolerance.read().trim().to_string();
                let mut follow_status = follow_status.clone();
                let mut follow_pending = follow_pending.clone();
                follow_pending.set(true);
                follow_status.set(Some("Following copy-trading source...".to_string()));
                spawn_local(async move {
                    let body = serde_json::json!({
                        "source_bot_id": id,
                        "broker": broker,
                        "credential_id": optional_string(&stored_credential),
                        "api_key": optional_string(&inline_key),
                        "secret_key": optional_string(&inline_secret),
                        "passphrase": optional_string(&inline_passphrase),
                        "copy_percentage": copy_percentage,
                        "max_amount_per_trade": max_per_trade,
                        "min_amount_per_trade": min_per_trade,
                        "slippage_tolerance": slippage_tolerance,
                    });
                    let result = send_authed_json(
                        "POST",
                        &format!("/api/copy-trading/sources/{id}/follow"),
                        Some(body),
                    )
                    .await;
                    match result {
                        Ok(message) => follow_status.set(Some(message)),
                        Err(err) => follow_status.set(Some(err)),
                    }
                    follow_pending.set(false);
                });
                let _ = sources;
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (
                    sources.clone(),
                    selected_source_id.clone(),
                    copy_percentage.clone(),
                    max_per_trade.clone(),
                    min_per_trade.clone(),
                    slippage_tolerance.clone(),
                    broker_slug.clone(),
                    credential_id.clone(),
                    api_key.clone(),
                    api_secret.clone(),
                    api_passphrase.clone(),
                    follow_pending.clone(),
                );
                follow_status.set(Some("Copy trading is only supported in the web build.".to_string()));
            }
        }
    };

    let selected_id_value = selected_source_id.read().clone();

    rsx! {
        div { class: "card", style: "margin-top: 1rem; padding: 1rem;",
            h3 { style: "color: var(--accent-green); margin: 0 0 0.4rem;", "Copy a public trading bot" }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                "Pick one of the public sources below, paste your exchange API key, and we will mirror its trades on your account. Stored credentials are reused if you already added them under Operations \u{2192} Credentials."
            }
            if let Some(msg) = sources_status.read().clone() {
                div { style: "color: var(--text-muted); font-size: 0.82rem; margin-bottom: 0.65rem;", "{msg}" }
            }
            div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.65rem; margin-bottom: 1rem;",
                for source in sources.read().iter() {
                    {
                        let is_selected = selected_id_value == source.bot_id;
                        let bot_id = source.bot_id.clone();
                        let mut selected_source_id = selected_source_id.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                style: format!(
                                    "text-align: left; padding: 0.85rem; border-radius: 14px; border: 1px solid {}; background: {}; color: var(--text-light); cursor: pointer;",
                                    if is_selected { "rgba(74, 222, 128, 0.78)" } else { "rgba(255,255,255,0.08)" },
                                    if is_selected { "linear-gradient(160deg, rgba(0,125,86,0.4), rgba(0,70,55,0.32))" } else { "rgba(255,255,255,0.02)" }
                                ),
                                onclick: move |_| selected_source_id.set(bot_id.clone()),
                                div { style: "font-weight: 800; margin-bottom: 0.2rem;", "{source.name}" }
                                div { style: "color: rgba(148,163,184,0.78); font-size: 0.82rem; margin-bottom: 0.45rem;", "{source.symbol} \u{00b7} {source.broker}" }
                                div { style: "color: var(--text-muted); font-size: 0.82rem; line-height: 1.45; margin-bottom: 0.55rem;", "{source.description}" }
                                div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap; font-size: 0.75rem;",
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "Win {source.win_rate:.1}%" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "Trades {source.total_trades}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "P&L ${source.profit:.2}" }
                                    if source.simulation_mode {
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(96,165,250,0.18); color: #cfe0ff;", "SIM" }
                                    } else {
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(74,222,128,0.18); color: #cffadc;", "LIVE" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "form-grid", style: "margin-bottom: 0.85rem;",
                {field_select_broker(broker_slug)}
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Stored credential id (optional)" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Use existing key from Operations \u{2192} Credentials",
                        value: "{credential_id.read()}",
                        oninput: move |evt| credential_id.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "API Key" }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Your broker API key",
                        value: "{api_key.read()}",
                        oninput: move |evt| api_key.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "API Secret" }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Your broker API secret",
                        value: "{api_secret.read()}",
                        oninput: move |evt| api_secret.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Passphrase (Coinbase / KuCoin only)" }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Optional",
                        value: "{api_passphrase.read()}",
                        oninput: move |evt| api_passphrase.set(evt.value()),
                    }
                }
                {field_pct("Copy %", "How much of your balance per trade", copy_percentage)}
                {field_pct("Max per trade ($)", "Hard cap per copied trade", max_per_trade)}
                {field_pct("Min per trade ($)", "Skip trades smaller than this", min_per_trade)}
                {field_pct("Slippage tolerance %", "Cancel if slippage exceeds this", slippage_tolerance)}
            }
            div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; align-items: center;",
                button {
                    r#type: "button",
                    class: "btn btn-primary",
                    disabled: *follow_pending.read(),
                    onclick: follow_one_click,
                    if *follow_pending.read() { "Following..." } else { "Follow with one click" }
                }
                small { style: "color: var(--text-muted);", "Tip: simulation-mode sources can be followed without an API key — the engine will paper-trade them." }
            }
            if let Some(message) = follow_status.read().clone() {
                div { style: "margin-top: 0.65rem; padding: 0.65rem 0.8rem; border-radius: 12px; background: rgba(255,255,255,0.04); color: var(--text-light); font-size: 0.88rem;",
                    "{message}"
                }
            }
        }
    }
}

fn field_pct(label: &'static str, hint: &'static str, mut signal: Signal<String>) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{signal.read()}",
                oninput: move |evt| signal.set(evt.value()),
            }
            small { style: "color: var(--text-muted); font-size: 0.78rem;", "{hint}" }
        }
    }
}

fn field_select_broker(mut signal: Signal<String>) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Broker" }
            select {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{signal.read()}",
                onchange: move |evt| signal.set(evt.value()),
                option { value: "binance_spot", "Binance Spot" }
                option { value: "binance_futures", "Binance Futures" }
                option { value: "kraken", "Kraken" }
                option { value: "kraken_futures", "Kraken Futures" }
                option { value: "coinbase", "Coinbase" }
                option { value: "kucoin", "KuCoin" }
                option { value: "coinex", "CoinEx" }
            }
            small { style: "color: var(--text-muted); font-size: 0.78rem;", "Where the trades will be executed on your account." }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_public_copy_sources() -> Result<Vec<PublicCopySourceCard>, String> {
    let text = grpc_text("GET", "/api/copy-trading/sources", None).await?;
    serde_json::from_str(&text).map_err(|err| format!("Could not parse copy sources: {err}"))
}

#[component]
pub fn SniperFormCard() -> Element {
    let mut form = use_signal(|| SniperForm {
        chain: "ethereum".to_string(),
        dex: "uniswap_v3".to_string(),
        buy_amount: "0.05".to_string(),
        max_slippage: "0.05".to_string(),
        gas_price_multiplier: "1.2".to_string(),
        auto_sell: "true".to_string(),
        take_profit_percentage: "0.5".to_string(),
        stop_loss_percentage: "0.2".to_string(),
        trailing_stop_percentage: "0.1".to_string(),
        max_retries: "3".to_string(),
        retry_delay_ms: "1500".to_string(),
        snipe_delay_ms: "0".to_string(),
        max_buy_tax: "0.1".to_string(),
        max_sell_tax: "0.1".to_string(),
        min_liquidity: "10000".to_string(),
        ..SniperForm::default()
    });
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();
    let status = use_signal(|| None::<String>);
    let submit = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let form = form.read().clone();
            let mut status = status.clone();
            spawn_local(async move {
                match create_sniper_config(&form).await {
                    Ok(message) => status.set(Some(message)),
                    Err(err) => status.set(Some(err)),
                }
            });
        }
    };

    rsx! {
        div { class: "card", style: "margin-top: 1rem; padding: 1rem;",
            h3 { style: "color: var(--accent-green); margin: 0 0 0.4rem;", "Sniper bot — new on-chain launches" }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                "Auto-buy newly launched tokens that pass safety filters (taxes, liquidity, market cap), then auto-sell on take-profit, stop-loss, or trailing stop."
            }
            div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Required" }
            div { class: "form-grid", style: "margin-bottom: 0.95rem;",
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Bot ID" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Bot id (from sidebar)",
                        value: "{form.read().bot_id}",
                        oninput: move |evt| form.with_mut(|f| f.bot_id = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Chain" }
                    select {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().chain}",
                        onchange: move |evt| form.with_mut(|f| f.chain = evt.value()),
                        option { value: "ethereum", "Ethereum" }
                        option { value: "bsc", "BNB Chain" }
                        option { value: "polygon", "Polygon" }
                        option { value: "base", "Base" }
                        option { value: "arbitrum", "Arbitrum" }
                        option { value: "optimism", "Optimism" }
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "DEX" }
                    select {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().dex}",
                        onchange: move |evt| form.with_mut(|f| f.dex = evt.value()),
                        option { value: "uniswap_v2", "Uniswap V2" }
                        option { value: "uniswap_v3", "Uniswap V3" }
                        option { value: "pancakeswap", "PancakeSwap" }
                        option { value: "sushiswap", "SushiSwap" }
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Buy amount" }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "Native token amount, e.g. 0.05",
                        value: "{form.read().buy_amount}",
                        oninput: move |evt| form.with_mut(|f| f.buy_amount = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", "How much of the chain's native token (ETH, BNB, MATIC, ...) to spend per snipe." }
                }
            }
            div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", "Exit rules" }
            div { class: "form-grid", style: "margin-bottom: 0.95rem;",
                div { class: "form-group",
                    label { class: "bot-form-checkbox-row", style: "display: flex; gap: 0.45rem; align-items: center;",
                        input {
                            r#type: "checkbox",
                            checked: form.read().auto_sell.eq_ignore_ascii_case("true"),
                            onchange: move |_| form.with_mut(|f| {
                                f.auto_sell = if f.auto_sell.eq_ignore_ascii_case("true") { "false".to_string() } else { "true".to_string() };
                            })
                        }
                        span { "Auto-sell on TP / SL / trailing" }
                    }
                }
                {field_sniper("Take Profit (e.g. 0.5 = +50%)", form, |f, v| f.take_profit_percentage = v)}
                {field_sniper("Stop Loss (e.g. 0.2 = -20%)", form, |f, v| f.stop_loss_percentage = v)}
                {field_sniper("Trailing Stop (e.g. 0.1 = 10%)", form, |f, v| f.trailing_stop_percentage = v)}
            }
            details {
                summary { style: "color: var(--accent-green); cursor: pointer; font-weight: 700; margin-bottom: 0.55rem;", "Advanced safety + execution filters" }
                div { class: "form-grid",
                    {field_sniper("Max Slippage", form, |f, v| f.max_slippage = v)}
                    {field_sniper("Gas Price Multiplier", form, |f, v| f.gas_price_multiplier = v)}
                    {field_sniper("Max Retries", form, |f, v| f.max_retries = v)}
                    {field_sniper("Retry Delay (ms)", form, |f, v| f.retry_delay_ms = v)}
                    {field_sniper("Snipe Delay (ms)", form, |f, v| f.snipe_delay_ms = v)}
                    {field_sniper("Max Market Cap (USD)", form, |f, v| f.max_market_cap = v)}
                    {field_sniper("Min Liquidity (USD)", form, |f, v| f.min_liquidity = v)}
                    {field_sniper("Max Buy Tax (e.g. 0.1)", form, |f, v| f.max_buy_tax = v)}
                    {field_sniper("Max Sell Tax (e.g. 0.1)", form, |f, v| f.max_sell_tax = v)}
                }
            }
            button {
                r#type: "button",
                class: "btn btn-primary",
                style: "margin-top: 0.85rem;",
                onclick: submit,
                "Create Sniper Config"
            }
            if let Some(message) = &status.read().clone() {
                div { style: "margin-top: 0.5rem; color: var(--text-muted); font-size: 0.88rem;", "{message}" }
            }
            details { style: "margin-top: 0.85rem;",
                summary { style: "color: var(--accent-green); cursor: pointer; font-weight: 700;", "Show payload" }
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{preview()}"
                }
            }
        }
    }
}

#[component]
pub fn PortfolioFormCard() -> Element {
    let form = use_signal(PortfolioSourceForm::default);
    let status = use_signal(|| None::<String>);
    let summary = use_signal(|| None::<String>);
    let holdings = use_signal(|| None::<String>);
    let onchain_positions = use_signal(|| None::<String>);
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();

    let add_source = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let form = form.read().clone();
            let mut status = status.clone();
            spawn_local(async move {
                match add_portfolio_source(&form).await {
                    Ok(message) => status.set(Some(message)),
                    Err(err) => status.set(Some(err)),
                }
            });
        }
    };

    let sync = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let mut status = status.clone();
            spawn_local(async move {
                match sync_portfolio().await {
                    Ok(message) => status.set(Some(message)),
                    Err(err) => status.set(Some(err)),
                }
            });
        }
    };

    let load_summary = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let mut summary = summary.clone();
            spawn_local(async move {
                match fetch_portfolio_summary().await {
                    Ok(value) => summary.set(Some(value)),
                    Err(err) => summary.set(Some(err)),
                }
            });
        }
    };

    let load_holdings = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let mut holdings = holdings.clone();
            spawn_local(async move {
                match fetch_portfolio_holdings().await {
                    Ok(value) => holdings.set(Some(value)),
                    Err(err) => holdings.set(Some(err)),
                }
            });
        }
    };

    let load_onchain = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let mut onchain_positions = onchain_positions.clone();
            spawn_local(async move {
                match fetch_onchain_investments().await {
                    Ok(value) => onchain_positions.set(Some(value)),
                    Err(err) => onchain_positions.set(Some(err)),
                }
            });
        }
    };

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.5rem;", "Portfolio Sources" }
            div { class: "form-grid",
                {field_portfolio("Source Type", form, |f, v| f.source_type = v)}
                {field_portfolio("Source ID", form, |f, v| f.source_id = v)}
                {field_portfolio_chain(form)}
                {field_portfolio("Wallet Address", form, |f, v| f.wallet_address = v)}
                {field_portfolio("Exchange Name", form, |f, v| f.exchange_name = v)}
                {field_portfolio_protocol(form)}
                {field_portfolio("API Key", form, |f, v| f.api_key = v)}
                {field_portfolio("API Secret", form, |f, v| f.api_secret = v)}
            }
            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                button { r#type: "button", class: "btn btn-primary", onclick: add_source, "Add Source" }
                button { r#type: "button", class: "btn btn-secondary", onclick: sync, "Sync Portfolio" }
                button { r#type: "button", class: "btn btn-secondary", onclick: load_summary, "Load Summary" }
                button { r#type: "button", class: "btn btn-secondary", onclick: load_holdings, "Load Holdings" }
                button { r#type: "button", class: "btn btn-secondary", onclick: load_onchain, "Load On-chain Investments" }
            }
            if let Some(message) = &status.read().clone() {
                div { class: "indicator-label", style: "margin-top: 0.5rem; color: var(--text-muted);", "{message}" }
            }
            if let Some(value) = &summary.read().clone() {
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{value}"
                }
            }
            if let Some(value) = &holdings.read().clone() {
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{value}"
                }
            }
            if let Some(value) = &onchain_positions.read().clone() {
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{value}"
                }
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
            }
        }
    }
}

fn field<F: Fn(&mut LimitOrderForm, String) + 'static>(
    label: &str,
    mut form: Signal<LimitOrderForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value_for(label, &form.read())}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
    }
}

fn value_for(label: &str, form: &LimitOrderForm) -> String {
    match label {
        "Bot ID" => form.bot_id.clone(),
        "Symbol" => form.symbol.clone(),
        "Trigger Type" => form.trigger_type.clone(),
        "Trigger Price" => form.trigger_price.clone(),
        "Trigger %" => form.trigger_percentage.clone(),
        "Trigger MCap" => form.trigger_market_cap.clone(),
        "Side" => form.side.clone(),
        "Quantity" => form.quantity.clone(),
        "Max Slippage" => form.max_slippage.clone(),
        "Expires At (ISO)" => form.expires_at.clone(),
        _ => String::new(),
    }
}

fn field_dca<F: Fn(&mut DCAForm, String) + 'static>(
    label: &str,
    mut form: Signal<DCAForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value_for_dca(label, &form.read())}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
    }
}

fn value_for_dca(label: &str, form: &DCAForm) -> String {
    match label {
        "Bot ID" => form.bot_id.clone(),
        "Symbol" => form.symbol.clone(),
        "Interval Type" => form.interval_type.clone(),
        "Interval Value" => form.interval_value.clone(),
        "Amount/Exec" => form.amount_per_execution.clone(),
        "Total Budget" => form.total_budget.clone(),
        "Expires At (ISO)" => form.expires_at.clone(),
        _ => String::new(),
    }
}

fn field_copy<F: Fn(&mut CopyTradingForm, String) + 'static>(
    label: &str,
    mut form: Signal<CopyTradingForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value_for_copy(label, &form.read())}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
    }
}

fn value_for_copy(label: &str, form: &CopyTradingForm) -> String {
    match label {
        "Follower Bot ID" => form.bot_id.clone(),
        "Source Bot ID" => form.source_bot_id.clone(),
        "Wallet Address" => form.wallet_address.clone(),
        "Chain" => form.chain.clone(),
        "Copy %" => form.copy_percentage.clone(),
        "Max Amount/Trade" => form.max_amount_per_trade.clone(),
        "Min Amount/Trade" => form.min_amount_per_trade.clone(),
        "Include Tokens (csv)" => form.include_tokens.clone(),
        "Exclude Tokens (csv)" => form.exclude_tokens.clone(),
        "Slippage Tolerance" => form.slippage_tolerance.clone(),
        _ => String::new(),
    }
}

fn field_sniper<F: Fn(&mut SniperForm, String) + 'static>(
    label: &str,
    mut form: Signal<SniperForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value_for_sniper(label, &form.read())}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
    }
}

fn value_for_sniper(label: &str, form: &SniperForm) -> String {
    match label {
        "Bot ID" => form.bot_id.clone(),
        "Chain" => form.chain.clone(),
        "Dex" => form.dex.clone(),
        "Buy Amount" => form.buy_amount.clone(),
        "Max Slippage" => form.max_slippage.clone(),
        "Gas Price Multiplier" => form.gas_price_multiplier.clone(),
        "Auto Sell (true/false)" => form.auto_sell.clone(),
        "Take Profit %" => form.take_profit_percentage.clone(),
        "Stop Loss %" => form.stop_loss_percentage.clone(),
        "Trailing Stop %" => form.trailing_stop_percentage.clone(),
        "Max Retries" => form.max_retries.clone(),
        "Retry Delay (ms)" => form.retry_delay_ms.clone(),
        "Snipe Delay (ms)" => form.snipe_delay_ms.clone(),
        "Max Market Cap" => form.max_market_cap.clone(),
        "Min Liquidity" => form.min_liquidity.clone(),
        "Max Buy Tax" => form.max_buy_tax.clone(),
        "Max Sell Tax" => form.max_sell_tax.clone(),
        _ => String::new(),
    }
}

fn field_portfolio<F: Fn(&mut PortfolioSourceForm, String) + 'static>(
    label: &str,
    mut form: Signal<PortfolioSourceForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value_for_portfolio(label, &form.read())}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
    }
}

fn value_for_portfolio(label: &str, form: &PortfolioSourceForm) -> String {
    match label {
        "Source Type" => form.source_type.clone(),
        "Source ID" => form.source_id.clone(),
        "Chain" => form.chain.clone(),
        "Wallet Address" => form.wallet_address.clone(),
        "Exchange Name" => form.exchange_name.clone(),
        "Protocol Name" => form.protocol_name.clone(),
        "API Key" => form.api_key.clone(),
        "API Secret" => form.api_secret.clone(),
        _ => String::new(),
    }
}

fn field_portfolio_chain(mut form: Signal<PortfolioSourceForm>) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Chain" }
            select {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{form.read().chain}",
                onchange: move |evt| form.with_mut(|f| f.chain = evt.value()),
                option { value: "", "Auto Detect" }
                option { value: "ethereum", "Ethereum" }
                option { value: "polygon", "Polygon" }
                option { value: "arbitrum", "Arbitrum" }
                option { value: "optimism", "Optimism" }
                option { value: "base", "Base" }
                option { value: "bsc", "BNB Chain" }
            }
        }
    }
}

fn field_portfolio_protocol(mut form: Signal<PortfolioSourceForm>) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Protocol Name" }
            select {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{form.read().protocol_name}",
                onchange: move |evt| form.with_mut(|f| f.protocol_name = evt.value()),
                option { value: "", "Auto / from source" }
                option { value: "all", "All Supported" }
                option { value: "aave", "Aave" }
                option { value: "spark", "Spark" }
                option { value: "compound", "Compound" }
                option { value: "venus", "Venus" }
                option { value: "uniswap", "Uniswap V3" }
                option { value: "sushi", "SushiSwap LP (V2 pair)" }
                option { value: "pancake", "PancakeSwap LP (V2 pair)" }
                option { value: "quickswap", "QuickSwap LP (V2 pair)" }
                option { value: "radiant", "Radiant (requires env address)" }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_i32(field: &str, value: &str) -> Result<i32, String> {
    value.trim().parse::<i32>().map_err(|_| format!("Invalid {field}"))
}

#[cfg(target_arch = "wasm32")]
fn parse_bool(field: &str, value: &str) -> Result<bool, String> {
    value.trim().parse::<bool>().map_err(|_| format!("Invalid {field}"))
}

#[cfg(target_arch = "wasm32")]
fn optional_string(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
fn validate_resource_id(field: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.len() < 8 || trimmed.len() > 128 {
        return Err(format!("Invalid {field}"));
    }
    if !trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(format!("Invalid {field}"));
    }
    Ok(trimmed.to_string())
}

#[cfg(target_arch = "wasm32")]
async fn send_authed_json(
    method: &str,
    url: &str,
    body: Option<Value>,
) -> Result<String, String> {
    let payload = body.map(|value| value.to_string());
    let text = grpc_text(method, url, payload).await?;
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        if let Some(msg) = value.get("message").and_then(|m| m.as_str()) {
            return Ok(msg.to_string());
        }
    }
    Ok(text)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_authed_json(url: &str) -> Result<String, String> {
    let text = grpc_text("GET", url, None).await?;
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        return Ok(serde_json::to_string_pretty(&value).unwrap_or(text));
    }
    Ok(text)
}

#[cfg(target_arch = "wasm32")]
async fn create_dca_strategy(form: &DCAForm) -> Result<String, String> {
    let interval_value = parse_i32("interval_value", &form.interval_value)?;
    let bot_id = validate_resource_id("bot_id", &form.bot_id)?;
    let body = serde_json::json!({
        "bot_id": bot_id,
        "symbol": form.symbol,
        "interval_type": form.interval_type,
        "interval_value": interval_value,
        "amount_per_execution": form.amount_per_execution,
        "total_budget": form.total_budget,
        "expires_at": optional_string(&form.expires_at),
    });
    send_authed_json("POST", "/api/dca", Some(body)).await
}

#[cfg(target_arch = "wasm32")]
async fn create_copy_trading_config(form: &CopyTradingForm) -> Result<String, String> {
    let bot_id = validate_resource_id("bot_id", &form.bot_id)?;
    let source_bot_id = optional_string(&form.source_bot_id)
        .map(|value| validate_resource_id("source_bot_id", &value))
        .transpose()?;
    let body = serde_json::json!({
        "bot_id": bot_id,
        "source_bot_id": source_bot_id,
        "wallet_address": optional_string(&form.wallet_address),
        "chain": optional_string(&form.chain),
        "copy_percentage": form.copy_percentage,
        "max_amount_per_trade": form.max_amount_per_trade,
        "min_amount_per_trade": form.min_amount_per_trade,
        "include_tokens": optional_string(&form.include_tokens),
        "exclude_tokens": optional_string(&form.exclude_tokens),
        "slippage_tolerance": form.slippage_tolerance,
    });
    send_authed_json("POST", "/api/copy-trading", Some(body)).await
}

#[cfg(target_arch = "wasm32")]
async fn create_sniper_config(form: &SniperForm) -> Result<String, String> {
    let auto_sell = parse_bool("auto_sell", &form.auto_sell)?;
    let bot_id = validate_resource_id("bot_id", &form.bot_id)?;
    let body = serde_json::json!({
        "bot_id": bot_id,
        "chain": form.chain,
        "dex": form.dex,
        "buy_amount": form.buy_amount,
        "max_slippage": form.max_slippage,
        "gas_price_multiplier": form.gas_price_multiplier,
        "auto_sell": auto_sell,
        "take_profit_percentage": optional_string(&form.take_profit_percentage),
        "stop_loss_percentage": optional_string(&form.stop_loss_percentage),
        "trailing_stop_percentage": optional_string(&form.trailing_stop_percentage),
        "max_retries": optional_string(&form.max_retries).and_then(|v| v.parse::<i32>().ok()),
        "retry_delay_ms": optional_string(&form.retry_delay_ms).and_then(|v| v.parse::<i32>().ok()),
        "snipe_delay_ms": optional_string(&form.snipe_delay_ms).and_then(|v| v.parse::<i32>().ok()),
        "max_market_cap": optional_string(&form.max_market_cap),
        "min_liquidity": form.min_liquidity,
        "max_buy_tax": form.max_buy_tax,
        "max_sell_tax": form.max_sell_tax,
    });
    send_authed_json("POST", "/api/sniper", Some(body)).await
}

#[cfg(target_arch = "wasm32")]
async fn add_portfolio_source(form: &PortfolioSourceForm) -> Result<String, String> {
    let body = serde_json::json!({
        "source_type": form.source_type,
        "source_id": form.source_id,
        "chain": optional_string(&form.chain),
        "wallet_address": optional_string(&form.wallet_address),
        "exchange_name": optional_string(&form.exchange_name),
        "protocol_name": optional_string(&form.protocol_name),
        "api_key": optional_string(&form.api_key),
        "api_secret": optional_string(&form.api_secret),
    });
    send_authed_json("POST", "/api/portfolio/sources", Some(body)).await
}

#[cfg(target_arch = "wasm32")]
async fn sync_portfolio() -> Result<String, String> {
    send_authed_json("POST", "/api/portfolio/sync", None).await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_portfolio_summary() -> Result<String, String> {
    fetch_authed_json("/api/portfolio").await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_portfolio_holdings() -> Result<String, String> {
    fetch_authed_json("/api/portfolio/holdings").await
}

#[cfg(target_arch = "wasm32")]
async fn fetch_onchain_investments() -> Result<String, String> {
    fetch_authed_json("/api/portfolio/onchain/investments").await
}
