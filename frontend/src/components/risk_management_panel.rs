// Risk Management panel (dashboard → Operations → Risk management).
//
// Self-serve UI over the risk-management layer exposed by the backend:
//
//   GET  /api/risk/limits?scope_type=<t>&scope_id=<uuid>   — current caps
//   POST /api/risk/limits                                  — set caps
//   POST /api/risk/reset-hard-halt                         — clear latch
//
// Two scopes:
//   * Account-wide  → scope_type="user", scope_id = current user id
//   * Per-bot       → scope_type="bot",  scope_id = bot id
//
// UX note on percentages: the API stores *fractions* (0.80 = 80%) but the
// form shows/edits *percent* values. Every `*_pct` field plus
// max_total_exposure_pct / max_single_position_pct is multiplied by 100 on
// load and divided by 100 on save. Leverage / multiplier fields
// (max_portfolio_leverage, dd_reduce_size_mult, gap_risk_multiplier) are
// plain decimals — no conversion.
//
// All numeric fields are kept as strings client-side: an empty string means
// "no limit" and is simply omitted from the POST body.

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Number, Value};

use crate::i18n::{t, Language};
use crate::utils::http::{rest_json, rest_text};

// Raw shape returned by GET /api/risk/limits. Only the fields this panel
// exposes are declared; serde ignores the rest. Decimal caps arrive as JSON
// numbers *or* strings (rust_decimal serializes as a string), so they are
// typed loosely as `Value`.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct RiskLimitsResp {
    // Portfolio limits
    #[serde(default)]
    max_total_exposure_pct: Option<Value>,
    #[serde(default)]
    max_single_position_pct: Option<Value>,
    #[serde(default)]
    max_concurrent_positions: Option<i32>,
    #[serde(default)]
    max_daily_trades: Option<i32>,
    #[serde(default)]
    max_portfolio_leverage: Option<Value>,
    #[serde(default)]
    max_leverage: Option<i32>,
    // Position rules
    #[serde(default)]
    require_stop_loss: Option<bool>,
    #[serde(default)]
    min_position_usd: Option<Value>,
    #[serde(default)]
    gap_risk_multiplier: Option<Value>,
    #[serde(default)]
    max_daily_loss: Option<Value>,
    #[serde(default)]
    max_notional_per_order: Option<Value>,
    #[serde(default)]
    max_slippage_bps: Option<Value>,
    #[serde(default)]
    kill_switch: Option<bool>,
    // Circuit breakers
    #[serde(default)]
    daily_dd_reduce_pct: Option<Value>,
    #[serde(default)]
    daily_dd_halt_pct: Option<Value>,
    #[serde(default)]
    weekly_dd_reduce_pct: Option<Value>,
    #[serde(default)]
    weekly_dd_halt_pct: Option<Value>,
    #[serde(default)]
    peak_dd_halt_pct: Option<Value>,
    #[serde(default)]
    dd_reduce_size_mult: Option<Value>,
    #[serde(default)]
    breaker_action: Option<String>,
    #[serde(default)]
    max_consecutive_losses: Option<i32>,
    #[serde(default)]
    max_daily_drawdown_pct: Option<Value>,
    // Latch state
    #[serde(default)]
    hard_halted: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct MeResp {
    #[serde(default)]
    user_id: String,
}

// Editable form mirror. Numeric fields are strings; `*_pct` fields hold the
// value in *percent* (e.g. "2" for 2%).
//
// Shared with the bot-creation form (`components::bot_form`), which embeds one
// of these in `BotFormState` so the same limits can be set while the bot is
// being created — hence the `Serialize`/`Deserialize` derives. `Default` means
// "every field blank" = "no limit anywhere", which is also the sentinel the bot
// form uses to decide whether it needs to POST risk limits at all.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RiskForm {
    // Portfolio
    pub(crate) max_total_exposure_pct: String,
    pub(crate) max_single_position_pct: String,
    pub(crate) max_concurrent_positions: String,
    pub(crate) max_daily_trades: String,
    pub(crate) max_portfolio_leverage: String,
    pub(crate) max_leverage: String,
    // Position
    pub(crate) require_stop_loss: bool,
    pub(crate) min_position_usd: String,
    pub(crate) gap_risk_multiplier: String,
    pub(crate) max_daily_loss: String,
    pub(crate) max_notional_per_order: String,
    pub(crate) max_slippage_bps: String,
    pub(crate) kill_switch: bool,
    // Breakers
    pub(crate) daily_dd_reduce_pct: String,
    pub(crate) daily_dd_halt_pct: String,
    pub(crate) weekly_dd_reduce_pct: String,
    pub(crate) weekly_dd_halt_pct: String,
    pub(crate) peak_dd_halt_pct: String,
    pub(crate) dd_reduce_size_mult: String,
    pub(crate) breaker_action: String,
    pub(crate) max_consecutive_losses: String,
    pub(crate) max_daily_drawdown_pct: String,
}

