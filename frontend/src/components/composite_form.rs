//! Composite bot editor: users build their own composite (`bot_type ==
//! "composite"`) by choosing the voting members, every member's settings, and
//! the whole-bot settings (vol target, rebalance band, max exposure).
//!
//! The JSON this produces is `indicator_config.composite_config`, matching
//! `AgonTrade_Bot/src/trading/composite.rs` (`CompositeConfig` / `MemberSpec`).
//! Bounds here mirror the backend's `CompositeConfig::validate`, which stays
//! authoritative.
//!
//! Catalog presets (e.g. `trend_composite`) fill this editor too. A preset is
//! only submitted under its catalog id while its config is unchanged; once the
//! user edits it, it is their own composite and the id is dropped, so a custom
//! build is never shown as the validated preset.

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::components::bot_form::BotFormState;

pub const KIND_TREND_MA: &str = "trend_ma";
pub const KIND_REGIME_BULL: &str = "regime_bull";
pub const KIND_DONCHIAN: &str = "donchian";

/// Backend limits (see `CompositeConfig::validate`).
const MAX_MEMBERS: usize = 16;
const MAX_REQUIRED_BARS: usize = 1500;
/// The live regime classifier never uses fewer bars than this, and ADX(14)
/// needs 2×14+4.
const REGIME_MIN_WINDOW: usize = 50;
const REGIME_ADX_MIN_BARS: usize = 32;

/// One member as typed into the form. Every field is a string so the inputs
/// can hold partial values; only the fields of `kind` are used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct CompositeMemberForm {
    pub kind: String,
    /// trend_ma: SMA length in bars.
    #[serde(default)]
    pub bars: String,
    /// trend_ma: days the close must stay on the new side of the average
    /// before the member flips (blank = 0 = flip on the first bar).
    #[serde(default)]
    pub confirm_days: String,
    /// regime_bull: classification window in bars.
    #[serde(default)]
    pub window_bars: String,
    /// regime_bull: ADX level that counts as trending.
    #[serde(default)]
    pub adx_trending: String,
    /// regime_bull: annualized-vol cutoff for "volatile chop", in percent.
    #[serde(default)]
    pub vol_high_pct: String,
    /// regime_bull: days a new regime must persist before it counts.
    #[serde(default)]
    pub hysteresis_days: String,
    /// donchian: breakout channel length in bars.
    #[serde(default)]
    pub entry_period: String,
    /// donchian: exit channel length in bars.
    #[serde(default)]
    pub exit_period: String,
}

impl CompositeMemberForm {
    /// A new member of `kind` with the form's starting values.
    pub fn new(kind: &str) -> Self {
        let mut m = Self { kind: kind.to_string(), ..Default::default() };
        m.fill_blank_defaults();
        m
    }

    /// Fill any empty field of this member's kind with its starting value.
    fn fill_blank_defaults(&mut self) {
        let set = |f: &mut String, v: &str| {
            if f.trim().is_empty() {
                *f = v.to_string();
            }
        };
        match self.kind.as_str() {
            KIND_TREND_MA => set(&mut self.bars, "400"),
            KIND_REGIME_BULL => {
                set(&mut self.window_bars, "84");
                set(&mut self.adx_trending, "24");
                set(&mut self.vol_high_pct, "85");
                set(&mut self.hysteresis_days, "2");
            }
            KIND_DONCHIAN => {
                set(&mut self.entry_period, "480");
                set(&mut self.exit_period, "240");
            }
            _ => {}
        }
    }

    fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            KIND_TREND_MA => "Trend MA",
            KIND_REGIME_BULL => "Bull regime",
            KIND_DONCHIAN => "Donchian breakout",
            _ => "Unknown",
        }
    }
}

/// The editor's starting members (shown when a user picks Composite with no
/// preset): two trend MAs, the bull-regime filter and a Donchian channel.
pub fn starting_members() -> Vec<CompositeMemberForm> {
    let mut fast = CompositeMemberForm::new(KIND_TREND_MA);
    fast.bars = "200".to_string();
    vec![
        CompositeMemberForm::new(KIND_TREND_MA),
        fast,
        CompositeMemberForm::new(KIND_REGIME_BULL),
        CompositeMemberForm::new(KIND_DONCHIAN),
    ]
}

