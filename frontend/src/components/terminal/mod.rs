//! Terminal panels: dense, linked analytics views shared by the analytics
//! page, the dashboard, the bot wizard and the arbitrage page.
//!
//! * [`bot`] — the bot fleet against holding its pairs, the strategy × pair
//!   backtest grid, pairs and correlation, monthly returns and a per-bot deep
//!   dive. Data: `/api/account/bot-terminal` and `/api/strategy-matrix`.
//! * [`arb`] — funding and spread matrices, venue health and the unified
//!   opportunity screener. Data: `/api/arbitrage/api/v1/terminal*`.
//!
//! Every panel in one terminal reads the same selection, so picking a pair,
//! strategy, asset or venue in any panel filters the others. Styling is scoped
//! under `.tm` and keys off the site accent tokens, so white-label brands
//! re-skin it without edits here.

pub mod arb;
pub mod bot;
pub mod preview;

use dioxus::prelude::*;

pub const TERMINAL_CSS: &str = r#"
.tm {
    --tm-bg: #05080d; --tm-panel: #0b1118; --tm-panel-2: #11151e; --tm-cell: #0e141c;
    --tm-line: rgba(211,223,236,.10); --tm-line-2: rgba(211,223,236,.20);
    --tm-fg: #f5f7fb; --tm-fg-2: rgba(237,243,248,.86); --tm-fg-3: #8a98a8; --tm-fg-4: rgba(223,227,239,.55);
    --tm-accent: var(--accent-brand, #00b2fc); --tm-gold: var(--accent-gold, #d0b06a);
    --tm-pos: #3fcf9b; --tm-neg: #ff6b6b; --tm-warn: #ff8a5c; --tm-info: #7fb2ff;
    --tm-mono: "IBM Plex Mono", "IBM Plex Mono Fallback", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    --tm-sans: "Inter", "Inter Fallback", var(--tm-sans);
    display: flex; flex-direction: column; gap: 12px; color: var(--tm-fg); font-size: 13px; line-height: 1.45;
    min-width: 0;
}
.tm * { box-sizing: border-box; }
.tm button { font: inherit; color: inherit; background: none; border: 0; cursor: pointer; padding: 0; }
.tm button:focus-visible, .tm [tabindex]:focus-visible { outline: 2px solid var(--tm-accent); outline-offset: 1px; }
.tm table { border-collapse: separate; border-spacing: 0; font-family: var(--tm-mono); font-variant-numeric: tabular-nums; font-size: 11.5px; width: 100%; }
.tm .controls { display: flex; flex-wrap: wrap; gap: 10px 18px; align-items: center; }
.tm .ctl { display: flex; align-items: center; gap: 8px; color: var(--tm-fg-3); font-size: 11px; text-transform: uppercase; letter-spacing: .06em; }
.tm .seg { display: inline-flex; border: 1px solid var(--tm-line-2); border-radius: 4px; overflow: hidden; }
.tm .seg button { padding: 4px 9px; font: 12px var(--tm-mono); color: var(--tm-fg-3); text-transform: none; letter-spacing: 0; }
.tm .seg button + button { border-left: 1px solid var(--tm-line-2); }
.tm .seg button.on { background: var(--tm-panel-2); color: var(--tm-fg); }
.tm .chips { display: flex; flex-wrap: wrap; gap: 6px; }
.tm .gchip { border: 1px solid var(--tm-line-2); border-radius: 4px; padding: 2px 8px; font-size: 12px; color: var(--tm-fg-3); }
.tm .gchip.on { color: var(--tm-fg); background: var(--tm-panel-2); border-color: var(--tm-fg-3); }
.tm .chip { border: 1px solid var(--tm-line-2); border-radius: 999px; padding: 3px 10px; font-size: 12px; color: var(--tm-fg-3); display: inline-flex; align-items: center; gap: 6px; }
.tm .chip i { width: 7px; height: 7px; border-radius: 50%; border: 1px solid var(--tm-fg-4); }
.tm .chip.on { color: var(--tm-fg); border-color: var(--tm-fg-3); background: var(--tm-panel-2); }
.tm .chip.on i { background: var(--c); border-color: var(--c); }
.tm .selbar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 8px; min-height: 26px; font-size: 12px; color: var(--tm-fg-3); }
.tm .selbar .lab { text-transform: uppercase; letter-spacing: .06em; font-size: 11px; }
.tm .fchip { display: inline-flex; align-items: center; gap: 6px; background: rgba(0, 178, 252, 0.07); border: 1px solid rgba(0, 178, 252, 0.245); color: var(--tm-fg); border-radius: 4px; padding: 2px 4px 2px 8px; font: 12px var(--tm-mono); }
.tm .fchip button { color: var(--tm-fg-3); padding: 0 4px; font-size: 14px; line-height: 1; }
.tm .clear { color: var(--tm-accent); font-size: 12px; text-decoration: underline; text-underline-offset: 2px; }
.tm .hint { color: var(--tm-fg-4); }
.tm .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); border: 1px solid var(--tm-line); border-radius: 6px; background: var(--tm-panel); }
.tm .stat { padding: 9px 12px; display: flex; flex-direction: column; gap: 2px; min-width: 0; border-right: 1px solid var(--tm-line); }
.tm .stat .k { font-size: 11px; text-transform: uppercase; letter-spacing: .07em; color: var(--tm-fg-3); }
.tm .stat .v { font: 600 16px var(--tm-mono); }
.tm .stat .v small { color: var(--tm-fg-3); font-weight: 400; }
.tm .stat .s { font: 11.5px var(--tm-mono); color: var(--tm-fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.tm .panel { background: var(--tm-panel); border: 1px solid var(--tm-line); border-radius: 6px; min-width: 0; }
.tm .ph { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px 12px; padding: 9px 12px; border-bottom: 1px solid var(--tm-line); }
.tm .ph h2 { margin: 0; font-size: 13px; font-weight: 600; color: var(--tm-fg); }
.tm .ph h2 span { color: var(--tm-accent); font-family: var(--tm-mono); }
.tm .ph p { margin: 2px 0 0; color: var(--tm-fg-3); font-size: 11.5px; max-width: 80ch; }
.tm .tools { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; }
.tm .tools .lab { font-size: 11px; text-transform: uppercase; letter-spacing: .06em; color: var(--tm-fg-3); }
.tm .scroll { overflow: auto; max-width: 100%; }
.tm .pf { display: flex; flex-wrap: wrap; gap: 6px 16px; align-items: center; padding: 8px 12px; border-top: 1px solid var(--tm-line); color: var(--tm-fg-3); font-size: 11px; }
.tm .scale { display: inline-flex; align-items: center; gap: 6px; font-family: var(--tm-mono); }
.tm .scale i { display: inline-block; width: 110px; height: 8px; border-radius: 2px; background: linear-gradient(90deg, var(--tm-neg), var(--tm-cell) 50%, var(--tm-pos)); }
.tm .ring { display: inline-block; width: 10px; height: 10px; border: 1.5px solid var(--tm-fg); border-radius: 2px; }
.tm .grid2 { display: grid; grid-template-columns: minmax(0,1.2fr) minmax(0,1fr); gap: 12px; align-items: start; }
.tm .stack { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
@media (max-width: 1180px) { .tm .grid2 { grid-template-columns: minmax(0,1fr); } }
.tm .empty { padding: 24px 12px; color: var(--tm-fg-3); text-align: center; font-size: 12.5px; }
.tm .note { margin: 0; color: var(--tm-fg-3); font-size: 12px; line-height: 1.5; }
.tm .pos { color: var(--tm-pos); } .tm .neg { color: var(--tm-neg); } .tm .dimv { color: var(--tm-fg-4); } .tm .warnv { color: var(--tm-warn); }

/* wide grouped table */
.tm .wt th, .tm .wt td { padding: 4px 8px; white-space: nowrap; text-align: right; border-bottom: 1px solid var(--tm-line); }
.tm .wt thead tr.g th { background: var(--tm-bg); color: var(--tm-fg-3); font: 500 11px var(--tm-sans); text-transform: uppercase; letter-spacing: .07em; text-align: left; border-left: 1px solid var(--tm-line); position: sticky; top: 0; z-index: 3; height: 24px; }
.tm .wt thead tr.c th { background: var(--tm-panel-2); color: var(--tm-fg-3); font-weight: 500; position: sticky; top: 24px; z-index: 3; vertical-align: bottom; }
.tm .wt thead tr.c th button { display: flex; flex-direction: column; align-items: flex-end; width: 100%; }
.tm .wt thead tr.c th.l button { align-items: flex-start; }
.tm .wt thead tr.c th small { color: var(--tm-fg-4); font-size: 11px; }
.tm .wt thead tr.c th.sorted { color: var(--tm-fg); }
.tm .wt .l { text-align: left; }
.tm .wt .gs { border-left: 1px solid var(--tm-line); }
.tm .wt td.sticky, .tm .wt th.sticky { position: sticky; left: 0; z-index: 2; background: var(--tm-panel); }
.tm .wt thead th.sticky { z-index: 4; background: var(--tm-panel-2); }
.tm .wt tbody tr.row { cursor: pointer; }
.tm .wt tbody tr.row:hover td { background: var(--tm-panel-2); }
.tm .wt tbody tr.sel td { background: #0f1b1a; }
.tm .wt tbody tr.sel td.sticky { box-shadow: inset 2px 0 var(--tm-accent); }
.tm .wt tbody tr.grp td { background: var(--tm-bg); color: var(--tm-fg-3); font-family: var(--tm-sans); font-size: 11px; padding-top: 7px; text-transform: uppercase; letter-spacing: .06em; text-align: left; }
.tm .wt tbody tr.grp td b { color: var(--tm-fg); font-family: var(--tm-mono); letter-spacing: 0; text-transform: none; }
.tm .nm { display: flex; flex-direction: column; line-height: 1.25; text-align: left; }
.tm .nm b { font-family: var(--tm-sans); font-weight: 600; color: var(--tm-fg); }
.tm .nm small { color: var(--tm-fg-3); font-family: var(--tm-sans); }
.tm .pill { display: inline-flex; align-items: center; border-radius: 3px; padding: 0 6px; font: 500 11px var(--tm-sans); text-transform: uppercase; letter-spacing: .05em; border: 1px solid var(--c); color: var(--c); }
.tm .st { display: inline-flex; align-items: center; gap: 5px; font-family: var(--tm-sans); font-size: 11.5px; color: var(--tm-fg-2); }
.tm .st::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--c); }
.tm .segs { display: inline-flex; gap: 2px; vertical-align: middle; margin-right: 6px; }
.tm .segs i { width: 6px; height: 10px; border-radius: 1px; background: var(--c); }
.tm .meter { display: inline-block; width: 56px; height: 5px; border-radius: 3px; background: var(--tm-line-2); position: relative; overflow: hidden; vertical-align: middle; margin-right: 6px; }
.tm .meter i { position: absolute; top: 0; bottom: 0; left: 0; background: var(--c); }
.tm .why { max-width: 260px; overflow: hidden; text-overflow: ellipsis; color: var(--tm-fg-2); font-family: var(--tm-sans); display: inline-block; vertical-align: bottom; }

/* heat matrices */
.tm .mx th, .tm .mx td { padding: 0 6px; height: 24px; white-space: nowrap; border-bottom: 1px solid var(--tm-bg); border-right: 1px solid var(--tm-bg); }
.tm .mx thead th { position: sticky; top: 0; z-index: 2; background: var(--tm-panel-2); color: var(--tm-fg-3); font-weight: 500; height: 30px; text-align: right; vertical-align: bottom; padding-bottom: 4px; }
.tm .mx thead th small { display: block; color: var(--tm-fg-4); font-size: 11px; }
.tm .mx .sl { position: sticky; left: 0; z-index: 1; background: var(--tm-panel-2); text-align: left; color: var(--tm-fg-2); font-weight: 500; font-family: var(--tm-sans); }
.tm .mx thead .sl { z-index: 3; }
.tm .mx .hc { cursor: pointer; } .tm .mx .hc:hover { color: var(--tm-fg); } .tm .mx .hc.on { color: var(--tm-accent); }
.tm .mc { text-align: right; min-width: 54px; cursor: pointer; position: relative; color: var(--tm-fg); }
.tm .mc:hover { outline: 1px solid var(--tm-fg-3); outline-offset: -1px; }
.tm .mc.live { outline: 1.5px solid var(--tm-fg); outline-offset: -2px; }
.tm .mc.dimc { opacity: .35; }
.tm .mc.thin { color: var(--tm-fg-3); }
.tm .mc.pick { outline: 1px solid var(--tm-accent); outline-offset: -1px; }
.tm .mc .ps { position: absolute; left: 0; bottom: 0; height: 2px; background: var(--tm-fg-2); opacity: .55; }
.tm .mc .fl { position: absolute; top: 3px; left: 3px; width: 5px; height: 5px; border-radius: 50%; background: var(--tm-gold); }
.tm .na { color: var(--tm-fg-4); text-align: center; background: var(--tm-bg); }
.tm .xc { text-align: right; color: var(--tm-fg-2); background: var(--tm-panel); }
.tm .axis { color: var(--tm-fg-4); font-size: 11px; text-transform: uppercase; letter-spacing: .06em; }
.tm .mx tr.on th.sl { color: var(--tm-accent); box-shadow: inset 2px 0 var(--tm-accent); }
.tm .mx tr.dim td, .tm .mx tr.dim th.sl { opacity: .42; }
.tm .mx td.vd { opacity: .32; }

/* plain list tables */
.tm .pt th, .tm .pt td { padding: 5px 8px; text-align: right; white-space: nowrap; border-bottom: 1px solid var(--tm-line); }
.tm .pt thead th { color: var(--tm-fg-3); font-weight: 500; background: var(--tm-panel-2); position: sticky; top: 0; }
.tm .pt th:first-child, .tm .pt td:first-child { text-align: left; }
.tm .pt tbody tr.row { cursor: pointer; }
.tm .pt tbody tr.row:hover td { background: var(--tm-panel-2); }
.tm .pt tbody tr.on td { background: rgba(0, 178, 252, 0.056); }
.tm .pt tbody tr.on td:first-child { box-shadow: inset 2px 0 var(--tm-accent); color: var(--tm-accent); }
.tm .pt td.l, .tm .pt th.l { text-align: left; }
.tm .bar { display: inline-block; width: 40px; height: 4px; background: var(--tm-line-2); border-radius: 2px; vertical-align: middle; margin-left: 6px; position: relative; overflow: hidden; }
.tm .bar i { position: absolute; top: 0; bottom: 0; left: 0; background: var(--tm-fg-3); }

/* detail */
.tm .detail { display: grid; grid-template-columns: minmax(0,1.5fr) minmax(0,1fr) minmax(0,1.15fr); }
.tm .detail > section { padding: 12px; min-width: 0; display: flex; flex-direction: column; gap: 12px; }
.tm .detail > section + section { border-left: 1px solid var(--tm-line); }
@media (max-width: 1280px) { .tm .detail { grid-template-columns: minmax(0,1fr) minmax(0,1fr); } .tm .detail > section:last-child { grid-column: 1 / -1; border-left: 0; border-top: 1px solid var(--tm-line); } }
@media (max-width: 760px) { .tm .detail { grid-template-columns: minmax(0,1fr); } .tm .detail > section + section { border-left: 0; border-top: 1px solid var(--tm-line); } }
.tm .sechead { font-size: 11px; color: var(--tm-fg-3); text-transform: uppercase; letter-spacing: .07em; display: flex; justify-content: space-between; gap: 8px; align-items: baseline; }
.tm .sechead span { text-transform: none; letter-spacing: 0; font-family: var(--tm-mono); }
.tm .chart svg { width: 100%; height: auto; display: block; }
.tm .legend { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 11px; color: var(--tm-fg-3); }
.tm .legend i { display: inline-block; width: 16px; height: 2px; vertical-align: middle; margin-right: 5px; }
.tm .kv { display: grid; grid-template-columns: repeat(3, minmax(0,1fr)); gap: 1px; background: var(--tm-line); border: 1px solid var(--tm-line); border-radius: 4px; overflow: hidden; }
.tm .kv div { background: var(--tm-panel); padding: 6px 8px; display: flex; flex-direction: column; gap: 1px; min-width: 0; }
.tm .kv span { font-size: 11px; color: var(--tm-fg-3); text-transform: uppercase; letter-spacing: .05em; }
.tm .kv b { font: 600 13px var(--tm-mono); }
.tm .dl { display: grid; grid-template-columns: 1fr auto; gap: 4px 12px; font: 12px var(--tm-mono); margin: 0; }
.tm .dl dt { color: var(--tm-fg-3); font-family: var(--tm-sans); }
.tm .dl dd { margin: 0; text-align: right; }
.tm .risk { display: flex; flex-direction: column; gap: 6px; }
.tm .risk .r { display: grid; grid-template-columns: 130px 1fr 76px; gap: 8px; align-items: center; font: 11.5px var(--tm-mono); }
.tm .risk .r span:first-child { font-family: var(--tm-sans); color: var(--tm-fg-3); }
.tm .risk .r span:last-child { text-align: right; }
.tm .risk .t { height: 6px; background: var(--tm-line-2); border-radius: 3px; position: relative; overflow: hidden; }
.tm .risk .t i { position: absolute; top: 0; bottom: 0; left: 0; border-radius: 3px; background: var(--c); }
.tm .wf { display: grid; grid-template-columns: repeat(auto-fit, minmax(28px, 1fr)); gap: 4px; }
.tm .wf div { border-radius: 3px; padding: 4px; text-align: center; font-size: 11px; border: 1px solid var(--c); color: var(--c); }
.tm .jt th, .tm .jt td { padding: 4px 6px; border-bottom: 1px solid var(--tm-line); text-align: left; vertical-align: top; }
.tm .jt thead th { color: var(--tm-fg-3); font-weight: 500; background: var(--tm-panel-2); position: sticky; top: 0; }
.tm .jt td.r, .tm .jt th.r { text-align: right; }
.tm .jt td.why2 { font-family: var(--tm-sans); color: var(--tm-fg-2); white-space: normal; min-width: 180px; }
.tm .act { font: 600 11px var(--tm-sans); letter-spacing: .05em; }
.tm .btn { border: 1px solid var(--tm-accent); color: var(--tm-bg); background: var(--tm-accent); border-radius: 4px; padding: 5px 11px; font-weight: 600; font-size: 12px; text-decoration: none; display: inline-block; }
.tm .btn.ghost { background: transparent; color: var(--tm-accent); }
.tm .acts { display: flex; flex-wrap: wrap; gap: 8px; }

/* opportunity drawer / waterfall */
.tm .lower { display: grid; grid-template-columns: minmax(0,1fr) 340px; gap: 12px; align-items: start; }
@media (max-width: 1180px) { .tm .lower { grid-template-columns: minmax(0,1fr); } }
.tm .drawer { position: sticky; top: 84px; }
.tm .dr { padding: 12px; display: flex; flex-direction: column; gap: 12px; }
.tm .dr h3 { margin: 0; font-size: 15px; font-weight: 600; color: var(--tm-fg); }
.tm .legs { display: grid; grid-template-columns: auto 1fr; gap: 3px 10px; font: 12px var(--tm-mono); color: var(--tm-fg-2); }
.tm .legs span:nth-child(odd) { color: var(--tm-fg-3); font-family: var(--tm-sans); }
.tm .wfall { display: flex; flex-direction: column; gap: 5px; }
.tm .wfall .r { display: grid; grid-template-columns: 92px 1fr 70px; align-items: center; gap: 8px; font: 11.5px var(--tm-mono); }
.tm .wfall .r span:first-child { font-family: var(--tm-sans); color: var(--tm-fg-3); }
.tm .wfall .r span:last-child { text-align: right; }
.tm .wfall .t { height: 10px; position: relative; background: var(--tm-cell); border-radius: 2px; }
.tm .wfall .t i { position: absolute; top: 0; bottom: 0; left: 0; border-radius: 2px; }
.tm .wfall .r.total { border-top: 1px solid var(--tm-line-2); padding-top: 5px; font-weight: 600; }
.tm .tp { display: inline-flex; align-items: center; gap: 6px; font-family: var(--tm-sans); font-size: 11.5px; color: var(--tm-fg-2); }
.tm .tp::before { content: ""; width: 8px; height: 8px; border-radius: 2px; background: var(--c); }
.tm .leg small { color: var(--tm-fg-4); margin-left: 4px; }
.tm select { background: var(--tm-panel-2); color: var(--tm-fg); border: 1px solid var(--tm-line-2); border-radius: 4px; padding: 4px 8px; font: 12px var(--tm-mono); }
.tm .chk { display: flex; align-items: center; gap: 6px; color: var(--tm-fg-3); font-size: 12px; cursor: pointer; }
.tm .chk input { accent-color: var(--tm-accent); }
.tm .preset { font-size: 12px; color: var(--tm-accent); text-decoration: underline; text-underline-offset: 2px; }
"#;

/// Signed number with a real minus sign; `—` when missing.
pub fn sgn(v: Option<f64>, d: usize) -> String {
    match v {
        Some(x) if x.is_finite() => {
            let s = if x < 0.0 { "−" } else if x > 0.0 { "+" } else { "" };
            format!("{s}{:.*}", d, x.abs())
        }
        _ => "—".to_string(),
    }
}

pub fn num(v: Option<f64>, d: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.d$}"),
        _ => "—".to_string(),
    }
}

