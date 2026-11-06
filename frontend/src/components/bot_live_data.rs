//! Everything the bot service records about one bot that is not a chart or a
//! trade list, on one tab.
//!
//! | Section | Source |
//! |---|---|
//! | Strategy state | `/api/bots/{id}/grid`, `/donchian` or `/market-making`, picked from the bot's `bot_type` |
//! | Performance metrics | `/api/bots/{id}/metrics` — PnL, trade quality, drawdown, Sharpe/Sortino, monthly and annual |
//! | Walk-forward history | `/api/walk-forward/bot/{id}` — every stored out-of-sample validation run |
//!
//! Payloads stay `serde_json::Value`: the bot crate's types carry `Decimal`
//! (serialized as strings) and must not be pulled into the WASM build.

use dioxus::prelude::*;
use serde_json::Value;

use crate::utils::grpc_proxy::grpc_text;
use crate::utils::http::rest_json;

const INK: &str = "#f8fafc";
const MUTED: &str = "rgba(148,163,184,0.72)";
const LINE: &str = "rgba(148,163,184,0.22)";
const UP: &str = "#34d399";
const DOWN: &str = "#f87171";
const WARN: &str = "#fde68a";

/// A number that may arrive as a JSON number or a `Decimal` string.
fn numv(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn num(v: &Value, key: &str) -> Option<f64> {
    numv(v.get(key))
}

fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn money(v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(x) if x.abs() >= 1000.0 => format!("{x:+.0}"),
        Some(x) => format!("{x:+.2}"),
    }
}

fn plain(v: Option<f64>, decimals: usize) -> String {
    v.map(|x| format!("{x:.decimals$}")).unwrap_or_else(|| "—".into())
}

fn pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:+.2}%")).unwrap_or_else(|| "—".into())
}

fn signed_color(v: Option<f64>) -> &'static str {
    match v {
        Some(x) if x > 0.0 => UP,
        Some(x) if x < 0.0 => DOWN,
        _ => INK,
    }
}

fn date_ms(ms: Option<i64>) -> String {
    match ms {
        Some(ms) if ms > 0 => {
            let days = ms.div_euclid(86_400_000);
            let (y, m, d) = civil_from_days(days);
            format!("{y:04}-{m:02}-{d:02}")
        }
        _ => "—".into(),
    }
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `indicator_config.bot_type` from a `/api/bots/{id}` body, which may nest the
/// bot under `bot` and may carry the config as an object or a JSON string.
pub fn bot_type_of(body: &Value) -> String {
    let bot = body.get("bot").unwrap_or(body);
    let config = match bot.get("indicator_config") {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or(Value::Null),
        Some(v) => v.clone(),
        None => Value::Null,
    };
    config
        .get("bot_type")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("signal")
        .to_string()
}

/// The state endpoint for a bot type, when that type keeps live state.
pub fn state_path(bot_type: &str, bot_id: &str) -> Option<String> {
    let tail = match bot_type {
        "grid" => "grid",
        "donchian" => "donchian",
        "market_making" => "market-making",
        _ => return None,
    };
    Some(format!("/api/bots/{bot_id}/{tail}"))
}

fn type_label(bot_type: &str) -> &'static str {
    match bot_type {
        "grid" => "Grid",
        "donchian" => "Donchian breakout",
        "market_making" => "Market making",
        "cash_carry" => "Cash-and-carry",
        "funding_fade" => "Funding fade",
        _ => "Signal (indicator-driven)",
    }
}

#[derive(Clone, Default, PartialEq)]
struct Loaded {
    bot_type: String,
    state: Option<Value>,
    metrics: Option<Value>,
    runs: Vec<Value>,
    errors: Vec<String>,
}

