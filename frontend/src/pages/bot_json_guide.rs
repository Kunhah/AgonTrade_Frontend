#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::Language;

#[derive(PartialEq)]
struct FieldDoc {
    name: &'static str,
    kind: &'static str,
    details: &'static str,
}

#[derive(PartialEq, Clone, Copy)]
enum NoticeKind {
    Info,
    Warning,
    Tip,
}

#[derive(PartialEq, Clone, Copy)]
struct TocEntry {
    anchor: &'static str,
    label: &'static str,
}

const TOC: &[TocEntry] = &[
    TocEntry { anchor: "rules",      label: "1. Raw JSON rules" },
    TocEntry { anchor: "minimal",    label: "2. Smallest payload" },
    TocEntry { anchor: "defaults",   label: "3. Backend defaults" },
    TocEntry { anchor: "advanced",   label: "4. Advanced fields" },
    TocEntry { anchor: "indicator",  label: "5. Indicator config" },
    TocEntry { anchor: "grid",       label: "6. Grid config" },
    TocEntry { anchor: "ml",         label: "7. ML config" },
    TocEntry { anchor: "examples",   label: "8. Full examples" },
    TocEntry { anchor: "validation", label: "9. Validation rules" },
    TocEntry { anchor: "quick",      label: "10. Raw vs quick-create" },
    TocEntry { anchor: "workflow",   label: "11. Recommended workflow" },
];

const BROKER_SLUGS: &[(&str, &str)] = &[
    ("binance",         "Alias accepted by the backend; resolves to Binance Spot in most paths."),
    ("binance_spot",    "Binance Spot exchange (centralized)."),
    ("binance_futures", "Binance USDⓈ-M Futures."),
    ("coinbase",        "Coinbase Advanced Trade. Requires `passphrase` for inline credentials."),
    ("kraken",          "Kraken Spot."),
    ("kucoin",          "KuCoin Spot. Requires `passphrase` for inline credentials."),
    ("coinex",          "CoinEx Spot."),
    ("pancakeswap",     "PancakeSwap (BSC). Treated as on-chain liquidity routing."),
    ("sushiswap",       "SushiSwap. Treated as on-chain liquidity routing."),
    ("onchain",         "Generic on-chain broker. `chain` is mandatory (e.g. `polygon`, `ethereum`, `bsc`)."),
];

const ADVANCED_FIELDS: &[FieldDoc] = &[
    FieldDoc {
        name: "watchlist",
        kind: "string[]",
        details: "Optional list of symbols to scan. When `only_best_signal=true`, the backend ensures the primary `symbol` is included even if you forgot it.",
    },
    FieldDoc {
        name: "only_best_signal",
        kind: "boolean",
        details: "Tells the bot to choose the best signal from the watchlist instead of trading only the primary symbol. If true and `watchlist` is empty, the backend seeds the list with the main symbol.",
    },
    FieldDoc {
        name: "simulation_mode",
        kind: "boolean",
        details: "Paper trading switch. Defaults to `true` when omitted in the backend create flow, so raw JSON can safely start in simulation unless you explicitly turn it off.",
    },
    FieldDoc {
        name: "is_minimal",
        kind: "boolean",
        details: "Marks the bot as a minimal/basic bot. Defaults to `true` in the backend create flow, even though the chat template shows a richer example payload.",
    },
    FieldDoc {
        name: "position_sizing_mode",
        kind: "fixed_quantity | percent_of_equity | risk_per_trade",
        details: "Sizing mode. `fixed_quantity` uses `quantity` directly. `percent_of_equity` requires `balance_allocation_pct`. `risk_per_trade` requires `risk_per_trade_pct`.",
    },
    FieldDoc {
        name: "balance_allocation_pct",
        kind: "decimal (0, 1]",
        details: "Required when `position_sizing_mode=percent_of_equity`. Use fractions, not whole percents: `0.25` means 25% of equity.",
    },
    FieldDoc {
        name: "risk_per_trade_pct",
        kind: "decimal (0, 1]",
        details: "Required when `position_sizing_mode=risk_per_trade`. Also expressed as a fraction: `0.01` means 1% risk per trade.",
    },
    FieldDoc {
        name: "credential_id",
        kind: "UUID string",
        details: "Reference an already-saved credential instead of sending raw exchange keys inline. If this is present, the backend ignores inline `api_key`, `secret_key`, and `passphrase` for storage.",
    },
    FieldDoc {
        name: "strategy_id",
        kind: "UUID string",
        details: "Optional strategy grouping/reference id. Useful when the bot belongs to a higher-level workflow or catalog entry.",
    },
    FieldDoc {
        name: "org_id",
        kind: "UUID string",
        details: "Optional organization scope. The authenticated user must have at least trader-level access in that org.",
    },
    FieldDoc {
        name: "leverage",
        kind: "integer",
        details: "Futures-only setting. Safe to omit for spot/on-chain bots. Pair it with `margin_type` and optionally `position_side`.",
    },
    FieldDoc {
        name: "margin_type",
        kind: "string",
        details: "Usually `cross` or `isolated`. The chat clients accept those lowercase values and pass them through.",
    },
    FieldDoc {
        name: "position_side",
        kind: "string",
        details: "Usually `both`, `long`, or `short` depending on broker capabilities and hedge mode.",
    },
    FieldDoc {
        name: "timeframe",
        kind: "string",
        details: "Kline timeframe like `1m`, `5m`, `15m`, `1h`. Backend default is `1m` if omitted from raw JSON.",
    },
    FieldDoc {
        name: "chain",
        kind: "string",
        details: "Required when `broker` is `onchain` (and recommended for `pancakeswap`/`sushiswap`). Example values include `polygon`, `ethereum`, or `bsc`.",
    },
    FieldDoc {
        name: "indicator_config.bot_type",
        kind: "signal | grid",
        details: "Execution mode embedded inside `indicator_config`. Omit it or set `signal` for the indicator-driven strategy engine. Set `grid` to enable grid trading.",
    },
    FieldDoc {
        name: "indicator_config.grid_config",
        kind: "object",
        details: "Required when `indicator_config.bot_type=grid`. Must include valid price bounds, grid count, and total quote allocation. See section 6.",
    },
    FieldDoc {
        name: "indicator_config.ml_config",
        kind: "object",
        details: "Optional machine-learning settings. `enabled=true` is restricted to VIP, Fund, and Enterprise tiers in the backend. See section 7.",
    },
];

