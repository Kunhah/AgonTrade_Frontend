#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use crate::i18n::{t, Language};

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

#[component]
pub fn LimitOrderFormCard() -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
    let form = use_signal(LimitOrderForm::default);
    let preview = || serde_json::to_string_pretty(&*form.read()).unwrap_or_default();

    rsx! {
        div { class: "card", style: "margin-top: 1rem;",
            h3 { style: "color: var(--accent-brand); margin-bottom: 0.5rem;", { t(language, "strategy_forms.limit.title") } }
            div { class: "form-grid",
                {field(t(language, "strategy_forms.common.bot_id"), form.read().bot_id.clone(), form, |f, v| f.bot_id = v)}
                {field(t(language, "strategy_forms.common.symbol"), form.read().symbol.clone(), form, |f, v| f.symbol = v)}
                {field(t(language, "strategy_forms.limit.trigger_type"), form.read().trigger_type.clone(), form, |f, v| f.trigger_type = v)}
                {field(t(language, "strategy_forms.limit.trigger_price"), form.read().trigger_price.clone(), form, |f, v| f.trigger_price = v)}
                {field(t(language, "strategy_forms.limit.trigger_percentage"), form.read().trigger_percentage.clone(), form, |f, v| f.trigger_percentage = v)}
                {field(t(language, "strategy_forms.limit.trigger_market_cap"), form.read().trigger_market_cap.clone(), form, |f, v| f.trigger_market_cap = v)}
                {field(t(language, "strategy_forms.common.side"), form.read().side.clone(), form, |f, v| f.side = v)}
                {field(t(language, "strategy_forms.common.quantity"), form.read().quantity.clone(), form, |f, v| f.quantity = v)}
                {field(t(language, "strategy_forms.common.max_slippage"), form.read().max_slippage.clone(), form, |f, v| f.max_slippage = v)}
                {field(t(language, "strategy_forms.limit.expires_at_iso"), form.read().expires_at.clone(), form, |f, v| f.expires_at = v)}
            }
            pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                "{preview()}"
            }
        }
    }
}