async fn load_all(bot_id: String) -> Loaded {
    let mut out = Loaded::default();
    out.bot_type = match grpc_text("GET", &format!("/api/bots/{bot_id}"), None).await {
        Ok(body) => serde_json::from_str::<Value>(&body).map(|v| bot_type_of(&v)).unwrap_or_else(|_| "signal".into()),
        Err(e) => {
            out.errors.push(format!("Bot config: {e}"));
            "signal".into()
        }
    };
    if let Some(path) = state_path(&out.bot_type, &bot_id) {
        match rest_json::<Value>("GET", &path, None).await {
            Ok(v) => out.state = Some(v),
            Err(e) => out.errors.push(format!("Strategy state: {e}")),
        }
    }
    match rest_json::<Value>("GET", &format!("/api/bots/{bot_id}/metrics"), None).await {
        Ok(v) => out.metrics = Some(v),
        Err(e) => out.errors.push(format!("Metrics: {e}")),
    }
    match rest_json::<Vec<Value>>("GET", &format!("/api/walk-forward/bot/{bot_id}"), None).await {
        Ok(mut runs) => {
            runs.sort_by_key(|r| std::cmp::Reverse(text(r, "created_at")));
            out.runs = runs;
        }
        Err(e) => out.errors.push(format!("Walk-forward history: {e}")),
    }
    out
}

#[component]
pub fn BotLiveData(bot_id: String) -> Element {
    let mut loaded = use_signal(|| None::<Loaded>);
    let mut loading = use_signal(|| false);
    let mut nonce = use_signal(|| 0u32);

    let id_for_effect = bot_id.clone();
    use_effect(use_reactive!(|id_for_effect| {
        let _ = nonce.read();
        let id = id_for_effect.clone();
        loading.set(true);
        spawn(async move {
            let result = load_all(id).await;
            loaded.set(Some(result));
            loading.set(false);
        });
    }));

    let data = loaded.read().clone();

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "display:flex; justify-content:space-between; gap:0.6rem; flex-wrap:wrap; align-items:baseline;",
                div {
                    div { style: "color:{INK}; font-weight:800; font-size:1.02rem;", "Bot data" }
                    p { style: "color:{MUTED}; font-size:0.82rem; margin:0.3rem 0 0; line-height:1.5; max-width:92ch;",
                        "What the bot service holds for this bot: its strategy's live state, performance computed from every recorded fill, and each stored walk-forward validation."
                    }
                }
                button {
                    r#type: "button",
                    class: "dex-workspace-tab",
                    disabled: *loading.read(),
                    onclick: move |_| { let n = *nonce.peek(); nonce.set(n + 1); },
                    i { class: "fas fa-sync-alt", style: "margin-right:0.35rem;" }
                    if *loading.read() { "Loading…" } else { "Refresh" }
                }
            }
        }
        match data {
            None => rsx! { p { style: "color:{MUTED}; font-size:0.82rem; margin-top:0.8rem;", "Loading…" } },
            Some(d) => rsx! {
                for err in d.errors.iter() {
                    p { style: "color:#fca5a5; font-size:0.8rem; margin:0.6rem 0 0;", "{err}" }
                }
                StrategyState { bot_type: d.bot_type.clone(), state: d.state.clone() }
                MetricsSection { body: d.metrics.clone() }
                WalkForwardSection { runs: d.runs.clone() }
            },
        }
    }
}

#[component]
fn Tile(label: String, value: String, sub: String, color: String) -> Element {
    rsx! {
        div { style: "border:1px solid {LINE}; border-radius:10px; padding:0.6rem 0.7rem;",
            div { style: "color:{MUTED}; font-size:0.68rem; text-transform:uppercase; letter-spacing:0.06em;", "{label}" }
            div { style: "color:{color}; font-size:1.15rem; font-weight:800; font-variant-numeric:tabular-nums; margin-top:0.12rem;", "{value}" }
            if !sub.is_empty() {
                div { style: "color:{MUTED}; font-size:0.72rem; margin-top:0.12rem; line-height:1.35;", "{sub}" }
            }
        }
    }
}