const INDICATOR_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "sma_weight",                kind: "decimal", details: "Signal weight for simple moving average contribution." },
    FieldDoc { name: "ema_weight",                kind: "decimal", details: "Signal weight for EMA contribution." },
    FieldDoc { name: "wma_weight",                kind: "decimal", details: "Signal weight for WMA contribution." },
    FieldDoc { name: "hma_weight",                kind: "decimal", details: "Signal weight for HMA contribution." },
    FieldDoc { name: "vwma_weight",               kind: "decimal", details: "Signal weight for VWMA contribution." },
    FieldDoc { name: "macd_weight",               kind: "decimal", details: "Signal weight for MACD contribution." },
    FieldDoc { name: "adx_weight",                kind: "decimal", details: "Signal weight for ADX contribution." },
    FieldDoc { name: "parabolic_sar_weight",      kind: "decimal", details: "Signal weight for Parabolic SAR contribution." },
    FieldDoc { name: "ichimoku_weight",           kind: "decimal", details: "Signal weight for Ichimoku contribution." },
    FieldDoc { name: "supertrend_weight",         kind: "decimal", details: "Signal weight for Supertrend contribution." },
    FieldDoc { name: "rsi_weight",                kind: "decimal", details: "Signal weight for RSI contribution." },
    FieldDoc { name: "stoch_rsi_weight",          kind: "decimal", details: "Signal weight for Stoch RSI contribution." },
    FieldDoc { name: "mfi_weight",                kind: "decimal", details: "Signal weight for MFI contribution." },
    FieldDoc { name: "cci_weight",                kind: "decimal", details: "Signal weight for CCI contribution." },
    FieldDoc { name: "momentum_weight",           kind: "decimal", details: "Signal weight for momentum contribution." },
    FieldDoc { name: "roc_weight",                kind: "decimal", details: "Signal weight for rate-of-change contribution." },
    FieldDoc { name: "bollinger_weight",          kind: "decimal", details: "Signal weight for Bollinger contribution." },
    FieldDoc { name: "atr_weight",                kind: "decimal", details: "Signal weight for ATR contribution." },
    FieldDoc { name: "keltner_weight",            kind: "decimal", details: "Signal weight for Keltner channel contribution." },
    FieldDoc { name: "donchian_weight",           kind: "decimal", details: "Signal weight for Donchian contribution." },
    FieldDoc { name: "obv_weight",                kind: "decimal", details: "Signal weight for OBV contribution." },
    FieldDoc { name: "vwap_weight",               kind: "decimal", details: "Signal weight for VWAP contribution." },
    FieldDoc { name: "volume_osc_weight",         kind: "decimal", details: "Signal weight for volume oscillator contribution." },
    FieldDoc { name: "cmf_weight",                kind: "decimal", details: "Signal weight for Chaikin money flow contribution." },
    FieldDoc { name: "support_resistance_weight", kind: "decimal", details: "Signal weight for support/resistance contribution." },
    FieldDoc { name: "pivot_points_weight",       kind: "decimal", details: "Signal weight for pivot points contribution." },
    FieldDoc { name: "fibonacci_weight",          kind: "decimal", details: "Signal weight for Fibonacci contribution." },
    FieldDoc { name: "candles_weight",            kind: "decimal", details: "Signal weight for candle-pattern contribution." },
    FieldDoc { name: "ml_weight",                 kind: "decimal", details: "Signal weight for the ML model contribution when enabled." },
    FieldDoc { name: "bollinger_stddev",          kind: "number",  details: "Standard deviation multiplier for Bollinger Bands." },
    FieldDoc { name: "macd_fast / macd_slow / macd_signal", kind: "integer", details: "MACD period tuple." },
    FieldDoc { name: "rsi_period / rsi_overbought / rsi_oversold",     kind: "integer / decimal", details: "RSI tuning values." },
    FieldDoc { name: "stoch_rsi_period / stoch_overbought / stoch_oversold", kind: "integer / decimal", details: "Stoch RSI tuning values." },
    FieldDoc { name: "mfi_period / mfi_overbought / mfi_oversold",     kind: "integer / decimal", details: "Money Flow Index tuning values." },
    FieldDoc { name: "cci_period / cci_overbought / cci_oversold",     kind: "integer / decimal", details: "CCI tuning values." },
    FieldDoc { name: "momentum_period / roc_period / adx_period",      kind: "integer", details: "Momentum, ROC, and ADX window lengths." },
    FieldDoc { name: "adx_trend_threshold",       kind: "decimal", details: "Threshold that defines a strong ADX trend." },
    FieldDoc { name: "supertrend_period / supertrend_multiplier",      kind: "integer / decimal", details: "Supertrend configuration." },
    FieldDoc { name: "atr_period / keltner_multiplier / donchian_period", kind: "integer / decimal", details: "ATR/Keltner/Donchian configuration." },
    FieldDoc { name: "volume_osc_short / volume_osc_long",             kind: "integer", details: "Volume oscillator windows." },
    FieldDoc { name: "cmf_period / support_resistance_lookback",       kind: "integer", details: "CMF and support/resistance windows." },
];

