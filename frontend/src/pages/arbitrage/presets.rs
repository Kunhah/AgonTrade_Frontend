//! Whole-strategy presets for the arbitrage bot form, ported from the source
//! dashboard: the 120-pair alt-universe experiment, the exchange-only
//! stablecoin set, the stablecoin grid retune and the hold/exit A/B arms.
//!
//! The preset data is exported verbatim from the source dashboard into
//! `presets.json`, in its form-field vocabulary (`minSpreadBps`,
//! `selectedExchanges`, ...). [`stack_preset`] folds one preset into a profile
//! body in this service's request shape, so the numbers stay exactly the ones
//! that were measured rather than a hand-copied approximation.
//!
//! The source's DEX presets are not carried over: they need on-chain venues the
//! arbitrage service here does not mint yet.

use super::*;
use std::sync::OnceLock;

fn preset_data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("presets.json")).unwrap_or(Value::Null))
}

/// One preset group from `presets.json` (`alt_universe`, `stablecoin_cex`,
/// `hold_exit`) as its list of `{id, label, blurb, fields}` rows.
pub(super) fn preset_group(key: &str) -> Vec<Value> {
    preset_data().get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// A preset's `label` or `blurb` in `lang`, from its `i18n` block; en-us (and
/// any language without an entry) uses the top-level field.
pub(super) fn localized(lang: Language, preset: &Value, field: &str) -> String {
    preset
        .get("i18n")
        .and_then(|m| m.get(lang.as_path()))
        .and_then(|m| m.get(field))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| str_field(preset, field))
}

/// The single grid-retune entry (`{label, blurb, fields}`).
pub(super) fn grid_retune() -> Value {
    preset_data().get("grid_retune").cloned().unwrap_or(Value::Null)
}

/// Form scalar -> JSON number. Presets carry numbers as strings ("15").
fn num(v: &Value) -> Option<Value> {
    match v {
        Value::Number(_) => Some(v.clone()),
        Value::String(s) => jdec(s),
        _ => None,
    }
}

