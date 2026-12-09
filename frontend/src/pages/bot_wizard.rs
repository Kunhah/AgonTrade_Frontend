//! Create a bot in four short steps: market, strategy, amount, mode.
//!
//! The full bot form still exists as "Advanced settings"; this page covers
//! the common case in five clicks from anywhere in the app (the "+ Create
//! bot" button in the top bar, dashboard empty states, the scanner, the
//! marketplace and "Promote to live" all land here, prefilled through the
//! query string: `asset`, `market=futures`, `leverage`, `strategy`,
//! `amount`, `mode=live`, `venue=<credential id>`).
//!
//! Venue rules the user never sees: a wallet bot is sent as broker
//! `wallet` and the trading engine picks the route (cheapest DEX route
//! through the aggregator for spot, the perps protocol for leverage). An
//! exchange bot uses the user's saved API key for that exchange.
//!
//! The bot is built with the same `BotFormState` + `bot_payload_from_form`
//! the advanced form uses, with a validated strategy template applied, so a
//! wizard bot and a form bot are the same object.

use dioxus::prelude::*;

use crate::components::terminal::bot::StrategyPairMatrix;
use serde::Deserialize;

use crate::components::bot_form::{
    apply_strategy_template, bot_payload_from_form, fetch_strategy_library, BotFormState,
    StrategyTemplateDto,
};
use crate::components::connect_to_trade::ConnectToTradePanel;
use crate::i18n::{t, Language};

/// Assets offered as one-tap chips; any other ticker can be typed.
const POPULAR_ASSETS: &[&str] = &["BTC", "ETH", "SOL", "BNB", "XRP", "DOGE", "AVAX", "LINK"];
const AMOUNT_PRESETS: &[u32] = &[25, 50, 100, 250];
const MAX_LEVERAGE: u32 = 10;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct CredentialRow {
    credential_id: String,
    broker: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    is_active: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
struct WalletStatus {
    #[serde(default)]
    linked: bool,
    #[serde(default)]
    wallet_address: Option<String>,
}

/// Everything the wizard needs to know about the account.
#[derive(Clone, Debug, Default, PartialEq)]
struct Account {
    loaded: bool,
    signed_in: bool,
    credentials: Vec<CredentialRow>,
    wallet: WalletStatus,
}

impl Account {
    fn exchange_credentials(&self) -> Vec<CredentialRow> {
        self.credentials
            .iter()
            .filter(|c| c.is_active && !is_wallet_broker(&c.broker))
            .cloned()
            .collect()
    }
    fn agent_credential(&self) -> Option<String> {
        self.credentials
            .iter()
            .find(|c| c.is_active && c.broker.eq_ignore_ascii_case("hyperliquid"))
            .map(|c| c.credential_id.clone())
    }
    /// Can a live wallet bot run now? Spot needs the linked wallet (token
    /// allowance), leverage needs the trade-only agent.
    fn wallet_ready(&self, futures: bool) -> bool {
        if futures {
            self.agent_credential().is_some()
        } else {
            self.wallet.linked || self.agent_credential().is_some()
        }
    }
}

/// Venues that are part of "your wallet" and never shown by name.
fn is_wallet_broker(broker: &str) -> bool {
    matches!(
        broker.trim().to_ascii_lowercase().as_str(),
        "hyperliquid" | "hl" | "onchain" | "pancakeswap" | "sushiswap" | "gmx" | "gmx_v2" | "wallet"
    )
}

pub fn exchange_label(broker: &str) -> String {
    match broker.trim().to_ascii_lowercase().as_str() {
        "binance" | "binance_spot" | "binance_futures" => "Binance".into(),
        "bybit" => "Bybit".into(),
        "okx" => "OKX".into(),
        "kucoin" => "KuCoin".into(),
        "bitget" => "Bitget".into(),
        "mexc" => "MEXC".into(),
        "kraken" | "kraken_futures" => "Kraken".into(),
        "blofin" => "BloFin".into(),
        "coinbase" => "Coinbase".into(),
        "coinex" => "CoinEx".into(),
        "pacifica" | "solana_perps" => "Solana Perps".into(),
        other => other.to_string(),
    }
}

fn query(name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        crate::utils::navigation::decoded_query_param(name).filter(|v| !v.trim().is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = name;
        None
    }
}

pub fn normalize_asset(raw: &str) -> String {
    let upper: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    for quote in ["USDT", "USDC", "USD"] {
        if let Some(stripped) = upper.strip_suffix(quote) {
            if !stripped.is_empty() {
                return stripped.to_string();
            }
        }
    }
    upper
}

/// Exchange broker id for the chosen market. Binance splits spot and
/// futures into two venues; the others take leverage on the same id.
fn exchange_broker(broker: &str, futures: bool) -> String {
    let b = broker.trim().to_ascii_lowercase();
    match b.as_str() {
        "binance" | "binance_spot" | "binance_futures" => {
            if futures { "binance_futures".into() } else { "binance_spot".into() }
        }
        "kraken" | "kraken_futures" => {
            if futures { "kraken_futures".into() } else { "kraken".into() }
        }
        _ => b,
    }
}

#[derive(Clone, PartialEq)]
struct WizardChoice {
    asset: String,
    /// `None` = wallet; `Some(credential_id)` = that exchange key.
    venue: Option<String>,
    futures: bool,
    leverage: u32,
    strategy: Option<StrategyTemplateDto>,
    amount_usd: String,
    live: bool,
}

fn build_form(choice: &WizardChoice, account: &Account) -> Result<BotFormState, String> {
    let mut form = BotFormState::default();
    if let Some(tpl) = choice.strategy.as_ref() {
        apply_strategy_template(&mut form, tpl);
        form.strategy_id = String::new();
    }
    let strategy_name = choice
        .strategy
        .as_ref()
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "Signal".into());
    form.name = format!("{} · {}", choice.asset, strategy_name);
    form.symbol = format!("{}USDT", choice.asset);
    form.watchlist = form.symbol.clone();
    form.simulation_mode = !choice.live;
    form.position_sizing_mode = "fixed_notional".into();
    form.order_notional_usd = choice.amount_usd.trim().to_string();
    form.quantity = String::new();
    form.leverage = if choice.futures { choice.leverage.max(2).to_string() } else { String::new() };
    match choice.venue.as_deref() {
        None => {
            form.broker = "wallet".into();
            form.credential_id = if choice.live {
                account.agent_credential().unwrap_or_default()
            } else {
                String::new()
            };
        }
        Some(credential_id) => {
            let cred = account
                .credentials
                .iter()
                .find(|c| c.credential_id == credential_id)
                .ok_or_else(|| "The selected exchange key is no longer available.".to_string())?;
            form.broker = exchange_broker(&cred.broker, choice.futures);
            form.credential_id = if choice.live { credential_id.to_string() } else { String::new() };
        }
    }
    Ok(form)
}

