use dioxus::prelude::*;
use crate::i18n::{t, Language};
use serde::{Serialize, Deserialize};
use std::collections::BTreeMap;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

#[derive(Clone, Debug, PartialEq)]
pub struct StoredCredentialOption {
    pub credential_id: String,
    pub broker: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SupportedBrokerOption {
    pub slug: String,
    pub label: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BotFormState {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub watchlist: String,
    pub quantity: String,
    pub position_sizing_mode: String,
    pub balance_allocation_pct: String,
    pub risk_per_trade_pct: String,
    pub leverage: String,
    pub margin_type: String,
    pub position_side: String,
    pub timeframe: String,
    pub sensitivity_buy: String,
    pub sensitivity_sell: String,
    pub threshold: String,
    pub stop_loss_partial: String,
    pub stop_loss_lower_half_average: String,
    pub stop_loss_last: String,
    pub stop_loss_trailing_start: String,
    pub stop_loss_trailing_end: String,
    pub take_profit_partial: String,
    pub take_profit_lower_half_average: String,
    pub take_profit_last: String,
    pub take_profit_trailing_start: String,
    pub take_profit_trailing_end: String,
    pub ema_short_period: String,
    pub ema_long_period: String,
    pub bollinger_period: String,
    pub signal_period: String,
    pub tenkan_period: String,
    pub kijun_period: String,
    pub senkou_span_b_period: String,
    pub chikou_span_period: String,
    pub ema_exponent: String,
    pub bollinger_exponent: String,
    pub macd_exponent: String,
    pub rsi_exponent: String,
    pub vwap_exponent: String,
    pub ichimoku_exponent: String,
    pub selling_exponent: String,
    pub indicator_config: String,
    pub only_best_signal: bool,
    pub is_minimal: bool,
    pub simulation_mode: bool,
    pub strategy_id: String,
    pub org_id: String,
    pub credential_id: String,
    pub api_key: String,
    pub secret_key: String,
    pub passphrase: String,
}

impl Default for BotFormState {
    fn default() -> Self {
        Self {
            name: String::new(),
            broker: String::new(),
            symbol: String::new(),
            watchlist: String::new(),
            quantity: String::new(),
            position_sizing_mode: "fixed_quantity".to_string(),
            balance_allocation_pct: String::new(),
            risk_per_trade_pct: String::new(),
            leverage: String::new(),
            margin_type: String::new(),
            position_side: String::new(),
            timeframe: "1m".to_string(),
            sensitivity_buy: "1.0".to_string(),
            sensitivity_sell: "1.0".to_string(),
            threshold: "0.95".to_string(),
            stop_loss_partial: "0.05".to_string(),
            stop_loss_lower_half_average: "0.05".to_string(),
            stop_loss_last: "0.05".to_string(),
            stop_loss_trailing_start: "0.02".to_string(),
            stop_loss_trailing_end: "0.01".to_string(),
            take_profit_partial: "0.1".to_string(),
            take_profit_lower_half_average: "0.15".to_string(),
            take_profit_last: "0.2".to_string(),
            take_profit_trailing_start: "0.05".to_string(),
            take_profit_trailing_end: "0.03".to_string(),
            ema_short_period: "200".to_string(),
            ema_long_period: "1000".to_string(),
            bollinger_period: "250".to_string(),
            signal_period: "9".to_string(),
            tenkan_period: "9".to_string(),
            kijun_period: "26".to_string(),
            senkou_span_b_period: "52".to_string(),
            chikou_span_period: "26".to_string(),
            ema_exponent: "1.0".to_string(),
            bollinger_exponent: "1.15".to_string(),
            macd_exponent: "1.25".to_string(),
            rsi_exponent: "1.15".to_string(),
            vwap_exponent: "3.0".to_string(),
            ichimoku_exponent: "1.5".to_string(),
            selling_exponent: "2.5".to_string(),
            indicator_config: String::new(),
            only_best_signal: false,
            is_minimal: false,
            simulation_mode: true,
            strategy_id: String::new(),
            org_id: String::new(),
            credential_id: String::new(),
            api_key: String::new(),
            secret_key: String::new(),
            passphrase: String::new(),
        }
    }
}

#[component]
pub fn BotForm(
    on_created: EventHandler<String>,
    #[props(default = Vec::<StoredCredentialOption>::new())] credentials: Vec<StoredCredentialOption>,
    #[props(default = Vec::<SupportedBrokerOption>::new())] brokers: Vec<SupportedBrokerOption>,
) -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
    let mut form = use_signal(BotFormState::default);
    let mut status = use_signal(|| Option::<String>::None);
    let is_submitting = use_signal(|| false);
    let form_state = form.read();
    let as_json = || {
        let mut preview = form.read().clone();
        if !preview.api_key.is_empty() {
            preview.api_key = "<redacted>".to_string();
        }
        if !preview.secret_key.is_empty() {
            preview.secret_key = "<redacted>".to_string();
        }
        if !preview.passphrase.is_empty() {
            preview.passphrase = "<redacted>".to_string();
        }
        serde_json::to_string_pretty(&preview).unwrap_or_default()
    };
    let indicator_valid = || {
        let binding = form.read();
        let raw = binding.indicator_config.trim();
        raw.is_empty() || serde_json::from_str::<serde_json::Value>(raw).is_ok()
    };
    let mut validation_errors = Vec::new();
    let mut field_errors: BTreeMap<&'static str, String> = BTreeMap::new();
    let name = form_state.name.trim().to_string();
    let broker = form_state.broker.trim().to_string();
    let symbol = form_state.symbol.trim().to_string();
    let broker_requires_keys = broker_requires_credentials(&broker);
    let has_stored_credential = !form_state.credential_id.trim().is_empty();
    let has_inline_credentials =
        !form_state.api_key.trim().is_empty() && !form_state.secret_key.trim().is_empty();
    if name.is_empty() {
        let msg = "Name is required.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Name", msg);
    }
    if broker.is_empty() {
        let msg = "Broker is required.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Broker", msg);
    }
    if symbol.is_empty() {
        let msg = "Symbol is required.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Symbol", msg);
    }
    if form_state.quantity.trim().is_empty() {
        let msg = "Quantity is required.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Quantity", msg);
    }
    let position_sizing_mode = if form_state.position_sizing_mode.trim().is_empty() {
        "fixed_quantity".to_string()
    } else {
        form_state.position_sizing_mode.trim().to_string()
    };
    if !matches!(
        position_sizing_mode.as_str(),
        "fixed_quantity" | "percent_of_equity" | "risk_per_trade"
    ) {
        let msg = "Position sizing mode must be fixed_quantity, percent_of_equity, or risk_per_trade.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Position Sizing Mode", msg);
    }
    if !indicator_valid() {
        let msg = "Indicator config must be valid JSON or empty.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Indicator Config (JSON)", msg);
    }
    let mut validate_non_negative = |label: &'static str, raw: &str, errors: &mut Vec<String>| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        match trimmed.parse::<f64>() {
            Ok(v) if v >= 0.0 => {}
            _ => {
                let msg = format!("{label} must be a non-negative number.");
                errors.push(msg.clone());
                field_errors.insert(label, msg);
            }
        }
    };
    validate_non_negative("Quantity", &form_state.quantity, &mut validation_errors);
    validate_non_negative("Leverage", &form_state.leverage, &mut validation_errors);
    validate_non_negative("Sensitivity Buy", &form_state.sensitivity_buy, &mut validation_errors);
    validate_non_negative("Sensitivity Sell", &form_state.sensitivity_sell, &mut validation_errors);
    validate_non_negative("Threshold", &form_state.threshold, &mut validation_errors);
    validate_non_negative("Balance Allocation %", &form_state.balance_allocation_pct, &mut validation_errors);
    validate_non_negative("Risk Per Trade %", &form_state.risk_per_trade_pct, &mut validation_errors);
    validate_non_negative("Stop Loss Partial", &form_state.stop_loss_partial, &mut validation_errors);
    validate_non_negative("Stop Loss Lower Half Average", &form_state.stop_loss_lower_half_average, &mut validation_errors);
    validate_non_negative("Stop Loss Last", &form_state.stop_loss_last, &mut validation_errors);
    validate_non_negative("Stop Loss Trailing Start", &form_state.stop_loss_trailing_start, &mut validation_errors);
    validate_non_negative("Stop Loss Trailing End", &form_state.stop_loss_trailing_end, &mut validation_errors);
    validate_non_negative("Take Profit Partial", &form_state.take_profit_partial, &mut validation_errors);
    validate_non_negative("Take Profit Lower Half Average", &form_state.take_profit_lower_half_average, &mut validation_errors);
    validate_non_negative("Take Profit Last", &form_state.take_profit_last, &mut validation_errors);
    validate_non_negative("Take Profit Trailing Start", &form_state.take_profit_trailing_start, &mut validation_errors);
    validate_non_negative("Take Profit Trailing End", &form_state.take_profit_trailing_end, &mut validation_errors);
    validate_non_negative("EMA Exponent", &form_state.ema_exponent, &mut validation_errors);
    validate_non_negative("Bollinger Exponent", &form_state.bollinger_exponent, &mut validation_errors);
    validate_non_negative("MACD Exponent", &form_state.macd_exponent, &mut validation_errors);
    validate_non_negative("RSI Exponent", &form_state.rsi_exponent, &mut validation_errors);
    validate_non_negative("VWAP Exponent", &form_state.vwap_exponent, &mut validation_errors);
    validate_non_negative("Ichimoku Exponent", &form_state.ichimoku_exponent, &mut validation_errors);
    validate_non_negative("Selling Exponent", &form_state.selling_exponent, &mut validation_errors);
    let mut validate_min = |label: &'static str, raw: &str, min_value: f64, errors: &mut Vec<String>| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        match trimmed.parse::<f64>() {
            Ok(v) if v >= min_value => {}
            _ => {
                let msg = format!("{label} must be at least {min_value}.");
                errors.push(msg.clone());
                field_errors.insert(label, msg);
            }
        }
    };
    validate_min("Quantity", &form_state.quantity, 0.000_000_1, &mut validation_errors);
    validate_min("Leverage", &form_state.leverage, 1.0, &mut validation_errors);
    if position_sizing_mode == "percent_of_equity" && form_state.balance_allocation_pct.trim().is_empty() {
        let msg = "Balance Allocation % is required for percent_of_equity.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Balance Allocation %", msg);
    }
    if position_sizing_mode == "risk_per_trade" && form_state.risk_per_trade_pct.trim().is_empty() {
        let msg = "Risk Per Trade % is required for risk_per_trade.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Risk Per Trade %", msg);
    }
    if !form_state.simulation_mode && broker_requires_keys && !has_stored_credential && !has_inline_credentials {
        let msg = "A stored credential or inline API key + secret is required for live trading.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Credential", msg);
    }
    if !form_state.simulation_mode
        && broker.eq_ignore_ascii_case("coinbase")
        && !has_stored_credential
        && has_inline_credentials
        && form_state.passphrase.trim().is_empty()
    {
        let msg = "Coinbase live trading requires a passphrase.".to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("Passphrase", msg);
    }
    let can_submit = validation_errors.is_empty();
    let submit_disabled = !can_submit || *is_submitting.read();

    rsx! {
        div { class: "card",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.75rem;", {t(language, "bot_form.title")} }
            div { class: "form-grid",
                {input_field(
                    language,
                    "Name",
                    "text",
                    "text",
                    Some("Bot name"),
                    form_state.name.clone(),
                    field_errors.get("Name").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.name = v,
                    Some("bot_form.help.name")
                )}
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Broker" }
                    select {
                        value: "{form_state.broker}",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        onchange: move |evt| {
                            form.with_mut(|f| f.broker = evt.value());
                        },
                        option { value: "", "Select a supported broker" }
                        for broker in brokers.iter() {
                            option { value: "{broker.slug}", "{broker.label}" }
                        }
                    }
                    {help_disclosure(language, "bot_form.help.broker")}
                    if let Some(msg) = field_errors.get("Broker").cloned() {
                        small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;", "{msg}" }
                    }
                }
                {input_field(
                    language,
                    "Symbol",
                    "text",
                    "text",
                    Some("e.g. BTCUSDT"),
                    form_state.symbol.clone(),
                    field_errors.get("Symbol").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.symbol = v,
                    Some("bot_form.help.symbol")
                )}
                {input_field(
                    language,
                    "Watchlist",
                    "text",
                    "text",
                    Some("Comma-separated symbols"),
                    form_state.watchlist.clone(),
                    field_errors.get("Watchlist").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.watchlist = v,
                    Some("bot_form.help.watchlist")
                )}
                {input_field(
                    language,
                    "Quantity",
                    "number",
                    "decimal",
                    Some("Trade size"),
                    form_state.quantity.clone(),
                    field_errors.get("Quantity").cloned(),
                    Some("0.0000001"),
                    None,
                    Some("any"),
                    form,
                    |f, v| f.quantity = v,
                    Some("bot_form.help.quantity")
                )}
                div { class: "form-group",
                    label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-light); margin-bottom: 0.25rem;",
                        input {
                            r#type: "checkbox",
                            checked: form_state.simulation_mode,
                            onchange: move |_| {
                                let current = form.read().simulation_mode;
                                form.with_mut(|f| f.simulation_mode = !current);
                            }
                        }
                        "Simulation mode"
                    }
                    small { style: "display: block; color: var(--text-muted); margin-top: 0.25rem;",
                        "Leave enabled for paper trading. Disable it and provide credentials to place live orders."
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Position Sizing Mode" }
                    select {
                        value: "{position_sizing_mode}",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        onchange: move |evt| {
                            form.with_mut(|f| f.position_sizing_mode = evt.value());
                        },
                        option { value: "fixed_quantity", {t(language, "bot_form.option.fixed_quantity")} }
                        option { value: "percent_of_equity", {t(language, "bot_form.option.percent_of_equity")} }
                        option { value: "risk_per_trade", {t(language, "bot_form.option.risk_per_trade")} }
                    }
                    {help_disclosure(language, "bot_form.help.position_sizing_mode")}
                    if let Some(msg) = field_errors.get("Position Sizing Mode").cloned() {
                        small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;", "{msg}" }
                    }
                }
                {input_field(
                    language,
                    "Balance Allocation %",
                    "number",
                    "decimal",
                    Some("0.01 to 1.0"),
                    form_state.balance_allocation_pct.clone(),
                    field_errors.get("Balance Allocation %").cloned(),
                    Some("0.000001"),
                    Some("1"),
                    Some("any"),
                    form,
                    |f, v| f.balance_allocation_pct = v,
                    Some("bot_form.help.balance_allocation_pct")
                )}
                {input_field(
                    language,
                    "Risk Per Trade %",
                    "number",
                    "decimal",
                    Some("0.01 to 1.0"),
                    form_state.risk_per_trade_pct.clone(),
                    field_errors.get("Risk Per Trade %").cloned(),
                    Some("0.000001"),
                    Some("1"),
                    Some("any"),
                    form,
                    |f, v| f.risk_per_trade_pct = v,
                    Some("bot_form.help.risk_per_trade_pct")
                )}
                {input_field(
                    language,
                    "Leverage",
                    "number",
                    "decimal",
                    Some(">= 1"),
                    form_state.leverage.clone(),
                    field_errors.get("Leverage").cloned(),
                    Some("1"),
                    None,
                    Some("any"),
                    form,
                    |f, v| f.leverage = v,
                    Some("bot_form.help.leverage")
                )}
                {input_field(
                    language,
                    "Margin Type",
                    "text",
                    "text",
                    Some("isolated or cross"),
                    form_state.margin_type.clone(),
                    field_errors.get("Margin Type").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.margin_type = v,
                    Some("bot_form.help.margin_type")
                )}
                {input_field(
                    language,
                    "Position Side",
                    "text",
                    "text",
                    Some("long or short"),
                    form_state.position_side.clone(),
                    field_errors.get("Position Side").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.position_side = v,
                    Some("bot_form.help.position_side")
                )}
                {input_field(
                    language,
                    "Timeframe",
                    "text",
                    "text",
                    Some("e.g. 1m, 5m, 1h"),
                    form_state.timeframe.clone(),
                    field_errors.get("Timeframe").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.timeframe = v,
                    Some("bot_form.help.timeframe")
                )}
                {input_field(
                    language,
                    "Sensitivity Buy",
                    "number",
                    "decimal",
                    Some(">= 0"),
                    form_state.sensitivity_buy.clone(),
                    field_errors.get("Sensitivity Buy").cloned(),
                    Some("0"),
                    None,
                    Some("any"),
                    form,
                    |f, v| f.sensitivity_buy = v,
                    Some("bot_form.help.sensitivity_buy")
                )}
                {input_field(
                    language,
                    "Sensitivity Sell",
                    "number",
                    "decimal",
                    Some(">= 0"),
                    form_state.sensitivity_sell.clone(),
                    field_errors.get("Sensitivity Sell").cloned(),
                    Some("0"),
                    None,
                    Some("any"),
                    form,
                    |f, v| f.sensitivity_sell = v,
                    Some("bot_form.help.sensitivity_sell")
                )}
                {input_field(
                    language,
                    "Threshold",
                    "number",
                    "decimal",
                    Some(">= 0"),
                    form_state.threshold.clone(),
                    field_errors.get("Threshold").cloned(),
                    Some("0"),
                    None,
                    Some("any"),
                    form,
                    |f, v| f.threshold = v,
                    Some("bot_form.help.threshold")
                )}
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Stored Credential" }
                    select {
                        value: "{form_state.credential_id}",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        onchange: move |evt| {
                            form.with_mut(|f| f.credential_id = evt.value());
                        },
                        option { value: "", "None" }
                        for credential in credentials.iter() {
                            option {
                                value: "{credential.credential_id}",
                                "{credential.label} ({credential.broker})"
                            }
                        }
                    }
                    if let Some(msg) = field_errors.get("Credential").cloned() {
                        small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;", "{msg}" }
                    }
                }
                {input_field(
                    language,
                    "API Key",
                    "password",
                    "text",
                    Some("Optional inline key"),
                    form_state.api_key.clone(),
                    field_errors.get("API Key").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.api_key = v,
                    None
                )}
                {input_field(
                    language,
                    "Secret Key",
                    "password",
                    "text",
                    Some("Optional inline secret"),
                    form_state.secret_key.clone(),
                    field_errors.get("Secret Key").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.secret_key = v,
                    None
                )}
                {input_field(
                    language,
                    "Passphrase",
                    "password",
                    "text",
                    Some("Coinbase only"),
                    form_state.passphrase.clone(),
                    field_errors.get("Passphrase").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.passphrase = v,
                    None
                )}
            }
            div { class: "form-group", style: "margin-top: 0.75rem;" ,
                details {
                    open: true,
                    summary {
                        style: "cursor: pointer; color: var(--accent-green); font-weight: 700; margin-bottom: 0.5rem;",
                        "Risk exits and trailing logic"
                    }
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem; font-size: 0.92rem;",
                        "These percentages define how the bot scales out or protects capital across partial exits, lower-half average exits, last exits, and trailing behavior."
                    }
                    div { class: "form-grid",
                        {input_field(language, "Stop Loss Partial", "number", "decimal", Some("Default 0.05"), form_state.stop_loss_partial.clone(), field_errors.get("Stop Loss Partial").cloned(), Some("0"), None, Some("any"), form, |f, v| f.stop_loss_partial = v, None)}
                        {input_field(language, "Stop Loss Lower Half Average", "number", "decimal", Some("Default 0.05"), form_state.stop_loss_lower_half_average.clone(), field_errors.get("Stop Loss Lower Half Average").cloned(), Some("0"), None, Some("any"), form, |f, v| f.stop_loss_lower_half_average = v, None)}
                        {input_field(language, "Stop Loss Last", "number", "decimal", Some("Default 0.05"), form_state.stop_loss_last.clone(), field_errors.get("Stop Loss Last").cloned(), Some("0"), None, Some("any"), form, |f, v| f.stop_loss_last = v, None)}
                        {input_field(language, "Stop Loss Trailing Start", "number", "decimal", Some("Default 0.02"), form_state.stop_loss_trailing_start.clone(), field_errors.get("Stop Loss Trailing Start").cloned(), Some("0"), None, Some("any"), form, |f, v| f.stop_loss_trailing_start = v, None)}
                        {input_field(language, "Stop Loss Trailing End", "number", "decimal", Some("Default 0.01"), form_state.stop_loss_trailing_end.clone(), field_errors.get("Stop Loss Trailing End").cloned(), Some("0"), None, Some("any"), form, |f, v| f.stop_loss_trailing_end = v, None)}
                        {input_field(language, "Take Profit Partial", "number", "decimal", Some("Default 0.1"), form_state.take_profit_partial.clone(), field_errors.get("Take Profit Partial").cloned(), Some("0"), None, Some("any"), form, |f, v| f.take_profit_partial = v, None)}
                        {input_field(language, "Take Profit Lower Half Average", "number", "decimal", Some("Default 0.15"), form_state.take_profit_lower_half_average.clone(), field_errors.get("Take Profit Lower Half Average").cloned(), Some("0"), None, Some("any"), form, |f, v| f.take_profit_lower_half_average = v, None)}
                        {input_field(language, "Take Profit Last", "number", "decimal", Some("Default 0.2"), form_state.take_profit_last.clone(), field_errors.get("Take Profit Last").cloned(), Some("0"), None, Some("any"), form, |f, v| f.take_profit_last = v, None)}
                        {input_field(language, "Take Profit Trailing Start", "number", "decimal", Some("Default 0.05"), form_state.take_profit_trailing_start.clone(), field_errors.get("Take Profit Trailing Start").cloned(), Some("0"), None, Some("any"), form, |f, v| f.take_profit_trailing_start = v, None)}
                        {input_field(language, "Take Profit Trailing End", "number", "decimal", Some("Default 0.03"), form_state.take_profit_trailing_end.clone(), field_errors.get("Take Profit Trailing End").cloned(), Some("0"), None, Some("any"), form, |f, v| f.take_profit_trailing_end = v, None)}
                    }
                }
            }
            div { class: "form-group", style: "margin-top: 0.75rem;" ,
                details {
                    summary {
                        style: "cursor: pointer; color: var(--accent-green); font-weight: 700; margin-bottom: 0.5rem;",
                        "Indicator periods"
                    }
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem; font-size: 0.92rem;",
                        "These values control how much history each indicator uses. Leave the defaults unless you know you want a different signal horizon."
                    }
                    div { class: "form-grid",
                        {input_field(language, "EMA Short Period", "number", "numeric", Some("Default 200"), form_state.ema_short_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.ema_short_period = v, None)}
                        {input_field(language, "EMA Long Period", "number", "numeric", Some("Default 1000"), form_state.ema_long_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.ema_long_period = v, None)}
                        {input_field(language, "Bollinger Period", "number", "numeric", Some("Default 250"), form_state.bollinger_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.bollinger_period = v, None)}
                        {input_field(language, "Signal Period", "number", "numeric", Some("Default 9"), form_state.signal_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.signal_period = v, None)}
                        {input_field(language, "Tenkan Period", "number", "numeric", Some("Default 9"), form_state.tenkan_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.tenkan_period = v, None)}
                        {input_field(language, "Kijun Period", "number", "numeric", Some("Default 26"), form_state.kijun_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.kijun_period = v, None)}
                        {input_field(language, "Senkou Span B Period", "number", "numeric", Some("Default 52"), form_state.senkou_span_b_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.senkou_span_b_period = v, None)}
                        {input_field(language, "Chikou Span Period", "number", "numeric", Some("Default 26"), form_state.chikou_span_period.clone(), None, Some("1"), None, Some("1"), form, |f, v| f.chikou_span_period = v, None)}
                    }
                }
            }
            div { class: "form-group", style: "margin-top: 0.75rem;" ,
                details {
                    summary {
                        style: "cursor: pointer; color: var(--accent-green); font-weight: 700; margin-bottom: 0.5rem;",
                        "Indicator weights and advanced routing"
                    }
                    p { style: "color: var(--text-muted); margin: 0 0 0.75rem; font-size: 0.92rem;",
                        "Use these to rebalance how strongly each indicator contributes to the final signal and to attach the bot to an optional strategy or org."
                    }
                    div { class: "form-grid",
                        {input_field(language, "EMA Exponent", "number", "decimal", Some("Default 1.0"), form_state.ema_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.ema_exponent = v, None)}
                        {input_field(language, "Bollinger Exponent", "number", "decimal", Some("Default 1.15"), form_state.bollinger_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.bollinger_exponent = v, None)}
                        {input_field(language, "MACD Exponent", "number", "decimal", Some("Default 1.25"), form_state.macd_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.macd_exponent = v, None)}
                        {input_field(language, "RSI Exponent", "number", "decimal", Some("Default 1.15"), form_state.rsi_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.rsi_exponent = v, None)}
                        {input_field(language, "VWAP Exponent", "number", "decimal", Some("Default 3.0"), form_state.vwap_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.vwap_exponent = v, None)}
                        {input_field(language, "Ichimoku Exponent", "number", "decimal", Some("Default 1.5"), form_state.ichimoku_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.ichimoku_exponent = v, None)}
                        {input_field(language, "Selling Exponent", "number", "decimal", Some("Default 2.5"), form_state.selling_exponent.clone(), None, Some("0"), None, Some("any"), form, |f, v| f.selling_exponent = v, None)}
                        {input_field(language, "Strategy ID", "text", "text", Some("Optional UUID"), form_state.strategy_id.clone(), None, None, None, Some("any"), form, |f, v| f.strategy_id = v, None)}
                        {input_field(language, "Org ID", "text", "text", Some("Optional UUID"), form_state.org_id.clone(), None, None, None, Some("any"), form, |f, v| f.org_id = v, None)}
                    }
                }
            }
            div { class: "form-group", style: "margin-top: 0.5rem;",
                label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-light);",
                    input {
                        r#type: "checkbox",
                        checked: form_state.only_best_signal,
                        onchange: move |_| {
                            let current = form.read().only_best_signal;
                            form.with_mut(|f| f.only_best_signal = !current);
                        }
                    }
                    "Only buy best signal from watchlist"
                }
                small { style: "display: block; color: var(--text-muted); margin-top: 0.25rem;",
                    "When enabled, the bot scans the watchlist and buys only the top-ranked signal."
                }
            }
            div { class: "form-group", style: "margin-top: 0.5rem;",
                label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-light);",
                    input {
                        r#type: "checkbox",
                        checked: form_state.is_minimal,
                        onchange: move |_| {
                            let current = form.read().is_minimal;
                            form.with_mut(|f| f.is_minimal = !current);
                        }
                    }
                    "Minimal bot profile"
                }
                small { style: "display: block; color: var(--text-muted); margin-top: 0.25rem;",
                    "Enable this only if you want the backend to treat the bot as a reduced/minimal profile."
                }
            }
            div { class: "form-group", style: "margin-top: 0.75rem;",
                label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "Indicator Config (JSON)" }
                textarea {
                    value: "{form_state.indicator_config}",
                    rows: "4",
                    style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                    oninput: move |evt| {
                        form.with_mut(|f| f.indicator_config = evt.value());
                    }
                }
                {help_disclosure(language, "bot_form.help.indicator_config")}
                if !indicator_valid() {
                    small { style: "display: block; color: var(--accent-red); margin-top: 0.25rem;",
                        "Invalid JSON. Please fix or clear the field."
                    }
                }
            }
            div { class: "form-group", style: "margin-top: 1rem; font-size: 0.9rem; color: var(--text-muted);",
                "Payload preview:"
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.75rem; border-radius: 6px; overflow-x: auto; font-size: 0.8rem;",
                "{as_json()}"
            }
            if !can_submit {
                div { class: "form-group", style: "margin-top: 0.75rem;",
                    for error in validation_errors {
                        small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;",
                            "{error}"
                        }
                    }
                }
            }
            if let Some(msg) = &status.read().clone() {
                div { class: "form-group", style: "margin-top: 0.75rem; color: var(--text-muted);",
                    "{msg}"
                }
            }
            button {
                class: "btn-primary",
                style: "margin-top: 0.75rem;",
                disabled: submit_disabled,
                onclick: move |_| {
                    if submit_disabled {
                        return;
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        let payload = form.read().clone();
                        let mut form = form.clone();
                        let mut status = status.clone();
                        let mut is_submitting = is_submitting.clone();
                        let on_created = on_created.clone();
                        is_submitting.set(true);
                        status.set(None);
                        spawn_local(async move {
                            match create_bot(&payload).await {
                                Ok(message) => {
                                    status.set(Some(message.clone()));
                                    form.set(BotFormState::default());
                                    on_created.call(message);
                                }
                                Err(err) => {
                                    status.set(Some(err));
                                }
                            }
                            is_submitting.set(false);
                        });
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        status.set(Some("Bot creation is only supported in the web build.".to_string()));
                    }
                },
                { if *is_submitting.read() { "Creating..." } else { "Create Bot" } }
            }
        }
    }
}