/// `makerRestingTtlMs` -> `maker_resting_ttl_ms`.
fn snake(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for ch in key.chars() {
        if ch.is_ascii_uppercase() {
            out.push('_');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// The account a preset venue lands on: the first connected account of that
/// exchange type, preferring a mainnet one for paper runs (a testnet feed
/// quotes invented prices, which reads as phantom arbitrage).
fn account_for(accounts: &[Value], venue: &str, paper: bool) -> Option<Value> {
    let want = canonical_exchange_type(venue);
    let mut matching = accounts
        .iter()
        .filter(|a| canonical_exchange_type(&str_field(a, "exchange_type")) == want);
    if paper {
        let all: Vec<&Value> = matching.collect();
        all.iter()
            .find(|a| !bool_field(a, "is_testnet"))
            .or_else(|| all.first())
            .map(|a| (*a).clone())
    } else {
        matching.next().cloned()
    }
}

/// Fold a preset's `fields` into `current` (a profile body as the bot form
/// builds it) and return the result with the venues the user has no account
/// for.
///
/// Stacking, not replacing, as in the source dashboard: pairs and venues union
/// with what is already there, fee overrides merge per venue, and scalar
/// settings (thresholds, execution style, scoring) take the preset's value,
/// because a bot has exactly one set of those. The per-pair thresholds cascade
/// onto every pair card, the same way the quick tuning presets do.
pub(super) fn stack_preset(current: &Value, fields: &Value, accounts: &[Value]) -> (Value, Vec<String>) {
    let mut body = current.as_object().cloned().unwrap_or_default();
    let Some(fields) = fields.as_object() else {
        return (Value::Object(body), Vec::new());
    };

    // Paper flag first: it decides which accounts a venue may bind to.
    let mut metadata = body
        .get("metadata")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(paper) = fields.get("paperTrading").and_then(Value::as_bool) {
        metadata.insert("paper_trading".into(), Value::from(paper));
        if paper {
            metadata.insert("mode".into(), Value::from("simulation"));
        }
    }
    let paper = metadata.get("paper_trading").and_then(Value::as_bool).unwrap_or(true);

    for key in ["name", "description"] {
        let blank = body.get(key).and_then(Value::as_str).map(|s| s.trim().is_empty()).unwrap_or(true);
        if blank {
            if let Some(v) = fields.get(key).and_then(Value::as_str) {
                body.insert(key.into(), Value::from(v));
            }
        }
    }

    // --- Pairs: union by symbol, then cascade the preset's per-pair values. ---
    let mut symbols: Vec<Value> = body
        .get("symbols")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let template = symbols.first().cloned().unwrap_or_else(|| {
        serde_json::json!({
            "min_edge_bps": 12, "max_quote_age_ms": 400, "price_scale": 4,
            "quantity_scale": 4, "slippage_tolerance_bps": 5, "trade_size": 0,
            "trade_notional_usd": 50
        })
    });
    let mut added: Vec<String> = Vec::new();
    if let Some(csv) = fields.get("symbols").and_then(Value::as_str) {
        for sym in csv.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()) {
            let present = symbols.iter().any(|row| str_field(row, "symbol").eq_ignore_ascii_case(&sym));
            if !present {
                let mut row = template.as_object().cloned().unwrap_or_default();
                row.insert("symbol".into(), Value::from(sym.clone()));
                symbols.push(Value::Object(row));
                added.push(sym);
            }
        }
    }
    let pair_fields = [
        ("minSpreadBps", "min_edge_bps"),
        ("maxQuoteAgeMs", "max_quote_age_ms"),
        ("slippageToleranceBps", "slippage_tolerance_bps"),
        ("tradeNotionalUsd", "trade_notional_usd"),
    ];
    for row in symbols.iter_mut() {
        if let Some(obj) = row.as_object_mut() {
            for (src, dst) in pair_fields {
                if let Some(v) = fields.get(src).and_then(num) {
                    obj.insert(dst.into(), v);
                }
            }
        }
    }
    let pair_count = symbols.len();
    body.insert("symbols".into(), Value::Array(symbols));

    // --- Venues: union by account, fee overrides merge per venue type. ---
    let taker_overrides = fields.get("feeOverridesBps").and_then(Value::as_object).cloned().unwrap_or_default();
    let maker_overrides = fields.get("makerFeeOverridesBps").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut exchanges: Vec<Value> = body
        .get("exchanges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut missing = Vec::new();
    let venues: Vec<String> = fields
        .get("selectedExchanges")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    for venue in &venues {
        let Some(account) = account_for(accounts, venue, paper) else {
            missing.push(venue.clone());
            continue;
        };
        let account_id = str_field(&account, "account_id");
        if !exchanges.iter().any(|e| str_field(e, "account_id") == account_id) {
            exchanges.push(serde_json::json!({
                "account_id": account_id,
                "taker_fee_bps": default_taker_fee_bps(venue),
                "symbols": [],
            }));
        }
    }
    // Fee overrides apply to every bound account of that venue type, whether
    // this preset added it or it was already on the form.
    for ex in exchanges.iter_mut() {
        // A venue already on the form lists its pairs explicitly (that is how
        // per-venue opt-outs are stored), so newly stacked pairs must be bound
        // there too - left out, they would read back as opted out.
        if let Some(bound) = ex.get_mut("symbols").and_then(Value::as_array_mut) {
            if !bound.is_empty() {
                for sym in &added {
                    bound.push(serde_json::json!({
                        "canonical_symbol": sym,
                        "exchange_symbol": sym.replace('/', ""),
                    }));
                }
            }
        }
        let id = str_field(ex, "account_id");
        let ex_type = accounts
            .iter()
            .find(|a| str_field(a, "account_id") == id)
            .map(|a| canonical_exchange_type(&str_field(a, "exchange_type")))
            .unwrap_or_default();
        let Some(obj) = ex.as_object_mut() else { continue };
        for (venue, fee) in &taker_overrides {
            if canonical_exchange_type(venue) == ex_type {
                if let Some(v) = num(fee) {
                    obj.insert("taker_fee_bps".into(), v);
                }
            }
        }
        for (venue, fee) in &maker_overrides {
            if canonical_exchange_type(venue) == ex_type {
                if let Some(v) = num(fee) {
                    obj.insert("maker_fee_bps".into(), v);
                }
            }
        }
        obj.insert("poll_every_ms".into(), Value::from(rest_poll_every_ms(pair_count)));
    }
    body.insert("exchanges".into(), Value::Array(exchanges));

    // --- Scoring. ---
    let mut scoring = body.get("scoring").and_then(Value::as_object).cloned().unwrap_or_default();
    for (src, dst) in [
        ("minSuccessRate", "min_success_rate"),
        ("minExpectedEdgeBps", "min_expected_edge_bps"),
        ("missPenaltyBps", "miss_penalty_bps"),
        ("warmupAttempts", "warmup_attempts"),
    ] {
        if let Some(v) = fields.get(src).and_then(num) {
            scoring.insert(dst.into(), v);
        }
    }
    body.insert("scoring".into(), Value::Object(scoring));

    // --- Execution: every remaining field maps 1:1 by name. ---
    let handled = [
        "paperTrading", "name", "description", "symbols", "minSpreadBps", "maxQuoteAgeMs",
        "slippageToleranceBps", "tradeNotionalUsd", "selectedExchanges", "feeOverridesBps",
        "makerFeeOverridesBps", "shadowLatencyMsByExchange", "minSuccessRate",
        "minExpectedEdgeBps", "missPenaltyBps", "warmupAttempts", "dexVenues", "mode",
        "tradeSize", "excludedSymbolsByExchange", "triangleVenue", "triangleLegs",
    ];
    let mut execution = body.get("execution").and_then(Value::as_object).cloned().unwrap_or_default();
    for (key, value) in fields {
        if handled.contains(&key.as_str()) {
            continue;
        }
        let converted = match value {
            Value::Bool(_) => Some(value.clone()),
            Value::String(s) if key == "executionStyle" => Some(Value::from(s.clone())),
            other => num(other),
        };
        if let Some(v) = converted {
            execution.insert(snake(key), v);
        }
    }
    body.insert("execution".into(), Value::Object(execution));
    body.insert("metadata".into(), Value::Object(metadata));

    (Value::Object(body), missing)
}

/// Human list of venues a preset wanted but the user has no account for.
pub(super) fn missing_note(lang: Language, missing: &[String]) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let key = if missing.len() == 1 { "arbitrage.presets.missing_one" } else { "arbitrage.presets.missing_many" };
    Some(tf(lang, key, &[("venues", missing.join(", "))]))
}

/// One collapsible preset row: chips that stack a preset onto the form, the
/// hovered/last-applied preset's explanation, and (alt universe) a run-now
/// button that builds the bot from a blank form and starts it.
#[component]
pub(super) fn PresetRow(
    lang: Language,
    title: String,
    help: String,
    group: String,
    #[props(default = false)] open: bool,
    #[props(default = false)] launchable: bool,
    on_apply: EventHandler<Value>,
    #[props(default)] on_launch: Option<EventHandler<Value>>,
) -> Element {
    let presets = preset_group(&group);
    let mut active = use_signal(String::new);
    let shown = presets
        .iter()
        .find(|p| str_field(p, "id") == active())
        .map(|p| localized(lang, p, "blurb"));
    rsx! {
        details { class: "arb-preset-row", open,
            summary { "{title}" }
            p { class: "hint", "{help}" }
            div { class: "arb-presets",
                for preset in presets.iter().cloned() {
                    {
                        let id = str_field(&preset, "id");
                        let label = localized(lang, &preset, "label");
                        let id_hover = id.clone();
                        let apply = preset.clone();
                        let launch = preset.clone();
                        let is_active = active() == id;
                        rsx! {
                            span { class: "arb-preset-group",
                                button {
                                    class: if is_active { "arb-preset active" } else { "arb-preset" },
                                    r#type: "button",
                                    title: t(lang, "arbitrage.presets.stack_tip"),
                                    onmouseenter: move |_| active.set(id_hover.clone()),
                                    onclick: move |_| {
                                        active.set(id.clone());
                                        on_apply.call(apply.get("fields").cloned().unwrap_or(Value::Null));
                                    },
                                    "{label}"
                                }
                                if launchable {
                                    if let Some(cb) = on_launch {
                                        button {
                                            class: "arb-preset run",
                                            r#type: "button",
                                            title: t(lang, "arbitrage.presets.run_tip"),
                                            onclick: move |_| cb.call(launch.clone()),
                                            { t(lang, "arbitrage.presets.run") }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(blurb) = shown {
                p { class: "arb-note", "{blurb}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accounts() -> Vec<Value> {
        vec![
            serde_json::json!({ "account_id": "a-mexc", "exchange_type": "MEXC", "is_testnet": false }),
            serde_json::json!({ "account_id": "a-bin-test", "exchange_type": "BinanceSpot", "is_testnet": true }),
            serde_json::json!({ "account_id": "a-bin", "exchange_type": "BinanceSpot", "is_testnet": false }),
        ]
    }

    #[test]
    fn preset_data_loads_every_group() {
        assert_eq!(preset_group("alt_universe").len(), 2);
        assert!(!preset_group("stablecoin_cex").is_empty());
        assert!(!preset_group("hold_exit").is_empty());
        assert!(grid_retune().get("fields").is_some());
    }

    #[test]
    fn camel_case_fields_map_to_request_names() {
        assert_eq!(snake("makerRestingTtlMs"), "maker_resting_ttl_ms");
        assert_eq!(snake("stablecoinMaxLocalSpreadBps"), "stablecoin_max_local_spread_bps");
    }

    #[test]
    fn stacking_unions_pairs_and_venues_and_prefers_mainnet_for_paper() {
        let current = serde_json::json!({
            "symbols": [{ "symbol": "BTC/USDT", "min_edge_bps": 8 }],
            "exchanges": [{
                "account_id": "a-mexc",
                "taker_fee_bps": 10,
                "symbols": [{ "canonical_symbol": "BTC/USDT", "exchange_symbol": "BTCUSDT" }]
            }],
            "execution": {},
            "scoring": {},
            "metadata": {}
        });
        let fields = serde_json::json!({
            "paperTrading": true,
            "symbols": "ETH/USDT,BTC/USDT",
            "minSpreadBps": "15",
            "selectedExchanges": ["MEXC", "BinanceSpot", "Gate"],
            "feeOverridesBps": { "MEXC": "5" },
            "makerRestingTtlMs": "4000",
            "executionStyle": "maker",
            "missPenaltyBps": "25"
        });
        let (body, missing) = stack_preset(&current, &fields, &accounts());

        let symbols: Vec<String> = array_at(&body, "symbols").iter().map(|s| str_field(s, "symbol")).collect();
        assert_eq!(symbols, vec!["BTC/USDT", "ETH/USDT"]);
        // Pair thresholds cascade onto every pair.
        assert!(array_at(&body, "symbols").iter().all(|s| num_opt(s, "min_edge_bps") == Some(15.0)));

        let ids: Vec<String> = array_at(&body, "exchanges").iter().map(|e| str_field(e, "account_id")).collect();
        assert_eq!(ids, vec!["a-mexc", "a-bin"], "testnet account skipped for a paper preset");
        assert_eq!(missing, vec!["Gate".to_string()]);

        let mexc = &array_at(&body, "exchanges")[0];
        assert_eq!(num_opt(mexc, "taker_fee_bps"), Some(5.0));
        // The venue's explicit bindings gain the newly stacked pair.
        let bound: Vec<String> = array_at(mexc, "symbols").iter().map(|b| str_field(b, "canonical_symbol")).collect();
        assert_eq!(bound, vec!["BTC/USDT", "ETH/USDT"]);

        let execution = body.get("execution").unwrap();
        assert_eq!(num_opt(execution, "maker_resting_ttl_ms"), Some(4000.0));
        assert_eq!(str_field(execution, "execution_style"), "maker");
        assert_eq!(num_opt(body.get("scoring").unwrap(), "miss_penalty_bps"), Some(25.0));
        assert_eq!(body["metadata"]["paper_trading"], Value::from(true));
    }

    #[test]
    fn rest_poll_scales_with_pair_count() {
        assert_eq!(rest_poll_every_ms(2), 250);
        assert_eq!(rest_poll_every_ms(120), 1440);
        assert_eq!(rest_poll_every_ms(1000), 3000);
    }
}