#[component]
pub fn DCAFormCard() -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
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
            h3 { style: "color: var(--accent-brand); margin: 0 0 0.4rem;", { t(language, "strategy_forms.dca.title") } }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                { t(language, "strategy_forms.dca.body") }
            }
            div { class: "form-grid",
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.bot_id") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.dca.bot_id_placeholder\")}",
                        value: "{form.read().bot_id}",
                        oninput: move |evt| form.with_mut(|f| f.bot_id = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "strategy_forms.dca.bot_id_hint") } }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.symbol") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.dca.symbol_placeholder\")}",
                        value: "{form.read().symbol}",
                        oninput: move |evt| form.with_mut(|f| f.symbol = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.dca.interval_type") } }
                    select {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().interval_type}",
                        onchange: move |evt| form.with_mut(|f| f.interval_type = evt.value()),
                        option { value: "minute", { t(language, "strategy_forms.dca.interval_minutes") } }
                        option { value: "hour", { t(language, "strategy_forms.dca.interval_hours") } }
                        option { value: "day", { t(language, "strategy_forms.dca.interval_days") } }
                        option { value: "week", { t(language, "strategy_forms.dca.interval_weeks") } }
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.dca.interval_value") } }
                    input {
                        r#type: "number",
                        min: "1",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        value: "{form.read().interval_value}",
                        oninput: move |evt| form.with_mut(|f| f.interval_value = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "strategy_forms.dca.interval_value_hint") } }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.dca.amount_per_execution") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.dca.amount_placeholder\")}",
                        value: "{form.read().amount_per_execution}",
                        oninput: move |evt| form.with_mut(|f| f.amount_per_execution = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.dca.total_budget") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.dca.total_budget_placeholder\")}",
                        value: "{form.read().total_budget}",
                        oninput: move |evt| form.with_mut(|f| f.total_budget = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.dca.expires_at_optional") } }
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
                { t(language, "strategy_forms.dca.create") }
            }
            if let Some(message) = &status.read().clone() {
                div { style: "margin-top: 0.5rem; color: var(--text-muted); font-size: 0.88rem;", "{message}" }
            }
            details { style: "margin-top: 0.85rem;",
                summary { style: "color: var(--accent-brand); cursor: pointer; font-weight: 700;", { t(language, "strategy_forms.common.show_payload") } }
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
    // ── Validated backtest stats (2y · 1h · $10k initial, realistic fees) ─
    #[serde(default)]
    pub backtest_return_pct: f64,
    /// Compound monthly return derived over 24 months.
    #[serde(default)]
    pub backtest_monthly_return_pct: f64,
    #[serde(default)]
    pub backtest_max_drawdown_pct: f64,
    #[serde(default)]
    pub backtest_sharpe: f64,
    #[serde(default)]
    pub backtest_win_rate_pct: f64,
    #[serde(default)]
    pub backtest_trade_events: i32,
    // ── Monte Carlo projection ─────────────────────────────────────────────
    #[serde(default)]
    pub mc_iterations: i32,
    #[serde(default)]
    pub mc_horizon_steps: i32,
    #[serde(default)]
    pub mc_profit_probability: f64,
    #[serde(default)]
    pub mc_p05: f64,
    #[serde(default)]
    pub mc_median_ending: f64,
    #[serde(default)]
    pub mc_avg_ending: f64,
    #[serde(default)]
    pub mc_p95: f64,
    #[serde(default)]
    pub mc_std_dev: f64,
    #[serde(default)]
    pub mc_best: f64,
    #[serde(default)]
    pub mc_worst: f64,
    #[serde(default)]
    pub mc_max_drawdown_pct: f64,
    #[serde(default)]
    pub mc_sharpe: f64,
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
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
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
                    sources_status.set(Some(t(language, "strategy_forms.copy.loading_sources").to_string()));
                    match fetch_public_copy_sources().await {
                        Ok(items) => {
                            if let Some(first) = items.first() {
                                if selected_source_id.peek().is_empty() {
                                    selected_source_id.set(first.bot_id.clone());
                                }
                            }
                            sources_status.set(if items.is_empty() {
                                Some(t(language, "strategy_forms.copy.no_sources").to_string())
                            } else {
                                Some(format!("{} {}", items.len(), t(language, "strategy_forms.copy.sources_loaded_suffix")))
                            });
                            sources.set(items);
                        }
                        Err(err) => sources_status.set(Some(format!("{} {err}", t(language, "strategy_forms.copy.load_failed")))),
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
                    follow_status.set(Some(t(language, "strategy_forms.copy.source_required").to_string()));
                    return;
                }
                let stored_credential = credential_id.read().trim().to_string();
                let inline_key = api_key.read().trim().to_string();
                let inline_secret = api_secret.read().trim().to_string();
                let inline_passphrase = api_passphrase.read().trim().to_string();
                if stored_credential.is_empty() && (inline_key.is_empty() || inline_secret.is_empty()) {
                    follow_status.set(Some(
                        t(language, "strategy_forms.copy.credentials_required").to_string(),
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
                follow_status.set(Some(t(language, "strategy_forms.copy.following_status").to_string()));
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
                        &format!("/api/trading-presets/sources/{id}/apply"),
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
                follow_status.set(Some(t(language, "strategy_forms.copy.web_only").to_string()));
            }
        }
    };

    let selected_id_value = selected_source_id.read().clone();

    rsx! {
        div { class: "card", style: "margin-top: 1rem; padding: 1rem;",
            h3 { style: "color: var(--accent-brand); margin: 0 0 0.4rem;", { t(language, "strategy_forms.copy.title") } }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                { t(language, "strategy_forms.copy.body") }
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
                                // Section 1: live activity (this bot's live trading record).
                                // Hidden when total_trades == 0 to keep the card uncluttered.
                                if source.total_trades > 0 {
                                    div { style: "color: rgba(148,163,184,0.6); font-size: 0.66rem; letter-spacing: 0.05em; text-transform: uppercase; margin-bottom: 0.25rem;", { t(language, "strategy_forms.copy.section.live") } }
                                    div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; font-size: 0.75rem; margin-bottom: 0.55rem;",
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.win_rate\")} {source.win_rate:.1}%" }
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.trades\")} {source.total_trades}" }
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.profit\")} ${source.profit:.2}" }
                                    }
                                }
                                // Section 2: validated backtest (2y on 1h candles).
                                // Always shown — every cataloged seed has positive stats here.
                                div { style: "color: rgba(148,163,184,0.6); font-size: 0.66rem; letter-spacing: 0.05em; text-transform: uppercase; margin-bottom: 0.25rem;", { t(language, "strategy_forms.copy.section.backtest") } }
                                div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; font-size: 0.75rem; margin-bottom: 0.55rem;",
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(74,222,128,0.18); color: #cffadc; font-weight: 700;", "{t(language, \"strategy_forms.copy.monthly_return\")} {source.backtest_monthly_return_pct:+.2}%" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(74,222,128,0.10); color: #cffadc;", "{t(language, \"strategy_forms.copy.return_2y\")} {source.backtest_return_pct:+.1}%" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(248,180,100,0.16); color: rgba(248,180,100,1);", "{t(language, \"strategy_forms.copy.max_dd\")} {source.backtest_max_drawdown_pct:.1}%" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.sharpe\")} {source.backtest_sharpe:.2}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.win_rate\")} {source.backtest_win_rate_pct:.1}%" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.bt_trades\")} {source.backtest_trade_events}" }
                                }
                                // Section 3: Monte Carlo forward-looking. Colour the
                                // profit-probability chip green ≥50%, amber 35-50%,
                                // red <35% so users see at-a-glance whether the
                                // forward edge is robust.
                                div { style: "color: rgba(148,163,184,0.6); font-size: 0.66rem; letter-spacing: 0.05em; text-transform: uppercase; margin-bottom: 0.25rem;", { t(language, "strategy_forms.copy.section.monte_carlo") } }
                                div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; font-size: 0.75rem; margin-bottom: 0.55rem;",
                                    {
                                        let pp = source.mc_profit_probability;
                                        let (bg, fg) = if pp >= 50.0 {
                                            ("rgba(74,222,128,0.18)", "#cffadc")
                                        } else if pp >= 35.0 {
                                            ("rgba(248,180,100,0.18)", "rgba(248,180,100,1)")
                                        } else {
                                            ("rgba(248,113,113,0.20)", "rgba(252,165,165,1)")
                                        };
                                        rsx! {
                                            span {
                                                style: format!("padding: 0.2rem 0.5rem; border-radius: 999px; background: {}; color: {};", bg, fg),
                                                "{t(language, \"strategy_forms.copy.mc_profit_prob\")} {pp:.0}%"
                                            }
                                        }
                                    }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_median\")} ${source.mc_median_ending:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_avg\")} ${source.mc_avg_ending:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_p05\")} ${source.mc_p05:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_p95\")} ${source.mc_p95:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_worst\")} ${source.mc_worst:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(255,255,255,0.06);", "{t(language, \"strategy_forms.copy.mc_best\")} ${source.mc_best:.0}" }
                                    span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(248,180,100,0.16); color: rgba(248,180,100,1);", "{t(language, \"strategy_forms.copy.max_dd\")} {source.mc_max_drawdown_pct:.1}%" }
                                }
                                div { style: "font-size: 0.66rem; color: rgba(148,163,184,0.55); margin-top: -0.3rem; margin-bottom: 0.4rem;",
                                    "{t(language, \"strategy_forms.copy.mc_caption\")} {source.mc_iterations} \u{00d7} {source.mc_horizon_steps}"
                                }
                                // Sim/live badge — visually distinct from the metric chips.
                                div { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; font-size: 0.7rem;",
                                    if source.simulation_mode {
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(96,165,250,0.18); color: #cfe0ff;", { t(language, "strategy_forms.copy.sim") } }
                                    } else {
                                        span { style: "padding: 0.2rem 0.5rem; border-radius: 999px; background: rgba(74,222,128,0.18); color: #d2edff;", { t(language, "strategy_forms.copy.live") } }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "form-grid", style: "margin-bottom: 0.85rem;",
                {field_select_broker(language, broker_slug)}
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.copy.stored_credential_id") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.copy.stored_credential_placeholder\")}",
                        value: "{credential_id.read()}",
                        oninput: move |evt| credential_id.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.api_key") } }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.copy.api_key_placeholder\")}",
                        value: "{api_key.read()}",
                        oninput: move |evt| api_key.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.api_secret") } }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.copy.api_secret_placeholder\")}",
                        value: "{api_secret.read()}",
                        oninput: move |evt| api_secret.set(evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.copy.passphrase") } }
                    input {
                        r#type: "password",
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.copy.passphrase_placeholder\")}",
                        value: "{api_passphrase.read()}",
                        oninput: move |evt| api_passphrase.set(evt.value()),
                    }
                }
                {field_pct(language, t(language, "strategy_forms.copy.copy_percentage"), t(language, "strategy_forms.copy.copy_percentage_hint"), copy_percentage)}
                {field_pct(language, t(language, "strategy_forms.copy.max_per_trade"), t(language, "strategy_forms.copy.max_per_trade_hint"), max_per_trade)}
                {field_pct(language, t(language, "strategy_forms.copy.min_per_trade"), t(language, "strategy_forms.copy.min_per_trade_hint"), min_per_trade)}
                {field_pct(language, t(language, "strategy_forms.copy.slippage_tolerance"), t(language, "strategy_forms.copy.slippage_tolerance_hint"), slippage_tolerance)}
            }
            div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; align-items: center;",
                button {
                    r#type: "button",
                    class: "btn btn-primary",
                    disabled: *follow_pending.read(),
                    onclick: follow_one_click,
                    { if *follow_pending.read() { t(language, "strategy_forms.copy.following_button") } else { t(language, "strategy_forms.copy.follow_button") } }
                }
                small { style: "color: var(--text-muted);", { t(language, "strategy_forms.copy.tip") } }
            }
            if let Some(message) = follow_status.read().clone() {
                div { style: "margin-top: 0.65rem; padding: 0.65rem 0.8rem; border-radius: 12px; background: rgba(255,255,255,0.04); color: var(--text-light); font-size: 0.88rem;",
                    "{message}"
                }
            }
        }
    }
}