#[component]
pub fn BotWizardPage(lang: Language) -> Element {
    let language = lang;
    let mut step = use_signal(|| 1u8);
    let account = use_signal(Account::default);
    let account_reload = use_signal(|| 0u32);
    let strategies = use_signal(Vec::<StrategyTemplateDto>::new);

    let mut asset = use_signal(|| query("asset").map(|a| normalize_asset(&a)).unwrap_or_else(|| "BTC".into()));
    let mut venue = use_signal(|| query("venue"));
    let mut futures = use_signal(|| query("market").as_deref() == Some("futures"));
    let mut leverage = use_signal(|| {
        query("leverage")
            .and_then(|l| l.parse::<u32>().ok())
            .map(|l| l.clamp(2, MAX_LEVERAGE))
            .unwrap_or(3)
    });
    let mut strategy_id = use_signal(|| query("strategy"));
    let matrix_pair = use_signal(|| Option::<String>::None);
    let matrix_strat = use_signal(|| Option::<String>::None);
    let mut amount = use_signal(|| query("amount").unwrap_or_else(|| "50".into()));
    let mut live = use_signal(|| query("mode").as_deref() == Some("live"));
    let mut risk_ack = use_signal(|| false);
    let busy = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);

    // Account state: signed in, saved keys, linked wallet.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let _ = account_reload.read();
        let mut account = account;
        wasm_bindgen_futures::spawn_local(async move {
            use crate::utils::grpc_proxy::grpc_json;
            let me: Result<serde_json::Value, String> =
                crate::utils::http::rest_json("GET", "/api/users/me", None).await;
            if me.is_err() {
                account.set(Account { loaded: true, ..Default::default() });
                return;
            }
            let credentials: Vec<CredentialRow> =
                grpc_json("GET", "/api/credentials", None).await.unwrap_or_default();
            let wallet: WalletStatus =
                grpc_json("GET", "/api/wallet/me", None).await.unwrap_or_default();
            account.set(Account { loaded: true, signed_in: true, credentials, wallet });
        });
    });

    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let mut strategies = strategies;
        wasm_bindgen_futures::spawn_local(async move {
            let list: Vec<StrategyTemplateDto> = fetch_strategy_library()
                .await
                .into_iter()
                .filter(|s| !s.is_variant)
                .collect();
            if strategy_id.peek().is_none() {
                if let Some(first) = list.first() {
                    strategy_id.set(Some(first.id.clone()));
                }
            }
            strategies.set(list);
        });
    });
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (fetch_strategy_library, account_reload, strategies);

    let acct = account.read().clone();
    if acct.loaded && !acct.signed_in {
        return rsx! {
            div { class: "dashboard-page",
                div { class: "main-content", style: "padding-top: 5.5rem;",
                    div { class: "container", style: "max-width: 560px; display: grid; gap: 1rem;",
                        h1 { class: "eq-display eq-display--md", { t(language, "wizard.title") } }
                        p { style: "color: var(--text-muted);", { t(language, "wizard.signin_needed") } }
                        a { class: "btn btn-primary", href: format!("/{}/login", language.as_path()), { t(language, "nav.login") } }
                        a { class: "btn btn-outline-custom", href: format!("/{}/register", language.as_path()), { t(language, "home.cta.start") } }
                    }
                }
            }
        };
    }

    let selected_strategy = strategy_id
        .read()
        .as_ref()
        .and_then(|id| strategies.read().iter().find(|s| &s.id == id).cloned());
    let choice = WizardChoice {
        asset: asset.read().clone(),
        venue: venue.read().clone(),
        futures: *futures.read(),
        leverage: *leverage.read(),
        strategy: selected_strategy.clone(),
        amount_usd: amount.read().clone(),
        live: *live.read(),
    };
    let exchanges = acct.exchange_credentials();
    let venue_label = match choice.venue.as_deref() {
        None => t(language, "wizard.venue.wallet").to_string(),
        Some(id) => exchanges
            .iter()
            .find(|c| c.credential_id == id)
            .map(|c| exchange_label(&c.broker))
            .unwrap_or_else(|| t(language, "wizard.venue.wallet").to_string()),
    };
    let needs_connection = choice.live
        && match choice.venue {
            None => !acct.wallet_ready(choice.futures),
            Some(_) => false,
        };
    let amount_ok = choice.amount_usd.trim().parse::<f64>().map(|v| v >= 5.0).unwrap_or(false);
    let can_create = !choice.asset.is_empty()
        && amount_ok
        && choice.strategy.is_some()
        && !needs_connection
        && (!choice.live || *risk_ack.read())
        && !*busy.read();

    let create = {
        let choice = choice.clone();
        let acct = acct.clone();
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut busy = busy;
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut error = error;
        move |_| {
            let form = match build_form(&choice, &acct) {
                Ok(form) => form,
                Err(err) => {
                    error.set(Some(err));
                    return;
                }
            };
            let payload = match bot_payload_from_form(&form) {
                Ok(p) => p,
                Err(err) => {
                    error.set(Some(err));
                    return;
                }
            };
            #[cfg(target_arch = "wasm32")]
            {
                busy.set(true);
                error.set(None);
                let live = choice.live;
                wasm_bindgen_futures::spawn_local(async move {
                    match create_and_start(payload, live).await {
                        Ok(bot_id) => {
                            let target = format!("/{}/dashboard?bot={}", language.as_path(), bot_id);
                            if let Some(window) = web_sys::window() {
                                let _ = window.location().set_href(&target);
                            }
                        }
                        Err(err) => {
                            error.set(Some(err));
                            busy.set(false);
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = payload;
                error.set(Some(t(language, "wallet_auth.web_only").to_string()));
            }
        }
    };

    let step_now = *step.read();
    let steps = [
        (1u8, t(language, "wizard.step.market")),
        (2, t(language, "wizard.step.strategy")),
        (3, t(language, "wizard.step.amount")),
        (4, t(language, "wizard.step.mode")),
    ];

    rsx! {
        div { class: "dashboard-page bot-wizard",
            div { class: "main-content", style: "padding-top: 5.5rem;",
                div { class: "container", style: "max-width: 980px; display: grid; gap: 1.25rem;",
                    div {
                        h1 { class: "eq-display eq-display--md", style: "margin: 0;", { t(language, "wizard.title") } }
                        p { style: "margin: 0.35rem 0 0; color: var(--text-muted);", { t(language, "wizard.subtitle") } }
                    }
                    ol { class: "wizard-steps", style: "list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 0.5rem;",
                        for (n, label) in steps {
                            li {
                                button {
                                    r#type: "button",
                                    class: "btn",
                                    "aria-current": if n == step_now { "step" } else { "false" },
                                    style: format!(
                                        "width: 100%; text-align: left; padding: 0.6rem 0.75rem; border-radius: 12px; color: var(--text-light); border: 1px solid {}; background: {};",
                                        if n == step_now { "rgba(52, 211, 153, 0.7)" } else { "rgba(148, 163, 184, 0.18)" },
                                        if n < step_now { "rgba(0, 43, 134, 0.35)" } else { "rgba(10, 14, 22, 0.6)" },
                                    ),
                                    onclick: move |_| step.set(n),
                                    span { style: "display: block; font-size: 0.72rem; color: var(--text-muted);", "{n}" }
                                    "{label}"
                                }
                            }
                        }
                    }

                    div { style: "display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(240px, 1fr); gap: 1rem; align-items: start;", class: "wizard-layout",
                        div { class: "eq-panel eq-panel--no-crosshair", style: "display: grid; gap: 1rem;",
                            if step_now == 1 {
                                div { class: "form-group", style: "margin: 0;",
                                    label { class: "form-label", r#for: "wizard-asset", { t(language, "wizard.market.asset") } }
                                    input {
                                        id: "wizard-asset",
                                        class: "form-input",
                                        value: "{asset.read()}",
                                        placeholder: "BTC",
                                        oninput: move |e| asset.set(normalize_asset(&e.value())),
                                    }
                                    div { style: "display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.5rem;",
                                        for a in POPULAR_ASSETS.iter() {
                                            button {
                                                r#type: "button",
                                                class: if asset.read().as_str() == *a { "btn btn-primary" } else { "btn btn-outline-custom" },
                                                style: "padding: 0.3rem 0.75rem;",
                                                onclick: move |_| asset.set(a.to_string()),
                                                "{a}"
                                            }
                                        }
                                    }
                                }
                                if !exchanges.is_empty() {
                                    div { class: "form-group", style: "margin: 0;",
                                        label { class: "form-label", r#for: "wizard-venue", { t(language, "wizard.market.venue") } }
                                        select {
                                            id: "wizard-venue",
                                            class: "form-input",
                                            value: venue.read().clone().unwrap_or_else(|| "wallet".into()),
                                            onchange: move |e| {
                                                let v = e.value();
                                                venue.set(if v == "wallet" { None } else { Some(v) });
                                            },
                                            option { value: "wallet", { t(language, "wizard.venue.wallet_default") } }
                                            for c in exchanges.iter() {
                                                option { value: "{c.credential_id}", { format!("{} · {}", exchange_label(&c.broker), c.label) } }
                                            }
                                        }
                                    }
                                }
                                div { class: "form-group", style: "margin: 0;",
                                    span { class: "form-label", { t(language, "wizard.market.type") } }
                                    div { class: "dex-mode-switch", role: "radiogroup", style: "display: flex; gap: 0.5rem;",
                                        button {
                                            r#type: "button",
                                            role: "radio",
                                            "aria-checked": if !*futures.read() { "true" } else { "false" },
                                            class: if !*futures.read() { "btn btn-primary" } else { "btn btn-outline-custom" },
                                            onclick: move |_| futures.set(false),
                                            { t(language, "wizard.market.spot") }
                                        }
                                        button {
                                            r#type: "button",
                                            role: "radio",
                                            "aria-checked": if *futures.read() { "true" } else { "false" },
                                            class: if *futures.read() { "btn btn-primary" } else { "btn btn-outline-custom" },
                                            onclick: move |_| futures.set(true),
                                            { t(language, "wizard.market.futures") }
                                        }
                                    }
                                }
                                if *futures.read() {
                                    div { class: "form-group", style: "margin: 0;",
                                        label { class: "form-label", r#for: "wizard-leverage",
                                            { t(language, "wizard.market.leverage") } " " strong { "{leverage.read()}x" }
                                        }
                                        input {
                                            id: "wizard-leverage",
                                            r#type: "range",
                                            min: "2",
                                            max: "{MAX_LEVERAGE}",
                                            step: "1",
                                            value: "{leverage.read()}",
                                            style: "width: 100%;",
                                            oninput: move |e| {
                                                if let Ok(v) = e.value().parse::<u32>() {
                                                    leverage.set(v.clamp(2, MAX_LEVERAGE));
                                                }
                                            },
                                        }
                                        p { style: "margin: 0.3rem 0 0; color: var(--text-muted); font-size: 0.85rem;", { t(language, "wizard.market.leverage_hint") } }
                                    }
                                }
                            }
                            if step_now == 2 {
                                if strategies.read().is_empty() {
                                    p { style: "color: var(--text-muted);", { t(language, "bot_form.strategy.loading") } }
                                }
                                div { style: "display: grid; gap: 0.6rem;",
                                    for (idx, s) in strategies.read().iter().take(6).cloned().enumerate() {
                                        button {
                                            r#type: "button",
                                            role: "radio",
                                            "aria-checked": if strategy_id.read().as_deref() == Some(s.id.as_str()) { "true" } else { "false" },
                                            class: "btn",
                                            style: format!(
                                                "text-align: left; display: grid; gap: 0.25rem; padding: 0.8rem 0.95rem; border-radius: 14px; color: var(--text-light); border: 1px solid {}; background: rgba(10, 14, 22, 0.6);",
                                                if strategy_id.read().as_deref() == Some(s.id.as_str()) { "rgba(52, 211, 153, 0.7)" } else { "rgba(148, 163, 184, 0.18)" },
                                            ),
                                            onclick: {
                                                let id = s.id.clone();
                                                move |_| strategy_id.set(Some(id.clone()))
                                            },
                                            div { style: "display: flex; justify-content: space-between; gap: 0.5rem;",
                                                strong { "{s.name}" }
                                                if idx == 0 {
                                                    span { class: "eq-pill eq-pill--accent", style: "font-size: 0.7rem;", { t(language, "wizard.strategy.recommended") } }
                                                }
                                            }
                                            span { style: "color: var(--text-muted); font-size: 0.88rem;", "{s.summary}" }
                                            if !s.best_when.is_empty() {
                                                span { style: "color: var(--text-muted); font-size: 0.8rem;", { t(language, "wizard.strategy.best_when") } " " "{s.best_when}" }
                                            }
                                        }
                                    }
                                }
                                // How every catalog strategy did on every pair over the
                                // same window; a cell click picks both strategy and asset.
                                details { style: "margin: 0.4rem 0;",
                                    summary { style: "cursor: pointer; color: var(--accent-brand); font-size: 0.9rem;", { t(language, "term.mx.wizard_open") } }
                                    p { style: "color: var(--text-muted); font-size: 0.84rem; margin: 0.4rem 0;", { t(language, "term.mx.wizard_sub") } }
                                    StrategyPairMatrix {
                                        lang: language,
                                        pair: matrix_pair,
                                        strat: matrix_strat,
                                        live: Vec::new(),
                                        on_pick: move |(sid, sym): (String, String)| {
                                            strategy_id.set(Some(sid));
                                            asset.set(normalize_asset(&crate::components::terminal::base_of(&sym)));
                                        },
                                    }
                                }
                                a {
                                    href: format!("/{}/dashboard?tab=build", language.as_path()),
                                    style: "color: var(--accent-brand); font-size: 0.9rem;",
                                    { t(language, "wizard.advanced_link") }
                                }
                            }
                            if step_now == 3 {
                                div { class: "form-group", style: "margin: 0;",
                                    label { class: "form-label", r#for: "wizard-amount", { t(language, "wizard.amount.label") } }
                                    input {
                                        id: "wizard-amount",
                                        class: "form-input",
                                        inputmode: "decimal",
                                        value: "{amount.read()}",
                                        oninput: move |e| amount.set(e.value()),
                                    }
                                    div { style: "display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.5rem;",
                                        for p in AMOUNT_PRESETS.iter() {
                                            button {
                                                r#type: "button",
                                                class: if amount.read().as_str() == p.to_string() { "btn btn-primary" } else { "btn btn-outline-custom" },
                                                style: "padding: 0.3rem 0.75rem;",
                                                onclick: move |_| amount.set(p.to_string()),
                                                "${p}"
                                            }
                                        }
                                    }
                                    p { style: "margin: 0.5rem 0 0; color: var(--text-muted); font-size: 0.85rem;", { t(language, "wizard.amount.hint") } }
                                    if !amount_ok {
                                        p { role: "alert", style: "margin: 0.3rem 0 0; color: #ffb3ba; font-size: 0.85rem;", { t(language, "wizard.amount.invalid") } }
                                    }
                                }
                            }
                            if step_now == 4 {
                                div { role: "radiogroup", style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.6rem;",
                                    button {
                                        r#type: "button",
                                        role: "radio",
                                        "aria-checked": if !*live.read() { "true" } else { "false" },
                                        class: "btn",
                                        style: format!("text-align: left; display: grid; gap: 0.25rem; padding: 0.8rem 0.95rem; border-radius: 14px; color: var(--text-light); border: 1px solid {};", if !*live.read() { "rgba(52, 211, 153, 0.7)" } else { "rgba(148, 163, 184, 0.18)" }),
                                        onclick: move |_| live.set(false),
                                        strong { { t(language, "bot_form.mode.paper") } }
                                        span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "bot_form.mode.paper.summary") } }
                                    }
                                    button {
                                        r#type: "button",
                                        role: "radio",
                                        "aria-checked": if *live.read() { "true" } else { "false" },
                                        class: "btn",
                                        style: format!("text-align: left; display: grid; gap: 0.25rem; padding: 0.8rem 0.95rem; border-radius: 14px; color: var(--text-light); border: 1px solid {};", if *live.read() { "rgba(251, 191, 36, 0.8)" } else { "rgba(148, 163, 184, 0.18)" }),
                                        onclick: move |_| live.set(true),
                                        strong { { t(language, "bot_form.mode.live") } }
                                        span { style: "color: var(--text-muted); font-size: 0.85rem;", { t(language, "wizard.mode.live_summary") } }
                                    }
                                }
                                if needs_connection {
                                    ConnectToTradePanel {
                                        lang: language,
                                        futures_first: choice.futures,
                                        on_changed: move |_| {
                                            let mut reload = account_reload;
                                            reload.set(reload() + 1);
                                        },
                                    }
                                }
                                if *live.read() {
                                    label { class: "form-label", style: "display: flex; gap: 0.6rem; align-items: flex-start;",
                                        input {
                                            r#type: "checkbox",
                                            checked: *risk_ack.read(),
                                            oninput: move |_| {
                                                let v = *risk_ack.read();
                                                risk_ack.set(!v);
                                            },
                                        }
                                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "wizard.mode.risk_ack") } }
                                    }
                                }
                            }
                            div { style: "display: flex; gap: 0.6rem; justify-content: space-between; flex-wrap: wrap;",
                                if step_now > 1 {
                                    button { r#type: "button", class: "btn btn-outline-custom", onclick: move |_| step.set(step_now - 1), { t(language, "register.back") } }
                                } else {
                                    span {}
                                }
                                if step_now < 4 {
                                    button { r#type: "button", class: "btn btn-primary", onclick: move |_| step.set(step_now + 1), { t(language, "wizard.next") } }
                                }
                            }
                        }

                        aside { class: "eq-panel eq-panel--accent eq-panel--no-crosshair", style: "display: grid; gap: 0.6rem; position: sticky; top: 6rem;",
                            div { class: "eq-kicker", { t(language, "wizard.summary") } }
                            dl { style: "margin: 0; display: grid; grid-template-columns: auto 1fr; gap: 0.35rem 0.8rem; font-size: 0.92rem;",
                                dt { style: "color: var(--text-muted);", { t(language, "wizard.step.market") } }
                                dd { style: "margin: 0; color: var(--text-light);",
                                    "{choice.asset} · "
                                    if choice.futures { { format!("{} {}x", t(language, "wizard.market.futures"), choice.leverage) } } else { { t(language, "wizard.market.spot") } }
                                }
                                dt { style: "color: var(--text-muted);", { t(language, "wizard.summary.venue") } }
                                dd { style: "margin: 0; color: var(--text-light);", "{venue_label}" }
                                dt { style: "color: var(--text-muted);", { t(language, "wizard.step.strategy") } }
                                dd { style: "margin: 0; color: var(--text-light);", { selected_strategy.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "—".into()) } }
                                dt { style: "color: var(--text-muted);", { t(language, "wizard.step.amount") } }
                                dd { style: "margin: 0; color: var(--text-light);", "${choice.amount_usd}" }
                                dt { style: "color: var(--text-muted);", { t(language, "wizard.step.mode") } }
                                dd { style: "margin: 0; color: var(--text-light);",
                                    if choice.live { { t(language, "bot_form.mode.live") } } else { { t(language, "bot_form.mode.paper") } }
                                }
                            }
                            if choice.venue.is_none() {
                                p { style: "margin: 0; color: var(--text-muted); font-size: 0.82rem;", { t(language, "wizard.summary.routing") } }
                            }
                            button {
                                r#type: "button",
                                class: "btn btn-primary",
                                style: "width: 100%;",
                                disabled: !can_create,
                                onclick: create,
                                if *busy.read() { { t(language, "bot_form.action.creating") } } else { { t(language, "wizard.create") } }
                            }
                            if needs_connection {
                                p { style: "margin: 0; color: var(--text-muted); font-size: 0.82rem;", { t(language, "wizard.connect_first") } }
                            }
                            if let Some(err) = error.read().clone() {
                                p { role: "alert", style: "margin: 0; color: #ffb3ba; font-size: 0.88rem;", "{err}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// POST the bot, then start it. A bot that was created but did not start
/// still counts as created; the error says so and the dashboard shows it.
#[cfg(target_arch = "wasm32")]
async fn create_and_start(payload: serde_json::Value, live: bool) -> Result<String, String> {
    use crate::utils::grpc_proxy::grpc_text;
    use crate::utils::http::friendly_error_message;

    if live {
        let _ = grpc_text("POST", "/api/users/me/risk-acknowledge", None).await;
    }
    let text = grpc_text("POST", "/api/bots", Some(payload.to_string()))
        .await
        .map_err(|e| friendly_error_message(&e))?;
    let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
        return Err(value
            .get("error")
            .or_else(|| value.get("message"))
            .and_then(|v| v.as_str())
            .unwrap_or("The bot could not be created.")
            .to_string());
    }
    let bot_id = value
        .get("bot_id")
        .or_else(|| value.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "The server did not return the new bot's id.".to_string())?;
    if let Err(err) = crate::grpc::start_bot(&bot_id).await {
        return Err(format!(
            "The bot was created but could not start: {}. Open it in the dashboard to retry.",
            friendly_error_message(&err)
        ));
    }
    Ok(bot_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_normalization() {
        assert_eq!(normalize_asset(" btcusdt "), "BTC");
        assert_eq!(normalize_asset("eth/usdc"), "ETH");
        assert_eq!(normalize_asset("sol"), "SOL");
    }

    #[test]
    fn exchange_futures_venues() {
        assert_eq!(exchange_broker("binance_spot", true), "binance_futures");
        assert_eq!(exchange_broker("binance_futures", false), "binance_spot");
        assert_eq!(exchange_broker("bybit", true), "bybit");
    }

    #[test]
    fn wallet_bot_payload_hides_venue() {
        let choice = WizardChoice {
            asset: "ETH".into(),
            venue: None,
            futures: true,
            leverage: 5,
            strategy: None,
            amount_usd: "100".into(),
            live: false,
        };
        let form = build_form(&choice, &Account::default()).unwrap();
        assert_eq!(form.broker, "wallet");
        assert_eq!(form.leverage, "5");
        assert!(form.simulation_mode);
        let payload = bot_payload_from_form(&form).unwrap();
        assert_eq!(payload["broker"], "wallet");
        assert_eq!(payload["position_sizing_mode"], "fixed_notional");
    }
}
