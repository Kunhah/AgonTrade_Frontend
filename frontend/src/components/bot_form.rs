use dioxus::prelude::*;
use crate::i18n::{t, Language};
use serde::{Serialize, Deserialize};
use serde_json::Value;
use std::collections::BTreeMap;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

const BOT_FORM_CSS: &str = r#"
    .bot-form-shell {
        position: relative;
        overflow: hidden;
    }

    .bot-form-shell::before {
        content: '';
        position: absolute;
        inset: 0;
        background:
            radial-gradient(circle at top right, rgba(0, 182, 133, 0.10), transparent 28%),
            linear-gradient(90deg, rgba(255,255,255,0.02) 1px, transparent 1px);
        background-size: auto, 44px 44px;
        mask-image: linear-gradient(180deg, rgba(0,0,0,0.38), transparent 88%);
        pointer-events: none;
    }

    .bot-form-shell > * {
        position: relative;
        z-index: 1;
    }

    .bot-form-section {
        margin-top: 1.4rem;
        padding: 1.1rem 1.15rem 1.2rem;
        border-radius: 16px;
        border: 1px solid rgba(211, 223, 236, 0.08);
        background: rgba(255, 255, 255, 0.025);
    }

    .bot-form-section--accent {
        border-color: rgba(63, 207, 155, 0.22);
        background:
            linear-gradient(180deg, rgba(6, 14, 22, 0.94), rgba(4, 9, 14, 0.94)),
            radial-gradient(circle at 95% 10%, rgba(63, 207, 155, 0.18), transparent 45%);
    }

    .bot-form-section__head {
        display: grid;
        gap: 0.2rem;
        margin-bottom: 0.85rem;
    }

    .bot-form-section__num {
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.7rem;
        font-weight: 700;
        letter-spacing: 0.18em;
        text-transform: uppercase;
        color: rgba(63, 207, 155, 0.75);
    }

    .bot-form-section__title {
        font-family: "Space Grotesk", "IBM Plex Sans", sans-serif;
        font-size: 1.18rem;
        font-weight: 700;
        letter-spacing: -0.015em;
        color: var(--text-light);
    }

    .bot-form-section__desc {
        margin: 0;
        color: rgba(223, 232, 228, 0.72);
        font-size: 0.9rem;
        line-height: 1.55;
    }

    .bot-form-chip-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.55rem;
    }

    .bot-form-chip {
        flex: 1 1 14rem;
        min-width: 12rem;
        padding: 0.85rem 1rem;
        border-radius: 16px;
        border: 1px solid rgba(0, 104, 78, 0.9);
        background: linear-gradient(180deg, rgba(0, 43, 33, 0.98), rgba(1, 20, 17, 0.98));
        color: rgba(218, 255, 241, 0.88);
        cursor: pointer;
        text-align: left;
        font-weight: 700;
        line-height: 1.4;
        transition: transform 140ms ease, border-color 140ms ease, background 140ms ease, color 140ms ease, box-shadow 140ms ease;
    }

    .bot-form-chip__title {
        display: block;
        font-size: 0.95rem;
        margin-bottom: 0.2rem;
    }

    .bot-form-chip__sub {
        display: block;
        font-weight: 500;
        font-size: 0.82rem;
        color: rgba(218, 255, 241, 0.62);
    }

    .bot-form-chip:hover {
        transform: translateY(-1px);
        border-color: rgba(0, 182, 133, 0.34);
        color: #f8fafc;
        box-shadow: 0 10px 24px rgba(0, 0, 0, 0.18);
    }

    .bot-form-chip.is-active {
        border-color: rgba(74, 222, 128, 0.86);
        background: linear-gradient(135deg, rgba(0, 125, 86, 0.98), rgba(0, 83, 65, 0.98));
        color: #f8fafc;
        box-shadow: inset 0 0 0 1px rgba(209, 250, 229, 0.18), 0 12px 28px rgba(0, 0, 0, 0.24);
    }

    .bot-form-chip.is-active .bot-form-chip__sub {
        color: rgba(220, 252, 231, 0.85);
    }

    .bot-form-tf-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.4rem;
        margin-top: 0.45rem;
    }

    .bot-form-tf-chip {
        padding: 0.42rem 0.85rem;
        border-radius: 999px;
        border: 1px solid rgba(0, 104, 78, 0.7);
        background: rgba(1, 20, 17, 0.6);
        color: rgba(218, 255, 241, 0.78);
        cursor: pointer;
        font-family: "IBM Plex Mono", monospace;
        font-size: 0.78rem;
        font-weight: 700;
        letter-spacing: 0.06em;
    }

    .bot-form-tf-chip.is-active {
        border-color: rgba(74, 222, 128, 0.86);
        background: linear-gradient(135deg, rgba(0, 125, 86, 0.98), rgba(0, 83, 65, 0.98));
        color: #f8fafc;
    }

    .bot-form-submit-btn {
        margin-top: 0.95rem;
        min-width: 13rem;
        padding: 1rem 1.4rem;
        border-radius: 22px;
        border: 1px solid rgba(74, 222, 128, 0.72);
        background: linear-gradient(135deg, rgba(0, 125, 86, 0.98), rgba(0, 70, 55, 0.98));
        color: #f8fafc;
        cursor: pointer;
        font-weight: 800;
        letter-spacing: 0.02em;
        box-shadow: inset 0 0 0 1px rgba(0, 182, 133, 0.10), 0 12px 30px rgba(0, 0, 0, 0.22);
    }

    .bot-form-secondary-btn {
        min-width: 10rem;
        padding: 0.9rem 1.25rem;
        border-radius: 18px;
        border: 1px solid rgba(0, 116, 86, 0.72);
        background: linear-gradient(180deg, rgba(0, 67, 50, 0.96), rgba(1, 28, 23, 0.98));
        color: #f8fafc;
        cursor: pointer;
        font-weight: 700;
        transition: transform 140ms ease, opacity 140ms ease, box-shadow 140ms ease;
    }

    .bot-form-secondary-btn:hover {
        transform: translateY(-1px);
        box-shadow: 0 10px 24px rgba(0, 0, 0, 0.18);
    }

    .bot-form-submit-btn:disabled,
    .bot-form-secondary-btn:disabled {
        cursor: not-allowed;
        opacity: 0.48;
        transform: none;
        box-shadow: none;
    }

    .bot-form-field,
    .bot-form-shell .bot-form-field {
        width: 100%;
        padding: 0.65rem 0.8rem;
        background: rgba(4, 10, 16, 0.85);
        border: 1px solid rgba(211, 223, 236, 0.08);
        color: var(--text-light);
        border-radius: 12px;
        font-family: "IBM Plex Sans", "Inter", sans-serif;
        font-size: 0.95rem;
        transition: border-color 140ms ease, background 140ms ease, box-shadow 140ms ease;
    }

    .bot-form-field:hover {
        border-color: rgba(141, 227, 187, 0.2);
    }

    .bot-form-field:focus,
    .bot-form-field:focus-visible {
        outline: none;
        border-color: rgba(74, 222, 128, 0.55);
        background: rgba(6, 14, 22, 0.95);
        box-shadow: 0 0 0 3px rgba(63, 207, 155, 0.14);
    }

    .bot-form-field::placeholder {
        color: rgba(170, 189, 179, 0.4);
    }

    .bot-form-field--mono {
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.88rem;
        letter-spacing: 0.01em;
    }

    .bot-form-field-label {
        display: block;
        margin-bottom: 0.35rem;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.7rem;
        font-weight: 700;
        letter-spacing: 0.14em;
        text-transform: uppercase;
        color: rgba(170, 189, 179, 0.72);
    }

    .bot-form-hint-panel {
        padding: 0.8rem 1rem;
        border-radius: 14px;
        border: 1px solid rgba(211, 223, 236, 0.08);
        background: rgba(255, 255, 255, 0.025);
        color: rgba(223, 232, 228, 0.72);
        font-size: 0.9rem;
        line-height: 1.55;
    }

    .bot-form-hint-panel strong {
        color: var(--text-light);
    }

    .bot-form-review {
        padding: 1rem 1.15rem;
        border-radius: 16px;
        border: 1px solid rgba(63, 207, 155, 0.22);
        background:
            linear-gradient(180deg, rgba(6, 14, 22, 0.94), rgba(4, 9, 14, 0.94)),
            radial-gradient(circle at 95% 10%, rgba(63, 207, 155, 0.18), transparent 45%);
        display: grid;
        gap: 0.55rem;
    }

    .bot-form-review__kicker {
        margin: 0;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.7rem;
        font-weight: 700;
        letter-spacing: 0.18em;
        text-transform: uppercase;
        color: rgba(63, 207, 155, 0.85);
    }

    .bot-form-review__row {
        display: grid;
        grid-template-columns: minmax(110px, 140px) 1fr;
        gap: 0.75rem;
        color: rgba(223, 232, 228, 0.82);
        font-size: 0.9rem;
        line-height: 1.5;
    }

    .bot-form-review__row > dt {
        margin: 0;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.72rem;
        font-weight: 700;
        letter-spacing: 0.12em;
        text-transform: uppercase;
        color: rgba(170, 189, 179, 0.62);
        align-self: start;
    }

    .bot-form-review__row > dd {
        margin: 0;
        color: var(--text-light);
        font-weight: 600;
    }

    .bot-form-checkbox-row {
        display: flex;
        align-items: center;
        gap: 0.6rem;
        padding: 0.6rem 0.8rem;
        border-radius: 12px;
        border: 1px solid rgba(211, 223, 236, 0.08);
        background: rgba(255, 255, 255, 0.025);
        color: var(--text-light);
        cursor: pointer;
        transition: border-color 140ms ease, background 140ms ease;
    }

    .bot-form-checkbox-row:hover {
        border-color: rgba(141, 227, 187, 0.22);
        background: rgba(255, 255, 255, 0.04);
    }

    .bot-form-checkbox-row input[type="checkbox"] {
        accent-color: var(--accent-green);
        width: 16px;
        height: 16px;
    }

    .bot-form-heading {
        margin: 0 0 0.4rem;
        font-family: "Space Grotesk", "IBM Plex Sans", sans-serif;
        font-size: 1.55rem;
        font-weight: 700;
        letter-spacing: -0.02em;
        color: var(--text-light);
    }

    .bot-form-subheading {
        margin: 0 0 0.4rem;
        color: rgba(223, 232, 228, 0.72);
        font-size: 0.95rem;
        line-height: 1.55;
    }

    .bot-form-heading__kicker {
        display: block;
        margin-bottom: 0.25rem;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.7rem;
        font-weight: 700;
        letter-spacing: 0.2em;
        text-transform: uppercase;
        color: rgba(63, 207, 155, 0.75);
    }

    .bot-form-code {
        background: rgba(4, 10, 16, 0.92);
        color: var(--text-light);
        padding: 0.85rem 1rem;
        border-radius: 12px;
        border: 1px solid rgba(211, 223, 236, 0.08);
        overflow-x: auto;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.82rem;
        line-height: 1.55;
    }

    .bot-form-errors {
        padding: 0.7rem 0.9rem;
        border-radius: 12px;
        border: 1px solid rgba(255, 71, 87, 0.28);
        background: rgba(255, 71, 87, 0.06);
        color: #ffb3ba;
    }

    .bot-form-errors small {
        display: block;
        color: #ffb3ba;
        font-size: 0.88rem;
        line-height: 1.55;
    }

    .bot-form-doc {
        display: grid;
        gap: 0.85rem;
        margin-top: 0.6rem;
    }

    .bot-form-doc-group {
        padding: 0.75rem 0.95rem;
        border-radius: 12px;
        border: 1px solid rgba(211, 223, 236, 0.08);
        background: rgba(4, 10, 16, 0.55);
    }

    .bot-form-doc-group h5 {
        margin: 0 0 0.35rem;
        font-family: "IBM Plex Mono", monospace;
        font-size: 0.72rem;
        letter-spacing: 0.16em;
        text-transform: uppercase;
        color: rgba(63, 207, 155, 0.78);
    }

    .bot-form-doc-group ul {
        margin: 0;
        padding: 0 0 0 1.1rem;
        color: rgba(223, 232, 228, 0.85);
        font-size: 0.86rem;
        line-height: 1.6;
    }

    .bot-form-doc-group code {
        font-family: "IBM Plex Mono", monospace;
        color: var(--accent-green-light, #5eead4);
        font-size: 0.82rem;
    }

    .bot-form-disclosure-summary {
        cursor: pointer;
        color: var(--accent-green);
        font-weight: 700;
        font-size: 0.92rem;
        padding: 0.25rem 0;
        user-select: none;
    }
"#;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuickLaunchRisk {
    Conservative,
    Balanced,
    Aggressive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuickLaunchStyle {
    Trend,
    Swing,
    Scalping,
}

impl QuickLaunchRisk {
    fn label_key(self) -> &'static str {
        match self {
            Self::Conservative => "bot_form.risk.conservative.label",
            Self::Balanced => "bot_form.risk.balanced.label",
            Self::Aggressive => "bot_form.risk.aggressive.label",
        }
    }

    fn summary_key(self) -> &'static str {
        match self {
            Self::Conservative => "bot_form.risk.conservative.summary",
            Self::Balanced => "bot_form.risk.balanced.summary",
            Self::Aggressive => "bot_form.risk.aggressive.summary",
        }
    }
}