const GRID_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "lower_price", kind: "decimal", details: "Bottom of the grid range. Must be greater than 0." },
    FieldDoc { name: "upper_price", kind: "decimal", details: "Top of the grid range. Must be strictly greater than `lower_price`." },
    FieldDoc { name: "grid_count",  kind: "integer", details: "Number of grid levels. Must be between 2 and 500 (inclusive)." },
    FieldDoc { name: "total_quote", kind: "decimal", details: "Total quote currency allocated to the grid. Must be greater than 0." },
    FieldDoc { name: "spacing",     kind: "arithmetic | geometric", details: "Distribution of grid levels between `lower_price` and `upper_price`." },
    FieldDoc { name: "stop_lower",  kind: "decimal (optional)", details: "If set, must be strictly below `lower_price`. The grid halts when price falls through it." },
    FieldDoc { name: "stop_upper",  kind: "decimal (optional)", details: "If set, must be strictly above `upper_price`. The grid halts when price breaks through it." },
];

const ML_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "enabled",            kind: "boolean", details: "Master switch. Setting `true` is tier-gated to VIP, Fund, and Enterprise; the backend rejects the create call otherwise." },
    FieldDoc { name: "feature_keys",       kind: "string[]", details: "Indicator keys fed to the ML model (e.g. `rsi`, `macd`, `adx`, `vwap`)." },
    FieldDoc { name: "data_timeframe",     kind: "string (optional)", details: "Kline timeframe used to build the training dataset, e.g. `1h`. Independent of the bot's live `timeframe`." },
    FieldDoc { name: "data_dir",           kind: "string (optional)", details: "Optional path override for cached training data. Most users should omit this." },
    FieldDoc { name: "horizon",            kind: "integer (optional)", details: "Number of forward bars the model tries to predict." },
    FieldDoc { name: "min_samples",        kind: "integer (optional)", details: "Minimum number of training samples required before the model will produce signals." },
    FieldDoc { name: "epochs",             kind: "integer (optional)", details: "Training epochs. Higher = longer training, more overfitting risk." },
    FieldDoc { name: "learning_rate",      kind: "number (optional)",  details: "Optimizer learning rate. Common values: `1e-3` to `1e-4`." },
    FieldDoc { name: "batch_size",         kind: "integer (optional)", details: "Mini-batch size used during training." },
    FieldDoc { name: "l2_regularization",  kind: "number (optional)",  details: "L2 weight decay. Helps fight overfitting." },
    FieldDoc { name: "validation_split",   kind: "number (optional)",  details: "Fraction of training data held out for validation, e.g. `0.2`." },
    FieldDoc { name: "early_stop_patience",kind: "integer (optional)", details: "Stop training after this many epochs without validation improvement." },
    FieldDoc { name: "label_clip",         kind: "number (optional)",  details: "Clip target labels to limit outlier influence on training." },
    FieldDoc { name: "prediction_threshold", kind: "decimal (optional)", details: "Confidence threshold the model must clear before its signal contributes." },
    FieldDoc { name: "signal_weight",      kind: "decimal (optional)", details: "Weight applied to the ML signal when it does fire (separate from `ml_weight` in `indicator_config`)." },
];

const MINIMAL_JSON: &str = r#"{
  "name": "btc-sim",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.01
}"#;

const FUTURES_JSON: &str = r#"{
  "name": "btc-futures-live",
  "broker": "binance_futures",
  "symbol": "BTCUSDT",
  "quantity": 0.01,
  "simulation_mode": false,
  "is_minimal": false,
  "timeframe": "15m",
  "leverage": 5,
  "margin_type": "cross",
  "position_side": "both",
  "credential_id": "11111111-2222-3333-4444-555555555555",
  "sensitivity_buy": 1.0,
  "sensitivity_sell": 1.0,
  "threshold": 0.95,
  "stop_loss_partial": 0.05,
  "stop_loss_lower_half_average": 0.05,
  "stop_loss_last": 0.05,
  "stop_loss_trailing_start": 0.02,
  "stop_loss_trailing_end": 0.01,
  "take_profit_partial": 0.1,
  "take_profit_lower_half_average": 0.15,
  "take_profit_last": 0.2,
  "take_profit_trailing_start": 0.05,
  "take_profit_trailing_end": 0.03
}"#;

