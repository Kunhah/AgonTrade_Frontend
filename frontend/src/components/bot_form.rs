use dioxus::prelude::*;
use serde::{Serialize, Deserialize};
use std::collections::BTreeMap;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct BotFormState {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub watchlist: String,
    pub quantity: String,
    pub leverage: String,
    pub margin_type: String,
    pub position_side: String,
    pub timeframe: String,
    pub sensitivity_buy: String,
    pub sensitivity_sell: String,
    pub threshold: String,
    pub indicator_config: String,
    pub only_best_signal: bool,
}

#[component]
pub fn BotForm(on_created: EventHandler<String>) -> Element {
    let mut form = use_signal(BotFormState::default);
    let mut status = use_signal(|| Option::<String>::None);
    let is_submitting = use_signal(|| false);
    let form_state = form.read();
    let as_json = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();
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
    let can_submit = validation_errors.is_empty();
    let submit_disabled = !can_submit || *is_submitting.read();

    rsx! {
        div { class: "card",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.75rem;", "Create Bot (advanced)" }
            div { class: "form-grid",
                {input_field(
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
                    |f, v| f.name = v
                )}
                {input_field(
                    "Broker",
                    "text",
                    "text",
                    Some("e.g. Binance, Bybit"),
                    form_state.broker.clone(),
                    field_errors.get("Broker").cloned(),
                    None,
                    None,
                    Some("any"),
                    form,
                    |f, v| f.broker = v
                )}
                {input_field(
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
                    |f, v| f.symbol = v
                )}
                {input_field(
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
                    |f, v| f.watchlist = v
                )}
                {input_field(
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
                    |f, v| f.quantity = v
                )}
                {input_field(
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
                    |f, v| f.leverage = v
                )}
                {input_field(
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
                    |f, v| f.margin_type = v
                )}
                {input_field(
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
                    |f, v| f.position_side = v
                )}
                {input_field(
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
                    |f, v| f.timeframe = v
                )}
                {input_field(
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
                    |f, v| f.sensitivity_buy = v
                )}
                {input_field(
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
                    |f, v| f.sensitivity_sell = v
                )}
                {input_field(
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
                    |f, v| f.threshold = v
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
            if let Some(msg) = error_message {
                small { style: "display: block; color: var(--accent-red); margin-top: 0.15rem;",
                    "{msg}"
                }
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
        "quantity": quantity,
        "leverage": leverage,
        "margin_type": optional_string(&form.margin_type),
        "position_side": optional_string(&form.position_side),
        "timeframe": optional_string(&form.timeframe),
        "sensitivity_buy": sensitivity_buy,
        "sensitivity_sell": sensitivity_sell,
        "threshold": threshold,
        "indicator_config": indicator_config,
        "is_minimal": true,
    });

    let text = grpc_text("POST", "/api/bots", Some(body.to_string())).await?;
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
            return Ok(format!("Bot created: {name}"));
        }
    }
    Ok("Bot created.".to_string())
}