/// Put the editor's starting values into any blank composite field, so
/// switching the bot type to Composite opens a ready-to-run config.
pub fn ensure_started(form: &mut BotFormState) {
    if form.cp_members.is_empty() {
        form.cp_members = starting_members();
        form.cp_vol_target_enabled = true;
    }
    let set = |f: &mut String, v: &str| {
        if f.trim().is_empty() {
            *f = v.to_string();
        }
    };
    set(&mut form.cp_target_vol_pct, "70");
    set(&mut form.cp_vol_lookback_bars, "168");
    set(&mut form.cp_rebalance_band_pct, "10");
    set(&mut form.cp_max_weight_pct, "100");
}

fn num(v: f64) -> String {
    // Round away float noise from the ×100 percent conversion.
    let r = (v * 1e9).round() / 1e9;
    if r.fract() == 0.0 {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

fn f64_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}

/// Fill the editor from a saved or preset `composite_config` JSON.
pub fn fill_from_config(form: &mut BotFormState, cfg: &Value) {
    let Some(obj) = cfg.as_object() else { return };
    form.cp_members = obj
        .get("members")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let kind = m.get("kind")?.as_str()?.to_string();
                    let s = |k: &str| f64_of(m.get(k)).map(num).unwrap_or_default();
                    let pct = |k: &str| f64_of(m.get(k)).map(|v| num(v * 100.0)).unwrap_or_default();
                    Some(CompositeMemberForm {
                        bars: s("bars"),
                        confirm_days: s("confirm_days"),
                        window_bars: s("window_bars"),
                        adx_trending: s("adx_trending"),
                        vol_high_pct: pct("vol_high"),
                        hysteresis_days: s("hysteresis_days"),
                        entry_period: s("entry_period"),
                        exit_period: s("exit_period"),
                        kind,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    match f64_of(obj.get("target_annualized_vol")) {
        Some(v) => {
            form.cp_vol_target_enabled = true;
            form.cp_target_vol_pct = num(v * 100.0);
        }
        None => {
            form.cp_vol_target_enabled = false;
        }
    }
    if let Some(v) = f64_of(obj.get("vol_lookback_bars")) {
        form.cp_vol_lookback_bars = num(v);
    }
    if let Some(v) = f64_of(obj.get("rebalance_band")) {
        form.cp_rebalance_band_pct = num(v * 100.0);
    }
    if let Some(v) = f64_of(obj.get("max_weight")) {
        form.cp_max_weight_pct = num(v * 100.0);
    }
    ensure_started(form);
}

fn whole(label: &str, raw: &str, min: u64, max: u64) -> Result<u64, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(format!("{label} is required."));
    }
    match t.parse::<u64>() {
        Ok(v) if (min..=max).contains(&v) => Ok(v),
        _ => Err(format!("{label} must be a whole number from {min} to {max}.")),
    }
}

fn positive(label: &str, raw: &str) -> Result<f64, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(format!("{label} is required."));
    }
    match t.parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(v),
        _ => Err(format!("{label} must be a number above 0.")),
    }
}

fn pct_in(label: &str, raw: &str, min_exclusive: bool, min: f64, max: f64) -> Result<f64, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(format!("{label} is required."));
    }
    let ok = |v: f64| v.is_finite() && v <= max && if min_exclusive { v > min } else { v >= min };
    match t.parse::<f64>() {
        Ok(v) if ok(v) => Ok(v),
        _ => Err(format!(
            "{label} must be {} {min}% and at most {max}%.",
            if min_exclusive { "above" } else { "at least" }
        )),
    }
}