const WATCHLIST_JSON: &str = r#"{
  "name": "majors-scanner",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.005,
  "only_best_signal": true,
  "watchlist": ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT"],
  "timeframe": "5m",
  "indicator_config": {
    "rsi_period": 14,
    "rsi_overbought": 70,
    "rsi_oversold": 30,
    "macd_fast": 12,
    "macd_slow": 26,
    "macd_signal": 9,
    "vwap_weight": 0.4,
    "pivot_points_weight": 0.2
  }
}"#;

const GRID_JSON: &str = r#"{
  "name": "eth-grid",
  "broker": "binance_spot",
  "symbol": "ETHUSDT",
  "quantity": 0.01,
  "simulation_mode": true,
  "indicator_config": {
    "bot_type": "grid",
    "grid_config": {
      "lower_price": 2800,
      "upper_price": 3600,
      "grid_count": 12,
      "total_quote": 1500,
      "spacing": "arithmetic",
      "stop_lower": 2600,
      "stop_upper": 3800
    }
  }
}"#;

const ONCHAIN_JSON: &str = r#"{
  "name": "polygon-usdc",
  "broker": "onchain",
  "chain": "polygon",
  "symbol": "WETH/USDC",
  "quantity": 100,
  "simulation_mode": true
}"#;

const ML_JSON: &str = r#"{
  "name": "ml-major-trend",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.01,
  "indicator_config": {
    "ml_weight": 1.0,
    "ml_config": {
      "enabled": true,
      "model_type": "mlp",
      "hidden_layers": [16, 8],
      "activation": "relu",
      "feature_keys": ["rsi", "macd_hist", "adx", "vwap", "ema_short", "ema_long", "atr", "momentum"],
      "data_timeframe": "1h",
      "horizon": 6,
      "epochs": 200,
      "batch_size": 64,
      "learning_rate": 0.005,
      "l2_regularization": 0.0001,
      "validation_split": 0.2,
      "early_stop_patience": 15,
      "walk_forward_folds": 4,
      "feature_importance": true,
      "prediction_threshold": 0.002,
      "signal_weight": 1.0
    }
  }
}"#;

