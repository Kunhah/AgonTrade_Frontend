//! Bot terminal panels.
//!
//! [`BotTerminal`] fetches `/api/account/bot-terminal` once per period and
//! renders linked panels over it: fleet summary, the fleet table, the strategy
//! × pair matrix, pairs, correlation, monthly returns and the selected bot's
//! deep dive. Pair, strategy and bot selections are shared, so a click in any
//! panel filters the rest. [`StrategyPairMatrix`] also stands alone (the bot
//! wizard uses it as a picker).

use std::collections::BTreeSet;

use dioxus::prelude::*;
use serde::Deserialize;

use super::*;
use crate::i18n::{t, Language};
use crate::utils::grpc_proxy::grpc_json;

// ───────────────────────────── data ─────────────────────────────

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct TerminalData {
    pub period_days: i64,
    pub as_of_ms: i64,
    pub start_day_ms: i64,
    pub bots: Vec<BotRow>,
    pub pairs: Vec<PairRow>,
    pub correlation: Correlation,
    pub methodology: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BotRow {
    pub bot_id: String,
    pub name: String,
    pub symbol: String,
    pub broker: String,
    pub price_venue: String,
    pub price_venue_native: bool,
    pub timeframe: String,
    pub leverage: i64,
    pub strategy_template_id: Option<String>,
    pub strategy_name: String,
    pub mode: String,
    pub is_active: bool,
    pub created_at_ms: i64,
    pub capital_base: Option<f64>,
    pub capital_base_source: String,
    pub realized_pnl: f64,
    pub return_pct: Option<f64>,
    pub total_return_pct: Option<f64>,
    pub hold_return_pct: Option<f64>,
    pub vs_hold_pts: Option<f64>,
    pub sharpe: Option<f64>,
    pub sortino: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub current_drawdown_pct: Option<f64>,
    pub trade_stats_days: i64,
    pub trades: Option<f64>,
    pub fills: Option<f64>,
    pub win_rate: Option<f64>,
    pub profit_factor: Option<f64>,
    pub expectancy: Option<f64>,
    pub fees: Option<f64>,
    pub avg_hold_days: Option<f64>,
    pub time_in_market_pct: Option<f64>,
    pub position: Position,
    pub equity: Vec<f64>,
    pub hold_equity: Vec<f64>,
    pub drawdown: Vec<f64>,
    pub monthly: Vec<MonthCell>,
    pub validation: Validation,
    pub risk: Option<RiskUsage>,
    pub last_decision: Option<Decision>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Position {
    pub open: bool,
    pub quantity: f64,
    pub avg_entry: f64,
    pub mark: Option<f64>,
    pub notional: Option<f64>,
    pub unrealized_pnl: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct MonthCell {
    pub period: String,
    pub bot_pct: Option<f64>,
    pub hold_pct: Option<f64>,
    pub partial: bool,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Validation {
    pub status: String,
    pub verdict: Option<String>,
    pub kind: Option<String>,
    pub run_at: Option<String>,
    pub segments: Vec<bool>,
    pub positive_pct: Option<f64>,
    pub mean_alpha_pct: Option<f64>,
    pub robustness_score: Option<f64>,
    pub worst_drawdown_pct: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RiskUsage {
    pub max_daily_loss: Option<f64>,
    pub realized_today: Option<f64>,
    pub used_pct: Option<f64>,
    pub kill_switch: bool,
    pub paused: bool,
    pub hard_halted: bool,
    pub breaker_halted: bool,
    pub breaker_reason: Option<String>,
}

impl RiskUsage {
    fn blocked(&self) -> bool {
        self.kill_switch || self.paused || self.hard_halted || self.breaker_halted
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Decision {
    pub at_ms: i64,
    pub action: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PairRow {
    pub symbol: String,
    pub venue: String,
    pub last: Option<f64>,
    pub change_pct: Option<f64>,
    pub vol_pct: Option<f64>,
    pub closes: Option<Vec<f64>>,
    pub bots_live: i64,
    pub bots_paper: i64,
    pub exposure: f64,
    pub realized_pnl: f64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Correlation {
    pub days: i64,
    pub symbols: Vec<String>,
    pub matrix: Vec<Vec<Option<f64>>>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatrixData {
    pub status: String,
    pub computed_at_ms: i64,
    pub window_days: i64,
    pub timeframe: String,
    pub fee_bps: f64,
    pub slippage_bps: f64,
    pub strategies: Vec<StrategyMeta>,
    pub pairs: Vec<MatrixPair>,
    pub cells: Vec<MatrixCell>,
    pub methodology: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct StrategyMeta {
    pub id: String,
    pub name: String,
    pub family: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatrixPair {
    pub symbol: String,
    pub status: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatrixCell {
    pub strategy_id: String,
    pub symbol: String,
    pub status: String,
    pub error: Option<String>,
    pub return_pct: Option<f64>,
    pub hold_pct: Option<f64>,
    pub vs_hold_pts: Option<f64>,
    pub sharpe: Option<f64>,
    pub max_drawdown_pct: Option<f64>,
    pub trades: Option<f64>,
    pub win_rate: Option<f64>,
    pub profit_factor: Option<f64>,
}

pub async fn fetch_terminal(period: i64) -> Result<TerminalData, String> {
    grpc_json("GET", &format!("/api/account/bot-terminal?period={period}"), None).await
}

pub async fn fetch_matrix() -> Result<MatrixData, String> {
    grpc_json("GET", "/api/strategy-matrix", None).await
}

// ───────────────────────────── state ─────────────────────────────

/// Which panels a placement shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Everything: the analytics page.
    Full,
    /// Summary, the fleet table and monthly returns: the dashboard.
    Compact,
}

#[derive(Clone, Copy, PartialEq)]
struct Sel {
    period: Signal<i64>,
    mode: Signal<&'static str>,
    group_by: Signal<&'static str>,
    pair: Signal<Option<String>>,
    strat: Signal<Option<String>>,
    bot: Signal<Option<String>>,
    sort: Signal<(&'static str, i8)>,
    groups: Signal<BTreeSet<&'static str>>,
}

const GROUPS: [(&str, &str); 6] = [
    ("ret", "term.grp.return"),
    ("risk", "term.grp.risk_adj"),
    ("dd", "term.grp.drawdown"),
    ("act", "term.grp.activity"),
    ("pos", "term.grp.position"),
    ("safe", "term.grp.safety"),
];

const GROUPS_KEY: &str = "tm.bot.groups";
/// The bot the dashboard asked the analytics page to open.
pub const SELECTED_BOT_KEY: &str = "tm.bot.selected";

fn load_groups(variant: Variant) -> BTreeSet<&'static str> {
    if variant == Variant::Compact {
        return ["ret", "safe"].into_iter().collect();
    }
    let all: BTreeSet<&'static str> = GROUPS.iter().map(|g| g.0).collect();
    match store_get(GROUPS_KEY) {
        Some(raw) => {
            let picked: BTreeSet<&'static str> = GROUPS
                .iter()
                .map(|g| g.0)
                .filter(|id| raw.split(',').any(|x| x == *id))
                .collect();
            if picked.is_empty() { all } else { picked }
        }
        None => all,
    }
}

fn matches(sel: &Sel, b: &BotRow) -> bool {
    let mode = *sel.mode.read();
    (mode == "all" || b.mode == mode)
        && sel.pair.read().as_ref().is_none_or(|p| &b.symbol == p)
        && sel
            .strat
            .read()
            .as_ref()
            .is_none_or(|s| b.strategy_template_id.as_ref() == Some(s))
}

fn validation_rank(v: &Validation) -> f64 {
    match v.status.as_str() {
        "pass" => 4.0,
        "partial" => 3.0,
        "none" => 1.0,
        _ => 0.0,
    }
}

enum SortVal {
    N(Option<f64>),
    S(String),
}

fn sort_val(b: &BotRow, key: &str) -> SortVal {
    use SortVal::*;
    match key {
        "name" => S(b.name.to_lowercase()),
        "pair" => S(b.symbol.clone()),
        "venue" => S(b.broker.clone()),
        "mode" => S(b.mode.clone()),
        "pnl" => N(Some(b.realized_pnl + b.position.unrealized_pnl.unwrap_or(0.0))),
        "ret" => N(b.total_return_pct),
        "hold" => N(b.hold_return_pct),
        "excess" => N(b.vs_hold_pts),
        "sharpe" => N(b.sharpe),
        "sortino" => N(b.sortino),
        "pf" => N(b.profit_factor),
        "exp" => N(b.expectancy),
        "mdd" => N(b.max_drawdown_pct),
        "cdd" => N(b.current_drawdown_pct),
        "trades" => N(b.trades),
        "win" => N(b.win_rate),
        "holdd" => N(b.avg_hold_days),
        "tim" => N(b.time_in_market_pct),
        "fees" => N(b.fees),
        "posn" => S(if b.position.open { "a".into() } else { "z".into() }),
        "size" => N(b.position.notional.filter(|_| b.position.open)),
        "upnl" => N(b.position.unrealized_pnl),
        "val" => N(Some(validation_rank(&b.validation))),
        "risk" => N(b.risk.as_ref().and_then(|r| r.used_pct)),
        "last" => N(b.last_decision.as_ref().map(|d| d.at_ms as f64)),
        _ => N(None),
    }
}

fn sorted_rows<'a>(rows: Vec<&'a BotRow>, key: &str, dir: i8) -> Vec<&'a BotRow> {
    let mut rows = rows;
    rows.sort_by(|a, b| {
        use std::cmp::Ordering::*;
        match (sort_val(a, key), sort_val(b, key)) {
            (SortVal::S(x), SortVal::S(y)) => if dir < 0 { y.cmp(&x) } else { x.cmp(&y) },
            (SortVal::N(x), SortVal::N(y)) => match (x, y) {
                (None, None) => Equal,
                (None, _) => Greater,
                (_, None) => Less,
                (Some(x), Some(y)) => {
                    let o = x.partial_cmp(&y).unwrap_or(Equal);
                    if dir < 0 { o.reverse() } else { o }
                }
            },
            _ => Equal,
        }
    });
    rows
}

fn mode_color(mode: &str) -> &'static str {
    if mode == "live" { "var(--tm-accent)" } else { "var(--tm-info)" }
}

fn status_of(lang: Language, b: &BotRow) -> (&'static str, &'static str) {
    if let Some(r) = b.risk.as_ref().filter(|r| r.blocked()) {
        let _ = r;
        return (t(lang, "term.status.risk_blocked"), "var(--tm-warn)");
    }
    if b.is_active {
        (t(lang, "term.status.running"), "var(--tm-pos)")
    } else {
        (t(lang, "term.status.stopped"), "var(--tm-fg-4)")
    }
}

fn validation_label(lang: Language, v: &Validation) -> (&'static str, &'static str) {
    match v.status.as_str() {
        "pass" => (t(lang, "term.val.passed"), "var(--tm-pos)"),
        "partial" => (t(lang, "term.val.partial"), "var(--tm-warn)"),
        "fail" => (t(lang, "term.val.failed"), "var(--tm-neg)"),
        _ => (t(lang, "term.val.not_run"), "var(--tm-fg-3)"),
    }
}

// ───────────────────────────── container ─────────────────────────────

#[component]
pub fn BotTerminal(
    lang: Language,
    variant: Variant,
    /// Told whenever the selected bot changes (the analytics page keeps its
    /// own per-bot sections in step).
    on_select: Option<EventHandler<String>>,
) -> Element {
    let sel = Sel {
        period: use_signal(|| 90),
        mode: use_signal(|| "all"),
        group_by: use_signal(|| "none"),
        pair: use_signal(|| None),
        strat: use_signal(|| None),
        bot: use_signal(|| store_get(SELECTED_BOT_KEY)),
        sort: use_signal(|| ("pnl", -1)),
        groups: use_signal(|| load_groups(variant)),
    };
    let data = use_resource(move || {
        let period = (sel.period)();
        async move { fetch_terminal(period).await }
    });
    let matrix = use_resource(move || async move {
        if variant == Variant::Full { fetch_matrix().await.ok() } else { None }
    });

    // Default the selection to the first bot once data arrives, and keep the
    // page informed of the choice.
    use_effect(move || {
        let d = data.read();
        let Some(Ok(d)) = d.as_ref() else { return };
        let current = sel.bot.peek().clone();
        let valid = current.as_ref().is_some_and(|id| d.bots.iter().any(|b| &b.bot_id == id));
        let mut bot = sel.bot;
        if !valid {
            bot.set(d.bots.first().map(|b| b.bot_id.clone()));
        }
    });
    use_effect(move || {
        if let Some(id) = (sel.bot)() {
            if let Some(h) = on_select.as_ref() {
                h.call(id);
            }
        }
    });

    let body = match &*data.read() {
        None => rsx! { div { class: "panel", div { class: "empty", { t(lang, "term.loading") } } } },
        Some(Err(e)) => {
            let msg = e.clone();
            rsx! { div { class: "panel", div { class: "empty", { t(lang, "term.unavailable") } br {} small { class: "dimv", "{msg}" } } } }
        }
        Some(Ok(d)) if d.bots.is_empty() => rsx! {
            div { class: "panel", div { class: "empty", { t(lang, "term.no_bots") } } }
        },
        Some(Ok(d)) => {
            let d = d.clone();
            let m = matrix.read().clone().flatten();
            rsx! {
                Controls { lang, sel, variant }
                SelBar { lang, sel, data: d.clone(), matrix: m.clone() }
                FleetStats { lang, sel, data: d.clone() }
                FleetTable { lang, sel, data: d.clone(), variant }
                if variant == Variant::Full {
                    div { class: "grid2",
                        MatrixPanel { lang, pair: sel.pair, strat: sel.strat, matrix: m.clone(), loading: matrix.read().is_none(), live: live_cells(&d), on_pick: None }
                        div { class: "stack",
                            PairTable { lang, sel, data: d.clone() }
                            CorrelationPanel { lang, sel, data: d.clone() }
                        }
                    }
                }
                MonthlyPanel { lang, sel, data: d.clone() }
                if variant == Variant::Full {
                    DeepDive { lang, sel, data: d.clone() }
                }
                details { class: "note",
                    summary { { t(lang, "term.how_measured") } }
                    p { class: "note", "{d.methodology}" }
                }
            }
        }
    };

    rsx! {
        style { {TERMINAL_CSS} }
        div { class: "tm", {body} }
    }
}

fn live_cells(d: &TerminalData) -> Vec<(String, String)> {
    d.bots
        .iter()
        .filter_map(|b| b.strategy_template_id.clone().map(|s| (s, b.symbol.clone())))
        .collect()
}

#[component]
fn Controls(lang: Language, sel: Sel, variant: Variant) -> Element {
    let Sel { mut period, mut mode, mut group_by, .. } = sel;
    rsx! {
        section { class: "controls", "aria-label": t(lang, "term.settings"),
            div { class: "ctl", { t(lang, "term.period") }
                div { class: "seg", role: "group",
                    for p in [30i64, 90, 180] {
                        button { r#type: "button", class: if period() == p { "on" } else { "" }, "aria-pressed": "{period() == p}",
                            onclick: move |_| period.set(p), "{p}d" }
                    }
                }
            }
            div { class: "ctl", { t(lang, "term.mode") }
                div { class: "seg", role: "group",
                    for (k, label) in [("all", "term.mode.all"), ("live", "term.mode.live"), ("paper", "term.mode.paper")] {
                        button { r#type: "button", class: if mode() == k { "on" } else { "" }, "aria-pressed": "{mode() == k}",
                            onclick: move |_| mode.set(k), { t(lang, label) } }
                    }
                }
            }
            if variant == Variant::Full {
                div { class: "ctl", { t(lang, "term.group_by") }
                    div { class: "seg", role: "group",
                        for (k, label) in [("none", "term.group.none"), ("pair", "term.group.pair"), ("strategy", "term.group.strategy")] {
                            button { r#type: "button", class: if group_by() == k { "on" } else { "" }, "aria-pressed": "{group_by() == k}",
                                onclick: move |_| group_by.set(k), { t(lang, label) } }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SelBar(lang: Language, sel: Sel, data: TerminalData, matrix: Option<MatrixData>) -> Element {
    let Sel { mut pair, mut strat, .. } = sel;
    let strat_name = strat().map(|id| {
        matrix
            .as_ref()
            .and_then(|m| m.strategies.iter().find(|s| s.id == id).map(|s| s.name.clone()))
            .or_else(|| data.bots.iter().find(|b| b.strategy_template_id.as_deref() == Some(&id)).map(|b| b.strategy_name.clone()))
            .unwrap_or(id)
    });
    let any = pair().is_some() || strat().is_some();
    rsx! {
        section { class: "selbar", "aria-live": "polite",
            span { class: "lab", { t(lang, "term.filter") } }
            if let Some(p) = pair() {
                span { class: "fchip", "{p}"
                    button { r#type: "button", "aria-label": t(lang, "term.remove_filter"), onclick: move |_| pair.set(None), "×" }
                }
            }
            if let Some(s) = strat_name {
                span { class: "fchip", "{s}"
                    button { r#type: "button", "aria-label": t(lang, "term.remove_filter"), onclick: move |_| strat.set(None), "×" }
                }
            }
            if any {
                button { r#type: "button", class: "clear", onclick: move |_| { pair.set(None); strat.set(None); }, { t(lang, "term.clear_all") } }
            } else {
                span { class: "hint", { t(lang, "term.filter_hint") } }
            }
        }
    }
}

#[component]
fn FleetStats(lang: Language, sel: Sel, data: TerminalData) -> Element {
    let rows: Vec<&BotRow> = data.bots.iter().filter(|b| matches(&sel, b)).collect();
    let live = rows.iter().filter(|b| b.mode == "live").count();
    let cap: f64 = rows.iter().filter_map(|b| b.capital_base).sum();
    let pnl: f64 = rows.iter().map(|b| b.realized_pnl + b.position.unrealized_pnl.unwrap_or(0.0)).sum();
    let held: f64 = rows
        .iter()
        .filter_map(|b| b.capital_base.zip(b.hold_return_pct).map(|(c, h)| c * h / 100.0))
        .sum();
    let expo: f64 = rows.iter().filter(|b| b.position.open).filter_map(|b| b.position.notional).sum();
    let beat = rows.iter().filter(|b| b.vs_hold_pts.is_some_and(|v| v > 0.0)).count();
    let unval = rows
        .iter()
        .filter(|b| b.mode == "live" && matches!(b.validation.status.as_str(), "fail" | "none"))
        .count();
    let attention = rows
        .iter()
        .filter(|b| !b.is_active || b.risk.as_ref().is_some_and(|r| r.blocked()))
        .count();
    let period = (sel.period)();
    let n = rows.len();
    let pnl_pct = (cap > 0.0).then(|| pnl / cap * 100.0);
    let expo_pct = (cap > 0.0).then(|| expo / cap * 100.0);
    rsx! {
        section { class: "stats", "aria-label": t(lang, "term.fleet_summary"),
            div { class: "stat", span { class: "k", { t(lang, "term.stat.bots") } }
                span { class: "v", "{n}" }
                span { class: "s", "{live} " { t(lang, "term.mode.live") } " · {n - live} " { t(lang, "term.mode.paper") } } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.net_pnl") } }
                span { class: "v {cls(Some(pnl))}", { susd(Some(pnl)) } }
                span { class: "s", { sgn(pnl_pct, 1) } "% " { t(lang, "term.stat.on") } " " { usd(Some(cap)) } } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.held") } }
                span { class: "v {cls(Some(held))}", { susd(Some(held)) } }
                span { class: "s", { t(lang, "term.stat.held_sub") } } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.beat_hold") } }
                span { class: "v", "{beat} " small { { t(lang, "term.stat.of") } " {n}" } }
                span { class: "s", { t(lang, "term.stat.last") } " {period}d" } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.exposure") } }
                span { class: "v", { usd(Some(expo)) } }
                span { class: "s", { num(expo_pct, 0) } "% " { t(lang, "term.stat.of_capital") } } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.unvalidated") } }
                span { class: if unval > 0 { "v warnv" } else { "v" }, "{unval}" }
                span { class: "s", { t(lang, "term.stat.unvalidated_sub") } } }
            div { class: "stat", span { class: "k", { t(lang, "term.stat.attention") } }
                span { class: if attention > 0 { "v warnv" } else { "v" }, "{attention}" }
                span { class: "s", { t(lang, "term.stat.attention_sub") } } }
        }
    }
}

// ───────────────────────────── fleet table ─────────────────────────────

struct Col {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    unit: &'static str,
    left: bool,
    sortable: bool,
}

const fn col(key: &'static str, group: &'static str, label: &'static str, unit: &'static str, left: bool) -> Col {
    Col { key, group, label, unit, left, sortable: true }
}

const COLS: &[Col] = &[
    col("name", "bot", "term.col.bot", "", true),
    col("pair", "bot", "term.col.pair", "", true),
    col("venue", "bot", "term.col.venue", "", true),
    col("mode", "bot", "term.col.mode_status", "", true),
    col("pnl", "ret", "term.col.net_pnl", "$", false),
    col("ret", "ret", "term.col.return", "%", false),
    col("hold", "ret", "term.col.hold", "term.unit.same_days", false),
    col("excess", "ret", "term.col.vs_hold", "pts", false),
    Col { key: "curve", group: "ret", label: "term.col.equity", unit: "term.unit.vs_hold", left: false, sortable: false },
    col("sharpe", "risk", "term.col.sharpe", "term.unit.ann", false),
    col("sortino", "risk", "term.col.sortino", "term.unit.ann", false),
    col("pf", "risk", "term.col.pf", "", false),
    col("exp", "risk", "term.col.expectancy", "term.unit.per_trade", false),
    col("mdd", "dd", "term.col.max_dd", "%", false),
    col("cdd", "dd", "term.col.cur_dd", "%", false),
    col("trades", "act", "term.col.trades", "", false),
    col("win", "act", "term.col.win_rate", "%", false),
    col("holdd", "act", "term.col.avg_hold", "term.unit.days", false),
    col("tim", "act", "term.col.time_in_market", "%", false),
    col("fees", "act", "term.col.fees", "$", false),
    col("posn", "pos", "term.col.position", "", true),
    col("size", "pos", "term.col.size", "$", false),
    col("upnl", "pos", "term.col.unrealized", "$", false),
    col("val", "safe", "term.col.validation", "", true),
    col("risk", "safe", "term.col.daily_loss", "term.unit.used", true),
    col("last", "safe", "term.col.last_decision", "", true),
];

fn unit_text(lang: Language, u: &'static str) -> &'static str {
    if u.starts_with("term.") { t(lang, u) } else { u }
}

fn cell(lang: Language, c: &Col, b: &BotRow) -> Element {
    match c.key {
        "name" => rsx! { div { class: "nm", b { "{b.name}" } small { "{b.strategy_name} · {b.timeframe}" if b.leverage > 1 { " · {b.leverage}×" } } } },
        "pair" => rsx! { "{b.symbol}" },
        "venue" => rsx! { div { class: "nm", span { "{b.broker}" } if !b.price_venue_native { small { { t(lang, "term.priced_on") } " {b.price_venue}" } } } },
        "mode" => {
            let (st, sc) = status_of(lang, b);
            let mode_label = t(lang, if b.mode == "live" { "term.mode.live" } else { "term.mode.paper" });
            let mc = mode_color(&b.mode);
            rsx! { div { class: "nm",
                span { span { class: "pill", style: "--c:{mc}", "{mode_label}" } }
                small { span { class: "st", style: "--c:{sc}", "{st}" } }
            } }
        }
        "pnl" => {
            let v = Some(b.realized_pnl + b.position.unrealized_pnl.unwrap_or(0.0));
            rsx! { span { class: cls(v), { susd(v) } } }
        }
        "ret" => rsx! { span { class: cls(b.total_return_pct), { sgn(b.total_return_pct, 1) } } },
        "hold" => rsx! { span { class: cls(b.hold_return_pct), { sgn(b.hold_return_pct, 1) } } },
        "excess" => rsx! { b { class: cls(b.vs_hold_pts), { sgn(b.vs_hold_pts, 1) } } },
        "curve" => sparkline(&b.equity, Some(&b.hold_equity), 72.0, 20.0, false),
        "sharpe" => rsx! { span { class: cls(b.sharpe), { num(b.sharpe, 2) } } },
        "sortino" => rsx! { { num(b.sortino, 2) } },
        "pf" => rsx! { span { class: match b.profit_factor { Some(p) if p >= 1.0 => "pos", Some(_) => "neg", None => "dimv" }, { num(b.profit_factor, 2) } } },
        "exp" => rsx! { span { class: cls(b.expectancy), { susd(b.expectancy) } } },
        "mdd" => rsx! { span { class: if b.max_drawdown_pct.is_some_and(|d| d < -20.0) { "neg" } else { "" }, { sgn(b.max_drawdown_pct, 1) } } },
        "cdd" => rsx! { span { class: if b.current_drawdown_pct.is_some_and(|d| d < -10.0) { "warnv" } else { "" }, { sgn(b.current_drawdown_pct, 1) } } },
        "trades" => rsx! { { num(b.trades, 0) } },
        "win" => rsx! { { num(b.win_rate, 0) } },
        "holdd" => rsx! { span { class: if b.avg_hold_days.is_none() { "dimv" } else { "" }, { num(b.avg_hold_days, 1) } } },
        "tim" => rsx! { { num(b.time_in_market_pct, 0) } },
        "fees" => rsx! { { usd(b.fees) } },
        "posn" => {
            if b.position.open {
                let q = num(Some(b.position.quantity), 4);
                rsx! { span { { t(lang, "term.pos.long") } " {q}" } }
            } else {
                rsx! { span { class: "dimv", { t(lang, "term.pos.flat") } } }
            }
        }
        "size" => rsx! { span { class: if b.position.open { "" } else { "dimv" }, { if b.position.open { usd(b.position.notional) } else { "—".into() } } } },
        "upnl" => rsx! { span { class: cls(b.position.unrealized_pnl), { susd(b.position.unrealized_pnl) } } },
        "val" => {
            let (label, color) = validation_label(lang, &b.validation);
            let segs = b.validation.segments.clone();
            let title = b.validation.verdict.clone().unwrap_or_default();
            rsx! { span { title: "{title}",
                if !segs.is_empty() {
                    span { class: "segs",
                        for ok in segs { i { style: if ok { "--c:var(--tm-pos)" } else { "--c:var(--tm-neg)" } } }
                    }
                }
                span { style: "color:{color}", "{label}" }
            } }
        }
        "risk" => match b.risk.as_ref().and_then(|r| r.used_pct) {
            Some(u) => {
                let c = if u > 75.0 { "var(--tm-neg)" } else if u > 50.0 { "var(--tm-warn)" } else { "var(--tm-pos)" };
                rsx! { span { class: "meter", i { style: "width:{u:.0}%;--c:{c}" } } "{u:.0}%" }
            }
            None => rsx! { span { class: "dimv", { t(lang, "term.no_limit") } } },
        },
        "last" => match b.last_decision.as_ref() {
            Some(d) => {
                let text = format!("{} · {}", d.action, d.reason);
                rsx! { span { class: "why", title: "{text}", "{text}" } }
            }
            None => rsx! { span { class: "dimv", "—" } },
        },
        _ => rsx! {},
    }
}

#[component]
fn FleetTable(lang: Language, sel: Sel, data: TerminalData, variant: Variant) -> Element {
    let Sel { mut bot, mut sort, mut groups, group_by, .. } = sel;
    let nav = dioxus_router::use_navigator();
    let (sort_key, dir) = sort();
    let gs = groups();
    let cols: Vec<&Col> = COLS.iter().filter(|c| c.group == "bot" || gs.contains(c.group)).collect();
    let rows = sorted_rows(data.bots.iter().filter(|b| matches(&sel, b)).collect(), sort_key, dir);
    let count = rows.len();

    // Header group spans.
    let mut spans: Vec<(&'static str, usize)> = Vec::new();
    for c in &cols {
        match spans.last_mut() {
            Some(s) if s.0 == c.group => s.1 += 1,
            _ => spans.push((c.group, 1)),
        }
    }
    let group_label = |g: &str| -> &'static str {
        if g == "bot" { t(lang, "term.grp.bot") } else { GROUPS.iter().find(|x| x.0 == g).map(|x| t(lang, x.1)).unwrap_or("") }
    };
    let ncols = cols.len();

    // Optional grouping rows.
    let gb = group_by();
    let mut sections: Vec<(Option<String>, Vec<&BotRow>)> = Vec::new();
    if gb == "none" || variant == Variant::Compact {
        sections.push((None, rows));
    } else {
        for b in rows {
            let key = if gb == "pair" { b.symbol.clone() } else { b.strategy_name.clone() };
            match sections.iter_mut().find(|s| s.0.as_deref() == Some(key.as_str())) {
                Some(s) => s.1.push(b),
                None => sections.push((Some(key), vec![b])),
            }
        }
    }

    rsx! {
        section { class: "panel",
            div { class: "ph",
                div {
                    h2 { { t(lang, "term.fleet") } " " span { "· {count}" } }
                    p { { t(lang, "term.fleet_sub") } }
                }
                if variant == Variant::Compact {
                    dioxus_router::Link { class: "btn ghost", to: crate::app::Route::AnalyticsRoute { lang }, { t(lang, "term.open_analytics") } }
                }
                if variant == Variant::Full {
                    div { class: "tools",
                        span { class: "lab", { t(lang, "term.columns") } }
                        div { class: "chips",
                            for (id, label) in GROUPS {
                                button { r#type: "button", class: if gs.contains(id) { "gchip on" } else { "gchip" }, "aria-pressed": "{gs.contains(id)}",
                                    onclick: move |_| {
                                        let mut g = groups();
                                        if !g.remove(id) { g.insert(id); }
                                        store_set(GROUPS_KEY, &g.iter().copied().collect::<Vec<_>>().join(","));
                                        groups.set(g);
                                    },
                                    { t(lang, label) }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "scroll", style: "max-height:520px",
                table { class: "wt",
                    thead {
                        tr { class: "g",
                            for (g, n) in spans.iter() { th { colspan: "{n}", { group_label(g) } } }
                        }
                        tr { class: "c",
                            for (i, c) in cols.iter().enumerate() {
                                {
                                    let gs_cls = if i > 0 && cols[i - 1].group != c.group { " gs" } else { "" };
                                    let sticky = if c.key == "name" { " sticky" } else { "" };
                                    let left = if c.left { " l" } else { "" };
                                    let sorted = sort_key == c.key;
                                    let class = format!("{left}{gs_cls}{sticky}{}", if sorted { " sorted" } else { "" });
                                    let arrow = if sorted { if dir < 0 { " ↓" } else { " ↑" } } else { "" };
                                    let key = c.key;
                                    let label = t(lang, c.label);
                                    let unit = unit_text(lang, c.unit);
                                    let aria = if sorted { if dir < 0 { "descending" } else { "ascending" } } else { "none" };
                                    rsx! {
                                        th { class: "{class}", "aria-sort": aria,
                                            if c.sortable {
                                                button { r#type: "button",
                                                    onclick: move |_| {
                                                        let (k, d) = sort();
                                                        sort.set(if k == key { (key, -d) } else { (key, -1) });
                                                    },
                                                    "{label}{arrow}" small { if unit.is_empty() { "\u{a0}" } else { "{unit}" } }
                                                }
                                            } else {
                                                span { "{label}" br {} small { "{unit}" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    tbody {
                        if count == 0 {
                            tr { td { colspan: "{ncols}", class: "empty", { t(lang, "term.no_match") } } }
                        }
                        for (head, members) in sections.iter() {
                            if let Some(h) = head {
                                {
                                    let cap: f64 = members.iter().filter_map(|b| b.capital_base).sum();
                                    let pnl: f64 = members.iter().map(|b| b.realized_pnl + b.position.unrealized_pnl.unwrap_or(0.0)).sum();
                                    let held: f64 = members.iter().filter_map(|b| b.capital_base.zip(b.hold_return_pct).map(|(c, h)| c * h / 100.0)).sum();
                                    let n = members.len();
                                    rsx! { tr { class: "grp", td { colspan: "{ncols}",
                                        b { "{h}" } " · {n} · " { usd(Some(cap)) } " · P&L "
                                        span { class: cls(Some(pnl)), { susd(Some(pnl)) } } " · " { t(lang, "term.holding") } " "
                                        span { class: cls(Some(held)), { susd(Some(held)) } }
                                    } } }
                                }
                            }
                            for b in members.iter() {
                                {
                                    let id = b.bot_id.clone();
                                    let selected = bot().as_deref() == Some(id.as_str());
                                    rsx! {
                                        tr { class: if selected { "row sel" } else { "row" }, tabindex: "0",
                                            onclick: move |_| {
                                                store_set(SELECTED_BOT_KEY, &id);
                                                bot.set(Some(id.clone()));
                                                // The dashboard's compact table opens the bot's deep dive.
                                                if variant == Variant::Compact {
                                                    nav.push(crate::app::Route::AnalyticsRoute { lang });
                                                }
                                            },
                                            for (i, c) in cols.iter().enumerate() {
                                                {
                                                    let gs_cls = if i > 0 && cols[i - 1].group != c.group { " gs" } else { "" };
                                                    let sticky = if c.key == "name" { " sticky" } else { "" };
                                                    let left = if c.left { " l" } else { "" };
                                                    rsx! { td { class: "{left}{gs_cls}{sticky}", { cell(lang, c, b) } } }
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
}

// ───────────────────────────── strategy × pair ─────────────────────────────

/// The strategy × pair backtest grid. Standalone (fetches its own data) when
/// `matrix` is `None` and `loading` is false.
#[component]
pub fn StrategyPairMatrix(
    lang: Language,
    pair: Signal<Option<String>>,
    strat: Signal<Option<String>>,
    /// (strategy id, symbol) cells the user already runs a bot on.
    live: Vec<(String, String)>,
    on_pick: Option<EventHandler<(String, String)>>,
) -> Element {
    let matrix = use_resource(move || async move { fetch_matrix().await.ok() });
    let m = matrix.read().clone().flatten();
    let loading = matrix.read().is_none();
    rsx! {
        style { {TERMINAL_CSS} }
        div { class: "tm",
            MatrixPanel { lang, pair, strat, matrix: m, loading, live, on_pick }
        }
    }
}

#[component]
fn MatrixPanel(
    lang: Language,
    pair: Signal<Option<String>>,
    strat: Signal<Option<String>>,
    matrix: Option<MatrixData>,
    loading: bool,
    live: Vec<(String, String)>,
    on_pick: Option<EventHandler<(String, String)>>,
) -> Element {
    let mut metric = use_signal(|| store_get("tm.mx.metric").unwrap_or_else(|| "excess".into()));
    let mut pair = pair;
    let mut strat = strat;
    let Some(m) = matrix.filter(|m| !m.cells.is_empty()) else {
        return rsx! {
            section { class: "panel",
                div { class: "ph", div { h2 { { t(lang, "term.mx.title") } } } }
                div { class: "empty", { t(lang, if loading { "term.loading" } else { "term.mx.pending" }) } }
            }
        };
    };
    let mk = metric();
    let (range, unit_key) = match mk.as_str() {
        "ret" => (80.0, "term.mx.scale.ret"),
        "sharpe" => (2.5, "term.mx.scale.sharpe"),
        "dd" => (40.0, "term.mx.scale.dd"),
        _ => (60.0, "term.mx.scale.excess"),
    };
    let val = |c: &MatrixCell| -> Option<f64> {
        match mk.as_str() {
            "ret" => c.return_pct,
            "sharpe" => c.sharpe,
            "dd" => c.max_drawdown_pct,
            _ => c.vs_hold_pts,
        }
    };
    let symbols: Vec<String> = m.pairs.iter().filter(|p| p.status != "no_data").map(|p| p.symbol.clone()).collect();
    let stale: Vec<String> = m.pairs.iter().filter(|p| p.status == "stale").map(|p| p.symbol.clone()).collect();
    let find = |s: &str, p: &str| m.cells.iter().find(|c| c.strategy_id == s && c.symbol == p);
    let window = m.window_days;
    let computed = short_day(m.computed_at_ms);
    let unit = t(lang, unit_key);
    let range_label = if mk == "sharpe" { format!("{range}") } else { format!("{range:.0}") };
    rsx! {
        section { class: "panel",
            div { class: "ph",
                div {
                    h2 { { t(lang, "term.mx.title") } }
                    p { { t(lang, "term.mx.sub") } " {window}d · {m.timeframe} · {m.fee_bps} + {m.slippage_bps} bps · {computed}" }
                }
                div { class: "seg", role: "group",
                    for (k, label) in [("excess", "term.mx.m.excess"), ("ret", "term.mx.m.ret"), ("sharpe", "term.mx.m.sharpe"), ("dd", "term.mx.m.dd")] {
                        button { r#type: "button", class: if mk == k { "on" } else { "" }, "aria-pressed": "{mk == k}",
                            onclick: move |_| { store_set("tm.mx.metric", k); metric.set(k.to_string()); }, { t(lang, label) } }
                    }
                }
            }
            div { class: "scroll",
                table { class: "mx",
                    thead { tr {
                        th { class: "sl", { t(lang, "term.mx.strategy") } }
                        for s in symbols.iter() {
                            {
                                let s2 = s.clone();
                                let on = pair().as_deref() == Some(s.as_str());
                                let label = base_of(s);
                                rsx! { th { class: if on { "hc on" } else { "hc" }, onclick: move |_| pair.set(if on { None } else { Some(s2.clone()) }), "{label}" } }
                            }
                        }
                        th { { t(lang, "term.mx.best") } }
                    } }
                    tbody {
                        for st in m.strategies.iter() {
                            {
                                let sid = st.id.clone();
                                let sid2 = sid.clone();
                                let on = strat().as_deref() == Some(sid.as_str());
                                let best = symbols
                                    .iter()
                                    .filter_map(|p| find(&sid, p).and_then(|c| val(c)).map(|v| (p.clone(), v)))
                                    .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                                    .map(|(p, _)| base_of(&p))
                                    .unwrap_or_else(|| "—".into());
                                let name = st.name.clone();
                                let family = st.family.clone();
                                rsx! {
                                    tr {
                                        th { class: if on { "sl hc on" } else { "sl hc" }, title: "{family}", onclick: move |_| strat.set(if on { None } else { Some(sid2.clone()) }), "{name}" }
                                        for p in symbols.iter() {
                                            {
                                                let c = find(&sid, p).cloned();
                                                let is_live = live.iter().any(|(s, sym)| *s == sid && sym == p);
                                                let dim = pair().as_ref().is_some_and(|x| x != p) || strat().as_ref().is_some_and(|x| *x != sid);
                                                let (p2, s3) = (p.clone(), sid.clone());
                                                let on_pick = on_pick;
                                                match c {
                                                    Some(c) if c.status == "ok" => {
                                                        let v = val(&c);
                                                        let style = heat_style(v, range, 1.0);
                                                        let text = if mk == "sharpe" { num(v, 2) } else { sgn(v, 0) };
                                                        let tip = format!(
                                                            "{} · {} · {}d\n{}: {}%\n{}: {}%\n{}: {} pts\nSharpe: {}\n{}: {}%\n{}: {}\n{}: {}",
                                                            name, p, window,
                                                            t(lang, "term.col.return"), sgn(c.return_pct, 1),
                                                            t(lang, "term.col.hold"), sgn(c.hold_pct, 1),
                                                            t(lang, "term.col.vs_hold"), sgn(c.vs_hold_pts, 1),
                                                            num(c.sharpe, 2),
                                                            t(lang, "term.col.max_dd"), sgn(c.max_drawdown_pct, 1),
                                                            t(lang, "term.col.trades"), num(c.trades, 0),
                                                            t(lang, "term.mx.bot_running"), if is_live { t(lang, "term.yes") } else { t(lang, "term.no") },
                                                        );
                                                        let class = format!("mc{}{}", if is_live { " live" } else { "" }, if dim { " dimc" } else { "" });
                                                        rsx! { td { class: "{class}", style: "{style}", title: "{tip}",
                                                            onclick: move |_| {
                                                                if let Some(h) = on_pick.as_ref() { h.call((s3.clone(), p2.clone())); }
                                                                else { strat.set(Some(s3.clone())); pair.set(Some(p2.clone())); }
                                                            },
                                                            "{text}" } }
                                                    }
                                                    Some(c) => {
                                                        let err = c.error.unwrap_or_default();
                                                        rsx! { td { class: "na", title: "{err}", "!" } }
                                                    }
                                                    None => rsx! { td { class: "na", "·" } },
                                                }
                                            }
                                        }
                                        td { style: "text-align:right;color:var(--tm-fg-2)", "{best}" }
                                    }
                                }
                            }
                        }
                        tr {
                            th { class: "sl", style: "color:var(--tm-fg-3)", { t(lang, "term.mx.hold_row") } }
                            for p in symbols.iter() {
                                {
                                    let h = m.cells.iter().find(|c| &c.symbol == p && c.hold_pct.is_some()).and_then(|c| c.hold_pct);
                                    let style = heat_style(h, 80.0, 1.0);
                                    rsx! { td { class: "mc", style: "{style}", { sgn(h, 0) } "%" } }
                                }
                            }
                            td {}
                        }
                    }
                }
            }
            div { class: "pf",
                span { class: "scale", "−{range_label} " i {} " +{range_label} {unit}" }
                span { span { class: "ring" } " " { t(lang, "term.mx.ring") } }
                if !stale.is_empty() {
                    span { class: "warnv", { t(lang, "term.mx.stale") } " " { stale.join(", ") } }
                }
            }
            details { class: "pf",
                summary { { t(lang, "term.how_measured") } }
                p { class: "note", "{m.methodology}" }
            }
        }
    }
}

// ───────────────────────────── pairs + correlation ─────────────────────────────

#[component]
fn PairTable(lang: Language, sel: Sel, data: TerminalData) -> Element {
    let mut pair = sel.pair;
    rsx! {
        section { class: "panel",
            div { class: "ph", div { h2 { { t(lang, "term.pairs") } } p { { t(lang, "term.pairs_sub") } } } }
            div { class: "scroll",
                table { class: "pt",
                    thead { tr {
                        th { { t(lang, "term.col.pair") } }
                        th { { t(lang, "term.col.price") } }
                        th { { t(lang, "term.col.change") } }
                        th { { t(lang, "term.col.vol") } }
                        th { { t(lang, "term.col.bots") } }
                        th { { t(lang, "term.stat.exposure") } }
                        th { { t(lang, "term.col.fleet_pnl") } }
                        th { { t(lang, "term.col.trend") } }
                    } }
                    tbody {
                        for p in data.pairs.iter() {
                            {
                                let s = p.symbol.clone();
                                let on = pair().as_deref() == Some(s.as_str());
                                let closes = p.closes.clone().unwrap_or_default();
                                let has_bots = p.bots_live + p.bots_paper > 0;
                                rsx! {
                                    tr { class: if on { "row on" } else { "row" }, tabindex: "0",
                                        onclick: move |_| pair.set(if on { None } else { Some(s.clone()) }),
                                        td { "{p.symbol}" }
                                        td { { price(p.last) } }
                                        td { class: cls(p.change_pct), { sgn(p.change_pct, 1) } "%" }
                                        td { { num(p.vol_pct, 0) } "%" }
                                        td { "{p.bots_live} " { t(lang, "term.mode.live") } " · {p.bots_paper} " { t(lang, "term.mode.paper") } }
                                        td { class: if p.exposure > 0.0 { "" } else { "dimv" }, { usd(Some(p.exposure)) } }
                                        td { class: if has_bots { cls(Some(p.realized_pnl)) } else { "dimv" }, { susd(Some(p.realized_pnl)) } }
                                        td { { sparkline(&closes, None, 64.0, 16.0, false) } }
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

#[component]
fn CorrelationPanel(lang: Language, sel: Sel, data: TerminalData) -> Element {
    let mut pair = sel.pair;
    let c = &data.correlation;
    if c.symbols.len() < 2 {
        return rsx! {
            section { class: "panel",
                div { class: "ph", div { h2 { { t(lang, "term.corr") } } } }
                div { class: "empty", { t(lang, "term.corr_need_two") } }
            }
        };
    }
    let days = c.days;
    rsx! {
        section { class: "panel",
            div { class: "ph", div { h2 { { t(lang, "term.corr") } " " span { "{days}d" } } p { { t(lang, "term.corr_sub") } } } }
            div { class: "scroll",
                table { class: "mx",
                    thead { tr {
                        th { class: "sl" }
                        for s in c.symbols.iter() {
                            {
                                let s2 = s.clone();
                                let on = pair().as_deref() == Some(s.as_str());
                                let label = base_of(s);
                                rsx! { th { class: if on { "hc on" } else { "hc" }, onclick: move |_| pair.set(if on { None } else { Some(s2.clone()) }), "{label}" } }
                            }
                        }
                    } }
                    tbody {
                        for (i, s) in c.symbols.iter().enumerate() {
                            tr {
                                th { class: "sl", { base_of(s) } }
                                for (j, q) in c.symbols.iter().enumerate() {
                                    {
                                        let v = c.matrix.get(i).and_then(|r| r.get(j)).copied().flatten();
                                        let sel_p = pair();
                                        let dim = sel_p.as_ref().is_some_and(|p| p != s && p != q);
                                        if i == j {
                                            rsx! { td { class: "na", "·" } }
                                        } else {
                                            let style = v.map(|v| mono_heat(v, "var(--tm-warn)")).unwrap_or_default();
                                            let tip = format!("{} / {} · {}d: {}", base_of(s), base_of(q), days, num(v, 2));
                                            rsx! { td { class: if dim { "mc dimc" } else { "mc" }, style: "{style}", title: "{tip}", { num(v, 2) } } }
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

// ───────────────────────────── monthly ─────────────────────────────

#[component]
fn MonthlyPanel(lang: Language, sel: Sel, data: TerminalData) -> Element {
    let mut color_by = use_signal(|| "excess");
    let mut bot = sel.bot;
    let rows: Vec<&BotRow> = data.bots.iter().filter(|b| matches(&sel, b)).collect();
    let months: Vec<(String, bool)> = data
        .bots
        .iter()
        .max_by_key(|b| b.monthly.len())
        .map(|b| b.monthly.iter().map(|m| (m.period.clone(), m.partial)).collect())
        .unwrap_or_default();
    let cb = color_by();
    rsx! {
        section { class: "panel",
            div { class: "ph",
                div { h2 { { t(lang, "term.monthly") } } p { { t(lang, "term.monthly_sub") } } }
                div { class: "seg", role: "group",
                    for (k, label) in [("ret", "term.monthly.by_return"), ("excess", "term.monthly.by_excess")] {
                        button { r#type: "button", class: if cb == k { "on" } else { "" }, "aria-pressed": "{cb == k}", onclick: move |_| color_by.set(k), { t(lang, label) } }
                    }
                }
            }
            div { class: "scroll",
                table { class: "mx",
                    thead { tr {
                        th { class: "sl", { t(lang, "term.col.bot") } }
                        for (p, partial) in months.iter() {
                            th { { month_label(p) } if *partial { small { { t(lang, "term.partial") } } } }
                        }
                        th { { t(lang, "term.monthly.beating") } }
                    } }
                    tbody {
                        for b in rows.iter() {
                            {
                                let id = b.bot_id.clone();
                                let on = bot().as_deref() == Some(id.as_str());
                                let mut beat = 0;
                                let mut cnt = 0;
                                for m in &b.monthly {
                                    if let (Some(r), Some(h)) = (m.bot_pct, m.hold_pct) {
                                        cnt += 1;
                                        if r > h { beat += 1; }
                                    }
                                }
                                rsx! {
                                    tr { class: if on { "on" } else { "" },
                                        th { class: "sl hc", onclick: move |_| { store_set(SELECTED_BOT_KEY, &id); bot.set(Some(id.clone())); }, "{b.name}" }
                                        for (p, _) in months.iter() {
                                            {
                                                match b.monthly.iter().find(|m| &m.period == p) {
                                                    Some(m) if m.bot_pct.is_some() => {
                                                        let x = m.bot_pct.zip(m.hold_pct).map(|(r, h)| r - h);
                                                        let style = if cb == "ret" { heat_style(m.bot_pct, 20.0, 1.0) } else { heat_style(x, 25.0, 1.0) };
                                                        let tip = format!("{} · {}\n{}: {}%\n{} {}: {}%\nvs hold: {} pts", b.name, p, t(lang, "term.col.bot"), sgn(m.bot_pct, 1), t(lang, "term.col.hold"), b.symbol, sgn(m.hold_pct, 1), sgn(x, 1));
                                                        rsx! { td { class: "mc", style: "{style}", title: "{tip}", { sgn(m.bot_pct, 1) } } }
                                                    }
                                                    _ => rsx! { td { class: "na", "·" } },
                                                }
                                            }
                                        }
                                        td { style: "text-align:right", "{beat} / {cnt}" }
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

// ───────────────────────────── deep dive ─────────────────────────────

fn equity_chart(lang: Language, b: &BotRow, start_day_ms: i64) -> Element {
    let n = b.equity.len();
    if n < 2 {
        return rsx! { div { class: "empty", { t(lang, "term.no_history") } } };
    }
    let (w, h, pad_l, pad_r, top, mid_h, dd_top, dd_h) = (640.0, 230.0, 44.0, 56.0, 12.0, 150.0, 176.0, 40.0);
    let e: Vec<f64> = b.equity.iter().map(|x| (x - 1.0) * 100.0).collect();
    let hold: Vec<f64> = b.hold_equity.iter().map(|x| (x - 1.0) * 100.0).collect();
    let mut lo = 0.0_f64;
    let mut hi = 0.0_f64;
    for v in e.iter().chain(hold.iter()) {
        lo = lo.min(*v);
        hi = hi.max(*v);
    }
    let rg = if hi - lo > 0.0 { hi - lo } else { 1.0 };
    let x = |i: usize| pad_l + i as f64 / (n - 1) as f64 * (w - pad_l - pad_r);
    let y = |v: f64| top + (hi - v) / rg * mid_h;
    let dmin = b.drawdown.iter().copied().fold(-1.0_f64, f64::min);
    let yd = |v: f64| dd_top + (v / dmin) * dd_h;
    let step = if rg > 60.0 { 20.0 } else if rg > 30.0 { 10.0 } else if rg > 10.0 { 5.0 } else { 2.0 };
    let mut ticks = Vec::new();
    let mut tk = (lo / step).ceil() * step;
    while tk <= hi {
        ticks.push(tk);
        tk += step;
    }
    // Month boundaries (series is one point per day from start_day_ms).
    let months: Vec<(f64, String)> = (0..n)
        .filter_map(|i| {
            let ms = start_day_ms + i as i64 * 86_400_000;
            let (_, _, d) = ymd(ms);
            (d == 1).then(|| (x(i), short_day(ms).split(' ').next().unwrap_or("").to_string()))
        })
        .collect();
    let path = |s: &[f64]| s.iter().enumerate().map(|(i, v)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, x(i), y(*v))).collect::<String>();
    let ep = path(&e);
    let hp = if hold.len() == n { path(&hold) } else { String::new() };
    let area = format!("{ep} L{:.1} {:.1} L{:.1} {:.1}Z", x(n - 1), y(0.0), x(0), y(0.0));
    let ddp = format!(
        "M{:.1} {dd_top} {} L{:.1} {dd_top}Z",
        x(0),
        b.drawdown.iter().enumerate().map(|(i, v)| format!("L{:.1} {:.1} ", x(i), yd(*v))).collect::<String>(),
        x(b.drawdown.len().saturating_sub(1)),
    );
    let last_e = *e.last().unwrap();
    let last_h = hold.last().copied();
    let le_y = y(last_e) + 3.5;
    let lh_y = last_h.map(|v| { let yy = y(v); if (yy - y(last_e)).abs() < 12.0 { yy + 14.0 } else { yy + 3.5 } });
    let vb = format!("0 0 {w} {h}");
    let label = format!("{} · {}", b.name, b.symbol);
    rsx! {
        svg { view_box: "{vb}", role: "img", "aria-label": "{label}",
            for tv in ticks.iter() {
                {
                    let yy = y(*tv);
                    let stroke = if *tv == 0.0 { "var(--tm-line-2)" } else { "var(--tm-line)" };
                    let lbl = format!("{}{tv:.0}%", if *tv > 0.0 { "+" } else { "" });
                    rsx! {
                        line { x1: "{pad_l}", x2: "{w - pad_r}", y1: "{yy:.1}", y2: "{yy:.1}", stroke: "{stroke}" }
                        text { x: "{pad_l - 6.0}", y: "{yy + 3.5:.1}", text_anchor: "end", font_size: "10", fill: "var(--tm-fg-3)", font_family: "var(--tm-mono)", "{lbl}" }
                    }
                }
            }
            for (mx, ml) in months.iter() {
                line { x1: "{mx:.1}", x2: "{mx:.1}", y1: "{top}", y2: "{dd_top + dd_h}", stroke: "var(--tm-line)" }
                text { x: "{mx + 3.0:.1}", y: "{h - 2.0}", font_size: "10", fill: "var(--tm-fg-3)", font_family: "var(--tm-mono)", "{ml}" }
            }
            if !hp.is_empty() {
                path { d: "{hp}", fill: "none", stroke: "var(--tm-fg-3)", stroke_width: "1.2", stroke_dasharray: "4 3" }
            }
            path { d: "{area}", fill: "var(--tm-accent)", fill_opacity: ".07" }
            path { d: "{ep}", fill: "none", stroke: "var(--tm-accent)", stroke_width: "1.8" }
            circle { cx: "{x(n - 1):.1}", cy: "{y(last_e):.1}", r: "3", fill: "var(--tm-accent)" }
            text { x: "{x(n - 1) + 6.0:.1}", y: "{le_y:.1}", font_size: "10.5", fill: "var(--tm-accent)", font_family: "var(--tm-mono)", { sgn(Some(last_e), 1) } "%" }
            if let Some(ly) = lh_y {
                text { x: "{x(n - 1) + 6.0:.1}", y: "{ly:.1}", font_size: "10.5", fill: "var(--tm-fg-3)", font_family: "var(--tm-mono)", { sgn(last_h, 1) } "%" }
            }
            line { x1: "{pad_l}", x2: "{w - pad_r}", y1: "{dd_top}", y2: "{dd_top}", stroke: "var(--tm-line-2)" }
            text { x: "{pad_l - 6.0}", y: "{dd_top + 4.0}", text_anchor: "end", font_size: "10", fill: "var(--tm-fg-3)", font_family: "var(--tm-mono)", "0%" }
            text { x: "{pad_l - 6.0}", y: "{dd_top + dd_h + 3.0}", text_anchor: "end", font_size: "10", fill: "var(--tm-fg-3)", font_family: "var(--tm-mono)", "{dmin:.0}%" }
            path { d: "{ddp}", fill: "var(--tm-neg)", fill_opacity: ".28", stroke: "var(--tm-neg)", stroke_width: ".8" }
            text { x: "{w - pad_r + 6.0}", y: "{dd_top + 12.0}", font_size: "10", fill: "var(--tm-fg-3)", { t(lang, "term.col.drawdown") } }
        }
    }
}

fn risk_bar(label: &'static str, pct: Option<f64>, text: String) -> Element {
    let p = pct.unwrap_or(0.0).clamp(0.0, 100.0);
    let c = if p > 75.0 { "var(--tm-neg)" } else if p > 50.0 { "var(--tm-warn)" } else { "var(--tm-pos)" };
    rsx! {
        div { class: "r",
            span { "{label}" }
            span { class: "t", i { style: "width:{p:.0}%;--c:{c}" } }
            span { "{text}" }
        }
    }
}

#[component]
fn DeepDive(lang: Language, sel: Sel, data: TerminalData) -> Element {
    let id = (sel.bot)();
    let Some(b) = data.bots.iter().find(|b| Some(&b.bot_id) == id.as_ref()).cloned() else {
        return rsx! {};
    };
    let (vl, vc) = validation_label(lang, &b.validation);
    let mc = mode_color(&b.mode);
    let mode_label = t(lang, if b.mode == "live" { "term.mode.live" } else { "term.mode.paper" });
    let (st, sc) = status_of(lang, &b);
    let risk = b.risk.clone().unwrap_or_default();
    let exposure_pct = b.position.notional.zip(b.capital_base).filter(|(_, c)| *c > 0.0).map(|(n, c)| n / c * 100.0);
    let dd_pct = b.current_drawdown_pct.map(|d| d.abs()).zip(b.max_drawdown_pct.map(|d| d.abs()))
        .map(|(c, m)| if m > 0.0 { c / m * 100.0 } else { 0.0 });
    let base_src = t(lang, if b.capital_base_source == "allocation" { "term.base.allocation" } else { "term.base.peak" });
    let decision = b.last_decision.clone();
    let start = data.start_day_ms;
    let pnl_total = Some(b.realized_pnl + b.position.unrealized_pnl.unwrap_or(0.0));
    let segs = b.validation.segments.clone();
    rsx! {
        section { class: "panel", "aria-label": t(lang, "term.selected_bot"),
            div { class: "ph",
                div {
                    h2 { "{b.name} " span { "{b.symbol}" } }
                    p { "{b.strategy_name} · {b.timeframe} · {b.broker} · "
                        span { class: "pill", style: "--c:{mc}", "{mode_label}" } " "
                        span { class: "st", style: "--c:{sc}", "{st}" } }
                }
            }
            div { class: "detail",
                section {
                    div { class: "sechead", { t(lang, "term.equity_vs_hold") } span { { sgn(b.total_return_pct, 1) } "% vs " { sgn(b.hold_return_pct, 1) } "%" } }
                    div { class: "chart", { equity_chart(lang, &b, start) } }
                    div { class: "legend",
                        span { i { style: "background:var(--tm-accent)" } { t(lang, "term.legend.bot") } }
                        span { i { style: "background:var(--tm-fg-3)" } { t(lang, "term.legend.hold") } " {b.symbol}" }
                        span { i { style: "background:var(--tm-neg);height:6px;opacity:.5" } { t(lang, "term.col.drawdown") } }
                    }
                    div { class: "kv",
                        div { span { { t(lang, "term.col.net_pnl") } } b { class: cls(pnl_total), { susd(pnl_total) } } }
                        div { span { { t(lang, "term.col.vs_hold") } } b { class: cls(b.vs_hold_pts), { sgn(b.vs_hold_pts, 1) } " pts" } }
                        div { span { "Sharpe" } b { { num(b.sharpe, 2) } } }
                        div { span { "Sortino" } b { { num(b.sortino, 2) } } }
                        div { span { { t(lang, "term.col.max_dd") } } b { class: "neg", { sgn(b.max_drawdown_pct, 1) } "%" } }
                        div { span { { t(lang, "term.col.pf") } } b { { num(b.profit_factor, 2) } } }
                        div { span { { t(lang, "term.col.trades") } } b { { num(b.trades, 0) } } }
                        div { span { { t(lang, "term.col.win_rate") } } b { { num(b.win_rate, 0) } "%" } }
                        div { span { { t(lang, "term.col.fees") } } b { { usd(b.fees) } } }
                    }
                    p { class: "note", { t(lang, "term.capital_base") } " " { usd(b.capital_base) } " (" "{base_src}" "). " { t(lang, "term.trade_stats_window") } " {b.trade_stats_days}d." }
                }
                section {
                    div { class: "sechead", { t(lang, "term.position") } }
                    dl { class: "dl",
                        dt { { t(lang, "term.col.position") } } dd { if b.position.open { { t(lang, "term.pos.long") } " " { num(Some(b.position.quantity), 6) } } else { { t(lang, "term.pos.flat") } } }
                        dt { { t(lang, "term.avg_entry") } } dd { { if b.position.open { price(Some(b.position.avg_entry)) } else { "—".into() } } }
                        dt { { t(lang, "term.mark") } } dd { { price(b.position.mark) } }
                        dt { { t(lang, "term.col.size") } } dd { { if b.position.open { usd(b.position.notional) } else { "—".into() } } }
                        dt { { t(lang, "term.col.unrealized") } } dd { class: cls(b.position.unrealized_pnl), { susd(b.position.unrealized_pnl) } }
                        dt { { t(lang, "term.col.avg_hold") } } dd { { num(b.avg_hold_days, 1) } " " { t(lang, "term.unit.days") } }
                        dt { { t(lang, "term.col.time_in_market") } } dd { { num(b.time_in_market_pct, 0) } "%" }
                    }
                    div { class: "sechead", { t(lang, "term.risk") } }
                    div { class: "risk",
                        { risk_bar(t(lang, "term.col.daily_loss"), risk.used_pct, risk.used_pct.map(|u| format!("{u:.0}% of {}", usd(risk.max_daily_loss))).unwrap_or_else(|| t(lang, "term.no_limit").to_string())) }
                        { risk_bar(t(lang, "term.col.cur_dd"), dd_pct, format!("{}%", sgn(b.current_drawdown_pct, 1))) }
                        { risk_bar(t(lang, "term.stat.exposure"), exposure_pct, format!("{}%", num(exposure_pct, 0))) }
                    }
                    if risk.blocked() {
                        p { class: "note warnv",
                            if risk.kill_switch { { t(lang, "term.risk.kill") } " " }
                            if risk.paused { { t(lang, "term.risk.paused") } " " }
                            if risk.hard_halted { { t(lang, "term.risk.hard_halt") } " " }
                            if risk.breaker_halted { { risk.breaker_reason.clone().unwrap_or_else(|| t(lang, "term.risk.breaker").to_string()) } }
                        }
                    }
                }
                section {
                    div { class: "sechead", { t(lang, "term.col.validation") } span { style: "color:{vc}", "{vl}" } }
                    if !segs.is_empty() {
                        div { class: "wf",
                            for (i, ok) in segs.iter().enumerate() {
                                div { style: if *ok { "--c:var(--tm-pos)" } else { "--c:var(--tm-neg)" }, "S{i + 1}" }
                            }
                        }
                    }
                    dl { class: "dl",
                        dt { { t(lang, "term.val.verdict") } } dd { { b.validation.verdict.clone().unwrap_or_else(|| "—".into()) } }
                        dt { { t(lang, "term.val.positive") } } dd { { num(b.validation.positive_pct, 0) } "%" }
                        dt { { t(lang, "term.val.alpha") } } dd { { sgn(b.validation.mean_alpha_pct, 1) } " pts" }
                        dt { { t(lang, "term.val.robustness") } } dd { { num(b.validation.robustness_score, 2) } }
                        dt { { t(lang, "term.val.worst_dd") } } dd { { sgn(b.validation.worst_drawdown_pct.map(|d| -d.abs()), 1) } "%" }
                    }
                    div { class: "sechead", { t(lang, "term.col.last_decision") } }
                    if let Some(d) = decision {
                        p { class: "note", span { class: "act", "{d.action}" } " · " { short_day(d.at_ms) } br {} "{d.reason}" }
                    } else {
                        p { class: "note", "—" }
                    }
                }
            }
        }
    }
}