/// Build `composite_config` from the editor, or say what is wrong.
pub fn build_config(form: &BotFormState) -> Result<Value, String> {
    if form.cp_members.is_empty() {
        return Err("Add at least one signal to the composite.".to_string());
    }
    if form.cp_members.len() > MAX_MEMBERS {
        return Err(format!("A composite can have at most {MAX_MEMBERS} signals."));
    }
    let mut members = Vec::with_capacity(form.cp_members.len());
    let mut required = 2usize;
    for (i, m) in form.cp_members.iter().enumerate() {
        let n = i + 1;
        let member = match m.kind.as_str() {
            KIND_TREND_MA => {
                let bars = whole(&format!("Signal {n}: MA length"), &m.bars, 2, MAX_REQUIRED_BARS as u64)?;
                required = required.max(bars as usize);
                let confirm = if m.confirm_days.trim().is_empty() {
                    0
                } else {
                    whole(&format!("Signal {n}: confirmation days"), &m.confirm_days, 0, 30)?
                };
                // Omit a zero wait so untouched presets keep their exact JSON.
                if confirm == 0 {
                    json!({ "kind": KIND_TREND_MA, "bars": bars })
                } else {
                    json!({ "kind": KIND_TREND_MA, "bars": bars, "confirm_days": confirm })
                }
            }
            KIND_REGIME_BULL => {
                let window = whole(&format!("Signal {n}: regime window"), &m.window_bars, 10, MAX_REQUIRED_BARS as u64)?;
                let adx = positive(&format!("Signal {n}: trending ADX level"), &m.adx_trending)?;
                let vol_high = pct_in(&format!("Signal {n}: high-volatility cutoff"), &m.vol_high_pct, true, 0.0, 1000.0)? / 100.0;
                let hyst = whole(&format!("Signal {n}: confirmation days"), &m.hysteresis_days, 0, 365)?;
                required = required.max((window as usize).max(REGIME_MIN_WINDOW).max(REGIME_ADX_MIN_BARS));
                json!({
                    "kind": KIND_REGIME_BULL,
                    "window_bars": window,
                    "adx_trending": adx,
                    "vol_high": vol_high,
                    "hysteresis_days": hyst,
                })
            }
            KIND_DONCHIAN => {
                let entry = whole(&format!("Signal {n}: breakout channel"), &m.entry_period, 2, MAX_REQUIRED_BARS as u64)?;
                let exit = whole(&format!("Signal {n}: exit channel"), &m.exit_period, 2, MAX_REQUIRED_BARS as u64)?;
                required = required.max(entry.max(exit) as usize + 1);
                json!({ "kind": KIND_DONCHIAN, "entry_period": entry, "exit_period": exit })
            }
            other => return Err(format!("Signal {n}: unknown signal type '{other}'.")),
        };
        members.push(member);
    }

    let mut cfg = Map::new();
    cfg.insert("members".to_string(), Value::Array(members));
    let lookback = whole("Volatility lookback", &form.cp_vol_lookback_bars, 3, MAX_REQUIRED_BARS as u64)?;
    if form.cp_vol_target_enabled {
        let target = pct_in("Volatility target", &form.cp_target_vol_pct, true, 0.0, 1000.0)? / 100.0;
        cfg.insert("target_annualized_vol".to_string(), json!(target));
        required = required.max(lookback as usize + 1);
    } else {
        cfg.insert("target_annualized_vol".to_string(), Value::Null);
    }
    cfg.insert("vol_lookback_bars".to_string(), json!(lookback));
    let band = pct_in("Rebalance band", &form.cp_rebalance_band_pct, false, 0.0, 100.0)? / 100.0;
    cfg.insert("rebalance_band".to_string(), json!(band));
    let max_w = pct_in("Maximum exposure", &form.cp_max_weight_pct, true, 0.0, 100.0)? / 100.0;
    cfg.insert("max_weight".to_string(), json!(max_w));

    if required > MAX_REQUIRED_BARS {
        return Err(format!(
            "This composite needs {required} bars of history; the limit is {MAX_REQUIRED_BARS}. Shorten the longest signal."
        ));
    }
    Ok(Value::Object(cfg))
}

/// Bars of history the current editor config needs before it can trade, when
/// it is valid.
pub fn warmup_bars(form: &BotFormState) -> Option<usize> {
    let cfg = build_config(form).ok()?;
    let mut need = 2usize;
    for m in cfg["members"].as_array()? {
        let u = |k: &str| m.get(k).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        need = need.max(match m["kind"].as_str()? {
            KIND_TREND_MA => u("bars"),
            KIND_REGIME_BULL => u("window_bars").max(REGIME_MIN_WINDOW).max(REGIME_ADX_MIN_BARS),
            KIND_DONCHIAN => u("entry_period").max(u("exit_period")) + 1,
            _ => 0,
        });
    }
    if !cfg["target_annualized_vol"].is_null() {
        need = need.max(cfg["vol_lookback_bars"].as_u64()? as usize + 1);
    }
    Some(need)
}

/// Numbers compare as f64 so `24` and `24.0` count as the same config.
fn canonical(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), canonical(v))).collect()),
        other => other.clone(),
    }
}

/// True when `built` is exactly the preset config the form was filled from.
pub fn matches_preset(form: &BotFormState, built: &Value) -> bool {
    if form.cp_preset_config.trim().is_empty() {
        return false;
    }
    match serde_json::from_str::<Value>(&form.cp_preset_config) {
        Ok(preset) => canonical(&preset) == canonical(built),
        Err(_) => false,
    }
}