#[cfg(target_arch = "wasm32")]
fn copy_to_clipboard(text: String) {
    use wasm_bindgen_futures::{spawn_local, JsFuture};
    spawn_local(async move {
        if let Some(window) = web_sys::window() {
            let promise = window.navigator().clipboard().write_text(&text);
            let _ = JsFuture::from(promise).await;
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_to_clipboard(_text: String) {}

#[component]
pub fn BotJsonGuidePage(lang: Language) -> Element {
    let _ = lang;

    rsx! {
        // Page-scoped CSS for things inline styles can't express well.
        style { {PAGE_CSS} }

        main { class: "bjg-shell",
            // ---------- Hero ----------
            header { class: "bjg-hero",
                div { class: "bjg-eyebrow", "Advanced bot docs" }
                h1 { class: "bjg-title", "Advanced bot options & raw JSON reference" }
                p { class: "bjg-lede",
                    "This page documents the full power-user payload for bot creation. It covers the advanced knobs exposed by the backend, the exact raw JSON shape accepted by the API, and how the same payload maps to the Telegram and Discord ", code { "/bots create" }, " command."
                }
                div { class: "bjg-hero-meta",
                    span { class: "bjg-chip", "Web dashboard" }
                    span { class: "bjg-chip", "REST API" }
                    span { class: "bjg-chip", "Telegram bot" }
                    span { class: "bjg-chip", "Discord bot" }
                }
            }

            // ---------- Two-column layout ----------
            div { class: "bjg-layout",
                aside { class: "bjg-toc",
                    div { class: "bjg-toc-title", "On this page" }
                    nav {
                        for entry in TOC.iter() {
                            a { class: "bjg-toc-link", href: "#{entry.anchor}", "{entry.label}" }
                        }
                    }
                    div { class: "bjg-toc-foot",
                        "Backend defaults verified against the create-bot handler."
                    }
                }

                article { class: "bjg-content",
                    NoticeCard {
                        kind: NoticeKind::Info,
                        title: "Where this payload works",
                        body: "Use the same create-bot payload in three places: the web dashboard, the REST create-bot endpoint, and the chat clients via `/bots create` followed by one JSON object. The backend schema is the source of truth — chat clients add convenience aliases for quick-create mode, but raw JSON bypasses those aliases and uses the canonical field names shown here."
                    }

                    // 1. Rules
                    Section {
                        anchor: "rules",
                        index: "1",
                        title: "Raw JSON rules",
                        DocList {
                            items: vec![
                                "Send one JSON object, not partial fragments. In Telegram/Discord the format is `/bots create` followed by a JSON object.",
                                "Use real JSON syntax: double-quoted keys, double-quoted strings, lowercase `true`/`false`, commas between fields, and square brackets for arrays.",
                                "Use fractional percentages in most risk fields. Example: `0.05` means 5%, `0.25` means 25%, and `1` means 100%.",
                                "Numbers can be integers or decimals. UUID references like `credential_id` must be strings.",
                                "If you omit optional fields, the backend fills many of them with defaults. Those defaults are documented in section 3.",
                                "The backend create flow defaults differ from the chat template in a few places. For predictable behavior, set fields explicitly instead of relying on the template.",
                            ]
                        }
                    }

                    // 2. Minimal payload
                    Section {
                        anchor: "minimal",
                        index: "2",
                        title: "Smallest valid payload",
                        p { class: "bjg-prose",
                            "This is the minimum the backend accepts for a standard spot bot. Everything else is filled in by the defaults in the next section."
                        }
                        JsonBlock { code: MINIMAL_JSON, label: "Minimal spot bot" }
                    }

                    // 3. Defaults
                    Section {
                        anchor: "defaults",
                        index: "3",
                        title: "Backend defaults when fields are omitted",
                        p { class: "bjg-prose",
                            "These are the create-time defaults wired in the backend bot API. A raw JSON payload that omits these fields inherits the values listed here — not whatever the chat template happens to display."
                        }
                        DefaultTable {}
                        NoticeCard {
                            kind: NoticeKind::Warning,
                            title: "Chat template ≠ backend defaults",
                            body: "The chat bot template advertises `timeframe: \"15m\"`, richer stop/take examples, and `is_minimal: false`. If you send a tiny raw JSON payload without those fields, the backend still defaults to `timeframe: \"1m\"`, `is_minimal: true`, and its own built-in stop/take values. If a value matters to you, write it explicitly."
                        }
                    }

                    // 4. Advanced fields
                    Section {
                        anchor: "advanced",
                        index: "4",
                        title: "Advanced top-level fields",
                        p { class: "bjg-prose",
                            "These are the most useful advanced fields beyond `name`, `broker`, `symbol`, and `quantity`."
                        }
                        FieldTable { fields: ADVANCED_FIELDS }
                    }

                    // 5. Indicator config
                    Section {
                        anchor: "indicator",
                        index: "5",
                        title: "Indicator config",
                        p { class: "bjg-prose",
                            "`indicator_config` is the deep customization object. Some fields are signal weights, some are periods/thresholds, and two of them switch the bot into alternate execution modes (grid in section 6, ML in section 7)."
                        }
                        FieldTable { fields: INDICATOR_FIELDS }
                        NoticeCard {
                            kind: NoticeKind::Tip,
                            title: "Chat command shortcut",
                            body: "In quick-create mode, the Telegram and Discord bots let you set common indicator fields with `key=value` flags and any arbitrary indicator field with the `ic_` prefix, e.g. `ic_supertrend_period=10`. In raw JSON mode, write the final nested structure under `indicator_config` directly."
                        }
                    }

                    // 6. Grid config
                    Section {
                        anchor: "grid",
                        index: "6",
                        title: "Grid config (`grid_config`)",
                        p { class: "bjg-prose",
                            "Required when `indicator_config.bot_type=\"grid\"`. The backend validates the bounds, level count, and quote allocation strictly — invalid grids are rejected at create time."
                        }
                        FieldTable { fields: GRID_FIELDS }
                    }

                    // 7. ML config
                    Section {
                        anchor: "ml",
                        index: "7",
                        title: "ML config (`ml_config`)",
                        p { class: "bjg-prose",
                            "Optional. Lives under `indicator_config.ml_config`. When `enabled=true`, the request is tier-gated."
                        }
                        FieldTable { fields: ML_FIELDS }
                    }

                    // 8. Examples
                    Section {
                        anchor: "examples",
                        index: "8",
                        title: "Full examples",
                        ExampleCard {
                            title: "Futures bot with stored credentials",
                            body: "Use this when you want an authenticated live futures bot without embedding exchange secrets in the message body.",
                            code: FUTURES_JSON,
                        }
                        ExampleCard {
                            title: "Best-signal scanner with watchlist",
                            body: "Use this when one bot should watch several symbols and act only on the strongest opportunity.",
                            code: WATCHLIST_JSON,
                        }
                        ExampleCard {
                            title: "Grid bot",
                            body: "Grid mode lives under `indicator_config.bot_type=\"grid\"`. The backend validates the bounds and quote allocation strictly.",
                            code: GRID_JSON,
                        }
                        ExampleCard {
                            title: "On-chain bot",
                            body: "When `broker` is `onchain`, `chain` becomes mandatory. Without it the backend rejects the request.",
                            code: ONCHAIN_JSON,
                        }
                        ExampleCard {
                            title: "ML-enabled indicator config",
                            body: "ML mode is tier-gated. The request shape is still valid, but the backend refuses it outside VIP/Fund/Enterprise tiers.",
                            code: ML_JSON,
                        }
                    }

                    // 9. Validation rules
                    Section {
                        anchor: "validation",
                        index: "9",
                        title: "Validation & edge cases",
                        h3 { class: "bjg-h3", "Supported `broker` slugs" }
                        BrokerList {}
                        h3 { class: "bjg-h3", style: "margin-top: 1.5rem;", "Other server-side checks" }
                        DocList {
                            items: vec![
                                "`quantity` must be greater than zero.",
                                "`balance_allocation_pct` and `risk_per_trade_pct` must be greater than 0 and at most 1.",
                                "`position_sizing_mode=percent_of_equity` without `balance_allocation_pct` is rejected.",
                                "`position_sizing_mode=risk_per_trade` without `risk_per_trade_pct` is rejected.",
                                "If `broker=onchain`, `chain` is mandatory.",
                                "If `indicator_config.bot_type=\"grid\"`, then `grid_config` is mandatory and must satisfy: `lower_price > 0`, `upper_price > lower_price`, `grid_count` between 2 and 500, `total_quote > 0`, `stop_lower < lower_price`, and `stop_upper > upper_price` when provided.",
                                "If `indicator_config.ml_config.enabled=true`, the request is tier-gated to VIP, Fund, and Enterprise.",
                                "If you send `credential_id`, the backend stores no new inline API keys for that bot.",
                                "For Coinbase- and KuCoin-style credentials, include `passphrase` when using inline credential fields.",
                            ]
                        }
                    }

                    // 10. Raw vs quick-create
                    Section {
                        anchor: "quick",
                        index: "10",
                        title: "Raw JSON vs quick-create flags",
                        p { class: "bjg-prose",
                            "Telegram and Discord support two creation styles. Quick-create looks like:"
                        }
                        JsonBlock {
                            code: "/bots create mybot binance_futures BTCUSDT 0.01 timeframe=5m leverage=10 margin_type=isolated",
                            label: "Quick-create example",
                        }
                        p { class: "bjg-prose",
                            "Raw JSON mode uses `/bots create` followed by a full JSON object. Quick-create is easier for simple cases, but covers only a subset of the backend schema and relies on alias parsing. Raw JSON is the better choice when you need watchlists, nested indicator config, grid config, ML config, organization linkage, or a payload you can reuse in scripts."
                        }
                    }

                    // 11. Workflow
                    Section {
                        anchor: "workflow",
                        index: "11",
                        title: "Recommended workflow",
                        DocList {
                            items: vec![
                                "Start from the smallest valid payload and add one advanced feature at a time.",
                                "Keep `simulation_mode=true` until the payload is stable.",
                                "Use `credential_id` instead of pasting secrets into chat whenever possible.",
                                "Pin key fields explicitly (`timeframe`, stop/take values, sizing mode) so backend defaults do not surprise you.",
                                "For grid bots and ML bots, test the exact JSON in simulation first — those modes are more configuration-sensitive than standard signal bots.",
                            ]
                        }
                    }
                }
            }
        }
    }
}

// ----------------- Helper components -----------------

#[component]
fn Section(anchor: &'static str, index: &'static str, title: &'static str, children: Element) -> Element {
    rsx! {
        section { class: "bjg-section", id: "{anchor}",
            div { class: "bjg-section-head",
                span { class: "bjg-section-index", "{index}" }
                h2 { class: "bjg-section-title", "{title}" }
            }
            div { class: "bjg-section-body", {children} }
        }
    }
}

#[component]
fn NoticeCard(kind: NoticeKind, title: &'static str, body: &'static str) -> Element {
    let class = match kind {
        NoticeKind::Info    => "bjg-notice bjg-notice--info",
        NoticeKind::Warning => "bjg-notice bjg-notice--warn",
        NoticeKind::Tip     => "bjg-notice bjg-notice--tip",
    };
    let icon = match kind {
        NoticeKind::Info    => "i",
        NoticeKind::Warning => "!",
        NoticeKind::Tip     => "★",
    };
    rsx! {
        div { class: "{class}",
            span { class: "bjg-notice-icon", "{icon}" }
            div { class: "bjg-notice-body",
                h3 { class: "bjg-notice-title", "{title}" }
                p { class: "bjg-notice-text", "{body}" }
            }
        }
    }
}

#[component]
fn DocList(items: Vec<&'static str>) -> Element {
    rsx! {
        ul { class: "bjg-list",
            for item in items {
                li { class: "bjg-list-item", "{item}" }
            }
        }
    }
}

#[component]
fn JsonBlock(code: &'static str, label: Option<&'static str>) -> Element {
    let label_text = label.unwrap_or("JSON");
    let code_owned = code.to_string();
    rsx! {
        div { class: "bjg-code",
            div { class: "bjg-code-bar",
                span { class: "bjg-code-label", "{label_text}" }
                button {
                    class: "bjg-copy-btn",
                    r#type: "button",
                    onclick: move |_| copy_to_clipboard(code_owned.clone()),
                    "Copy"
                }
            }
            pre { class: "bjg-pre",
                code { "{code}" }
            }
        }
    }
}

#[component]
fn ExampleCard(title: &'static str, body: &'static str, code: &'static str) -> Element {
    rsx! {
        div { class: "bjg-example",
            h3 { class: "bjg-example-title", "{title}" }
            p { class: "bjg-example-body", "{body}" }
            JsonBlock { code, label: Some(title) }
        }
    }
}

#[component]
fn FieldTable(fields: &'static [FieldDoc]) -> Element {
    rsx! {
        div { class: "bjg-fields",
            for field in fields {
                div { class: "bjg-field",
                    div { class: "bjg-field-head",
                        code { class: "bjg-field-name", "{field.name}" }
                        span { class: "bjg-field-kind", "{field.kind}" }
                    }
                    p { class: "bjg-field-detail", "{field.details}" }
                }
            }
        }
    }
}

#[component]
fn BrokerList() -> Element {
    rsx! {
        div { class: "bjg-fields",
            for (slug, note) in BROKER_SLUGS.iter() {
                div { class: "bjg-field",
                    div { class: "bjg-field-head",
                        code { class: "bjg-field-name", "{slug}" }
                    }
                    p { class: "bjg-field-detail", "{note}" }
                }
            }
        }
    }
}

#[component]
fn DefaultTable() -> Element {
    let defaults = vec![
        ("is_minimal", "true"),
        ("simulation_mode", "true"),
        ("only_best_signal", "false"),
        ("sensitivity_buy", "1.0"),
        ("sensitivity_sell", "1.0"),
        ("threshold", "0.95"),
        ("position_sizing_mode", "fixed_quantity"),
        ("stop_loss_partial", "0.05"),
        ("stop_loss_lower_half_average", "0.05"),
        ("stop_loss_last", "0.05"),
        ("stop_loss_trailing_start", "0.02"),
        ("stop_loss_trailing_end", "0.01"),
        ("take_profit_partial", "0.10"),
        ("take_profit_lower_half_average", "0.15"),
        ("take_profit_last", "0.20"),
        ("take_profit_trailing_start", "0.05"),
        ("take_profit_trailing_end", "0.03"),
        ("ema_short_period", "200"),
        ("ema_long_period", "1000"),
        ("bollinger_period", "250"),
        ("signal_period", "9"),
        ("tenkan_period", "9"),
        ("kijun_period", "26"),
        ("senkou_span_b_period", "52"),
        ("chikou_span_period", "26"),
        ("ema_exponent", "1.0"),
        ("bollinger_exponent", "1.15"),
        ("macd_exponent", "1.25"),
        ("rsi_exponent", "1.15"),
        ("vwap_exponent", "3"),
        ("ichimoku_exponent", "1.5"),
        ("selling_exponent", "2.5"),
        ("timeframe", "1m"),
        ("profit", "0"),
        ("total_trades", "0"),
        ("winning_trades", "0"),
        ("is_active", "true on create"),
    ];

    rsx! {
        div { class: "bjg-defaults",
            for (name, value) in defaults {
                div { class: "bjg-default",
                    div { class: "bjg-default-name", "{name}" }
                    div { class: "bjg-default-value", "{value}" }
                }
            }
        }
    }
}

// ----------------- Page CSS -----------------

const PAGE_CSS: &str = r#"
.bjg-shell {
    max-width: 1200px;
    margin: 0 auto;
    padding: 2rem 1.25rem 4rem;
    color: var(--text-primary, #edf3f8);
}

/* Hero */
.bjg-hero { margin-bottom: 1.75rem; }
.bjg-eyebrow {
    display: inline-block;
    padding: 0.28rem 0.7rem;
    border: 1px solid rgba(0,182,133,0.45);
    color: #9ef8c7;
    border-radius: 999px;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-weight: 600;
}
.bjg-title {
    margin: 0.6rem 0 0.5rem;
    font-size: clamp(1.6rem, 3.2vw, 2.15rem);
    line-height: 1.2;
    background: linear-gradient(90deg, #ffffff 0%, #9ef8c7 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
}
.bjg-lede {
    margin: 0;
    color: var(--text-muted, #8a98a8);
    max-width: 72ch;
    line-height: 1.65;
    font-size: 1rem;
}
.bjg-hero-meta { margin-top: 0.9rem; display: flex; gap: 0.4rem; flex-wrap: wrap; }
.bjg-chip {
    padding: 0.2rem 0.6rem;
    border-radius: 999px;
    background: rgba(148,163,184,0.10);
    border: 1px solid rgba(148,163,184,0.25);
    color: var(--text-muted, #8a98a8);
    font-size: 0.72rem;
}

/* Two-column layout */
.bjg-layout {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 2rem;
    align-items: start;
}
.bjg-toc {
    position: sticky;
    top: 5rem;
    padding: 1rem;
    border: 1px solid rgba(148,163,184,0.18);
    border-radius: 14px;
    background: rgba(15,23,42,0.55);
    max-height: calc(100vh - 6rem);
    overflow-y: auto;
}
.bjg-toc-title {
    font-size: 0.7rem;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--text-muted, #8a98a8);
    margin-bottom: 0.6rem;
}
.bjg-toc nav { display: flex; flex-direction: column; gap: 0.15rem; }
.bjg-toc-link {
    display: block;
    padding: 0.42rem 0.6rem;
    border-radius: 8px;
    color: var(--text-secondary, #c8d2dc);
    text-decoration: none;
    font-size: 0.86rem;
    border-left: 2px solid transparent;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
}
.bjg-toc-link:hover {
    background: rgba(0,182,133,0.08);
    color: #9ef8c7;
    border-left-color: #00b685;
}
.bjg-toc-foot {
    margin-top: 0.9rem;
    padding-top: 0.7rem;
    border-top: 1px solid rgba(148,163,184,0.15);
    font-size: 0.72rem;
    color: var(--text-muted, #8a98a8);
    line-height: 1.5;
}

@media (max-width: 880px) {
    .bjg-layout { grid-template-columns: 1fr; }
    .bjg-toc {
        position: static;
        max-height: none;
    }
}

/* Sections */
.bjg-section {
    margin-top: 2rem;
    scroll-margin-top: 5.5rem;
}
.bjg-section:first-of-type { margin-top: 1.25rem; }
.bjg-section-head {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    margin-bottom: 0.85rem;
    padding-bottom: 0.6rem;
    border-bottom: 1px solid rgba(148,163,184,0.12);
}
.bjg-section-index {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.85rem;
    height: 1.85rem;
    border-radius: 8px;
    background: linear-gradient(135deg, rgba(0,182,133,0.18), rgba(0,182,133,0.06));
    border: 1px solid rgba(0,182,133,0.35);
    color: #9ef8c7;
    font-weight: 700;
    font-size: 0.85rem;
    flex-shrink: 0;
}
.bjg-section-title {
    margin: 0;
    font-size: 1.25rem;
    line-height: 1.3;
}
.bjg-h3 {
    margin: 0 0 0.7rem;
    font-size: 1rem;
    color: var(--text-primary, #edf3f8);
}
.bjg-prose {
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.65;
    margin: 0 0 0.85rem;
}

/* Lists */
.bjg-list {
    margin: 0;
    padding-left: 1.25rem;
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.7;
}
.bjg-list-item { margin-bottom: 0.45rem; }

/* Notice cards */
.bjg-notice {
    display: flex;
    gap: 0.85rem;
    align-items: flex-start;
    padding: 1rem 1.1rem;
    border-radius: 12px;
    margin: 1rem 0 0.25rem;
    border: 1px solid;
}
.bjg-notice--info { background: rgba(0,182,133,0.08);  border-color: rgba(0,182,133,0.32);  color: #9ef8c7; }
.bjg-notice--warn { background: rgba(252,165,80,0.08); border-color: rgba(252,165,80,0.32); color: #fcd49a; }
.bjg-notice--tip  { background: rgba(96,165,250,0.08); border-color: rgba(96,165,250,0.32); color: #bfdbfe; }
.bjg-notice-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    border: 1px solid currentColor;
    font-weight: 700;
    font-size: 0.85rem;
    flex-shrink: 0;
    line-height: 1;
}
.bjg-notice-body { flex: 1; min-width: 0; }
.bjg-notice-title { margin: 0 0 0.25rem; font-size: 0.95rem; font-weight: 600; }
.bjg-notice-text  { margin: 0; color: var(--text-secondary, #c8d2dc); line-height: 1.6; font-size: 0.92rem; }

/* Code blocks */
.bjg-code {
    margin: 0.5rem 0 1rem;
    border-radius: 12px;
    border: 1px solid rgba(148,163,184,0.18);
    background: rgba(2,6,23,0.95);
    overflow: hidden;
}
.bjg-code-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.5rem 0.85rem;
    background: rgba(15,23,42,0.7);
    border-bottom: 1px solid rgba(148,163,184,0.12);
}
.bjg-code-label {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted, #8a98a8);
}
.bjg-copy-btn {
    appearance: none;
    cursor: pointer;
    padding: 0.25rem 0.7rem;
    border-radius: 6px;
    background: rgba(0,182,133,0.14);
    color: #9ef8c7;
    border: 1px solid rgba(0,182,133,0.35);
    font-size: 0.74rem;
    font-weight: 600;
    transition: background 0.15s ease;
}
.bjg-copy-btn:hover { background: rgba(0,182,133,0.24); }
.bjg-pre {
    margin: 0;
    padding: 1rem 1.1rem;
    color: #d8f5e9;
    font-family: 'JetBrains Mono', 'Fira Code', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 0.85rem;
    line-height: 1.6;
    overflow-x: auto;
    white-space: pre;
}

/* Example cards */
.bjg-example {
    margin-top: 1rem;
    padding: 1rem 1.1rem;
    border-radius: 14px;
    border: 1px solid rgba(148,163,184,0.18);
    background: rgba(15,23,42,0.55);
}
.bjg-example-title { margin: 0 0 0.3rem; font-size: 1rem; }
.bjg-example-body  { margin: 0 0 0.7rem; color: var(--text-muted, #8a98a8); line-height: 1.6; }

/* Field tables (responsive 2-col on wide screens) */
.bjg-fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
    gap: 0.7rem;
}
.bjg-field {
    padding: 0.85rem 0.95rem;
    border-radius: 10px;
    border: 1px solid rgba(148,163,184,0.16);
    background: rgba(255,255,255,0.018);
    transition: border-color 0.15s ease, background 0.15s ease;
}
.bjg-field:hover {
    border-color: rgba(0,182,133,0.35);
    background: rgba(0,182,133,0.04);
}
.bjg-field-head {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 0.35rem;
}
.bjg-field-name {
    color: #9ef8c7;
    font-size: 0.9rem;
    font-family: 'JetBrains Mono', ui-monospace, monospace;
}
.bjg-field-kind {
    color: var(--text-muted, #8a98a8);
    font-size: 0.74rem;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    background: rgba(148,163,184,0.10);
    border: 1px solid rgba(148,163,184,0.18);
    font-family: 'JetBrains Mono', ui-monospace, monospace;
}
.bjg-field-detail {
    margin: 0;
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.6;
    font-size: 0.9rem;
}

/* Defaults grid */
.bjg-defaults {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 0.55rem;
}
.bjg-default {
    padding: 0.7rem 0.85rem;
    border-radius: 10px;
    border: 1px solid rgba(148,163,184,0.16);
    background: rgba(255,255,255,0.018);
}
.bjg-default-name {
    color: #9ef8c7;
    font-family: 'JetBrains Mono', ui-monospace, monospace;
    font-size: 0.84rem;
}
.bjg-default-value {
    margin-top: 0.18rem;
    color: var(--text-secondary, #c8d2dc);
    font-family: 'JetBrains Mono', ui-monospace, monospace;
    font-size: 0.86rem;
}
"#;
