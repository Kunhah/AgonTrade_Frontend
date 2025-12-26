use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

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

#[component]
pub fn LimitOrderFormCard() -> Element {
    let mut form = use_signal(LimitOrderForm::default);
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
    let mut form = use_signal(DCAForm::default);
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.5rem;", "Create DCA Strategy" }
            div { class: "form-grid",
                {field_dca("Bot ID", form, |f, v| f.bot_id = v)}
                {field_dca("Symbol", form, |f, v| f.symbol = v)}
                {field_dca("Interval Type", form, |f, v| f.interval_type = v)}
                {field_dca("Interval Value", form, |f, v| f.interval_value = v)}
                {field_dca("Amount/Exec", form, |f, v| f.amount_per_execution = v)}
                {field_dca("Total Budget", form, |f, v| f.total_budget = v)}
                {field_dca("Expires At (ISO)", form, |f, v| f.expires_at = v)}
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