const GRID: &str = "display:grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap:0.55rem; margin-top:0.7rem;";
const TH: &str = "padding:0.4rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.22); text-align:left; font-weight:600;";
const TD: &str = "padding:0.4rem 0.5rem; border-bottom:1px solid rgba(148,163,184,0.22); font-variant-numeric:tabular-nums;";
const THEAD: &str = "color:rgba(148,163,184,0.72); font-size:0.68rem; text-transform:uppercase; letter-spacing:0.06em;";

#[component]
fn SectionTitle(title: String, note: String) -> Element {
    rsx! {
        div { style: "color:{INK}; font-weight:800; font-size:0.95rem;", "{title}" }
        if !note.is_empty() {
            p { style: "color:{MUTED}; font-size:0.78rem; margin:0.2rem 0 0; line-height:1.45; max-width:96ch;", "{note}" }
        }
    }
}

#[component]
fn StrategyState(bot_type: String, state: Option<Value>) -> Element {
    let label = type_label(&bot_type);
    let body = match (bot_type.as_str(), state) {
        ("grid", Some(s)) => rsx! { GridState { state: s } },
        ("donchian", Some(s)) => rsx! { DonchianState { state: s } },
        ("market_making", Some(s)) => rsx! { MmState { state: s } },
        ("grid" | "donchian" | "market_making", None) => rsx! {
            p { style: "color:{MUTED}; font-size:0.8rem; margin:0.5rem 0 0;", "State could not be loaded." }
        },
        _ => rsx! {
            p { style: "color:{MUTED}; font-size:0.8rem; margin:0.5rem 0 0; line-height:1.5;",
                "This bot type keeps no strategy state between ticks: each tick decides from the indicators alone. Its per-tick decisions and their reasons are in the Analytics tab; the indicator values it acted on are in Indicators."
            }
        },
    };
    rsx! {
        div { class: "dex-research-card", style: "margin-top: 12px;",
            SectionTitle { title: format!("Strategy state · {label}"), note: String::new() }
            {body}
        }
    }
}

fn run_status(state: &Value) -> (String, &'static str) {
    if state.get("halted").and_then(Value::as_bool).unwrap_or(false) {
        ("Halted".into(), DOWN)
    } else if state.get("initialized").and_then(Value::as_bool).unwrap_or(false) {
        ("Running".into(), UP)
    } else {
        ("Not started".into(), MUTED)
    }
}