// Panel-only load state. The editable values themselves live in a separate
// `Signal<RiskForm>` so the field UI can be shared verbatim with the bot form,
// which has no notion of loading/hard-halt.
#[derive(Clone, PartialEq)]
enum RiskState {
    Loading,
    Loaded { hard_halted: bool },
    Error(String),
}

// --- Conversion helpers ----------------------------------------------------

fn value_to_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

/// Trim a float to a short, human display string ("2", "2.5", "0.5").
fn trim_num(f: f64) -> String {
    let s = format!("{:.6}", f);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

/// A plain decimal cap → display string.
pub(crate) fn dec_to_str(opt: &Option<Value>) -> String {
    match opt {
        Some(v) => value_to_f64(v).map(trim_num).unwrap_or_default(),
        None => String::new(),
    }
}

/// A *fraction* cap (0.02) → *percent* display string ("2").
pub(crate) fn frac_to_pct(opt: &Option<Value>) -> String {
    match opt {
        Some(v) => value_to_f64(v).map(|f| trim_num(f * 100.0)).unwrap_or_default(),
        None => String::new(),
    }
}

pub(crate) fn int_to_str(opt: &Option<i32>) -> String {
    opt.map(|v| v.to_string()).unwrap_or_default()
}

pub(crate) fn form_from_resp(r: &RiskLimitsResp) -> RiskForm {
    RiskForm {
        max_total_exposure_pct: frac_to_pct(&r.max_total_exposure_pct),
        max_single_position_pct: frac_to_pct(&r.max_single_position_pct),
        max_concurrent_positions: int_to_str(&r.max_concurrent_positions),
        max_daily_trades: int_to_str(&r.max_daily_trades),
        max_portfolio_leverage: dec_to_str(&r.max_portfolio_leverage),
        max_leverage: int_to_str(&r.max_leverage),
        require_stop_loss: r.require_stop_loss.unwrap_or(false),
        min_position_usd: dec_to_str(&r.min_position_usd),
        gap_risk_multiplier: dec_to_str(&r.gap_risk_multiplier),
        max_daily_loss: dec_to_str(&r.max_daily_loss),
        max_notional_per_order: dec_to_str(&r.max_notional_per_order),
        max_slippage_bps: dec_to_str(&r.max_slippage_bps),
        kill_switch: r.kill_switch.unwrap_or(false),
        daily_dd_reduce_pct: frac_to_pct(&r.daily_dd_reduce_pct),
        daily_dd_halt_pct: frac_to_pct(&r.daily_dd_halt_pct),
        weekly_dd_reduce_pct: frac_to_pct(&r.weekly_dd_reduce_pct),
        weekly_dd_halt_pct: frac_to_pct(&r.weekly_dd_halt_pct),
        peak_dd_halt_pct: frac_to_pct(&r.peak_dd_halt_pct),
        dd_reduce_size_mult: dec_to_str(&r.dd_reduce_size_mult),
        breaker_action: r.breaker_action.clone().unwrap_or_default(),
        max_consecutive_losses: int_to_str(&r.max_consecutive_losses),
        max_daily_drawdown_pct: frac_to_pct(&r.max_daily_drawdown_pct),
    }
}

/// Resolve the (scope_type, scope_id) pair for the current selection.
/// `selected == "account"` needs the current user id; a bot id is used verbatim.
fn resolve_scope(selected: &str, uid: &str) -> Option<(String, String)> {
    if selected == "account" {
        if uid.trim().is_empty() {
            None
        } else {
            Some(("user".to_string(), uid.to_string()))
        }
    } else {
        Some(("bot".to_string(), selected.to_string()))
    }
}

pub(crate) fn put_dec(map: &mut Map<String, Value>, key: &str, raw: &str) -> Result<(), String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(());
    }
    let v: f64 = t
        .replace(',', ".")
        .parse()
        .map_err(|_| format!("{key} must be a number"))?;
    if !v.is_finite() || v < 0.0 {
        return Err(format!("{key} must be non-negative"));
    }
    let num = Number::from_f64(v)
        .map(Value::Number)
        .ok_or_else(|| format!("{key} is out of range"))?;
    map.insert(key.to_string(), num);
    Ok(())
}

fn put_positive_dec(map: &mut Map<String, Value>, key: &str, raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Ok(());
    }
    put_dec(map, key, raw)?;
    if map.get(key).and_then(Value::as_f64).unwrap_or_default() <= 0.0 {
        return Err(format!("{key} must be greater than zero"));
    }
    Ok(())
}