fn field_pct(_language: Language, label: &'static str, hint: &'static str, mut signal: Signal<String>) -> Element {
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

fn field_select_broker(language: Language, mut signal: Signal<String>) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.broker") } }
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
            small { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "strategy_forms.copy.broker_hint") } }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_public_copy_sources() -> Result<Vec<PublicCopySourceCard>, String> {
    let text = grpc_text("GET", "/api/trading-presets/sources", None).await?;
    serde_json::from_str(&text).map_err(|err| format!("Could not parse copy sources: {err}"))
}

#[component]
pub fn SniperFormCard() -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();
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
            h3 { style: "color: var(--accent-brand); margin: 0 0 0.4rem;", { t(language, "strategy_forms.sniper.title") } }
            p { style: "color: var(--text-muted); margin: 0 0 0.95rem; font-size: 0.92rem; line-height: 1.55;",
                { t(language, "strategy_forms.sniper.body") }
            }
            div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "strategy_forms.sniper.required") } }
            div { class: "form-grid", style: "margin-bottom: 0.95rem;",
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.bot_id") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.sniper.bot_id_placeholder\")}",
                        value: "{form.read().bot_id}",
                        oninput: move |evt| form.with_mut(|f| f.bot_id = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.common.chain") } }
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
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.sniper.dex") } }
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
                    label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", { t(language, "strategy_forms.sniper.buy_amount") } }
                    input {
                        style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                        placeholder: "{t(language, \"strategy_forms.sniper.buy_amount_placeholder\")}",
                        value: "{form.read().buy_amount}",
                        oninput: move |evt| form.with_mut(|f| f.buy_amount = evt.value()),
                    }
                    small { style: "color: var(--text-muted); font-size: 0.78rem;", { t(language, "strategy_forms.sniper.buy_amount_hint") } }
                }
            }
            div { style: "color: rgba(189,202,216,0.72); font-size: 0.72rem; letter-spacing: 0.06em; text-transform: uppercase; font-weight: 700; margin-bottom: 0.45rem;", { t(language, "strategy_forms.sniper.exit_rules") } }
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
                        span { { t(language, "strategy_forms.sniper.auto_sell") } }
                    }
                }
                {field_sniper(t(language, "strategy_forms.sniper.take_profit"), form.read().take_profit_percentage.clone(), form, |f, v| f.take_profit_percentage = v)}
                {field_sniper(t(language, "strategy_forms.sniper.stop_loss"), form.read().stop_loss_percentage.clone(), form, |f, v| f.stop_loss_percentage = v)}
                {field_sniper(t(language, "strategy_forms.sniper.trailing_stop"), form.read().trailing_stop_percentage.clone(), form, |f, v| f.trailing_stop_percentage = v)}
            }
            details {
                summary { style: "color: var(--accent-brand); cursor: pointer; font-weight: 700; margin-bottom: 0.55rem;", { t(language, "strategy_forms.sniper.advanced_filters") } }
                div { class: "form-grid",
                    {field_sniper(t(language, "strategy_forms.common.max_slippage"), form.read().max_slippage.clone(), form, |f, v| f.max_slippage = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.gas_price_multiplier"), form.read().gas_price_multiplier.clone(), form, |f, v| f.gas_price_multiplier = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.max_retries"), form.read().max_retries.clone(), form, |f, v| f.max_retries = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.retry_delay_ms"), form.read().retry_delay_ms.clone(), form, |f, v| f.retry_delay_ms = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.snipe_delay_ms"), form.read().snipe_delay_ms.clone(), form, |f, v| f.snipe_delay_ms = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.max_market_cap_usd"), form.read().max_market_cap.clone(), form, |f, v| f.max_market_cap = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.min_liquidity_usd"), form.read().min_liquidity.clone(), form, |f, v| f.min_liquidity = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.max_buy_tax"), form.read().max_buy_tax.clone(), form, |f, v| f.max_buy_tax = v)}
                    {field_sniper(t(language, "strategy_forms.sniper.max_sell_tax"), form.read().max_sell_tax.clone(), form, |f, v| f.max_sell_tax = v)}
                }
            }
            button {
                r#type: "button",
                class: "btn btn-primary",
                style: "margin-top: 0.85rem;",
                onclick: submit,
                { t(language, "strategy_forms.sniper.create") }
            }
            if let Some(message) = &status.read().clone() {
                div { style: "margin-top: 0.5rem; color: var(--text-muted); font-size: 0.88rem;", "{message}" }
            }
            details { style: "margin-top: 0.85rem;",
                summary { style: "color: var(--accent-brand); cursor: pointer; font-weight: 700;", { t(language, "strategy_forms.common.show_payload") } }
                pre { style: "background: var(--primary-dark); color: var(--text-light); padding: 0.5rem; border-radius: 6px; font-size: 0.8rem; overflow-x: auto;",
                    "{preview()}"
                }
            }
        }
    }
}

fn field<F: Fn(&mut LimitOrderForm, String) + 'static>(
    label: &str,
    value: String,
    mut form: Signal<LimitOrderForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
            }
        }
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
    value: String,
    mut form: Signal<SniperForm>,
    setter: F,
) -> Element {
    rsx! {
        div { class: "form-group",
            label { style: "display:block; color: var(--text-light); margin-bottom: 0.25rem;", "{label}" }
            input {
                style: "width: 100%; padding: 0.5rem; background: var(--primary-dark); border: 1px solid var(--border-color); color: var(--text-light); border-radius: 6px;",
                value: "{value}",
                oninput: move |evt| form.with_mut(|f| setter(f, evt.value())),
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
    send_authed_json("POST", "/api/trading-presets", Some(body)).await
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