/// Compact dollars: `$31.0B`, `$1.2M`, `$12k`, `$340`.
pub fn usd(v: Option<f64>) -> String {
    let Some(v) = v.filter(|x| x.is_finite()) else { return "—".into() };
    let a = v.abs();
    let s = if v < 0.0 { "−" } else { "" };
    if a >= 1e9 {
        format!("{s}${:.1}B", a / 1e9)
    } else if a >= 1e6 {
        format!("{s}${:.1}M", a / 1e6)
    } else if a >= 1e4 {
        format!("{s}${:.0}k", a / 1e3)
    } else if a >= 1e3 {
        format!("{s}${:.1}k", a / 1e3)
    } else if a >= 100.0 {
        format!("{s}${a:.0}")
    } else {
        format!("{s}${a:.2}")
    }
}

/// Signed compact dollars.
pub fn susd(v: Option<f64>) -> String {
    match v {
        Some(x) if x > 0.0 => format!("+{}", usd(Some(x))),
        other => usd(other),
    }
}

pub fn price(v: Option<f64>) -> String {
    match v {
        Some(x) if x >= 1000.0 => format!("{x:.0}"),
        Some(x) if x >= 1.0 => format!("{x:.2}"),
        Some(x) if x >= 0.01 => format!("{x:.4}"),
        Some(x) if x > 0.0 => format!("{x:.3e}"),
        _ => "—".into(),
    }
}