/// Same as `put_dec` but the input is a *percent* and is stored as a fraction.
pub(crate) fn put_pct(map: &mut Map<String, Value>, key: &str, raw: &str) -> Result<(), String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(());
    }
    let pct: f64 = t
        .replace(',', ".")
        .parse()
        .map_err(|_| format!("{key} must be a number"))?;
    if !pct.is_finite() || pct < 0.0 {
        return Err(format!("{key} must be non-negative"));
    }
    let num = Number::from_f64(pct / 100.0)
        .map(Value::Number)
        .ok_or_else(|| format!("{key} is out of range"))?;
    map.insert(key.to_string(), num);
    Ok(())
}

pub(crate) fn put_int(map: &mut Map<String, Value>, key: &str, raw: &str) -> Result<(), String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(());
    }
    let v: i32 = t
        .parse()
        .map_err(|_| format!("{key} must be an integer"))?;
    if v < 0 {
        return Err(format!("{key} must be non-negative"));
    }
    map.insert(key.to_string(), Value::Number(v.into()));
    Ok(())
}

/// Build the POST /api/risk/limits body. Only fields the user actually set are
/// included (empty inputs are omitted → "no limit"). `require_stop_loss` is a
/// checkbox so it is always sent.
pub(crate) fn build_body(scope_type: &str, scope_id: &str, f: &RiskForm) -> Result<Value, String> {
    let mut map = Map::new();
    map.insert("scope_type".into(), Value::String(scope_type.to_string()));
    map.insert("scope_id".into(), Value::String(scope_id.to_string()));
    map.insert("kill_switch".into(), Value::Bool(f.kill_switch));

    // Portfolio
    put_pct(&mut map, "max_total_exposure_pct", &f.max_total_exposure_pct)?;
    put_pct(&mut map, "max_single_position_pct", &f.max_single_position_pct)?;
    put_int(&mut map, "max_concurrent_positions", &f.max_concurrent_positions)?;
    put_int(&mut map, "max_daily_trades", &f.max_daily_trades)?;
    put_dec(&mut map, "max_portfolio_leverage", &f.max_portfolio_leverage)?;
    put_int(&mut map, "max_leverage", &f.max_leverage)?;
    // Position
    map.insert(
        "require_stop_loss".into(),
        Value::Bool(f.require_stop_loss),
    );
    put_dec(&mut map, "min_position_usd", &f.min_position_usd)?;
    put_dec(&mut map, "gap_risk_multiplier", &f.gap_risk_multiplier)?;
    put_dec(&mut map, "max_daily_loss", &f.max_daily_loss)?;
    put_dec(&mut map, "max_notional_per_order", &f.max_notional_per_order)?;
    put_positive_dec(&mut map, "max_slippage_bps", &f.max_slippage_bps)?;
    // Breakers
    put_pct(&mut map, "daily_dd_reduce_pct", &f.daily_dd_reduce_pct)?;
    put_pct(&mut map, "daily_dd_halt_pct", &f.daily_dd_halt_pct)?;
    put_pct(&mut map, "weekly_dd_reduce_pct", &f.weekly_dd_reduce_pct)?;
    put_pct(&mut map, "weekly_dd_halt_pct", &f.weekly_dd_halt_pct)?;
    put_pct(&mut map, "peak_dd_halt_pct", &f.peak_dd_halt_pct)?;
    put_dec(&mut map, "dd_reduce_size_mult", &f.dd_reduce_size_mult)?;
    let action = f.breaker_action.trim();
    if !action.is_empty() {
        map.insert("breaker_action".into(), Value::String(action.to_string()));
    }
    put_int(&mut map, "max_consecutive_losses", &f.max_consecutive_losses)?;
    put_pct(&mut map, "max_daily_drawdown_pct", &f.max_daily_drawdown_pct)?;

    Ok(Value::Object(map))
}

/// The risk API replaces its whole limits row on POST. Retain settings outside
/// this form while still letting an empty visible input clear its own limit.
fn merge_with_existing(mut existing: Value, update: Value) -> Result<Value, String> {
    let old = existing.as_object_mut().ok_or("Risk limits response was not an object")?;
    for key in [
        "max_total_exposure_pct", "max_single_position_pct", "max_concurrent_positions",
        "max_daily_trades", "max_portfolio_leverage", "max_leverage", "require_stop_loss",
        "min_position_usd", "gap_risk_multiplier", "max_daily_loss",
        "max_notional_per_order", "max_slippage_bps", "daily_dd_reduce_pct",
        "daily_dd_halt_pct", "weekly_dd_reduce_pct", "weekly_dd_halt_pct",
        "peak_dd_halt_pct", "dd_reduce_size_mult", "breaker_action",
        "max_consecutive_losses", "max_daily_drawdown_pct", "kill_switch",
    ] {
        old.remove(key);
    }
    let fields = update.as_object().ok_or("Risk limits update was not an object")?;
    for (key, value) in fields {
        old.insert(key.clone(), value.clone());
    }
    Ok(existing)
}