fn input_field<F: Fn(&mut BotFormState, String) + 'static>(
    language: Language,
    label: &str,
    input_type: &str,
    input_mode: &str,
    placeholder: Option<&str>,
    value: String,
    error_message: Option<String>,
    min: Option<&str>,
    max: Option<&str>,
    step: Option<&str>,
    mut form: Signal<BotFormState>,
    setter: F,
    help_key: Option<&'static str>,
) -> Element {
    let required = matches!(label, "Name" | "Broker" | "Symbol");
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                r#type: "{input_type}",
                inputmode: "{input_mode}",
                placeholder: "{placeholder.unwrap_or(\"\")}",
                min: "{min.unwrap_or(\"\")}",
                max: "{max.unwrap_or(\"\")}",
                step: "{step.unwrap_or(\"\")}",
                required: "{required}",
                value: "{value}",
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                oninput: move |evt| {
                    form.with_mut(|f| setter(f, evt.value()));
                }
            }
            if let Some(help_key) = help_key {
                {help_disclosure(language, help_key)}
            }
            if let Some(msg) = error_message {
                small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;",
                    "{msg}"
                }
            }
        }
    }
}

fn help_disclosure(language: Language, body_key: &'static str) -> Element {
    rsx! {
        details {
            style: "margin-top: 0.3rem;",
            summary {
                style: "cursor: pointer; color: var(--accent-green); font-size: 0.9rem; user-select: none;",
                {t(language, "bot_form.help.toggle")}
            }
            div {
                style: "margin-top: 0.45rem; padding: 0.65rem 0.75rem; border-radius: 8px; border: 1px solid var(--border-color); background: rgba(255,255,255,0.03); color: var(--text-muted); line-height: 1.55; font-size: 0.92rem;",
                "{t(language, body_key)}"
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_f64(field: &str, value: &str) -> Result<f64, String> {
    value.trim().parse::<f64>().map_err(|_| format!("Invalid {field}"))
}

#[cfg(target_arch = "wasm32")]
fn parse_i32(field: &str, value: &str) -> Result<i32, String> {
    value.trim().parse::<i32>().map_err(|_| format!("Invalid {field}"))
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
fn optional_f64(field: &str, value: &str) -> Result<Option<f64>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parse_f64(field, trimmed)?))
    }
}

#[cfg(target_arch = "wasm32")]
fn optional_i32(field: &str, value: &str) -> Result<Option<i32>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parse_i32(field, trimmed)?))
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_bot(form: &BotFormState) -> Result<String, String> {
    let quantity = parse_f64("Quantity", &form.quantity)?;
    let position_sizing_mode = if form.position_sizing_mode.trim().is_empty() {
        "fixed_quantity".to_string()
    } else {
        form.position_sizing_mode.trim().to_string()
    };
    let balance_allocation_pct =
        optional_f64("Balance Allocation %", &form.balance_allocation_pct)?;
    let risk_per_trade_pct = optional_f64("Risk Per Trade %", &form.risk_per_trade_pct)?;
    let leverage = optional_i32("Leverage", &form.leverage)?;
    let sensitivity_buy = optional_f64("Sensitivity Buy", &form.sensitivity_buy)?;
    let sensitivity_sell = optional_f64("Sensitivity Sell", &form.sensitivity_sell)?;
    let threshold = optional_f64("Threshold", &form.threshold)?;
    let stop_loss_partial = optional_f64("Stop Loss Partial", &form.stop_loss_partial)?;
    let stop_loss_lower_half_average =
        optional_f64("Stop Loss Lower Half Average", &form.stop_loss_lower_half_average)?;
    let stop_loss_last = optional_f64("Stop Loss Last", &form.stop_loss_last)?;
    let stop_loss_trailing_start =
        optional_f64("Stop Loss Trailing Start", &form.stop_loss_trailing_start)?;
    let stop_loss_trailing_end =
        optional_f64("Stop Loss Trailing End", &form.stop_loss_trailing_end)?;
    let take_profit_partial = optional_f64("Take Profit Partial", &form.take_profit_partial)?;
    let take_profit_lower_half_average =
        optional_f64("Take Profit Lower Half Average", &form.take_profit_lower_half_average)?;
    let take_profit_last = optional_f64("Take Profit Last", &form.take_profit_last)?;
    let take_profit_trailing_start =
        optional_f64("Take Profit Trailing Start", &form.take_profit_trailing_start)?;
    let take_profit_trailing_end =
        optional_f64("Take Profit Trailing End", &form.take_profit_trailing_end)?;
    let ema_short_period = optional_i32("EMA Short Period", &form.ema_short_period)?;
    let ema_long_period = optional_i32("EMA Long Period", &form.ema_long_period)?;
    let bollinger_period = optional_i32("Bollinger Period", &form.bollinger_period)?;
    let signal_period = optional_i32("Signal Period", &form.signal_period)?;
    let tenkan_period = optional_i32("Tenkan Period", &form.tenkan_period)?;
    let kijun_period = optional_i32("Kijun Period", &form.kijun_period)?;
    let senkou_span_b_period =
        optional_i32("Senkou Span B Period", &form.senkou_span_b_period)?;
    let chikou_span_period = optional_i32("Chikou Span Period", &form.chikou_span_period)?;
    let ema_exponent = optional_f64("EMA Exponent", &form.ema_exponent)?;
    let bollinger_exponent = optional_f64("Bollinger Exponent", &form.bollinger_exponent)?;
    let macd_exponent = optional_f64("MACD Exponent", &form.macd_exponent)?;
    let rsi_exponent = optional_f64("RSI Exponent", &form.rsi_exponent)?;
    let vwap_exponent = optional_f64("VWAP Exponent", &form.vwap_exponent)?;
    let ichimoku_exponent = optional_f64("Ichimoku Exponent", &form.ichimoku_exponent)?;
    let selling_exponent = optional_f64("Selling Exponent", &form.selling_exponent)?;
    let indicator_config = if form.indicator_config.trim().is_empty() {
        None
    } else {
        let value: Value = serde_json::from_str(&form.indicator_config)
            .map_err(|_| "Indicator config must be valid JSON.".to_string())?;
        Some(value)
    };

    let mut body = serde_json::Map::new();
    body.insert("name".to_string(), Value::String(form.name.trim().to_string()));
    body.insert("broker".to_string(), Value::String(form.broker.trim().to_string()));
    body.insert("symbol".to_string(), Value::String(form.symbol.trim().to_string()));
    body.insert("watchlist".to_string(), serde_json::to_value(parse_csv_list(&form.watchlist)).unwrap());
    body.insert("quantity".to_string(), serde_json::to_value(quantity).unwrap());
    body.insert("only_best_signal".to_string(), Value::Bool(form.only_best_signal));
    body.insert("is_minimal".to_string(), Value::Bool(form.is_minimal));
    body.insert("simulation_mode".to_string(), Value::Bool(form.simulation_mode));
    body.insert("position_sizing_mode".to_string(), serde_json::to_value(position_sizing_mode).unwrap());
    body.insert("balance_allocation_pct".to_string(), serde_json::to_value(balance_allocation_pct).unwrap());
    body.insert("risk_per_trade_pct".to_string(), serde_json::to_value(risk_per_trade_pct).unwrap());
    body.insert("leverage".to_string(), serde_json::to_value(leverage).unwrap());
    body.insert("margin_type".to_string(), serde_json::to_value(optional_string(&form.margin_type)).unwrap());
    body.insert("position_side".to_string(), serde_json::to_value(optional_string(&form.position_side)).unwrap());
    body.insert("timeframe".to_string(), serde_json::to_value(optional_string(&form.timeframe)).unwrap());
    body.insert("sensitivity_buy".to_string(), serde_json::to_value(sensitivity_buy).unwrap());
    body.insert("sensitivity_sell".to_string(), serde_json::to_value(sensitivity_sell).unwrap());
    body.insert("threshold".to_string(), serde_json::to_value(threshold).unwrap());
    body.insert("stop_loss_partial".to_string(), serde_json::to_value(stop_loss_partial).unwrap());
    body.insert("stop_loss_lower_half_average".to_string(), serde_json::to_value(stop_loss_lower_half_average).unwrap());
    body.insert("stop_loss_last".to_string(), serde_json::to_value(stop_loss_last).unwrap());
    body.insert("stop_loss_trailing_start".to_string(), serde_json::to_value(stop_loss_trailing_start).unwrap());
    body.insert("stop_loss_trailing_end".to_string(), serde_json::to_value(stop_loss_trailing_end).unwrap());
    body.insert("take_profit_partial".to_string(), serde_json::to_value(take_profit_partial).unwrap());
    body.insert("take_profit_lower_half_average".to_string(), serde_json::to_value(take_profit_lower_half_average).unwrap());
    body.insert("take_profit_last".to_string(), serde_json::to_value(take_profit_last).unwrap());
    body.insert("take_profit_trailing_start".to_string(), serde_json::to_value(take_profit_trailing_start).unwrap());
    body.insert("take_profit_trailing_end".to_string(), serde_json::to_value(take_profit_trailing_end).unwrap());
    body.insert("ema_short_period".to_string(), serde_json::to_value(ema_short_period).unwrap());
    body.insert("ema_long_period".to_string(), serde_json::to_value(ema_long_period).unwrap());
    body.insert("bollinger_period".to_string(), serde_json::to_value(bollinger_period).unwrap());
    body.insert("signal_period".to_string(), serde_json::to_value(signal_period).unwrap());
    body.insert("tenkan_period".to_string(), serde_json::to_value(tenkan_period).unwrap());
    body.insert("kijun_period".to_string(), serde_json::to_value(kijun_period).unwrap());
    body.insert("senkou_span_b_period".to_string(), serde_json::to_value(senkou_span_b_period).unwrap());
    body.insert("chikou_span_period".to_string(), serde_json::to_value(chikou_span_period).unwrap());
    body.insert("ema_exponent".to_string(), serde_json::to_value(ema_exponent).unwrap());
    body.insert("bollinger_exponent".to_string(), serde_json::to_value(bollinger_exponent).unwrap());
    body.insert("macd_exponent".to_string(), serde_json::to_value(macd_exponent).unwrap());
    body.insert("rsi_exponent".to_string(), serde_json::to_value(rsi_exponent).unwrap());
    body.insert("vwap_exponent".to_string(), serde_json::to_value(vwap_exponent).unwrap());
    body.insert("ichimoku_exponent".to_string(), serde_json::to_value(ichimoku_exponent).unwrap());
    body.insert("selling_exponent".to_string(), serde_json::to_value(selling_exponent).unwrap());
    body.insert("strategy_id".to_string(), serde_json::to_value(optional_string(&form.strategy_id)).unwrap());
    body.insert("org_id".to_string(), serde_json::to_value(optional_string(&form.org_id)).unwrap());
    body.insert("credential_id".to_string(), serde_json::to_value(optional_string(&form.credential_id)).unwrap());
    body.insert("api_key".to_string(), serde_json::to_value(optional_string(&form.api_key)).unwrap());
    body.insert("secret_key".to_string(), serde_json::to_value(optional_string(&form.secret_key)).unwrap());
    body.insert("passphrase".to_string(), serde_json::to_value(optional_string(&form.passphrase)).unwrap());
    body.insert("indicator_config".to_string(), serde_json::to_value(indicator_config).unwrap());
    let body = Value::Object(body);

    let text = grpc_text("POST", "/api/bots", Some(body.to_string())).await?;
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
            if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                return Err(error.to_string());
            }
        }
        if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
            return Ok(message.to_string());
        }
        if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
            return Ok(format!("Bot created: {name}"));
        }
    }
    Ok("Bot created.".to_string())
}

fn broker_requires_credentials(broker: &str) -> bool {
    !matches!(
        broker.trim().to_ascii_lowercase().as_str(),
        "pancakeswap" | "sushiswap"
    )
}

fn parse_csv_list(input: &str) -> Option<Vec<String>> {
    let items = input
        .split(',')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect::<Vec<_>>();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}