pub fn cls(v: Option<f64>) -> &'static str {
    match v {
        Some(x) if x > 0.0 => "pos",
        Some(x) if x < 0.0 => "neg",
        Some(_) => "",
        None => "dimv",
    }
}

/// Diverging cell background: green for positive, red for negative, scaled
/// to `range`; `alpha` fades cells that are less trustworthy.
pub fn heat_style(v: Option<f64>, range: f64, alpha: f64) -> String {
    let Some(v) = v.filter(|x| x.is_finite()) else { return String::new() };
    let t = (v / range).clamp(-1.0, 1.0);
    let pct = (t.abs() * 62.0 * alpha).round();
    let c = if t >= 0.0 { "var(--tm-pos)" } else { "var(--tm-neg)" };
    format!("background: color-mix(in oklab, {c} {pct}%, var(--tm-cell));")
}

/// One-sided cell background in `color` (e.g. correlation in warn amber).
pub fn mono_heat(v: f64, color: &str) -> String {
    let pct = (v.clamp(0.0, 1.0) * 60.0).round();
    format!("background: color-mix(in oklab, {color} {pct}%, var(--tm-cell));")
}

/// Inline sparkline with an optional dashed reference series (e.g. holding).
pub fn sparkline(vals: &[f64], reference: Option<&[f64]>, w: f64, h: f64, zero_line: bool) -> Element {
    if vals.len() < 2 {
        return rsx! { span { class: "dimv", "—" } };
    }
    let mut lo = vals.iter().copied().fold(f64::MAX, f64::min);
    let mut hi = vals.iter().copied().fold(f64::MIN, f64::max);
    if let Some(r) = reference {
        for v in r {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    if zero_line {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    let rg = if hi - lo > 0.0 { hi - lo } else { 1.0 };
    let x = |i: usize, n: usize| i as f64 / (n.max(2) - 1) as f64 * (w - 6.0) + 2.0;
    let y = |v: f64| h - 2.0 - (v - lo) / rg * (h - 4.0);
    let pts = |s: &[f64]| s.iter().enumerate().map(|(i, v)| format!("{:.1},{:.1}", x(i, s.len()), y(*v))).collect::<Vec<_>>().join(" ");
    let last = *vals.last().unwrap();
    let rising = if zero_line { last >= 0.0 } else { last >= vals[0] };
    let color = if rising { "var(--tm-pos)" } else { "var(--tm-neg)" };
    let main = pts(vals);
    let refl = reference.filter(|r| r.len() >= 2).map(pts);
    let (cx, cy) = (x(vals.len() - 1, vals.len()), y(last));
    let zy = y(0.0);
    let vb = format!("0 0 {w} {h}");
    rsx! {
        svg { width: "{w}", height: "{h}", view_box: "{vb}", "aria-hidden": "true", style: "display:block",
            if zero_line {
                line { x1: "2", x2: "{w - 2.0}", y1: "{zy:.1}", y2: "{zy:.1}", stroke: "var(--tm-line-2)", stroke_dasharray: "2 2" }
            }
            if let Some(r) = refl {
                polyline { points: "{r}", fill: "none", stroke: "var(--tm-fg-4)", stroke_width: "1", stroke_dasharray: "2 2" }
            }
            polyline { points: "{main}", fill: "none", stroke: "{color}", stroke_width: "1.25" }
            circle { cx: "{cx:.1}", cy: "{cy:.1}", r: "2", fill: "{color}" }
        }
    }
}

/// Per-browser remembered UI choice (column groups, metric toggles). Silently
/// does nothing outside the browser or when storage is blocked.
pub fn store_get(key: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        None
    }
}

pub fn store_set(key: &str, value: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = s.set_item(key, value);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (key, value);
    }
}

/// Browser-only async sleep for polling; parks forever on native/SSR.
pub async fn sleep_ms(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ms;
        std::future::pending::<()>().await;
    }
}