/// The composite editor, rendered in the bot form's strategy step when
/// `bot_type == "composite"`.
#[component]
pub fn CompositeEditor(form: Signal<BotFormState>, error: Option<String>) -> Element {
    let state = form.read().clone();
    let is_preset = !state.cp_preset_config.trim().is_empty() && {
        let built = build_config(&state).ok();
        built.map(|b| matches_preset(&state, &b)).unwrap_or(false)
    };
    let edited_preset = !state.cp_preset_config.trim().is_empty() && !is_preset;
    let count = state.cp_members.len();
    let can_remove = count > 1;
    let can_add = count < MAX_MEMBERS;
    let warmup = warmup_bars(&state);
    let each_pct = if count > 0 { 100.0 / count as f64 } else { 0.0 };

    rsx! {
        div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
            h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Composite configuration" }
            p { style: "margin: 0 0 0.6rem; font-size: 0.85rem; opacity: 0.75;",
                "Each signal votes long or cash on every closed bar. The bot holds the average of the votes, so with {count} signals each one controls {each_pct:.0}% of the position. The volatility target can then scale the position down, and it moves only when the target changes by at least the rebalance band." }
            if is_preset {
                div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(0,178,252,0.08); border: 1px solid rgba(0,178,252,0.3); border-radius: 6px; font-size: 0.82rem;",
                    "This is the preset exactly as tested. Changing any setting below makes it your own composite." }
            } else if edited_preset {
                div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                    "You changed the preset, so this is now your own composite. The preset's test results do not apply to it. Paper-test it first." }
            } else {
                div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                    "Your own composite: it has not been tested by us. In our research, signals like these mainly reduced drawdowns; none reliably beat buy-and-hold. Paper-test it first." }
            }

            for (i, m) in state.cp_members.iter().cloned().enumerate() {
                div {
                    key: "{i}",
                    style: "margin: 0 0 0.75rem; padding: 0.75rem; border: 1px solid rgba(255,255,255,0.08); border-radius: 6px;",
                    div { style: "display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.5rem; flex-wrap: wrap;",
                        strong { style: "font-size: 0.9rem;", "Signal {i + 1}" }
                        select {
                            class: "bot-form-field",
                            style: "flex: 1; min-width: 10rem;",
                            value: "{m.kind}",
                            onchange: move |evt| form.with_mut(|f| {
                                if let Some(mm) = f.cp_members.get_mut(i) {
                                    mm.kind = evt.value();
                                    mm.fill_blank_defaults();
                                }
                            }),
                            option { value: KIND_TREND_MA, "Trend MA — long above the moving average, cash below" }
                            option { value: KIND_REGIME_BULL, "Bull regime — long only in a confirmed bull trend" }
                            option { value: KIND_DONCHIAN, "Donchian breakout — long after a channel breakout" }
                        }
                        button {
                            r#type: "button",
                            class: "btn btn-secondary",
                            disabled: !can_remove,
                            title: if can_remove { "Remove this signal" } else { "A composite needs at least one signal" },
                            onclick: move |_| form.with_mut(|f| {
                                if f.cp_members.len() > 1 && i < f.cp_members.len() {
                                    f.cp_members.remove(i);
                                }
                            }),
                            "Remove"
                        }
                    }
                    div { class: "form-grid",
                        if m.kind == KIND_TREND_MA {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "MA length (bars) *" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "2",
                                    placeholder: "400 = 400-bar simple moving average",
                                    value: "{m.bars}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.bars = evt.value() }),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Confirmation (days)" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "0", max: "30",
                                    placeholder: "0 = switch on the first crossing",
                                    title: "Only switch after the price stays on the new side of the average this many days. Cuts whipsaw trades on hourly bars; exits come later.",
                                    value: "{m.confirm_days}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.confirm_days = evt.value() }),
                                }
                            }
                        }
                        if m.kind == KIND_REGIME_BULL {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Regime window (bars) *" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "10",
                                    placeholder: "Bars used to classify the regime (min 50 used)",
                                    value: "{m.window_bars}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.window_bars = evt.value() }),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Trending ADX level *" }
                                input { class: "bot-form-field", r#type: "number", step: "any", min: "0",
                                    placeholder: "ADX at or above this counts as a trend",
                                    value: "{m.adx_trending}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.adx_trending = evt.value() }),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "High-volatility cutoff (% a year) *" }
                                input { class: "bot-form-field", r#type: "number", step: "any", min: "0",
                                    placeholder: "Separates calm from volatile chop",
                                    value: "{m.vol_high_pct}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.vol_high_pct = evt.value() }),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Confirmation (days) *" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "0",
                                    placeholder: "Days a new regime must hold before it counts",
                                    value: "{m.hysteresis_days}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.hysteresis_days = evt.value() }),
                                }
                            }
                        }
                        if m.kind == KIND_DONCHIAN {
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Breakout channel (bars) *" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "2",
                                    placeholder: "Go long above the highest high of this many bars",
                                    value: "{m.entry_period}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.entry_period = evt.value() }),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Exit channel (bars) *" }
                                input { class: "bot-form-field", r#type: "number", step: "1", min: "2",
                                    placeholder: "Exit below the lowest low of this many bars",
                                    value: "{m.exit_period}",
                                    oninput: move |evt| form.with_mut(|f| if let Some(mm) = f.cp_members.get_mut(i) { mm.exit_period = evt.value() }),
                                }
                            }
                        }
                    }
                    small { style: "display: block; opacity: 0.6; font-size: 0.78rem;", "{m.kind_label()}" }
                }
            }

            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 1rem;",
                button { r#type: "button", class: "btn btn-secondary", disabled: !can_add,
                    onclick: move |_| form.with_mut(|f| if f.cp_members.len() < MAX_MEMBERS { f.cp_members.push(CompositeMemberForm::new(KIND_TREND_MA)) }),
                    "+ Trend MA" }
                button { r#type: "button", class: "btn btn-secondary", disabled: !can_add,
                    onclick: move |_| form.with_mut(|f| if f.cp_members.len() < MAX_MEMBERS { f.cp_members.push(CompositeMemberForm::new(KIND_REGIME_BULL)) }),
                    "+ Bull regime" }
                button { r#type: "button", class: "btn btn-secondary", disabled: !can_add,
                    onclick: move |_| form.with_mut(|f| if f.cp_members.len() < MAX_MEMBERS { f.cp_members.push(CompositeMemberForm::new(KIND_DONCHIAN)) }),
                    "+ Donchian" }
                button { r#type: "button", class: "btn btn-secondary",
                    onclick: move |_| form.with_mut(|f| {
                        f.cp_members = starting_members();
                        f.cp_vol_target_enabled = true;
                        f.cp_target_vol_pct = "70".to_string();
                        f.cp_vol_lookback_bars = "168".to_string();
                        f.cp_rebalance_band_pct = "10".to_string();
                        f.cp_max_weight_pct = "100".to_string();
                    }),
                    "Reset to starting setup" }
            }

            h4 { style: "margin: 0 0 0.4rem; font-size: 0.95rem;", "Position settings" }
            label { class: "form-group", style: "display: flex; align-items: flex-start; gap: 0.5rem; cursor: pointer;",
                input { r#type: "checkbox", style: "margin-top: 0.2rem;",
                    checked: state.cp_vol_target_enabled,
                    onchange: move |evt| form.with_mut(|f| f.cp_vol_target_enabled = evt.value() == "true"),
                }
                span { "Scale the position down when the market is more volatile than the target" }
            }
            div { class: "form-grid",
                if state.cp_vol_target_enabled {
                    div { class: "form-group",
                        label { class: "bot-form-field-label", "Volatility target (% a year) *" }
                        input { class: "bot-form-field", r#type: "number", step: "any", min: "0",
                            placeholder: "70 = aim for 70% annualized volatility",
                            value: "{state.cp_target_vol_pct}",
                            oninput: move |evt| form.with_mut(|f| f.cp_target_vol_pct = evt.value()),
                        }
                    }
                }
                div { class: "form-group",
                    label { class: "bot-form-field-label", "Volatility lookback (bars) *" }
                    input { class: "bot-form-field", r#type: "number", step: "1", min: "3",
                        placeholder: "Bars used to measure volatility",
                        value: "{state.cp_vol_lookback_bars}",
                        oninput: move |evt| form.with_mut(|f| f.cp_vol_lookback_bars = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { class: "bot-form-field-label", "Rebalance band (%) *" }
                    input { class: "bot-form-field", r#type: "number", step: "any", min: "0", max: "100",
                        placeholder: "Trade only when the target moves this much",
                        value: "{state.cp_rebalance_band_pct}",
                        oninput: move |evt| form.with_mut(|f| f.cp_rebalance_band_pct = evt.value()),
                    }
                }
                div { class: "form-group",
                    label { class: "bot-form-field-label", "Maximum exposure (%) *" }
                    input { class: "bot-form-field", r#type: "number", step: "any", min: "0", max: "100",
                        placeholder: "Cap on the share of capital in the asset",
                        value: "{state.cp_max_weight_pct}",
                        oninput: move |evt| form.with_mut(|f| f.cp_max_weight_pct = evt.value()),
                    }
                }
            }
            if let Some(n) = warmup {
                small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                    "Needs {n} bars of history before it trades (fetched automatically). Bar counts assume the 1h timeframe the signals were designed for. A narrow rebalance band trades more often, and fees add up." }
            }
            if let Some(err) = error {
                div { class: "field-error", style: "color: #ff6b6b; margin-top: 0.5rem; font-size: 0.85rem;", "{err}" }
            }
            small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                "Spot markets only. Indicator weights below are ignored for composite bots." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_with(cfg: &Value) -> BotFormState {
        let mut f = BotFormState::default();
        fill_from_config(&mut f, cfg);
        f.cp_preset_config = cfg.to_string();
        f
    }

    /// The backend's `CompositeConfig::default()` as it serializes; the
    /// `trend_composite` preset is built from it.
    fn backend_default() -> Value {
        json!({
            "members": [
                {"kind": "trend_ma", "bars": 400},
                {"kind": "trend_ma", "bars": 200},
                {"kind": "regime_bull", "window_bars": 84, "adx_trending": 24.0, "vol_high": 0.85, "hysteresis_days": 2},
                {"kind": "donchian", "entry_period": 480, "exit_period": 240}
            ],
            "target_annualized_vol": 0.7,
            "vol_lookback_bars": 168,
            "rebalance_band": 0.1,
            "max_weight": 1.0
        })
    }

    #[test]
    fn preset_round_trips_exactly() {
        let cfg = backend_default();
        let f = form_with(&cfg);
        let built = build_config(&f).unwrap();
        assert!(matches_preset(&f, &built), "built {built} != preset {cfg}");
    }

    #[test]
    fn single_member_preset_round_trips() {
        let mut cfg = backend_default();
        cfg["members"] = json!([{"kind": "donchian", "entry_period": 480, "exit_period": 240}]);
        let f = form_with(&cfg);
        assert!(matches_preset(&f, &build_config(&f).unwrap()));
    }

    #[test]
    fn editing_a_preset_breaks_the_match() {
        let mut f = form_with(&backend_default());
        f.cp_members[0].bars = "300".to_string();
        assert!(!matches_preset(&f, &build_config(&f).unwrap()));
    }

    #[test]
    fn starting_setup_is_valid_and_vol_target_can_be_off() {
        let mut f = BotFormState::default();
        ensure_started(&mut f);
        let cfg = build_config(&f).unwrap();
        assert_eq!(cfg["members"].as_array().unwrap().len(), 4);
        assert_eq!(warmup_bars(&f), Some(481));
        f.cp_vol_target_enabled = false;
        assert!(build_config(&f).unwrap()["target_annualized_vol"].is_null());
    }

    #[test]
    fn trend_confirmation_round_trips_and_is_bounded() {
        let mut f = form_with(&backend_default());
        assert!(build_config(&f).unwrap().to_string().find("confirm_days").is_none());
        f.cp_members[0].confirm_days = "2".to_string();
        let built = build_config(&f).unwrap();
        assert_eq!(built["members"][0]["confirm_days"], 2);
        assert!(!matches_preset(&f, &built), "adding a wait is an edit, not the preset");
        let back = form_with(&built);
        assert_eq!(back.cp_members[0].confirm_days, "2");
        f.cp_members[0].confirm_days = "31".to_string();
        assert!(build_config(&f).is_err());
    }

    #[test]
    fn rejects_bad_input() {
        let mut f = BotFormState::default();
        ensure_started(&mut f);
        f.cp_members.clear();
        assert!(build_config(&f).is_err());
        ensure_started(&mut f);
        f.cp_members[0].bars = "1".to_string();
        assert!(build_config(&f).is_err());
        f.cp_members[0].bars = "1600".to_string();
        assert!(build_config(&f).is_err());
        f.cp_members[0].bars = "400".to_string();
        f.cp_max_weight_pct = "0".to_string();
        assert!(build_config(&f).is_err());
        f.cp_max_weight_pct = "100".to_string();
        f.cp_rebalance_band_pct = "101".to_string();
        assert!(build_config(&f).is_err());
    }
}
