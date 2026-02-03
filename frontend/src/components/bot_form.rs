use dioxus::prelude::*;
use serde::{Serialize, Deserialize};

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
pub fn BotForm() -> Element {
    let mut form = use_signal(BotFormState::default);
    let as_json = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();

    rsx! {
        div { class: "card",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.75rem;", "Create Bot (advanced)" }
            div { class: "form-grid",
                {input_field("Name", form, |f, v| f.name = v)}
                {input_field("Broker", form, |f, v| f.broker = v)}
                {input_field("Symbol", form, |f, v| f.symbol = v)}
                {input_field("Watchlist", form, |f, v| f.watchlist = v)}
                {input_field("Quantity", form, |f, v| f.quantity = v)}
                {input_field("Leverage", form, |f, v| f.leverage = v)}
                {input_field("Margin Type", form, |f, v| f.margin_type = v)}
                {input_field("Position Side", form, |f, v| f.position_side = v)}
                {input_field("Timeframe", form, |f, v| f.timeframe = v)}
                {input_field("Sensitivity Buy", form, |f, v| f.sensitivity_buy = v)}
                {input_field("Sensitivity Sell", form, |f, v| f.sensitivity_sell = v)}
                {input_field("Threshold", form, |f, v| f.threshold = v)}
            }
            div { class: "form-group", style: "margin-top: 0.5rem;",
                label { style: "display: flex; align-items: center; gap: 0.5rem; color: var(--text-light);",
                    input {
                        r#type: "checkbox",
                        checked: form.read().only_best_signal,
                        onclick: move |_| {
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
                    value: "{form.read().indicator_config}",
                    rows: "4",
                    style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                    oninput: move |evt| {
                        form.with_mut(|f| f.indicator_config = evt.value());
                    }
                }
            }
            div { class: "form-group", style: "margin-top: 1rem; font-size: 0.9rem; color: var(--text-muted);",
                "Payload preview:"
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.75rem; border-radius: 6px; overflow-x: auto; font-size: 0.8rem;",
                "{as_json()}"
            }
            button {
                class: "btn-primary",
                style: "margin-top: 0.75rem;",
                onclick: move |_| {
                    // TODO: wire to backend create bot endpoint
                },
                "Create Bot"
            }
        }
    }
}

fn input_field<F: Fn(&mut BotFormState, String) + 'static>(
    label: &str,
    mut form: Signal<BotFormState>,
    setter: F,
) -> Element {
    let current = form.read().clone();
    let value = match label {
        "Name" => current.name,
        "Broker" => current.broker,
        "Symbol" => current.symbol,
        "Watchlist" => current.watchlist,
        "Quantity" => current.quantity,
        "Leverage" => current.leverage,
        "Margin Type" => current.margin_type,
        "Position Side" => current.position_side,
        "Timeframe" => current.timeframe,
        "Sensitivity Buy" => current.sensitivity_buy,
        "Sensitivity Sell" => current.sensitivity_sell,
        "Threshold" => current.threshold,
        _ => String::new(),
    };

    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                value: "{value}",
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                oninput: move |evt| {
                    form.with_mut(|f| setter(f, evt.value()));
                }
            }
        }
    }
}