/// UTC (year, month, day) for epoch milliseconds (Howard Hinnant's
/// days-to-civil; no date crate in the wasm bundle).
pub fn ymd(ms: i64) -> (i64, u32, u32) {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Short UTC date like `Sep 30`.
pub fn short_day(ms: i64) -> String {
    let (_, m, d) = ymd(ms);
    format!("{} {d}", MONTHS[(m as usize).saturating_sub(1).min(11)])
}

/// `2026-09` → `Sep`.
pub fn month_label(period: &str) -> String {
    period
        .split('-')
        .nth(1)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.wrapping_sub(1)))
        .map(|s| s.to_string())
        .unwrap_or_else(|| period.to_string())
}

/// Strip the quote currency for compact headers: `BTCUSDT` → `BTC`.
pub fn base_of(symbol: &str) -> String {
    for q in ["USDT", "USDC", "BUSD", "USD"] {
        if let Some(b) = symbol.strip_suffix(q) {
            if !b.is_empty() {
                return b.to_string();
            }
        }
    }
    symbol.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(sgn(Some(-1.234), 1), "−1.2");
        assert_eq!(sgn(Some(2.0), 0), "+2");
        assert_eq!(sgn(None, 1), "—");
        assert_eq!(usd(Some(12_345.0)), "$12k");
        assert_eq!(susd(Some(1_500.0)), "+$1.5k");
        assert_eq!(usd(Some(-2_500_000.0)), "−$2.5M");
        assert_eq!(base_of("BTCUSDT"), "BTC");
        assert_eq!(month_label("2026-09"), "Sep");
        // 2026-09-30T00:00:00Z
        assert_eq!(ymd(1_790_726_400_000), (2026, 9, 30));
        assert_eq!(short_day(1_790_726_400_000), "Sep 30");
        assert!(heat_style(Some(100.0), 50.0, 1.0).contains("62%"));
        assert_eq!(heat_style(None, 50.0, 1.0), "");
    }
}