#[component]
fn GridState(state: Value) -> Element {
    let (status, color) = run_status(&state);
    let levels: Vec<f64> = state.get("levels").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| numv(Some(v))).collect()).unwrap_or_default();
    let orders: Vec<Value> = state.get("orders").and_then(Value::as_array).cloned().unwrap_or_default();
    let open = orders.iter().filter(|o| text(o, "status") == "open").count();
    let filled = orders.iter().filter(|o| text(o, "status") == "filled").count();
    let lo = levels.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let realized = num(&state, "realized_quote_pnl");
    rsx! {
        div { style: GRID,
            Tile { label: "Status", value: status, sub: String::new(), color: color.to_string() }
            Tile { label: "Realized PnL", value: money(realized), sub: "Quote currency, closed grid round-trips".to_string(), color: signed_color(realized).to_string() }
            Tile {
                label: "Grid range",
                value: if levels.is_empty() { "—".to_string() } else { format!("{lo:.4} – {hi:.4}") },
                sub: format!("{} levels", levels.len()),
                color: INK.to_string(),
            }
            Tile { label: "Orders", value: format!("{open} open"), sub: format!("{filled} filled · {} tracked", orders.len()), color: INK.to_string() }
        }
        if !orders.is_empty() {
            div { style: "overflow-x:auto; margin-top:0.7rem;",
                table { style: "width:100%; border-collapse:collapse; font-size:0.8rem; min-width:560px; color:{INK};",
                    thead { tr { style: THEAD,
                        th { style: TH, "Level" } th { style: TH, "Side" } th { style: TH, "Price" }
                        th { style: TH, "Quantity" } th { style: TH, "Status" } th { style: TH, "Broker order" }
                    } }
                    tbody {
                        for o in orders.iter() {
                            tr {
                                td { style: TD, "{text(o, \"level_index\")}" }
                                td { style: "{TD} color:{side_color(&text(o, \"side\"))};", "{text(o, \"side\")}" }
                                td { style: TD, {plain(num(o, "price"), 4)} }
                                td { style: TD, {plain(num(o, "quantity"), 6)} }
                                td { style: TD, "{text(o, \"status\")}" }
                                td { style: "{TD} color:{MUTED}; font-size:0.72rem;", { let b = text(o, "broker_order_id"); if b.is_empty() { "—".to_string() } else { b } } }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn side_color(side: &str) -> &'static str {
    match side {
        "buy" => UP,
        "sell" => DOWN,
        _ => INK,
    }
}

#[component]
fn MmState(state: Value) -> Element {
    let (status, color) = run_status(&state);
    let quotes: Vec<Value> = state.get("quotes").and_then(Value::as_array).cloned().unwrap_or_default();
    let inventory = num(&state, "inventory_base");
    let realized = num(&state, "realized_quote_pnl");
    let fees = num(&state, "fees_quote_paid");
    rsx! {
        div { style: GRID,
            Tile { label: "Status", value: status, sub: String::new(), color: color.to_string() }
            Tile { label: "Inventory", value: plain(inventory, 6), sub: format!("avg entry {}", plain(num(&state, "avg_entry_price"), 4)), color: INK.to_string() }
            Tile { label: "Realized PnL", value: money(realized), sub: fees.map(|f| format!("fees paid {f:.2}")).unwrap_or_default(), color: signed_color(realized).to_string() }
            Tile { label: "Resting quotes", value: format!("{}", quotes.iter().filter(|q| text(q, "status") == "open").count()), sub: num(&state, "last_quote_mid").map(|m| format!("last mid {m:.4}")).unwrap_or_default(), color: INK.to_string() }
        }
        if !quotes.is_empty() {
            div { style: "overflow-x:auto; margin-top:0.7rem;",
                table { style: "width:100%; border-collapse:collapse; font-size:0.8rem; min-width:520px; color:{INK};",
                    thead { tr { style: THEAD,
                        th { style: TH, "Side" } th { style: TH, "Level" } th { style: TH, "Price" }
                        th { style: TH, "Quantity" } th { style: TH, "Status" } th { style: TH, "Broker order" }
                    } }
                    tbody {
                        for q in quotes.iter() {
                            tr {
                                td { style: "{TD} color:{side_color(&text(q, \"side\"))};", "{text(q, \"side\")}" }
                                td { style: TD, "{text(q, \"level\")}" }
                                td { style: TD, {plain(num(q, "price"), 4)} }
                                td { style: TD, {plain(num(q, "quantity"), 6)} }
                                td { style: TD, "{text(q, \"status\")}" }
                                td { style: "{TD} color:{MUTED}; font-size:0.72rem;", { let b = text(q, "broker_order_id"); if b.is_empty() { "—".to_string() } else { b } } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DonchianState(state: Value) -> Element {
    let (status, color) = run_status(&state);
    let trades = num(&state, "trades").unwrap_or(0.0);
    let wins = num(&state, "wins").unwrap_or(0.0);
    let realized = num(&state, "realized_quote_pnl");
    let position = state.get("position").filter(|p| !p.is_null()).cloned();
    let last = match state.get("last_trade_won").and_then(Value::as_bool) {
        Some(true) => "Won",
        Some(false) => "Lost",
        None => "—",
    };
    rsx! {
        div { style: GRID,
            Tile { label: "Status", value: status, sub: String::new(), color: color.to_string() }
            Tile { label: "Realized PnL", value: money(realized), sub: "Paper P&L the last-trade filter keys off".to_string(), color: signed_color(realized).to_string() }
            Tile {
                label: "Trades / wins",
                value: format!("{trades:.0} / {wins:.0}"),
                sub: if trades > 0.0 { format!("{:.0}% win rate", wins / trades * 100.0) } else { String::new() },
                color: INK.to_string(),
            }
            Tile { label: "Last trade", value: last.to_string(), sub: "Drives the trade-dependency filter".to_string(), color: INK.to_string() }
        }
        match position {
            None => rsx! { p { style: "color:{MUTED}; font-size:0.8rem; margin:0.6rem 0 0;", "Flat: no open position." } },
            Some(p) => {
                let dir = num(&p, "dir").unwrap_or(0.0);
                let phantom = p.get("phantom").and_then(Value::as_bool).unwrap_or(false);
                rsx! {
                    div { style: GRID,
                        Tile { label: "Position", value: if dir > 0.0 { "Long".to_string() } else { "Short".to_string() }, sub: if phantom { "Phantom: tracked for the filter, not placed".to_string() } else { "Live".to_string() }, color: if phantom { WARN.to_string() } else if dir > 0.0 { UP.to_string() } else { DOWN.to_string() } }
                        Tile { label: "Entry", value: plain(num(&p, "entry_price"), 4), sub: date_ms(p.get("entry_ms").and_then(Value::as_i64)), color: INK.to_string() }
                        Tile { label: "Quantity", value: plain(num(&p, "quantity"), 6), sub: String::new(), color: INK.to_string() }
                        Tile { label: "Stop", value: plain(num(&p, "stop_price"), 4), sub: String::new(), color: INK.to_string() }
                    }
                }
            }
        }
    }
}

#[component]
fn MetricsSection(body: Option<Value>) -> Element {
    let Some(body) = body else {
        return rsx! {};
    };
    let m = body.get("metrics").cloned().unwrap_or(Value::Null);
    let life = body.get("lifetime").cloned().unwrap_or(Value::Null);
    let monthly: Vec<Value> = m.get("monthly").and_then(Value::as_array).cloned().unwrap_or_default();
    let annual: Vec<Value> = m.get("annual").and_then(Value::as_array).cloned().unwrap_or_default();
    let pnl = num(&m, "total_realized_pnl");
    let span = match (text(&m, "first_trade_at"), text(&m, "last_trade_at")) {
        (a, b) if !a.is_empty() && !b.is_empty() => format!("{} → {} · {} active days", &a[..a.len().min(10)], &b[..b.len().min(10)], text(&m, "active_days")),
        _ => "No closed trades yet".to_string(),
    };
    rsx! {
        div { class: "dex-research-card", style: "margin-top: 12px;",
            SectionTitle {
                title: "Performance metrics".to_string(),
                note: format!("Computed from every recorded fill. Percentages use the capital base ({}); Sharpe and Sortino need a capital base and at least two trading days. {span}.", m.get("capital_base").and_then(|_| num(&m, "capital_base")).map(|c| format!("{c:.0}")).unwrap_or_else(|| "not set — set an allocation cap to get them".into())),
            }
            div { style: "color:{MUTED}; font-size:0.7rem; text-transform:uppercase; letter-spacing:0.06em; margin-top:0.8rem;", "Profit and loss" }
            div { style: GRID,
                Tile { label: "Net realized", value: money(pnl), sub: format!("gross +{:.2} / −{:.2}", num(&m, "gross_profit").unwrap_or(0.0), num(&m, "gross_loss").unwrap_or(0.0)), color: signed_color(pnl).to_string() }
                Tile { label: "Return", value: pct(num(&m, "return_pct")), sub: format!("annualized {}", pct(num(&m, "annualized_return_pct"))), color: signed_color(num(&m, "return_pct")).to_string() }
                Tile { label: "Fees paid", value: plain(num(&m, "total_fees"), 2), sub: "Execution + network".to_string(), color: INK.to_string() }
                Tile { label: "Lifetime PnL", value: money(num(&life, "total_pnl")), sub: format!("{} trades all-time", text(&life, "total_trades")), color: signed_color(num(&life, "total_pnl")).to_string() }
            }
            div { style: "color:{MUTED}; font-size:0.7rem; text-transform:uppercase; letter-spacing:0.06em; margin-top:0.9rem;", "Trade quality" }
            div { style: GRID,
                Tile { label: "Closed trades", value: text(&m, "closed_trades"), sub: format!("{} fills · {}W / {}L", text(&m, "total_fills"), text(&m, "winning_trades"), text(&m, "losing_trades")), color: INK.to_string() }
                Tile { label: "Win rate", value: num(&m, "win_rate").map(|w| format!("{w:.1}%")).unwrap_or_else(|| "—".into()), sub: String::new(), color: INK.to_string() }
                Tile { label: "Profit factor", value: plain(num(&m, "profit_factor"), 2), sub: "Gross profit ÷ gross loss".to_string(), color: INK.to_string() }
                Tile { label: "Expectancy", value: money(num(&m, "expectancy")), sub: "Per closed trade".to_string(), color: signed_color(num(&m, "expectancy")).to_string() }
                Tile { label: "Avg win / loss", value: format!("{} / {}", plain(num(&m, "average_win"), 2), plain(num(&m, "average_loss"), 2)), sub: String::new(), color: INK.to_string() }
                Tile { label: "Best / worst", value: format!("{} / {}", money(num(&m, "best_trade")), money(num(&m, "worst_trade"))), sub: String::new(), color: INK.to_string() }
            }
            div { style: "color:{MUTED}; font-size:0.7rem; text-transform:uppercase; letter-spacing:0.06em; margin-top:0.9rem;", "Risk" }
            div { style: GRID,
                Tile { label: "Max drawdown", value: plain(num(&m, "max_drawdown"), 2), sub: num(&m, "max_drawdown_pct").map(|d| format!("{d:.2}% of capital")).unwrap_or_default(), color: if num(&m, "max_drawdown").unwrap_or(0.0) > 0.0 { DOWN.to_string() } else { INK.to_string() } }
                Tile { label: "Sharpe", value: plain(num(&m, "sharpe_ratio"), 2), sub: "Annualized, daily returns".to_string(), color: INK.to_string() }
                Tile { label: "Sortino", value: plain(num(&m, "sortino_ratio"), 2), sub: "Downside deviation only".to_string(), color: INK.to_string() }
            }
            if !monthly.is_empty() || !annual.is_empty() {
                div { style: "display:grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap:1rem; margin-top:0.9rem;",
                    PeriodTable { title: "Monthly".to_string(), rows: monthly }
                    PeriodTable { title: "Annual".to_string(), rows: annual }
                }
            }
        }
    }
}

#[component]
fn PeriodTable(title: String, rows: Vec<Value>) -> Element {
    if rows.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { style: "overflow-x:auto;",
            div { style: "color:{INK}; font-weight:700; font-size:0.84rem;", "{title}" }
            table { style: "width:100%; border-collapse:collapse; font-size:0.78rem; color:{INK}; margin-top:0.3rem;",
                thead { tr { style: THEAD,
                    th { style: TH, "Period" } th { style: "{TH} text-align:right;", "PnL" }
                    th { style: "{TH} text-align:right;", "Trades" } th { style: "{TH} text-align:right;", "Return" }
                } }
                tbody {
                    for r in rows.iter().rev() {
                        tr {
                            td { style: TD, "{text(r, \"period\")}" }
                            td { style: "{TD} text-align:right; color:{signed_color(num(r, \"realized_pnl\"))};", {money(num(r, "realized_pnl"))} }
                            td { style: "{TD} text-align:right;", "{text(r, \"trades\")}" }
                            td { style: "{TD} text-align:right;", {pct(num(r, "return_pct"))} }
                        }
                    }
                }
            }
        }
    }
}

fn verdict_color(verdict: &str) -> &'static str {
    match verdict.to_ascii_lowercase().as_str() {
        "validated" => UP,
        "promising" => WARN,
        "likely no edge" => DOWN,
        _ => MUTED,
    }
}

#[component]
fn WalkForwardSection(runs: Vec<Value>) -> Element {
    rsx! {
        div { class: "dex-research-card", style: "margin-top: 12px;",
            SectionTitle {
                title: "Walk-forward history".to_string(),
                note: "Every stored out-of-sample validation of this bot's config, newest first. Each run splits history into chronological segments and trades each one unseen; open a run for its segments.".to_string(),
            }
            if runs.is_empty() {
                p { style: "color:{MUTED}; font-size:0.8rem; margin:0.6rem 0 0;", "No walk-forward runs stored yet. Run one from the Research tab." }
            } else {
                div { style: "overflow-x:auto; margin-top:0.6rem;",
                    table { style: "width:100%; border-collapse:collapse; font-size:0.78rem; min-width:860px; color:{INK};",
                        thead { tr { style: THEAD,
                            th { style: TH, "Run" } th { style: TH, "Data window" } th { style: TH, "Verdict" }
                            th { style: "{TH} text-align:right;", "Robustness" } th { style: "{TH} text-align:right;", "Positive segs" }
                            th { style: "{TH} text-align:right;", "Mean return" } th { style: "{TH} text-align:right;", "Mean alpha" }
                            th { style: "{TH} text-align:right;", "Worst DD" } th { style: "{TH} text-align:right;", "PSR" }
                            th { style: "{TH} text-align:right;", "Alpha p" }
                        } }
                        tbody {
                            for run in runs.iter() {
                                WalkForwardRow { run: run.clone() }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn WalkForwardRow(run: Value) -> Element {
    let mut open = use_signal(|| false);
    let report = run.get("report").cloned().unwrap_or(Value::Null);
    let sig = report.get("significance").cloned().unwrap_or(Value::Null);
    let verdict = { let v = text(&run, "verdict"); if v.is_empty() { text(&report, "verdict") } else { v } };
    let segments: Vec<Value> = report.get("segments").and_then(Value::as_array).cloned().unwrap_or_default();
    let created = text(&run, "created_at");
    rsx! {
        tr { style: "cursor:pointer;", onclick: move |_| { let o = *open.peek(); open.set(!o); },
            td { style: TD,
                i { class: if *open.read() { "fas fa-chevron-down" } else { "fas fa-chevron-right" }, style: "margin-right:0.35rem; color:{MUTED}; font-size:0.65rem;" }
                "{&created[..created.len().min(10)]} · {text(&run, \"symbol\")} {text(&run, \"timeframe\")}"
            }
            td { style: TD, "{date_ms(run.get(\"data_start_ms\").and_then(Value::as_i64))} → {date_ms(run.get(\"data_end_ms\").and_then(Value::as_i64))}" }
            td { style: "{TD} color:{verdict_color(&verdict)}; font-weight:600;", "{verdict}" }
            td { style: "{TD} text-align:right;", {plain(num(&report, "robustness_score"), 1)} }
            td { style: "{TD} text-align:right;", "{text(&report, \"positive_periods\")}/{text(&report, \"total_periods\")}" }
            td { style: "{TD} text-align:right; color:{signed_color(num(&report, \"mean_return_pct\"))};", {pct(num(&report, "mean_return_pct"))} }
            td { style: "{TD} text-align:right; color:{signed_color(num(&report, \"mean_alpha_pct\"))};", {pct(num(&report, "mean_alpha_pct"))} }
            td { style: "{TD} text-align:right;", {num(&report, "worst_drawdown_pct").map(|d| format!("{d:.2}%")).unwrap_or_else(|| "—".into())} }
            td { style: "{TD} text-align:right;", {plain(num(&sig, "probabilistic_sharpe"), 2)} }
            td { style: "{TD} text-align:right;", {plain(num(&sig, "alpha_bootstrap_p_value"), 3)} }
        }
        if *open.read() {
            tr {
                td { colspan: "10", style: "padding:0.5rem 0.5rem 0.9rem; border-bottom:1px solid {LINE};",
                    if !text(&report, "verdict_detail").is_empty() {
                        p { style: "color:{INK}; font-size:0.78rem; margin:0 0 0.4rem; line-height:1.45;", "{text(&report, \"verdict_detail\")}" }
                    }
                    if !text(&sig, "note").is_empty() {
                        p { style: "color:{MUTED}; font-size:0.74rem; margin:0 0 0.5rem; line-height:1.45;", "{text(&sig, \"note\")}" }
                    }
                    table { style: "width:100%; border-collapse:collapse; font-size:0.75rem; color:{INK};",
                        thead { tr { style: THEAD,
                            th { style: TH, "#" } th { style: TH, "Window" } th { style: "{TH} text-align:right;", "Candles" }
                            th { style: "{TH} text-align:right;", "Return" } th { style: "{TH} text-align:right;", "Buy & hold" }
                            th { style: "{TH} text-align:right;", "Alpha" } th { style: "{TH} text-align:right;", "Max DD" }
                            th { style: "{TH} text-align:right;", "Sharpe" } th { style: "{TH} text-align:right;", "Trades W/L" }
                        } }
                        tbody {
                            for s in segments.iter() {
                                tr {
                                    td { style: TD, "{text(s, \"segment_index\")}" }
                                    td { style: TD, "{text(s, \"start_date\")} → {text(s, \"end_date\")}" }
                                    td { style: "{TD} text-align:right;", "{text(s, \"candles\")}" }
                                    td { style: "{TD} text-align:right; color:{signed_color(num(s, \"return_pct\"))};", {pct(num(s, "return_pct"))} }
                                    td { style: "{TD} text-align:right;", {pct(num(s, "buy_hold_return_pct"))} }
                                    td { style: "{TD} text-align:right; color:{signed_color(num(s, \"alpha_vs_hold_pct\"))};", {pct(num(s, "alpha_vs_hold_pct"))} }
                                    td { style: "{TD} text-align:right;", {num(s, "max_drawdown").map(|d| format!("{d:.2}%")).unwrap_or_else(|| "—".into())} }
                                    td { style: "{TD} text-align:right;", {plain(num(s, "sharpe_ratio"), 2)} }
                                    td { style: "{TD} text-align:right;", "{text(s, \"total_trades\")} · {text(s, \"winning_trades\")}/{text(s, \"losing_trades\")}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bot_type_reads_nested_object_or_string_config() {
        assert_eq!(bot_type_of(&json!({"bot": {"indicator_config": {"bot_type": "grid"}}})), "grid");
        assert_eq!(bot_type_of(&json!({"indicator_config": "{\"bot_type\":\"donchian\"}"})), "donchian");
        assert_eq!(bot_type_of(&json!({"bot": {"indicator_config": null}})), "signal");
    }

    #[test]
    fn only_stateful_types_have_a_state_endpoint() {
        assert_eq!(state_path("market_making", "b").as_deref(), Some("/api/bots/b/market-making"));
        assert_eq!(state_path("grid", "b").as_deref(), Some("/api/bots/b/grid"));
        assert!(state_path("signal", "b").is_none());
        assert!(state_path("funding_fade", "b").is_none());
    }

    #[test]
    fn decimals_parse_from_strings_and_numbers() {
        assert_eq!(numv(Some(&json!("12.5"))), Some(12.5));
        assert_eq!(numv(Some(&json!(3))), Some(3.0));
        assert_eq!(numv(Some(&json!(null))), None);
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}