/// Mutate one field of the shared risk form in place.
fn set_field(mut form: Signal<RiskForm>, f: impl FnOnce(&mut RiskForm)) {
    form.with_mut(f);
}

/// The three risk-limit field groups (Portfolio limits / Position rules /
/// Circuit breakers), with no surrounding chrome.
///
/// This is the single definition of the risk field set. Both the dashboard
/// panel (`RiskManagementPanel`, which wraps it with a scope selector, load /
/// save and the hard-halt banner) and the bot-creation form (`bot_form`, which
/// embeds it as its own numbered step and saves the limits right after the bot
/// is created) render it, so the two can never drift apart.
///
/// The caller owns the `Signal<RiskForm>`; everything typed here is written
/// straight back into it as a raw string. Percent → fraction conversion happens
/// only at save time, in [`build_body`].
#[component]
pub(crate) fn RiskFieldsSections(form: Signal<RiskForm>, lang: Language) -> Element {
    let language = lang;
    let f = form.read().clone();
    // Per-instance disclosure state: beginners see a preset picker + the three
    // limits that actually matter; everything else stays folded away until they
    // ask for it. Local to the component so the bot-form step and the dashboard
    // panel each remember their own choice.
    let mut advanced = use_signal(|| false);
    let is_advanced = advanced();

    // One-click presets. Each fills BOTH the essentials and the advanced fields
    // so a beginner ends up with a complete, coherent risk config rather than a
    // half-set one. Values are percents (converted to fractions at save time).
    let apply_preset = move |exposure: &'static str,
                             single: &'static str,
                             concurrent: &'static str,
                             daily_reduce: &'static str,
                             daily_halt: &'static str,
                             weekly_reduce: &'static str,
                             weekly_halt: &'static str,
                             peak: &'static str| {
        set_field(form, move |form| {
            form.max_total_exposure_pct = exposure.to_string();
            form.max_single_position_pct = single.to_string();
            form.max_concurrent_positions = concurrent.to_string();
            form.daily_dd_reduce_pct = daily_reduce.to_string();
            form.daily_dd_halt_pct = daily_halt.to_string();
            form.weekly_dd_reduce_pct = weekly_reduce.to_string();
            form.weekly_dd_halt_pct = weekly_halt.to_string();
            form.peak_dd_halt_pct = peak.to_string();
            form.dd_reduce_size_mult = "0.5".to_string();
        });
    };

    rsx! {
        // ---- Quick setup (beginner path) ----
        div { class: "dex-section-title", style: "margin-top: 1.1rem; font-size: 0.92rem;",
            { t(language, "risk_mgmt.quick.group") }
        }
        div { style: "color: rgba(148,163,184,0.8); font-size: 0.78rem; margin: 0.2rem 0 0.55rem 0; line-height: 1.5;",
            { t(language, "risk_mgmt.quick.hint") }
        }
        div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
            button {
                r#type: "button", class: "bot-form-chip",
                onclick: move |_| apply_preset("50", "10", "3", "1", "2", "3", "5", "8"),
                { t(language, "risk_mgmt.preset.conservative") }
            }
            button {
                r#type: "button", class: "bot-form-chip",
                onclick: move |_| apply_preset("80", "15", "5", "2", "3", "5", "7", "10"),
                { t(language, "risk_mgmt.preset.balanced") }
            }
            button {
                r#type: "button", class: "bot-form-chip",
                onclick: move |_| apply_preset("95", "25", "8", "3", "5", "7", "10", "15"),
                { t(language, "risk_mgmt.preset.aggressive") }
            }
        }
        label { style: "display: flex; gap: 0.5rem; align-items: center; margin: 0.7rem 0 0; color: rgba(148,163,184,0.85); font-size: 0.85rem;",
            input {
                r#type: "checkbox",
                checked: f.kill_switch,
                oninput: move |evt: FormEvent| {
                    let checked = evt.value() == "true";
                    set_field(form, move |form| form.kill_switch = checked);
                },
            }
            span { { t(language, "risk_mgmt.field.kill_switch") } }
        }

        // ---- The three that matter most ----
        div { class: "dex-form-grid", style: "margin-top: 0.85rem;",
            {num_field(language, form, "risk_mgmt.field.max_total_exposure_pct", &f.max_total_exposure_pct, "80", |form, v| form.max_total_exposure_pct = v)}
            {num_field(language, form, "risk_mgmt.field.max_single_position_pct", &f.max_single_position_pct, "15", |form, v| form.max_single_position_pct = v)}
            {num_field(language, form, "risk_mgmt.field.daily_dd_halt_pct", &f.daily_dd_halt_pct, "3", |form, v| form.daily_dd_halt_pct = v)}
        }

        button {
            r#type: "button",
            style: "margin-top: 0.9rem; background: none; border: none; color: #60a5fa; font-size: 0.85rem; font-weight: 600; cursor: pointer; padding: 0;",
            onclick: move |_| advanced.set(!is_advanced),
            if is_advanced {
                { t(language, "risk_mgmt.advanced.hide") }
            } else {
                { t(language, "risk_mgmt.advanced.show") }
            }
        }

        if is_advanced {

        // ---- Portfolio limits (rest) ----
        div { class: "dex-section-title", style: "margin-top: 1.1rem; font-size: 0.92rem;",
            { t(language, "risk_mgmt.group.portfolio") }
        }
        div { class: "dex-form-grid",
            {num_field(language, form, "risk_mgmt.field.max_concurrent_positions", &f.max_concurrent_positions, "5", |form, v| form.max_concurrent_positions = v)}
            {num_field(language, form, "risk_mgmt.field.max_daily_trades", &f.max_daily_trades, "20", |form, v| form.max_daily_trades = v)}
            {num_field(language, form, "risk_mgmt.field.max_portfolio_leverage", &f.max_portfolio_leverage, "1.25", |form, v| form.max_portfolio_leverage = v)}
            {num_field(language, form, "risk_mgmt.field.max_leverage", &f.max_leverage, "—", |form, v| form.max_leverage = v)}
        }

        // ---- Position rules ----
        div { class: "dex-section-title", style: "margin-top: 1.1rem; font-size: 0.92rem;",
            { t(language, "risk_mgmt.group.position") }
        }
        label { style: "display: flex; gap: 0.5rem; align-items: center; margin: 0.5rem 0; color: rgba(148,163,184,0.85); font-size: 0.85rem;",
            input {
                r#type: "checkbox",
                checked: f.require_stop_loss,
                oninput: move |evt: FormEvent| {
                    let c = evt.value() == "true";
                    set_field(form, move |form| form.require_stop_loss = c);
                },
            }
            span { { t(language, "risk_mgmt.field.require_stop_loss") } }
        }
        div { class: "dex-form-grid",
            {num_field(language, form, "risk_mgmt.field.min_position_usd", &f.min_position_usd, "100", |form, v| form.min_position_usd = v)}
            {num_field(language, form, "risk_mgmt.field.gap_risk_multiplier", &f.gap_risk_multiplier, "3", |form, v| form.gap_risk_multiplier = v)}
            {num_field(language, form, "risk_mgmt.field.max_daily_loss", &f.max_daily_loss, "—", |form, v| form.max_daily_loss = v)}
            {num_field(language, form, "risk_mgmt.field.max_notional_per_order", &f.max_notional_per_order, "—", |form, v| form.max_notional_per_order = v)}
            {num_field(language, form, "risk_mgmt.field.max_slippage_bps", &f.max_slippage_bps, "—", |form, v| form.max_slippage_bps = v)}
        }
        p { style: "color: rgba(148,163,184,0.6); font-size: 0.72rem; margin: 0.2rem 0 0.5rem;",
            { t(language, "risk_mgmt.slippage_help") }
        }

        // ---- Circuit breakers ----
        div { class: "dex-section-title", style: "margin-top: 1.1rem; font-size: 0.92rem;",
            { t(language, "risk_mgmt.group.breakers") }
        }
        div { class: "dex-form-grid",
            {num_field(language, form, "risk_mgmt.field.daily_dd_reduce_pct", &f.daily_dd_reduce_pct, "2", |form, v| form.daily_dd_reduce_pct = v)}
            {num_field(language, form, "risk_mgmt.field.weekly_dd_reduce_pct", &f.weekly_dd_reduce_pct, "5", |form, v| form.weekly_dd_reduce_pct = v)}
            {num_field(language, form, "risk_mgmt.field.weekly_dd_halt_pct", &f.weekly_dd_halt_pct, "7", |form, v| form.weekly_dd_halt_pct = v)}
            {num_field(language, form, "risk_mgmt.field.peak_dd_halt_pct", &f.peak_dd_halt_pct, "10", |form, v| form.peak_dd_halt_pct = v)}
            {num_field(language, form, "risk_mgmt.field.dd_reduce_size_mult", &f.dd_reduce_size_mult, "0.5", |form, v| form.dd_reduce_size_mult = v)}
            {num_field(language, form, "risk_mgmt.field.max_consecutive_losses", &f.max_consecutive_losses, "—", |form, v| form.max_consecutive_losses = v)}
            {num_field(language, form, "risk_mgmt.field.max_daily_drawdown_pct", &f.max_daily_drawdown_pct, "—", |form, v| form.max_daily_drawdown_pct = v)}
            label { style: "display: flex; flex-direction: column; gap: 0.25rem;",
                span { style: "color: rgba(148,163,184,0.7); font-size: 0.74rem;", { t(language, "risk_mgmt.field.breaker_action") } }
                select {
                    class: "dex-form-control",
                    value: "{f.breaker_action}",
                    onchange: move |evt: FormEvent| {
                        let v = evt.value();
                        set_field(form, move |form| form.breaker_action = v);
                    },
                    option { value: "", { t(language, "risk_mgmt.breaker.default") } }
                    option { value: "halt_only", { t(language, "risk_mgmt.breaker.halt_only") } }
                    option { value: "auto_liquidate", { t(language, "risk_mgmt.breaker.auto_liquidate") } }
                }
            }
        }

        } // end if is_advanced
    }
}

