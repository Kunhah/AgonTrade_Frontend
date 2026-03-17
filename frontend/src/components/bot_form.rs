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
    pub indicator_config: String,
    pub only_best_signal: bool,
    pub simulation_mode: bool,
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
            timeframe: String::new(),
            sensitivity_buy: String::new(),
            sensitivity_sell: String::new(),
            threshold: String::new(),
            indicator_config: String::new(),
            only_best_signal: false,
            simulation_mode: true,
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
    let indicator_config = if form.indicator_config.trim().is_empty() {
        None
    } else {
        let value: Value = serde_json::from_str(&form.indicator_config)
            .map_err(|_| "Indicator config must be valid JSON.".to_string())?;
        Some(value)
    };

    let body = serde_json::json!({
        "name": form.name.trim(),
        "broker": form.broker.trim(),
        "symbol": form.symbol.trim(),
        "watchlist": parse_csv_list(&form.watchlist),
        "quantity": quantity,
        "only_best_signal": form.only_best_signal,
        "simulation_mode": form.simulation_mode,
        "position_sizing_mode": position_sizing_mode,
        "balance_allocation_pct": balance_allocation_pct,
        "risk_per_trade_pct": risk_per_trade_pct,
        "leverage": leverage,
        "margin_type": optional_string(&form.margin_type),
        "position_side": optional_string(&form.position_side),
        "timeframe": optional_string(&form.timeframe),
        "sensitivity_buy": sensitivity_buy,
        "sensitivity_sell": sensitivity_sell,
        "threshold": threshold,
        "credential_id": optional_string(&form.credential_id),
        "api_key": optional_string(&form.api_key),
        "secret_key": optional_string(&form.secret_key),
        "passphrase": optional_string(&form.passphrase),
        "indicator_config": indicator_config,
        "is_minimal": false,
    });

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