impl QuickLaunchStyle {
    fn label_key(self) -> &'static str {
        match self {
            Self::Trend => "bot_form.style.trend.label",
            Self::Swing => "bot_form.style.swing.label",
            Self::Scalping => "bot_form.style.scalping.label",
        }
    }

    fn summary_key(self) -> &'static str {
        match self {
            Self::Trend => "bot_form.style.trend.summary",
            Self::Swing => "bot_form.style.swing.summary",
            Self::Scalping => "bot_form.style.scalping.summary",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BotResearchKind {
    Backtest,
    MonteCarlo,
}

fn default_bot_type() -> String {
    "signal".to_string()
}

fn default_grid_spacing() -> String {
    "arithmetic".to_string()
}

#[derive(Clone, Debug)]
pub struct BotResearchRequest {
    pub kind: BotResearchKind,
    pub form: BotFormState,
    pub advanced_payload: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// `"signal"` (default) or `"grid"`. When `"grid"`, the grid_* fields below are
    /// merged into `indicator_config` at submit time.
    #[serde(default = "default_bot_type")]
    pub bot_type: String,
    #[serde(default)]
    pub grid_lower_price: String,
    #[serde(default)]
    pub grid_upper_price: String,
    #[serde(default)]
    pub grid_count: String,
    #[serde(default)]
    pub grid_total_quote: String,
    #[serde(default = "default_grid_spacing")]
    pub grid_spacing: String,
    #[serde(default)]
    pub grid_stop_lower: String,
    #[serde(default)]
    pub grid_stop_upper: String,
    pub only_best_signal: bool,
    pub is_minimal: bool,
    pub simulation_mode: bool,
    pub strategy_id: String,
    pub org_id: String,
    pub credential_id: String,
    pub api_key: String,
    pub secret_key: String,
    pub passphrase: String,
    pub chain: String,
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
            leverage: "1".to_string(),
            margin_type: String::new(),
            position_side: String::new(),
            timeframe: "15m".to_string(),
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
            ema_short_period: "55".to_string(),
            ema_long_period: "200".to_string(),
            bollinger_period: "20".to_string(),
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
            bot_type: "signal".to_string(),
            grid_lower_price: String::new(),
            grid_upper_price: String::new(),
            grid_count: "10".to_string(),
            grid_total_quote: String::new(),
            grid_spacing: "arithmetic".to_string(),
            grid_stop_lower: String::new(),
            grid_stop_upper: String::new(),
            only_best_signal: false,
            is_minimal: false,
            simulation_mode: true,
            strategy_id: String::new(),
            org_id: String::new(),
            credential_id: String::new(),
            api_key: String::new(),
            secret_key: String::new(),
            passphrase: String::new(),
            chain: String::new(),
        }
    }
}

const COMMON_TIMEFRAMES: &[&str] = &["1m", "5m", "15m", "1h", "4h", "1d"];

