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
    let form = use_signal(DCAForm::default);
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
            button {
                r#type: "button",
                class: "btn btn-primary",
                onclick: submit,
                "Create DCA Strategy"
            }
            if let Some(message) = &status.read().clone() {
                div { class: "indicator-label", style: "margin-top: 0.5rem; color: var(--text-muted);", "{message}" }
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
            }
        }
    }
}

#[component]
pub fn CopyTradingFormCard() -> Element {
    let form = use_signal(CopyTradingForm::default);
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();
    let status = use_signal(|| None::<String>);
    let submit = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let form = form.read().clone();
            let mut status = status.clone();
            spawn_local(async move {
                match create_copy_trading_config(&form).await {
                    Ok(message) => status.set(Some(message)),
                    Err(err) => status.set(Some(err)),
                }
            });
        }
    };

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.5rem;", "Create Copy Trading Config" }
            div { class: "form-grid",
                {field_copy("Follower Bot ID", form, |f, v| f.bot_id = v)}
                {field_copy("Source Bot ID", form, |f, v| f.source_bot_id = v)}
                {field_copy("Wallet Address", form, |f, v| f.wallet_address = v)}
                {field_copy("Chain", form, |f, v| f.chain = v)}
                {field_copy("Copy %", form, |f, v| f.copy_percentage = v)}
                {field_copy("Max Amount/Trade", form, |f, v| f.max_amount_per_trade = v)}
                {field_copy("Min Amount/Trade", form, |f, v| f.min_amount_per_trade = v)}
                {field_copy("Include Tokens (csv)", form, |f, v| f.include_tokens = v)}
                {field_copy("Exclude Tokens (csv)", form, |f, v| f.exclude_tokens = v)}
                {field_copy("Slippage Tolerance", form, |f, v| f.slippage_tolerance = v)}
            }
            p { class: "indicator-label", style: "margin-bottom: 0.75rem; color: var(--text-muted);",
                "Set `Source Bot ID` to mirror an existing bot's buy/sell activity. Leave it empty to follow an on-chain wallet instead."
            }
            button {
                r#type: "button",
                class: "btn btn-primary",
                onclick: submit,
                "Create Copy Trading Config"
            }
            if let Some(message) = &status.read().clone() {
                div { class: "indicator-label", style: "margin-top: 0.5rem; color: var(--text-muted);", "{message}" }
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
            }
        }
    }
}

#[component]
pub fn SniperFormCard() -> Element {
    let form = use_signal(SniperForm::default);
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
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-green); margin-bottom: 0.5rem;", "Create Sniper Config" }
            div { class: "form-grid",
                {field_sniper("Bot ID", form, |f, v| f.bot_id = v)}
                {field_sniper("Chain", form, |f, v| f.chain = v)}
                {field_sniper("Dex", form, |f, v| f.dex = v)}
                {field_sniper("Buy Amount", form, |f, v| f.buy_amount = v)}
                {field_sniper("Max Slippage", form, |f, v| f.max_slippage = v)}
                {field_sniper("Gas Price Multiplier", form, |f, v| f.gas_price_multiplier = v)}
                {field_sniper("Auto Sell (true/false)", form, |f, v| f.auto_sell = v)}
                {field_sniper("Take Profit %", form, |f, v| f.take_profit_percentage = v)}
                {field_sniper("Stop Loss %", form, |f, v| f.stop_loss_percentage = v)}
                {field_sniper("Trailing Stop %", form, |f, v| f.trailing_stop_percentage = v)}
                {field_sniper("Max Retries", form, |f, v| f.max_retries = v)}
                {field_sniper("Retry Delay (ms)", form, |f, v| f.retry_delay_ms = v)}
                {field_sniper("Snipe Delay (ms)", form, |f, v| f.snipe_delay_ms = v)}
                {field_sniper("Max Market Cap", form, |f, v| f.max_market_cap = v)}
                {field_sniper("Min Liquidity", form, |f, v| f.min_liquidity = v)}
                {field_sniper("Max Buy Tax", form, |f, v| f.max_buy_tax = v)}
                {field_sniper("Max Sell Tax", form, |f, v| f.max_sell_tax = v)}
            }
            button {
                r#type: "button",
                class: "btn btn-primary",
                onclick: submit,
                "Create Sniper Config"
            }
            if let Some(message) = &status.read().clone() {
                div { class: "indicator-label", style: "margin-top: 0.5rem; color: var(--text-muted);", "{message}" }
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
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