#[component]
pub fn RiskManagementPanel(lang: Language) -> Element {
    let language = lang;
    let mut user_id = use_signal(String::new);
    let mut bots = use_signal(Vec::<(String, String)>::new);
    let mut selected = use_signal(|| "account".to_string());
    let mut state = use_signal(|| RiskState::Loading);
    let mut form = use_signal(RiskForm::default);
    let mut status = use_signal(|| Option::<String>::None);

    // Reload the limits for the currently-selected scope. Copy closure
    // (captures only Copy signals) so it can be reused from several handlers.
    let load = move |sel: String| {
        let uid = user_id.read().clone();
        state.set(RiskState::Loading);
        spawn(async move {
            let (st, sid) = match resolve_scope(&sel, &uid) {
                Some(s) => s,
                None => {
                    state.set(RiskState::Error(
                        "Account id not loaded yet — try again.".to_string(),
                    ));
                    return;
                }
            };
            let url = format!("/api/risk/limits?scope_type={st}&scope_id={sid}");
            match rest_json::<RiskLimitsResp>("GET", &url, None).await {
                Ok(resp) => {
                    form.set(form_from_resp(&resp));
                    let hard_halted = resp.hard_halted.unwrap_or(false);
                    state.set(RiskState::Loaded { hard_halted });
                }
                Err(e) => state.set(RiskState::Error(e)),
            }
        });
    };

    // On mount: fetch the current user id + bot list, then load account limits.
    use_effect(move || {
        spawn(async move {
            let mut uid = String::new();
            if let Ok(me) = rest_json::<MeResp>("GET", "/api/users/me", None).await {
                uid = me.user_id.clone();
                user_id.set(me.user_id);
            }
            if let Ok(list) = rest_json::<Vec<Value>>("GET", "/api/bots", None).await {
                let opts: Vec<(String, String)> = list
                    .iter()
                    .filter_map(|v| {
                        let id = v.get("id").and_then(|x| x.as_str())?.to_string();
                        let name = v
                            .get("name")
                            .and_then(|x| x.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("bot")
                            .to_string();
                        Some((id, name))
                    })
                    .collect();
                bots.set(opts);
            }
            if uid.trim().is_empty() {
                state.set(RiskState::Error(
                    "Could not resolve your account id.".to_string(),
                ));
                return;
            }
            let url = format!("/api/risk/limits?scope_type=user&scope_id={uid}");
            match rest_json::<RiskLimitsResp>("GET", &url, None).await {
                Ok(resp) => {
                    form.set(form_from_resp(&resp));
                    let hard_halted = resp.hard_halted.unwrap_or(false);
                    state.set(RiskState::Loaded { hard_halted });
                }
                Err(e) => state.set(RiskState::Error(e)),
            }
        });
    });

    let on_scope_change = move |evt: FormEvent| {
        let mut load = load;
        let v = evt.value();
        selected.set(v.clone());
        status.set(None);
        load(v);
    };

    let do_save = move |_| {
        // Only savable once a scope has actually loaded.
        if !matches!(*state.read(), RiskState::Loaded { .. }) {
            return;
        }
        let form = form.read().clone();
        let uid = user_id.read().clone();
        let sel = selected.read().clone();
        let (st, sid) = match resolve_scope(&sel, &uid) {
            Some(s) => s,
            None => {
                status.set(Some("Select a valid scope first.".to_string()));
                return;
            }
        };
        let body = match build_body(&st, &sid, &form) {
            Ok(b) => b,
            Err(e) => {
                status.set(Some(e));
                return;
            }
        };
        status.set(Some(t(language, "risk_mgmt.saving").to_string()));
        spawn(async move {
            let mut load = load;
            let url = format!("/api/risk/limits?scope_type={st}&scope_id={sid}");
            let result = async {
                let existing = rest_json::<Value>("GET", &url, None).await?;
                let merged = merge_with_existing(existing, body)?;
                rest_text("POST", "/api/risk/limits", Some(merged.to_string())).await
            }
            .await;
            match result {
                Ok(_) => {
                    status.set(Some(t(language, "risk_mgmt.saved").to_string()));
                    load(sel);
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    let do_reset = move |_| {
        let uid = user_id.read().clone();
        let sel = selected.read().clone();
        let (st, sid) = match resolve_scope(&sel, &uid) {
            Some(s) => s,
            None => return,
        };
        let body = json!({ "scope_type": st, "scope_id": sid });
        status.set(Some(t(language, "risk_mgmt.saving").to_string()));
        spawn(async move {
            let mut load = load;
            match rest_text("POST", "/api/risk/reset-hard-halt", Some(body.to_string())).await {
                Ok(_) => {
                    status.set(Some(t(language, "risk_mgmt.halt_cleared").to_string()));
                    load(sel);
                }
                Err(e) => status.set(Some(e)),
            }
        });
    };

    rsx! {
        div { class: "dex-indicator-panel",
            div { class: "dex-section-title", { t(language, "risk_mgmt.title") } }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.83rem; margin: 0 0 0.75rem;",
                { t(language, "risk_mgmt.help") }
            }

            // Scope selector
            label { style: "display: flex; flex-direction: column; gap: 0.3rem; max-width: 380px;",
                span { style: "color: rgba(148,163,184,0.7); font-size: 0.78rem;", { t(language, "risk_mgmt.scope_label") } }
                select {
                    class: "dex-form-control",
                    value: "{selected.read()}",
                    onchange: on_scope_change,
                    option { value: "account", { t(language, "risk_mgmt.scope.account") } }
                    for (id , name) in bots.read().iter() {
                        option { value: "{id}", "{name}" }
                    }
                }
            }

            match state.read().clone() {
                RiskState::Loading => rsx! {
                    p { style: "color: rgba(148,163,184,0.6); font-size: 0.83rem; margin-top: 0.8rem;",
                        { t(language, "risk_mgmt.loading") }
                    }
                },
                RiskState::Error(msg) => rsx! {
                    div { class: "eq-form-error", style: "margin-top: 0.8rem;", "{msg}" }
                },
                RiskState::Loaded { hard_halted } => {
                    rsx! {
                        // Hard-halt banner
                        if hard_halted {
                            div {
                                style: "margin-top: 0.9rem; padding: 0.85rem 1rem; border-radius: 10px; border: 1px solid rgba(248,113,113,0.55); background: rgba(248,113,113,0.12); display: flex; flex-direction: column; gap: 0.5rem;",
                                div { style: "color: #fca5a5; font-weight: 800;",
                                    i { class: "fas fa-triangle-exclamation", style: "margin-right: 0.4rem;" }
                                    { t(language, "risk_mgmt.halt_banner_title") }
                                }
                                div { style: "color: rgba(252,165,165,0.85); font-size: 0.82rem;",
                                    { t(language, "risk_mgmt.halt_banner_body") }
                                }
                                div {
                                    button {
                                        r#type: "button",
                                        class: "dex-workspace-tab active",
                                        onclick: do_reset,
                                        { t(language, "risk_mgmt.reset_halt") }
                                    }
                                }
                            }
                        }

                        // The field set itself is shared verbatim with the
                        // bot-creation form's "Risk management" step.
                        RiskFieldsSections { form, lang: language }

                        div { style: "display: flex; gap: 0.6rem; align-items: center; margin-top: 1.1rem; flex-wrap: wrap;",
                            button {
                                r#type: "button",
                                class: "dex-workspace-tab active",
                                onclick: do_save,
                                { t(language, "risk_mgmt.save") }
                            }
                            if let Some(s) = status.read().clone() {
                                span { style: "font-size: 0.8rem; color: rgba(148,163,184,0.85);", "{s}" }
                            }
                        }
                        p { style: "color: rgba(148,163,184,0.5); font-size: 0.74rem; margin-top: 0.6rem;",
                            { t(language, "risk_mgmt.pct_hint") }
                        }
                    }
                }
            }
        }
    }
}

/// One labeled numeric input cell. `on_set` writes the raw string back into
/// the form (percent conversion happens at save time in `build_body`).
/// `placeholder` doubles as the recommended default for that limit.
pub(crate) fn num_field(
    language: Language,
    form: Signal<RiskForm>,
    label_key: &'static str,
    value: &str,
    placeholder: &'static str,
    on_set: fn(&mut RiskForm, String),
) -> Element {
    let value = value.to_string();
    rsx! {
        label { style: "display: flex; flex-direction: column; gap: 0.25rem;",
            span { style: "color: rgba(148,163,184,0.7); font-size: 0.74rem;", { t(language, label_key) } }
            input {
                class: "dex-form-control",
                r#type: "text",
                placeholder: "{placeholder}",
                value: "{value}",
                oninput: move |evt: FormEvent| {
                    let v = evt.value();
                    set_field(form, move |form| on_set(form, v));
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_form() -> RiskForm {
        RiskForm {
            max_total_exposure_pct: "80".into(),
            max_single_position_pct: "15".into(),
            max_concurrent_positions: "5".into(),
            max_daily_trades: "20".into(),
            max_portfolio_leverage: "1.25".into(),
            require_stop_loss: true,
            min_position_usd: "100".into(),
            gap_risk_multiplier: "3".into(),
            max_slippage_bps: "25".into(),
            daily_dd_reduce_pct: "2".into(),
            daily_dd_halt_pct: "3".into(),
            dd_reduce_size_mult: "0.5".into(),
            breaker_action: "halt_only".into(),
            ..Default::default()
        }
    }

    #[test]
    fn percent_fields_convert_to_fraction_on_save() {
        let body = build_body("user", "uid-1", &full_form()).unwrap();
        assert_eq!(body["scope_type"], "user");
        assert_eq!(body["scope_id"], "uid-1");
        // 80% -> 0.8, 2% -> 0.02
        assert_eq!(body["max_total_exposure_pct"], 0.8);
        assert_eq!(body["max_single_position_pct"], 0.15);
        assert_eq!(body["daily_dd_reduce_pct"], 0.02);
        assert_eq!(body["daily_dd_halt_pct"], 0.03);
    }

    #[test]
    fn decimals_and_ints_pass_through_without_conversion() {
        let body = build_body("bot", "bot-1", &full_form()).unwrap();
        assert_eq!(body["max_portfolio_leverage"], 1.25);
        assert_eq!(body["dd_reduce_size_mult"], 0.5);
        assert_eq!(body["gap_risk_multiplier"], 3.0);
        assert_eq!(body["min_position_usd"], 100.0);
        assert_eq!(body["max_slippage_bps"], 25.0);
        assert_eq!(body["kill_switch"], false);
        assert_eq!(body["max_concurrent_positions"], 5);
        assert_eq!(body["max_daily_trades"], 20);
        assert_eq!(body["require_stop_loss"], true);
        assert_eq!(body["breaker_action"], "halt_only");
    }

    #[test]
    fn empty_fields_are_omitted_but_stop_loss_always_sent() {
        let body = build_body("user", "uid-1", &RiskForm::default()).unwrap();
        assert!(body.get("max_total_exposure_pct").is_none());
        assert!(body.get("max_leverage").is_none());
        assert!(body.get("breaker_action").is_none());
        assert!(body.get("max_slippage_bps").is_none());
        // Checkbox is always present.
        assert_eq!(body["require_stop_loss"], false);
        assert_eq!(body["kill_switch"], false);
    }

    #[test]
    fn negative_and_nonnumeric_values_rejected() {
        let mut f = RiskForm::default();
        f.max_total_exposure_pct = "-5".into();
        assert!(build_body("user", "u", &f).unwrap_err().contains("non-negative"));

        let mut f = RiskForm::default();
        f.max_concurrent_positions = "abc".into();
        assert!(build_body("user", "u", &f).unwrap_err().contains("integer"));

        let mut f = RiskForm::default();
        f.max_slippage_bps = "0".into();
        assert!(build_body("bot", "b", &f).unwrap_err().contains("greater than zero"));
    }

    #[test]
    fn fraction_round_trips_to_clean_percent() {
        assert_eq!(frac_to_pct(&Some(Value::from(0.02))), "2");
        assert_eq!(frac_to_pct(&Some(Value::from(0.8))), "80");
        assert_eq!(frac_to_pct(&Some(Value::String("0.075".into()))), "7.5");
        assert_eq!(frac_to_pct(&None), "");
    }

    #[test]
    fn loading_and_saving_preserves_an_active_kill_switch() {
        let existing = RiskLimitsResp {
            kill_switch: Some(true),
            max_slippage_bps: Some(Value::from(25)),
            ..Default::default()
        };
        let form = form_from_resp(&existing);
        assert!(form.kill_switch);
        assert_eq!(form.max_slippage_bps, "25");
        let body = build_body("bot", "bot-1", &form).unwrap();
        assert_eq!(body["kill_switch"], true);
        assert_eq!(body["max_slippage_bps"], 25.0);
    }

    #[test]
    fn panel_save_preserves_limits_it_does_not_edit() {
        let existing = json!({
            "max_aggregate_notional": "5000",
            "hard_halted": true,
            "max_slippage_bps": "25",
        });
        let body = build_body("bot", "bot-1", &RiskForm::default()).unwrap();
        let merged = merge_with_existing(existing, body).unwrap();
        assert_eq!(merged["max_aggregate_notional"], "5000");
        assert_eq!(merged["hard_halted"], true);
        assert!(merged.get("max_slippage_bps").is_none());
    }
}