#[component]
pub fn BotForm(
    on_created: EventHandler<String>,
    #[props(default)] on_research: Option<EventHandler<BotResearchRequest>>,
    #[props(default = Vec::<StoredCredentialOption>::new())] credentials: Vec<StoredCredentialOption>,
    #[props(default = Vec::<SupportedBrokerOption>::new())] brokers: Vec<SupportedBrokerOption>,
) -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();

    let mut form = use_signal(BotFormState::default);
    let mut quick_risk = use_signal(|| QuickLaunchRisk::Balanced);
    let mut quick_style = use_signal(|| QuickLaunchStyle::Swing);
    let mut advanced_payload = use_signal(|| {
        bot_payload_from_form(&BotFormState::default())
            .and_then(|value| serde_json::to_string_pretty(&value).map_err(|err| err.to_string()))
            .unwrap_or_else(|_| "{}".to_string())
    });
    let mut status = use_signal(|| Option::<String>::None);
    let is_submitting = use_signal(|| false);

    // Read the form snapshot once per render so all derived strings stay coherent.
    let form_state = form.read().clone();

    let creds_ref = credentials.clone();
    let brokers_ref = brokers.clone();

    let indicator_valid = {
        let raw = form_state.indicator_config.trim().to_string();
        raw.is_empty() || serde_json::from_str::<serde_json::Value>(&raw).is_ok()
    };

    let mut validation_errors: Vec<String> = Vec::new();
    let mut field_errors: BTreeMap<&'static str, String> = BTreeMap::new();

    let name = form_state.name.trim().to_string();
    let broker = form_state.broker.trim().to_string();
    let symbol = form_state.symbol.trim().to_string();
    let broker_requires_keys = broker_requires_credentials(&broker);
    let has_stored_credential = !form_state.credential_id.trim().is_empty();
    let has_inline_credentials = !form_state.api_key.trim().is_empty()
        && !form_state.secret_key.trim().is_empty();

    if name.is_empty() {
        let msg = t(language, "bot_form.error.name_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("name", msg);
    }
    if broker.is_empty() {
        let msg = t(language, "bot_form.error.broker_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("broker", msg);
    }
    if symbol.is_empty() {
        let msg = t(language, "bot_form.error.symbol_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("symbol", msg);
    }
    if broker.eq_ignore_ascii_case("onchain") && form_state.chain.trim().is_empty() {
        let msg = t(language, "bot_form.error.chain_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("chain", msg);
    }
    if form_state.quantity.trim().is_empty() {
        let msg = t(language, "bot_form.error.quantity_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("quantity", msg);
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
        let msg = t(language, "bot_form.error.sizing_mode_invalid").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("sizing_mode", msg);
    }
    if !indicator_valid {
        let msg = t(language, "bot_form.error.indicator_invalid").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("indicator_config", msg);
    }

    let non_neg_suffix = t(language, "bot_form.error.non_negative_suffix");
    let min_suffix = t(language, "bot_form.error.min_suffix");
    let mut validate_non_negative = |key: &'static str,
                                     human_label: &str,
                                     raw: &str,
                                     errors: &mut Vec<String>| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        match trimmed.parse::<f64>() {
            Ok(v) if v >= 0.0 => {}
            _ => {
                let msg = format!("{human_label}{non_neg_suffix}");
                errors.push(msg.clone());
                field_errors.insert(key, msg);
            }
        }
    };
    let label_qty = t(language, "bot_form.field.quantity");
    let label_lev = t(language, "bot_form.field.leverage");
    let label_alloc = t(language, "bot_form.field.balance_pct");
    let label_risk = t(language, "bot_form.field.risk_pct");
    let label_sb = t(language, "bot_form.field.sensitivity_buy");
    let label_ss = t(language, "bot_form.field.sensitivity_sell");
    let label_th = t(language, "bot_form.field.threshold");
    validate_non_negative("quantity", label_qty, &form_state.quantity, &mut validation_errors);
    validate_non_negative("leverage", label_lev, &form_state.leverage, &mut validation_errors);
    validate_non_negative("sensitivity_buy", label_sb, &form_state.sensitivity_buy, &mut validation_errors);
    validate_non_negative("sensitivity_sell", label_ss, &form_state.sensitivity_sell, &mut validation_errors);
    validate_non_negative("threshold", label_th, &form_state.threshold, &mut validation_errors);
    validate_non_negative("balance_pct", label_alloc, &form_state.balance_allocation_pct, &mut validation_errors);
    validate_non_negative("risk_pct", label_risk, &form_state.risk_per_trade_pct, &mut validation_errors);

    let mut validate_min = |key: &'static str,
                            human_label: &str,
                            raw: &str,
                            min_value: f64,
                            errors: &mut Vec<String>| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        match trimmed.parse::<f64>() {
            Ok(v) if v >= min_value => {}
            _ => {
                let msg = format!("{human_label}{min_suffix}{min_value}");
                errors.push(msg.clone());
                field_errors.insert(key, msg);
            }
        }
    };
    validate_min("quantity", label_qty, &form_state.quantity, 0.000_000_1, &mut validation_errors);
    validate_min("leverage", label_lev, &form_state.leverage, 1.0, &mut validation_errors);

    if position_sizing_mode == "percent_of_equity" && form_state.balance_allocation_pct.trim().is_empty() {
        let msg = t(language, "bot_form.error.balance_pct_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("balance_pct", msg);
    }
    if position_sizing_mode == "risk_per_trade" && form_state.risk_per_trade_pct.trim().is_empty() {
        let msg = t(language, "bot_form.error.risk_pct_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("risk_pct", msg);
    }
    if !form_state.simulation_mode && broker_requires_keys && !has_stored_credential && !has_inline_credentials {
        let msg = t(language, "bot_form.error.live_credential_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("credential", msg);
    }
    if !form_state.simulation_mode
        && broker.eq_ignore_ascii_case("coinbase")
        && !has_stored_credential
        && has_inline_credentials
        && form_state.passphrase.trim().is_empty()
    {
        let msg = t(language, "bot_form.error.passphrase_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("passphrase", msg);
    }

    let can_submit = validation_errors.is_empty();
    let submit_disabled = !can_submit || *is_submitting.read();

    let selected_broker_label = brokers_ref
        .iter()
        .find(|item| item.slug == broker)
        .map(|item| item.label.clone())
        .unwrap_or_else(|| t(language, "bot_form.summary.no_broker").to_string());

    let credential_summary = if has_stored_credential {
        creds_ref
            .iter()
            .find(|item| item.credential_id == form_state.credential_id)
            .map(|item| {
                format!(
                    "{} {} ({})",
                    t(language, "bot_form.summary.using_stored_prefix"),
                    item.label,
                    item.broker
                )
            })
            .unwrap_or_else(|| t(language, "bot_form.summary.using_stored").to_string())
    } else if has_inline_credentials {
        t(language, "bot_form.summary.inline_creds").to_string()
    } else if form_state.simulation_mode {
        t(language, "bot_form.summary.paper_no_creds").to_string()
    } else {
        t(language, "bot_form.summary.live_needs_creds").to_string()
    };

    let sizing_summary = match position_sizing_mode.as_str() {
        "percent_of_equity" => {
            let pct = if form_state.balance_allocation_pct.trim().is_empty() {
                "--".to_string()
            } else {
                form_state.balance_allocation_pct.trim().to_string()
            };
            format!("{} {}", pct, t(language, "bot_form.summary.allocation_short"))
        }
        "risk_per_trade" => {
            let pct = if form_state.risk_per_trade_pct.trim().is_empty() {
                "--".to_string()
            } else {
                form_state.risk_per_trade_pct.trim().to_string()
            };
            format!("{} {}", pct, t(language, "bot_form.summary.risk_short"))
        }
        _ => format!(
            "{} {}",
            t(language, "bot_form.summary.fixed_short"),
            form_state.quantity.trim()
        ),
    };

    let bot_name_summary = if name.is_empty() {
        t(language, "bot_form.summary.unnamed").to_string()
    } else {
        name.clone()
    };
    let symbol_summary = if symbol.is_empty() {
        "--".to_string()
    } else {
        symbol.clone()
    };
    let mode_summary = if form_state.simulation_mode {
        t(language, "bot_form.mode.paper").to_string()
    } else {
        t(language, "bot_form.mode.live").to_string()
    };
    let preset_summary = format!(
        "{} • {}",
        t(language, quick_style.read().label_key()),
        t(language, quick_risk.read().label_key())
    );

    let show_credentials_section = !form_state.simulation_mode && broker_requires_keys;

    rsx! {
        div { class: "card bot-form-shell",
            style { {BOT_FORM_CSS} }
            h3 { class: "bot-form-heading",
                span { class: "bot-form-heading__kicker", {t(language, "bot_form.heading_kicker")} }
                {t(language, "bot_form.title")}
            }
            p { class: "bot-form-subheading", {t(language, "bot_form.subtitle")} }

            // ── 1. Identity ─────────────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", {format!("01 • {}", t(language, "bot_form.section.identity"))} }
                    div { class: "bot-form-section__title", {t(language, "bot_form.section.identity.title")} }
                    p { class: "bot-form-section__desc", {t(language, "bot_form.section.identity.desc")} }
                }
                div { class: "form-group",
                    label { class: "bot-form-field-label", {t(language, "bot_form.field.name")} }
                    input {
                        class: "bot-form-field",
                        r#type: "text",
                        placeholder: "{t(language, \"bot_form.field.name.placeholder\")}",
                        value: "{form_state.name}",
                        oninput: move |evt| form.with_mut(|f| f.name = evt.value()),
                    }
                    if let Some(msg) = field_errors.get("name").cloned() {
                        small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                    }
                }
                div { style: "margin-top: 0.9rem;",
                    label { class: "bot-form-field-label", {t(language, "bot_form.mode.label")} }
                    div { class: "bot-form-chip-row",
                        button {
                            r#type: "button",
                            class: if form_state.simulation_mode { "bot-form-chip is-active" } else { "bot-form-chip" },
                            onclick: move |_| form.with_mut(|f| f.simulation_mode = true),
                            span { class: "bot-form-chip__title", {t(language, "bot_form.mode.paper")} }
                            span { class: "bot-form-chip__sub", {t(language, "bot_form.mode.paper.summary")} }
                        }
                        button {
                            r#type: "button",
                            class: if !form_state.simulation_mode { "bot-form-chip is-active" } else { "bot-form-chip" },
                            onclick: move |_| form.with_mut(|f| f.simulation_mode = false),
                            span { class: "bot-form-chip__title", {t(language, "bot_form.mode.live")} }
                            span { class: "bot-form-chip__sub", {t(language, "bot_form.mode.live.summary")} }
                        }
                    }
                }
            }

            // ── 2. Market ──────────────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", {format!("02 • {}", t(language, "bot_form.section.market"))} }
                    div { class: "bot-form-section__title", {t(language, "bot_form.section.market.title")} }
                    p { class: "bot-form-section__desc", {t(language, "bot_form.section.market.desc")} }
                }
                div { class: "form-grid",
                    div { class: "form-group",
                        label { class: "bot-form-field-label", {t(language, "bot_form.field.broker")} }
                        select {
                            class: "bot-form-field",
                            value: "{form_state.broker}",
                            onchange: move |evt| form.with_mut(|f| f.broker = evt.value()),
                            option { value: "", {t(language, "bot_form.field.broker.placeholder")} }
                            for broker_opt in brokers_ref.iter() {
                                option { value: "{broker_opt.slug}", "{broker_opt.label}" }
                            }
                        }
                        if let Some(msg) = field_errors.get("broker").cloned() {
                            small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                        }
                    }
                    if form_state.broker.eq_ignore_ascii_case("onchain") {
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.chain")} }
                            select {
                                class: "bot-form-field",
                                value: "{form_state.chain}",
                                onchange: move |evt| form.with_mut(|f| f.chain = evt.value()),
                                option { value: "", {t(language, "bot_form.field.chain.placeholder")} }
                                option { value: "polygon", "Polygon" }
                                option { value: "ethereum", disabled: true, {t(language, "bot_form.field.chain.ethereum_soon")} }
                                option { value: "bsc", disabled: true, {t(language, "bot_form.field.chain.bsc_soon")} }
                            }
                            if let Some(msg) = field_errors.get("chain").cloned() {
                                small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                            }
                        }
                    }
                    div { class: "form-group",
                        label { class: "bot-form-field-label", {t(language, "bot_form.field.symbol")} }
                        input {
                            class: "bot-form-field",
                            r#type: "text",
                            placeholder: "{t(language, \"bot_form.field.symbol.placeholder\")}",
                            value: "{form_state.symbol}",
                            oninput: move |evt| form.with_mut(|f| f.symbol = evt.value()),
                        }
                        if let Some(msg) = field_errors.get("symbol").cloned() {
                            small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                        }
                    }
                    div { class: "form-group",
                        label { class: "bot-form-field-label", {t(language, "bot_form.field.timeframe")} }
                        input {
                            class: "bot-form-field",
                            r#type: "text",
                            placeholder: "{t(language, \"bot_form.field.timeframe.placeholder\")}",
                            value: "{form_state.timeframe}",
                            oninput: move |evt| form.with_mut(|f| f.timeframe = evt.value()),
                        }
                        div { class: "bot-form-tf-row",
                            for tf in COMMON_TIMEFRAMES.iter() {
                                {
                                    let tf_str = (*tf).to_string();
                                    let tf_owned = tf_str.clone();
                                    let active = form_state.timeframe.trim() == tf_str;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: if active { "bot-form-tf-chip is-active" } else { "bot-form-tf-chip" },
                                            onclick: move |_| {
                                                let val = tf_owned.clone();
                                                form.with_mut(|f| f.timeframe = val);
                                            },
                                            "{tf}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── 3. Strategy preset ─────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", {format!("03 • {}", t(language, "bot_form.section.strategy"))} }
                    div { class: "bot-form-section__title", {t(language, "bot_form.section.strategy.title")} }
                    p { class: "bot-form-section__desc", {t(language, "bot_form.section.strategy.desc")} }
                }
                div { style: "display: grid; gap: 0.85rem;",
                    div {
                        label { class: "bot-form-field-label", style: "margin-bottom: 0.45rem;", {t(language, "bot_form.style.label")} }
                        div { class: "bot-form-chip-row",
                            for style in [QuickLaunchStyle::Trend, QuickLaunchStyle::Swing, QuickLaunchStyle::Scalping] {
                                button {
                                    r#type: "button",
                                    class: if *quick_style.read() == style { "bot-form-chip is-active" } else { "bot-form-chip" },
                                    onclick: move |_| {
                                        quick_style.set(style);
                                        form.with_mut(|f| apply_quick_launch_preset(f, *quick_risk.read(), style));
                                    },
                                    span { class: "bot-form-chip__title", {t(language, style.label_key())} }
                                    span { class: "bot-form-chip__sub", {t(language, style.summary_key())} }
                                }
                            }
                        }
                    }
                    div {
                        label { class: "bot-form-field-label", style: "margin-bottom: 0.45rem;", {t(language, "bot_form.risk.label")} }
                        div { class: "bot-form-chip-row",
                            for risk in [QuickLaunchRisk::Conservative, QuickLaunchRisk::Balanced, QuickLaunchRisk::Aggressive] {
                                button {
                                    r#type: "button",
                                    class: if *quick_risk.read() == risk { "bot-form-chip is-active" } else { "bot-form-chip" },
                                    onclick: move |_| {
                                        quick_risk.set(risk);
                                        form.with_mut(|f| apply_quick_launch_preset(f, risk, *quick_style.read()));
                                    },
                                    span { class: "bot-form-chip__title", {t(language, risk.label_key())} }
                                    span { class: "bot-form-chip__sub", {t(language, risk.summary_key())} }
                                }
                            }
                        }
                    }
                }
            }

            // ── 4. Position sizing ─────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", {format!("04 • {}", t(language, "bot_form.section.sizing"))} }
                    div { class: "bot-form-section__title", {t(language, "bot_form.section.sizing.title")} }
                    p { class: "bot-form-section__desc", {t(language, "bot_form.section.sizing.desc")} }
                }
                // Beginner-friendly: only the order quantity is required up front.
                // Sizing mode, allocation/risk %, leverage, margin and position side
                // sit behind one disclosure for users who need finer control.
                div { class: "form-group",
                    label { class: "bot-form-field-label", {t(language, "bot_form.field.quantity")} }
                    input {
                        class: "bot-form-field",
                        r#type: "number",
                        inputmode: "decimal",
                        placeholder: "{t(language, \"bot_form.field.quantity.placeholder\")}",
                        min: "0.0000001",
                        step: "any",
                        value: "{form_state.quantity}",
                        oninput: move |evt| form.with_mut(|f| f.quantity = evt.value()),
                    }
                    {help_disclosure(language, "bot_form.help.quantity")}
                    if let Some(msg) = field_errors.get("quantity").cloned() {
                        small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                    }
                }
                details { style: "margin-top: 0.85rem;",
                    summary { class: "bot-form-disclosure-summary", {t(language, "bot_form.sizing.advanced_toggle")} }
                    p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                        {t(language, "bot_form.sizing.advanced_desc")}
                    }
                    div { class: "form-grid", style: "margin-top: 0.55rem;",
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.sizing_mode")} }
                            select {
                                class: "bot-form-field",
                                value: "{position_sizing_mode}",
                                onchange: move |evt| form.with_mut(|f| f.position_sizing_mode = evt.value()),
                                option { value: "fixed_quantity", {t(language, "bot_form.option.fixed_quantity")} }
                                option { value: "percent_of_equity", {t(language, "bot_form.option.percent_of_equity")} }
                                option { value: "risk_per_trade", {t(language, "bot_form.option.risk_per_trade")} }
                            }
                            {help_disclosure(language, "bot_form.help.position_sizing_mode")}
                        }
                        if position_sizing_mode == "percent_of_equity" {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", {t(language, "bot_form.field.balance_pct")} }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    inputmode: "decimal",
                                    placeholder: "{t(language, \"bot_form.field.balance_pct.placeholder\")}",
                                    min: "0",
                                    max: "1",
                                    step: "any",
                                    value: "{form_state.balance_allocation_pct}",
                                    oninput: move |evt| form.with_mut(|f| f.balance_allocation_pct = evt.value()),
                                }
                                {help_disclosure(language, "bot_form.help.balance_allocation_pct")}
                                if let Some(msg) = field_errors.get("balance_pct").cloned() {
                                    small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                                }
                            }
                        }
                        if position_sizing_mode == "risk_per_trade" {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", {t(language, "bot_form.field.risk_pct")} }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    inputmode: "decimal",
                                    placeholder: "{t(language, \"bot_form.field.risk_pct.placeholder\")}",
                                    min: "0",
                                    max: "1",
                                    step: "any",
                                    value: "{form_state.risk_per_trade_pct}",
                                    oninput: move |evt| form.with_mut(|f| f.risk_per_trade_pct = evt.value()),
                                }
                                {help_disclosure(language, "bot_form.help.risk_per_trade_pct")}
                                if let Some(msg) = field_errors.get("risk_pct").cloned() {
                                    small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                                }
                            }
                        }
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.leverage")} }
                            input {
                                class: "bot-form-field",
                                r#type: "number",
                                inputmode: "decimal",
                                placeholder: "{t(language, \"bot_form.field.leverage.placeholder\")}",
                                min: "1",
                                step: "any",
                                value: "{form_state.leverage}",
                                oninput: move |evt| form.with_mut(|f| f.leverage = evt.value()),
                            }
                            {help_disclosure(language, "bot_form.help.leverage")}
                            if let Some(msg) = field_errors.get("leverage").cloned() {
                                small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                            }
                        }
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.margin_type")} }
                            input {
                                class: "bot-form-field",
                                r#type: "text",
                                placeholder: "{t(language, \"bot_form.field.margin_type.placeholder\")}",
                                value: "{form_state.margin_type}",
                                oninput: move |evt| form.with_mut(|f| f.margin_type = evt.value()),
                            }
                            {help_disclosure(language, "bot_form.help.margin_type")}
                        }
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.position_side")} }
                            input {
                                class: "bot-form-field",
                                r#type: "text",
                                placeholder: "{t(language, \"bot_form.field.position_side.placeholder\")}",
                                value: "{form_state.position_side}",
                                oninput: move |evt| form.with_mut(|f| f.position_side = evt.value()),
                            }
                            {help_disclosure(language, "bot_form.help.position_side")}
                        }
                    }
                }
            }

            // ── 5. Credentials (only when Live + broker needs keys) ────────
            if show_credentials_section {
                section { class: "bot-form-section",
                    div { class: "bot-form-section__head",
                        div { class: "bot-form-section__num", {format!("05 • {}", t(language, "bot_form.section.connect"))} }
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.connect.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.connect.desc")} }
                    }
                    div { class: "form-grid",
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.stored_credential")} }
                            select {
                                class: "bot-form-field",
                                value: "{form_state.credential_id}",
                                onchange: move |evt| form.with_mut(|f| f.credential_id = evt.value()),
                                option { value: "", {t(language, "bot_form.field.stored_credential.none")} }
                                for cred in creds_ref.iter() {
                                    option { value: "{cred.credential_id}", "{cred.label} ({cred.broker})" }
                                }
                            }
                            if let Some(msg) = field_errors.get("credential").cloned() {
                                small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                            }
                        }
                        if !has_stored_credential {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", {t(language, "bot_form.field.api_key")} }
                                input {
                                    class: "bot-form-field bot-form-field--mono",
                                    r#type: "password",
                                    placeholder: "{t(language, \"bot_form.field.api_key.placeholder\")}",
                                    value: "{form_state.api_key}",
                                    oninput: move |evt| form.with_mut(|f| f.api_key = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", {t(language, "bot_form.field.secret_key")} }
                                input {
                                    class: "bot-form-field bot-form-field--mono",
                                    r#type: "password",
                                    placeholder: "{t(language, \"bot_form.field.secret_key.placeholder\")}",
                                    value: "{form_state.secret_key}",
                                    oninput: move |evt| form.with_mut(|f| f.secret_key = evt.value()),
                                }
                            }
                            if broker.eq_ignore_ascii_case("coinbase") {
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", {t(language, "bot_form.field.passphrase")} }
                                    input {
                                        class: "bot-form-field bot-form-field--mono",
                                        r#type: "password",
                                        placeholder: "{t(language, \"bot_form.field.passphrase.placeholder\")}",
                                        value: "{form_state.passphrase}",
                                        oninput: move |evt| form.with_mut(|f| f.passphrase = evt.value()),
                                    }
                                    if let Some(msg) = field_errors.get("passphrase").cloned() {
                                        small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── 6. Indicator settings (advanced, collapsible) ─────────────
            details { class: "bot-form-section",
                summary { class: "bot-form-disclosure-summary", style: "font-size: 1rem;",
                    {t(language, "bot_form.section.indicators.title")}
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.indicators.desc")}
                }
                {indicator_group(
                    language,
                    "bot_form.group.ema",
                    &[
                        ("bot_form.field.ema_short_period", "ema_short_period", form_state.ema_short_period.clone(), false),
                        ("bot_form.field.ema_long_period", "ema_long_period", form_state.ema_long_period.clone(), false),
                        ("bot_form.field.ema_exponent", "ema_exponent", form_state.ema_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.macd",
                    &[
                        ("bot_form.field.signal_period", "signal_period", form_state.signal_period.clone(), false),
                        ("bot_form.field.macd_exponent", "macd_exponent", form_state.macd_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.bollinger",
                    &[
                        ("bot_form.field.bollinger_period", "bollinger_period", form_state.bollinger_period.clone(), false),
                        ("bot_form.field.bollinger_exponent", "bollinger_exponent", form_state.bollinger_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.rsi",
                    &[
                        ("bot_form.field.rsi_exponent", "rsi_exponent", form_state.rsi_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.vwap",
                    &[
                        ("bot_form.field.vwap_exponent", "vwap_exponent", form_state.vwap_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.ichimoku",
                    &[
                        ("bot_form.field.tenkan_period", "tenkan_period", form_state.tenkan_period.clone(), false),
                        ("bot_form.field.kijun_period", "kijun_period", form_state.kijun_period.clone(), false),
                        ("bot_form.field.senkou_span_b_period", "senkou_span_b_period", form_state.senkou_span_b_period.clone(), false),
                        ("bot_form.field.chikou_span_period", "chikou_span_period", form_state.chikou_span_period.clone(), false),
                        ("bot_form.field.ichimoku_exponent", "ichimoku_exponent", form_state.ichimoku_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.signal",
                    &[
                        ("bot_form.field.sensitivity_buy", "sensitivity_buy", form_state.sensitivity_buy.clone(), true),
                        ("bot_form.field.sensitivity_sell", "sensitivity_sell", form_state.sensitivity_sell.clone(), true),
                        ("bot_form.field.threshold", "threshold", form_state.threshold.clone(), true),
                        ("bot_form.field.selling_exponent", "selling_exponent", form_state.selling_exponent.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.stop_loss",
                    &[
                        ("bot_form.field.sl_partial", "stop_loss_partial", form_state.stop_loss_partial.clone(), true),
                        ("bot_form.field.sl_lower_half", "stop_loss_lower_half_average", form_state.stop_loss_lower_half_average.clone(), true),
                        ("bot_form.field.sl_last", "stop_loss_last", form_state.stop_loss_last.clone(), true),
                        ("bot_form.field.sl_trailing_start", "stop_loss_trailing_start", form_state.stop_loss_trailing_start.clone(), true),
                        ("bot_form.field.sl_trailing_end", "stop_loss_trailing_end", form_state.stop_loss_trailing_end.clone(), true),
                    ],
                    form,
                )}
                {indicator_group(
                    language,
                    "bot_form.group.take_profit",
                    &[
                        ("bot_form.field.tp_partial", "take_profit_partial", form_state.take_profit_partial.clone(), true),
                        ("bot_form.field.tp_lower_half", "take_profit_lower_half_average", form_state.take_profit_lower_half_average.clone(), true),
                        ("bot_form.field.tp_last", "take_profit_last", form_state.take_profit_last.clone(), true),
                        ("bot_form.field.tp_trailing_start", "take_profit_trailing_start", form_state.take_profit_trailing_start.clone(), true),
                        ("bot_form.field.tp_trailing_end", "take_profit_trailing_end", form_state.take_profit_trailing_end.clone(), true),
                    ],
                    form,
                )}
                div { class: "form-grid", style: "margin-top: 0.85rem;",
                    div { class: "form-group",
                        label { class: "bot-form-field-label", {t(language, "bot_form.field.watchlist")} }
                        input {
                            class: "bot-form-field",
                            r#type: "text",
                            placeholder: "{t(language, \"bot_form.field.watchlist.placeholder\")}",
                            value: "{form_state.watchlist}",
                            oninput: move |evt| form.with_mut(|f| f.watchlist = evt.value()),
                        }
                        {help_disclosure(language, "bot_form.help.watchlist")}
                    }
                    div { class: "form-group",
                        label { class: "bot-form-checkbox-row",
                            input {
                                r#type: "checkbox",
                                checked: form_state.only_best_signal,
                                onchange: move |_| {
                                    let cur = form.read().only_best_signal;
                                    form.with_mut(|f| f.only_best_signal = !cur);
                                }
                            }
                            span { style: "font-weight: 600;", {t(language, "bot_form.field.only_best_signal")} }
                        }
                    }
                    div { class: "form-group",
                        label { class: "bot-form-checkbox-row",
                            input {
                                r#type: "checkbox",
                                checked: form_state.is_minimal,
                                onchange: move |_| {
                                    let cur = form.read().is_minimal;
                                    form.with_mut(|f| f.is_minimal = !cur);
                                }
                            }
                            span { style: "font-weight: 600;", {t(language, "bot_form.field.is_minimal")} }
                        }
                    }
                }
                div { class: "form-group", style: "margin-top: 0.85rem;",
                    label { class: "bot-form-field-label", {t(language, "bot_form.field.indicator_config")} }
                    textarea {
                        class: "bot-form-field bot-form-field--mono",
                        rows: "6",
                        placeholder: "{t(language, \"bot_form.field.indicator_config.placeholder\")}",
                        value: "{form_state.indicator_config}",
                        oninput: move |evt| form.with_mut(|f| f.indicator_config = evt.value()),
                    }
                    {help_disclosure(language, "bot_form.help.indicator_config")}
                    if let Some(msg) = field_errors.get("indicator_config").cloned() {
                        small { style: "display: block; color: #ffb3ba; margin-top: 0.35rem; font-size: 0.85rem;", "{msg}" }
                    }
                }

                // Bot type — controls whether the indicator strategy or the grid runner drives the bot.
                div { class: "form-group", style: "margin-top: 1rem;",
                    label { class: "bot-form-field-label", "Bot Type" }
                    select {
                        class: "bot-form-field",
                        value: "{form_state.bot_type}",
                        onchange: move |evt| form.with_mut(|f| f.bot_type = evt.value()),
                        option { value: "signal", "Signal — indicator-driven" }
                        option { value: "grid", "Grid — spot grid trading" }
                    }
                    small { style: "display: block; opacity: 0.7; margin-top: 0.3rem; font-size: 0.85rem;",
                        "Grid bots ignore the indicator weights above and instead place a ladder of buy/sell limit orders." }
                }

                if form_state.bot_type == "grid" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(255,255,255,0.08);",
                        h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Grid configuration" }
                        p { style: "margin: 0 0 0.85rem; font-size: 0.85rem; opacity: 0.75;",
                            "Bot places buy limit orders at every level at-or-below the current price. When a buy fills, a sell is placed one level up; when a sell fills, a buy is placed one level down." }
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Lower price *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    value: "{form_state.grid_lower_price}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_lower_price = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Upper price *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    value: "{form_state.grid_upper_price}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_upper_price = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Grid count *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "2",
                                    value: "{form_state.grid_count}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_count = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Total quote *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "USDT to deploy across all buys",
                                    value: "{form_state.grid_total_quote}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_total_quote = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Spacing" }
                                select {
                                    class: "bot-form-field",
                                    value: "{form_state.grid_spacing}",
                                    onchange: move |evt| form.with_mut(|f| f.grid_spacing = evt.value()),
                                    option { value: "arithmetic", "Arithmetic (equal $)" }
                                    option { value: "geometric", "Geometric (equal %)" }
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Stop lower (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Halt if price falls below this",
                                    value: "{form_state.grid_stop_lower}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_stop_lower = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Stop upper (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Halt if price rises above this",
                                    value: "{form_state.grid_stop_upper}",
                                    oninput: move |evt| form.with_mut(|f| f.grid_stop_upper = evt.value()),
                                }
                            }
                        }
                    }
                }
            }

            // ── 7. Raw JSON payload (advanced, collapsible) ────────────────
            details { class: "bot-form-section",
                summary { class: "bot-form-disclosure-summary", style: "font-size: 1rem;",
                    {t(language, "bot_form.section.json.title")}
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.json.desc")}
                }
                div { class: "bot-form-hint-panel", style: "margin-top: 0.8rem;",
                    strong { {t(language, "bot_form.json.intro_title")} }
                    p { style: "margin: 0.4rem 0 0;",
                        {t(language, "bot_form.json.intro_body")}
                    }
                }
                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; align-items: center; margin-top: 0.8rem; margin-bottom: 0.55rem;",
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| advanced_payload.set(advanced_example_payload()),
                        {t(language, "bot_form.json.load_example")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| advanced_payload.set(advanced_empty_payload()),
                        {t(language, "bot_form.json.load_empty")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            let next = bot_payload_from_form(&form.read())
                                .and_then(|value| serde_json::to_string_pretty(&value).map_err(|err| err.to_string()))
                                .unwrap_or_else(|_| "{}".to_string());
                            advanced_payload.set(next);
                        },
                        {t(language, "bot_form.json.load_from_form")}
                    }
                }
                textarea {
                    class: "bot-form-field bot-form-field--mono",
                    value: "{advanced_payload.read()}",
                    rows: "20",
                    oninput: move |evt| advanced_payload.set(evt.value())
                }
                small { style: "display: block; color: var(--text-muted); margin-top: 0.4rem; font-size: 0.85rem; line-height: 1.55;",
                    {t(language, "bot_form.json.submit_note")}
                }
                {json_doc_panel(language)}
            }

            // ── Review summary ─────────────────────────────────────────────
            section { class: "bot-form-section bot-form-section--accent", style: "margin-top: 1.4rem;",
                dl { class: "bot-form-review", style: "border: none; padding: 0;",
                    p { class: "bot-form-review__kicker", {t(language, "bot_form.review.title")} }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.bot")} }
                        dd { "{bot_name_summary}" }
                    }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.market")} }
                        dd { "{selected_broker_label}  •  {symbol_summary}  •  {form_state.timeframe}" }
                    }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.mode")} }
                        dd { "{mode_summary}" }
                    }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.sizing")} }
                        dd { "{sizing_summary}" }
                    }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.preset")} }
                        dd { "{preset_summary}" }
                    }
                    div { class: "bot-form-review__row",
                        dt { {t(language, "bot_form.review.credential")} }
                        dd { "{credential_summary}" }
                    }
                }
            }

            // ── Validation errors ──────────────────────────────────────────
            if !can_submit {
                div { class: "form-group bot-form-errors", style: "margin-top: 0.95rem;",
                    for error in validation_errors {
                        small { "{error}" }
                    }
                }
            }
            if let Some(msg) = &status.read().clone() {
                div { class: "bot-form-hint-panel", style: "margin-top: 0.75rem;", "{msg}" }
            }

            // ── Actions ────────────────────────────────────────────────────
            div { style: "display: flex; gap: 0.6rem; flex-wrap: wrap; margin-top: 0.95rem;",
                button {
                    r#type: "button",
                    class: "bot-form-submit-btn",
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
                            let advanced = advanced_payload.read().clone();
                            let on_created = on_created.clone();
                            // Submit prefers the form unless the user has clearly customised the JSON
                            // beyond what bot_payload_from_form would produce.
                            let form_json = bot_payload_from_form(&payload)
                                .and_then(|value| serde_json::to_string_pretty(&value).map_err(|err| err.to_string()))
                                .unwrap_or_default();
                            let use_advanced = !advanced.trim().is_empty()
                                && advanced.trim() != form_json.trim()
                                && advanced.trim() != "{}";
                            is_submitting.set(true);
                            status.set(None);
                            spawn_local(async move {
                                let result = if use_advanced {
                                    create_bot_from_json(&advanced).await
                                } else {
                                    create_bot(&payload).await
                                };
                                match result {
                                    Ok(message) => {
                                        status.set(Some(message.clone()));
                                        form.set(BotFormState::default());
                                        advanced_payload.set(
                                            bot_payload_from_form(&BotFormState::default())
                                                .and_then(|value| serde_json::to_string_pretty(&value).map_err(|err| err.to_string()))
                                                .unwrap_or_else(|_| "{}".to_string())
                                        );
                                        quick_risk.set(QuickLaunchRisk::Balanced);
                                        quick_style.set(QuickLaunchStyle::Swing);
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
                            status.set(Some(t(language, "bot_form.action.web_only").to_string()));
                        }
                    },
                    { if *is_submitting.read() { t(language, "bot_form.action.creating") } else { t(language, "bot_form.action.create") } }
                }
                if let Some(handler) = on_research.as_ref() {
                    {
                        let handler_bt = handler.clone();
                        let handler_mc = handler.clone();
                        let advanced_for_bt = advanced_payload.clone();
                        let advanced_for_mc = advanced_payload.clone();
                        let form_for_bt = form.clone();
                        let form_for_mc = form.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                disabled: submit_disabled,
                                onclick: move |_| {
                                    if submit_disabled { return; }
                                    let payload = form_for_bt.read().clone();
                                    let advanced_raw = advanced_for_bt.read().clone();
                                    let advanced = if advanced_raw.trim().is_empty() { None } else { Some(advanced_raw) };
                                    handler_bt.call(BotResearchRequest {
                                        kind: BotResearchKind::Backtest,
                                        form: payload,
                                        advanced_payload: advanced,
                                    });
                                },
                                {t(language, "bot_form.action.backtest")}
                            }
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                disabled: submit_disabled,
                                onclick: move |_| {
                                    if submit_disabled { return; }
                                    let payload = form_for_mc.read().clone();
                                    let advanced_raw = advanced_for_mc.read().clone();
                                    let advanced = if advanced_raw.trim().is_empty() { None } else { Some(advanced_raw) };
                                    handler_mc.call(BotResearchRequest {
                                        kind: BotResearchKind::MonteCarlo,
                                        form: payload,
                                        advanced_payload: advanced,
                                    });
                                },
                                {t(language, "bot_form.action.montecarlo")}
                            }
                        }
                    }
                }
            }
            if on_research.is_some() {
                small { style: "display: block; color: var(--text-muted); margin-top: 0.5rem; font-size: 0.82rem; line-height: 1.55;",
                    {t(language, "bot_form.action.research_hint")}
                }
            }
        }
    }
}

fn apply_quick_launch_preset(
    form: &mut BotFormState,
    risk: QuickLaunchRisk,
    style: QuickLaunchStyle,
) {
    match style {
        QuickLaunchStyle::Trend => {
            form.timeframe = "1h".to_string();
            form.ema_short_period = "100".to_string();
            form.ema_long_period = "300".to_string();
            form.signal_period = "9".to_string();
        }
        QuickLaunchStyle::Swing => {
            form.timeframe = "15m".to_string();
            form.ema_short_period = "55".to_string();
            form.ema_long_period = "200".to_string();
            form.signal_period = "9".to_string();
        }
        QuickLaunchStyle::Scalping => {
            form.timeframe = "5m".to_string();
            form.ema_short_period = "21".to_string();
            form.ema_long_period = "89".to_string();
            form.signal_period = "7".to_string();
        }
    }

    match risk {
        QuickLaunchRisk::Conservative => {
            form.sensitivity_buy = "0.85".to_string();
            form.sensitivity_sell = "1.1".to_string();
            form.threshold = "1.1".to_string();
            form.stop_loss_partial = "0.03".to_string();
            form.stop_loss_lower_half_average = "0.03".to_string();
            form.stop_loss_last = "0.03".to_string();
            form.take_profit_partial = "0.06".to_string();
            form.take_profit_lower_half_average = "0.09".to_string();
            form.take_profit_last = "0.12".to_string();
            form.take_profit_trailing_start = "0.03".to_string();
            form.take_profit_trailing_end = "0.015".to_string();
        }
        QuickLaunchRisk::Balanced => {
            form.sensitivity_buy = "1.0".to_string();
            form.sensitivity_sell = "1.0".to_string();
            form.threshold = "0.95".to_string();
            form.stop_loss_partial = "0.05".to_string();
            form.stop_loss_lower_half_average = "0.05".to_string();
            form.stop_loss_last = "0.05".to_string();
            form.take_profit_partial = "0.10".to_string();
            form.take_profit_lower_half_average = "0.15".to_string();
            form.take_profit_last = "0.20".to_string();
            form.take_profit_trailing_start = "0.05".to_string();
            form.take_profit_trailing_end = "0.03".to_string();
        }
        QuickLaunchRisk::Aggressive => {
            form.sensitivity_buy = "1.2".to_string();
            form.sensitivity_sell = "0.9".to_string();
            form.threshold = "0.82".to_string();
            form.stop_loss_partial = "0.07".to_string();
            form.stop_loss_lower_half_average = "0.07".to_string();
            form.stop_loss_last = "0.07".to_string();
            form.take_profit_partial = "0.14".to_string();
            form.take_profit_lower_half_average = "0.20".to_string();
            form.take_profit_last = "0.28".to_string();
            form.take_profit_trailing_start = "0.08".to_string();
            form.take_profit_trailing_end = "0.05".to_string();
        }
    }
}

fn indicator_group(
    language: Language,
    title_key: &'static str,
    fields: &[(&'static str, &'static str, String, bool)],
    mut form: Signal<BotFormState>,
) -> Element {
    rsx! {
        div { style: "margin-top: 0.85rem;",
            div { class: "bot-form-field-label", style: "font-size: 0.75rem;",
                {t(language, title_key)}
            }
            div { class: "form-grid", style: "margin-top: 0.45rem;",
                for (label_key, field_id, value, is_decimal) in fields.iter() {
                    {
                        let label_key = *label_key;
                        let field_id = *field_id;
                        let value = value.clone();
                        let is_decimal = *is_decimal;
                        let step = if is_decimal { "any" } else { "1" };
                        rsx! {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", {t(language, label_key)} }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    inputmode: if is_decimal { "decimal" } else { "numeric" },
                                    step: "{step}",
                                    min: "0",
                                    value: "{value}",
                                    oninput: move |evt| {
                                        let new_value = evt.value();
                                        let id = field_id;
                                        form.with_mut(|f| set_field(f, id, new_value));
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn set_field(form: &mut BotFormState, field: &str, value: String) {
    match field {
        "ema_short_period" => form.ema_short_period = value,
        "ema_long_period" => form.ema_long_period = value,
        "ema_exponent" => form.ema_exponent = value,
        "signal_period" => form.signal_period = value,
        "macd_exponent" => form.macd_exponent = value,
        "bollinger_period" => form.bollinger_period = value,
        "bollinger_exponent" => form.bollinger_exponent = value,
        "rsi_exponent" => form.rsi_exponent = value,
        "vwap_exponent" => form.vwap_exponent = value,
        "tenkan_period" => form.tenkan_period = value,
        "kijun_period" => form.kijun_period = value,
        "senkou_span_b_period" => form.senkou_span_b_period = value,
        "chikou_span_period" => form.chikou_span_period = value,
        "ichimoku_exponent" => form.ichimoku_exponent = value,
        "sensitivity_buy" => form.sensitivity_buy = value,
        "sensitivity_sell" => form.sensitivity_sell = value,
        "threshold" => form.threshold = value,
        "selling_exponent" => form.selling_exponent = value,
        "stop_loss_partial" => form.stop_loss_partial = value,
        "stop_loss_lower_half_average" => form.stop_loss_lower_half_average = value,
        "stop_loss_last" => form.stop_loss_last = value,
        "stop_loss_trailing_start" => form.stop_loss_trailing_start = value,
        "stop_loss_trailing_end" => form.stop_loss_trailing_end = value,
        "take_profit_partial" => form.take_profit_partial = value,
        "take_profit_lower_half_average" => form.take_profit_lower_half_average = value,
        "take_profit_last" => form.take_profit_last = value,
        "take_profit_trailing_start" => form.take_profit_trailing_start = value,
        "take_profit_trailing_end" => form.take_profit_trailing_end = value,
        _ => {}
    }
}

fn json_doc_panel(language: Language) -> Element {
    let groups: &[(&'static str, &[(&'static str, &'static str)])] = &[
        (
            "bot_form.json.group.required",
            &[
                ("name", "string — bot_form.json.doc.name"),
                ("broker", "string — bot_form.json.doc.broker"),
                ("symbol", "string — bot_form.json.doc.symbol"),
                ("quantity", "number — bot_form.json.doc.quantity"),
            ],
        ),
        (
            "bot_form.json.group.market",
            &[
                ("timeframe", "string — bot_form.json.doc.timeframe"),
                ("watchlist", "array<string> — bot_form.json.doc.watchlist"),
                ("chain", "string — bot_form.json.doc.chain"),
                ("simulation_mode", "boolean — bot_form.json.doc.simulation_mode"),
                ("only_best_signal", "boolean — bot_form.json.doc.only_best_signal"),
                ("is_minimal", "boolean — bot_form.json.doc.is_minimal"),
            ],
        ),
        (
            "bot_form.json.group.sizing",
            &[
                ("position_sizing_mode", "string — bot_form.json.doc.position_sizing_mode"),
                ("balance_allocation_pct", "number — bot_form.json.doc.balance_allocation_pct"),
                ("risk_per_trade_pct", "number — bot_form.json.doc.risk_per_trade_pct"),
                ("leverage", "integer — bot_form.json.doc.leverage"),
                ("margin_type", "string — bot_form.json.doc.margin_type"),
                ("position_side", "string — bot_form.json.doc.position_side"),
            ],
        ),
        (
            "bot_form.json.group.signal",
            &[
                ("sensitivity_buy", "number — bot_form.json.doc.sensitivity_buy"),
                ("sensitivity_sell", "number — bot_form.json.doc.sensitivity_sell"),
                ("threshold", "number — bot_form.json.doc.threshold"),
                ("selling_exponent", "number — bot_form.json.doc.selling_exponent"),
            ],
        ),
        (
            "bot_form.json.group.indicators",
            &[
                ("ema_short_period", "integer — bot_form.json.doc.ema_short_period"),
                ("ema_long_period", "integer — bot_form.json.doc.ema_long_period"),
                ("bollinger_period", "integer — bot_form.json.doc.bollinger_period"),
                ("signal_period", "integer — bot_form.json.doc.signal_period"),
                ("tenkan_period", "integer — bot_form.json.doc.tenkan_period"),
                ("kijun_period", "integer — bot_form.json.doc.kijun_period"),
                ("senkou_span_b_period", "integer — bot_form.json.doc.senkou_span_b_period"),
                ("chikou_span_period", "integer — bot_form.json.doc.chikou_span_period"),
                ("ema_exponent", "number — bot_form.json.doc.ema_exponent"),
                ("bollinger_exponent", "number — bot_form.json.doc.bollinger_exponent"),
                ("macd_exponent", "number — bot_form.json.doc.macd_exponent"),
                ("rsi_exponent", "number — bot_form.json.doc.rsi_exponent"),
                ("vwap_exponent", "number — bot_form.json.doc.vwap_exponent"),
                ("ichimoku_exponent", "number — bot_form.json.doc.ichimoku_exponent"),
                ("indicator_config", "object — bot_form.json.doc.indicator_config"),
            ],
        ),
        (
            "bot_form.json.group.exits",
            &[
                ("stop_loss_partial", "number — bot_form.json.doc.stop_loss_partial"),
                ("stop_loss_lower_half_average", "number — bot_form.json.doc.stop_loss_lower_half_average"),
                ("stop_loss_last", "number — bot_form.json.doc.stop_loss_last"),
                ("stop_loss_trailing_start", "number — bot_form.json.doc.stop_loss_trailing_start"),
                ("stop_loss_trailing_end", "number — bot_form.json.doc.stop_loss_trailing_end"),
                ("take_profit_partial", "number — bot_form.json.doc.take_profit_partial"),
                ("take_profit_lower_half_average", "number — bot_form.json.doc.take_profit_lower_half_average"),
                ("take_profit_last", "number — bot_form.json.doc.take_profit_last"),
                ("take_profit_trailing_start", "number — bot_form.json.doc.take_profit_trailing_start"),
                ("take_profit_trailing_end", "number — bot_form.json.doc.take_profit_trailing_end"),
            ],
        ),
        (
            "bot_form.json.group.credentials",
            &[
                ("credential_id", "string — bot_form.json.doc.credential_id"),
                ("api_key", "string — bot_form.json.doc.api_key"),
                ("secret_key", "string — bot_form.json.doc.secret_key"),
                ("passphrase", "string — bot_form.json.doc.passphrase"),
            ],
        ),
        (
            "bot_form.json.group.linking",
            &[
                ("strategy_id", "string — bot_form.json.doc.strategy_id"),
                ("org_id", "string — bot_form.json.doc.org_id"),
            ],
        ),
    ];

    rsx! {
        div { class: "bot-form-doc",
            // Quick-reference: minimal payload first, so users can copy-paste
            // a working request before scrolling through every field.
            div { class: "bot-form-doc-group",
                h5 { {t(language, "bot_form.json.minimal_example.title")} }
                p { style: "margin: 0 0 0.55rem; color: rgba(223, 232, 228, 0.78); font-size: 0.86rem; line-height: 1.55;",
                    {t(language, "bot_form.json.minimal_example.desc")}
                }
                pre { class: "bot-form-code",
                    "{MINIMAL_EXAMPLE_PAYLOAD}"
                }
            }
            div { class: "bot-form-doc-group",
                h5 { {t(language, "bot_form.json.usage.title")} }
                ul {
                    li { {t(language, "bot_form.json.usage.point_endpoint")} }
                    li { {t(language, "bot_form.json.usage.point_required")} }
                    li { {t(language, "bot_form.json.usage.point_optional")} }
                    li { {t(language, "bot_form.json.usage.point_types")} }
                    li { {t(language, "bot_form.json.usage.point_simulation")} }
                }
            }
            for (group_key, fields) in groups.iter() {
                {
                    let group_key = *group_key;
                    let fields = *fields;
                    rsx! {
                        div { class: "bot-form-doc-group",
                            h5 { {t(language, group_key)} }
                            ul {
                                for (name, type_and_key) in fields.iter() {
                                    {
                                        let parts: Vec<&str> = type_and_key.splitn(2, " — ").collect();
                                        let type_str = parts.first().copied().unwrap_or("");
                                        let key = parts.get(1).copied().unwrap_or("");
                                        let body = if key.is_empty() { String::new() } else { t(language, key).to_string() };
                                        rsx! {
                                            li {
                                                code { "{name}" }
                                                " ({type_str}) — {body}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

const MINIMAL_EXAMPLE_PAYLOAD: &str = r#"{
  "name": "My BTC bot",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": "0.001"
}"#;

fn help_disclosure(language: Language, body_key: &'static str) -> Element {
    rsx! {
        details {
            style: "margin-top: 0.4rem;",
            summary {
                style: "cursor: pointer; color: var(--accent-green-light); font-family: 'IBM Plex Mono', monospace; font-size: 0.7rem; font-weight: 600; letter-spacing: 0.14em; text-transform: uppercase; user-select: none;",
                {t(language, "bot_form.help.toggle")}
            }
            div { class: "bot-form-hint-panel", style: "margin-top: 0.45rem;",
                "{t(language, body_key)}"
            }
        }
    }
}

fn parse_f64(field: &str, value: &str) -> Result<f64, String> {
    value.trim().parse::<f64>().map_err(|_| format!("Invalid {field}"))
}

fn parse_i32(field: &str, value: &str) -> Result<i32, String> {
    value.trim().parse::<i32>().map_err(|_| format!("Invalid {field}"))
}

fn optional_string(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn optional_f64(field: &str, value: &str) -> Result<Option<f64>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parse_f64(field, trimmed)?))
    }
}

fn optional_i32(field: &str, value: &str) -> Result<Option<i32>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parse_i32(field, trimmed)?))
    }
}

pub fn bot_payload_from_form(form: &BotFormState) -> Result<Value, String> {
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
    let mut indicator_config = if form.indicator_config.trim().is_empty() {
        None
    } else {
        let value: Value = serde_json::from_str(&form.indicator_config)
            .map_err(|_| "Indicator config must be valid JSON.".to_string())?;
        Some(value)
    };

    // Grid bots merge a typed `grid_config` block into the indicator_config JSON.
    // Backend validation owns sanity checks (lower < upper, count >= 2, etc.); the frontend
    // only enforces "number parses" so server-side errors stay authoritative.
    if form.bot_type.trim() == "grid" {
        let lower = parse_f64("Grid lower price", &form.grid_lower_price)?;
        let upper = parse_f64("Grid upper price", &form.grid_upper_price)?;
        let count = optional_i32("Grid count", &form.grid_count)?
            .ok_or_else(|| "Grid count is required for grid bots.".to_string())?;
        let total_quote = parse_f64("Grid total quote", &form.grid_total_quote)?;
        let spacing = match form.grid_spacing.trim() {
            "" | "arithmetic" => "arithmetic",
            "geometric" => "geometric",
            other => return Err(format!("Unknown grid spacing '{}': use 'arithmetic' or 'geometric'.", other)),
        };
        let stop_lower = optional_f64("Grid stop lower", &form.grid_stop_lower)?;
        let stop_upper = optional_f64("Grid stop upper", &form.grid_stop_upper)?;

        let mut grid = serde_json::Map::new();
        grid.insert("lower_price".to_string(), serde_json::to_value(lower).unwrap());
        grid.insert("upper_price".to_string(), serde_json::to_value(upper).unwrap());
        grid.insert("grid_count".to_string(), serde_json::to_value(count).unwrap());
        grid.insert("total_quote".to_string(), serde_json::to_value(total_quote).unwrap());
        grid.insert("spacing".to_string(), Value::String(spacing.to_string()));
        if let Some(v) = stop_lower {
            grid.insert("stop_lower".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = stop_upper {
            grid.insert("stop_upper".to_string(), serde_json::to_value(v).unwrap());
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'grid'.".to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("bot_type".to_string(), Value::String("grid".to_string()));
        cfg_map.insert("grid_config".to_string(), Value::Object(grid));
        indicator_config = Some(Value::Object(cfg_map));
    }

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
    body.insert(
        "chain".to_string(),
        serde_json::to_value(optional_string(&form.chain)).unwrap(),
    );
    Ok(Value::Object(body))
}

#[cfg(target_arch = "wasm32")]
async fn create_bot(form: &BotFormState) -> Result<String, String> {
    let body = bot_payload_from_form(form)?;
    let text = grpc_text("POST", "/api/bots", Some(body.to_string())).await?;
    parse_bot_create_response(&text)
}

#[cfg(target_arch = "wasm32")]
async fn create_bot_from_json(raw: &str) -> Result<String, String> {
    let body: Value =
        serde_json::from_str(raw).map_err(|err| format!("Advanced bot payload is invalid JSON: {err}"))?;
    let text = grpc_text("POST", "/api/bots", Some(body.to_string())).await?;
    parse_bot_create_response(&text)
}

fn advanced_example_payload() -> String {
    r#"{
  "name": "BTC trend bot — example",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "watchlist": ["BTCUSDT"],
  "timeframe": "5m",
  "simulation_mode": true,
  "is_minimal": false,
  "only_best_signal": false,
  "quantity": "0.001",
  "position_sizing_mode": "fixed_quantity",
  "balance_allocation_pct": null,
  "risk_per_trade_pct": null,
  "leverage": 1,
  "margin_type": "isolated",
  "position_side": "long",
  "sensitivity_buy": "1.0",
  "sensitivity_sell": "1.0",
  "threshold": "0.95",
  "stop_loss_partial": "0.05",
  "stop_loss_lower_half_average": "0.05",
  "stop_loss_last": "0.05",
  "stop_loss_trailing_start": "0.02",
  "stop_loss_trailing_end": "0.01",
  "take_profit_partial": "0.10",
  "take_profit_lower_half_average": "0.15",
  "take_profit_last": "0.20",
  "take_profit_trailing_start": "0.05",
  "take_profit_trailing_end": "0.03",
  "ema_short_period": 21,
  "ema_long_period": 89,
  "bollinger_period": 20,
  "signal_period": 9,
  "tenkan_period": 9,
  "kijun_period": 26,
  "senkou_span_b_period": 52,
  "chikou_span_period": 26,
  "ema_exponent": "1.0",
  "bollinger_exponent": "1.15",
  "macd_exponent": "1.25",
  "rsi_exponent": "1.15",
  "vwap_exponent": "3.0",
  "ichimoku_exponent": "1.5",
  "selling_exponent": "2.5",
  "indicator_config": {
    "rsi": { "period": 14, "overbought": 70, "oversold": 30 },
    "macd": { "fast": 12, "slow": 26, "signal": 9 },
    "bollinger": { "period": 20, "stddev": 2.0 },
    "ichimoku": { "tenkan": 9, "kijun": 26, "senkou_b": 52 }
  },
  "credential_id": null,
  "api_key": null,
  "secret_key": null,
  "passphrase": null,
  "strategy_id": null,
  "org_id": null
}"#
    .to_string()
}

// Skeleton payload — every field present, every value null/empty/default.
// Lets API users see the full shape and fill what they need without
// re-deriving the schema from documentation.
fn advanced_empty_payload() -> String {
    r#"{
  "name": "",
  "broker": "",
  "symbol": "",
  "watchlist": [],
  "timeframe": "",
  "simulation_mode": true,
  "is_minimal": false,
  "only_best_signal": false,
  "quantity": "",
  "position_sizing_mode": "fixed_quantity",
  "balance_allocation_pct": null,
  "risk_per_trade_pct": null,
  "leverage": null,
  "margin_type": null,
  "position_side": null,
  "sensitivity_buy": null,
  "sensitivity_sell": null,
  "threshold": null,
  "stop_loss_partial": null,
  "stop_loss_lower_half_average": null,
  "stop_loss_last": null,
  "stop_loss_trailing_start": null,
  "stop_loss_trailing_end": null,
  "take_profit_partial": null,
  "take_profit_lower_half_average": null,
  "take_profit_last": null,
  "take_profit_trailing_start": null,
  "take_profit_trailing_end": null,
  "ema_short_period": null,
  "ema_long_period": null,
  "bollinger_period": null,
  "signal_period": null,
  "tenkan_period": null,
  "kijun_period": null,
  "senkou_span_b_period": null,
  "chikou_span_period": null,
  "ema_exponent": null,
  "bollinger_exponent": null,
  "macd_exponent": null,
  "rsi_exponent": null,
  "vwap_exponent": null,
  "ichimoku_exponent": null,
  "selling_exponent": null,
  "indicator_config": null,
  "credential_id": null,
  "api_key": null,
  "secret_key": null,
  "passphrase": null,
  "strategy_id": null,
  "org_id": null,
  "chain": null
}"#
    .to_string()
}

fn parse_bot_create_response(text: &str) -> Result<String, String> {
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
        "pancakeswap" | "sushiswap" | "onchain"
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
