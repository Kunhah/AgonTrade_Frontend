//! Portfolio workspace.
//!
//! One page for everything the bot's `/api/portfolio/*` and `/api/rebalance/*`
//! surface can do: a consolidated overview (value, P&L, allocation by asset and
//! by connection), the full holdings table, connection management with a guided
//! add flow, DeFi positions with liquidation health, the non-executing insight
//! scanner and reallocation simulator, and rebalance plans.
//!
//! It loads on open (no "load X" buttons), and every mutation re-reads the
//! whole picture so the panels never disagree with each other. The same
//! `PortfolioWorkspace` renders as the standalone `/:lang/portfolio` page and
//! embedded as the dashboard's Portfolio workspace tab.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::app::Route;
use crate::components::icon::Icon;
use crate::i18n::{t, Language};
use crate::seo::{apply_seo, portfolio_seo};
use crate::utils::http::{rest_json, rest_text};

#[path = "portfolio_lab.rs"]
mod lab;

const PAGE_CSS: &str = r#"
.pf {
    --pf-mono: "IBM Plex Mono", SFMono-Regular, Consolas, monospace;
    --pf-ground: #05080d;
    --pf-raised: #0b1118;
    --pf-tertiary: #17202a;
    --pf-text: #edf3f8;
    --pf-text-2: #c3cdd8;
    --pf-muted: #8a98a8;
    --pf-loss: #ff4757;
    --pf-loss-text: #ff8a8f;
    --pf-warn: #ff8a5c;
    max-width: 1360px;
    margin: 0 auto;
    /* Top pad clears the fixed navbar, like the other dashboards. */
    padding: 6.5rem var(--eq-space-4) var(--eq-space-16);
    color: var(--pf-text);
    font-size: var(--eq-text-md);
    line-height: var(--eq-leading-ui);
}
.pf.embedded { padding: 0; max-width: none; }
.pf ::selection { background: rgba(0, 178, 252, 0.35); color: #fff; }

.pf-head { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: var(--eq-space-4); margin-bottom: var(--eq-space-5); }
.pf-title { margin: 0; font: 700 var(--eq-text-3xl)/1.1 "Inter Tight", Inter, sans-serif; letter-spacing: -0.015em; text-wrap: balance; }
.pf.embedded .pf-title { font-size: var(--eq-text-2xl); }
.pf-sub { margin: var(--eq-space-2) 0 0; color: var(--pf-muted); max-width: 62ch; }
.pf-actions { display: flex; flex-wrap: wrap; align-items: center; gap: var(--eq-space-2); }
.pf-stamp { display: inline-flex; align-items: center; gap: 8px; padding-right: var(--eq-space-2); font: 500 var(--eq-text-xs)/1.4 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf-stamp .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--eq-accent); flex: none; }
.pf-stamp.stale { color: var(--pf-warn); }
.pf-stamp.stale .dot { background: var(--pf-warn); }

.pf-btn { appearance: none; display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 36px; padding: 0 14px; border-radius: 8px; border: 1px solid var(--eq-edge-strong); background: transparent; color: var(--pf-text); font: 600 var(--eq-text-sm)/1 Inter, sans-serif; cursor: pointer; white-space: nowrap; text-decoration: none; transition: background-color var(--eq-dur-fast) var(--eq-ease-out), border-color var(--eq-dur-fast) var(--eq-ease-out), color var(--eq-dur-fast) var(--eq-ease-out); }
.pf-btn:hover { background: rgba(237, 243, 248, 0.06); border-color: rgba(211, 223, 236, 0.42); }
.pf-btn.primary { background: var(--eq-accent); border-color: var(--eq-accent); color: var(--eq-accent-ink-on); }
.pf-btn.primary:hover { background: var(--eq-accent-strong); border-color: var(--eq-accent-strong); }
.pf-btn.execute { border-color: rgba(0, 178, 252, 0.6); color: var(--eq-accent-strong); }
.pf-btn.execute:hover { background: var(--eq-accent); border-color: var(--eq-accent); color: var(--eq-accent-ink-on); }
.pf-btn.danger { color: var(--pf-loss-text); border-color: rgba(255, 71, 87, 0.45); }
.pf-btn.danger:hover { background: rgba(255, 71, 87, 0.1); }
.pf-btn.ghost { border-color: transparent; color: var(--pf-muted); }
.pf-btn.ghost:hover { color: var(--pf-text); background: rgba(237, 243, 248, 0.06); }
.pf-btn.sm { min-height: 28px; padding: 0 10px; font-size: var(--eq-text-xs); }
.pf-btn:disabled { opacity: 0.5; cursor: not-allowed; }
.pf-btn.sm:has(> .eq-icon:only-child) { width: 28px; padding: 0; }
.pf-btn.sm:has(> .eq-icon:only-child) { width: 28px; padding: 0; }

.pf-kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(168px, 1fr)); border: 1px solid var(--eq-edge-strong); border-radius: 8px; background: var(--pf-raised); margin-bottom: var(--eq-space-4); overflow: hidden; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04); }
.pf-kpi { padding: 12px 16px; border-right: 1px solid var(--eq-edge); border-bottom: 1px solid var(--eq-edge); margin: 0 -1px -1px 0; min-width: 0; }
.pf-kpi .l { font: 600 var(--eq-text-2xs)/1.4 Inter, sans-serif; letter-spacing: var(--eq-tracking-label); text-transform: uppercase; color: var(--pf-muted); }
.pf-kpi .v { margin-top: 4px; font: 500 1.25rem/1.3 var(--pf-mono); font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.pf-kpi .m { margin-top: 2px; font: 400 var(--eq-text-xs)/1.4 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf .pos { color: var(--eq-gain); }
.pf .neg { color: var(--pf-loss); }
.pf .warn { color: var(--pf-warn); }
.pf .dim { color: var(--pf-muted); }

.pf-tabs { display: flex; gap: 4px; border-bottom: 1px solid var(--eq-edge); margin-bottom: var(--eq-space-4); overflow-x: auto; scrollbar-width: none; }
.pf-tabs::-webkit-scrollbar { display: none; }
.pf-tab { appearance: none; display: inline-flex; align-items: center; gap: 8px; margin-bottom: -1px; padding: 10px 12px; background: none; border: 0; border-bottom: 2px solid transparent; color: var(--pf-muted); font: 600 var(--eq-text-md)/1 Inter, sans-serif; cursor: pointer; white-space: nowrap; transition: color var(--eq-dur-fast) var(--eq-ease-out), border-color var(--eq-dur-fast) var(--eq-ease-out); }
.pf-tab:hover { color: var(--pf-text); }
.pf-tab[aria-selected="true"] { color: var(--pf-text); border-bottom-color: var(--eq-accent); }
.pf-tab .c { padding: 3px 7px; border-radius: 999px; background: rgba(237, 243, 248, 0.08); color: var(--pf-muted); font: 500 var(--eq-text-2xs)/1 var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-tab .c.warn { background: rgba(255, 107, 53, 0.14); color: var(--pf-warn); }

.pf-grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 12px; align-items: start; }
.pf-col { display: grid; gap: 12px; min-width: 0; }
.pf-stack { display: grid; gap: 12px; }
.pf-panel { background: var(--pf-raised); border: 1px solid var(--eq-edge-strong); border-radius: 8px; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.04); min-width: 0; }
.pf-panel-h { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px 12px; padding: 10px 12px; background: var(--pf-tertiary); border-bottom: 1px solid var(--eq-edge); border-radius: 8px 8px 0 0; }
.pf-panel-h h2 { margin: 0; font: 600 var(--eq-text-2xs)/1.4 Inter, sans-serif; letter-spacing: var(--eq-tracking-label); text-transform: uppercase; color: var(--pf-text); }
.pf-panel-h .meta { font: 400 var(--eq-text-xs)/1.4 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf-panel-b { padding: 12px; }
.pf-seg { display: inline-flex; border: 1px solid var(--eq-edge); border-radius: 8px; overflow: hidden; }
.pf-seg button { appearance: none; border: 0; background: none; color: var(--pf-muted); padding: 5px 10px; font: 600 var(--eq-text-xs)/1 Inter, sans-serif; cursor: pointer; }
.pf-seg button + button { border-left: 1px solid var(--eq-edge); }
.pf-seg button[aria-pressed="true"] { background: rgba(0, 178, 252, 0.12); color: #d2edff; }

.pf-scroll { overflow-x: auto; }
.pf-table { width: 100%; border-collapse: collapse; font-size: var(--eq-text-sm); }
.pf-table th { text-align: left; padding: 8px 12px; border-bottom: 1px solid var(--eq-edge); background: var(--pf-raised); color: var(--pf-muted); font: 600 var(--eq-text-2xs)/1.4 Inter, sans-serif; letter-spacing: var(--eq-tracking-label); text-transform: uppercase; white-space: nowrap; }
.pf-table td { padding: 8px 12px; border-bottom: 1px solid var(--eq-edge); white-space: nowrap; vertical-align: middle; }
.pf-table th.r, .pf-table td.r { text-align: right; }
.pf-table td.num { text-align: right; font-family: var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-table th:first-child, .pf-table td:first-child { position: sticky; left: 0; z-index: 1; background: var(--pf-raised); }
.pf-table tbody tr:hover td { background: #111922; }
.pf-table tbody tr.click { cursor: pointer; }
.pf-table tbody tr.muted td { color: var(--pf-muted); }
.pf-table tfoot td { border-bottom: 0; font-weight: 600; }
.pf-table .sort { appearance: none; background: none; border: 0; padding: 0; font: inherit; letter-spacing: inherit; text-transform: inherit; color: inherit; cursor: pointer; display: inline-flex; gap: 4px; align-items: center; }
.pf-table .sort:hover, .pf-table .sort.on { color: var(--pf-text); }
.pf-table td.wrap { white-space: normal; min-width: 220px; }
.pf-row-actions { display: inline-flex; gap: 4px; justify-content: flex-end; }
.pf-asset { display: flex; align-items: center; gap: 10px; font-weight: 600; }
.pf-cell-sub { display: block; font-size: var(--eq-text-xs); font-weight: 400; color: var(--pf-muted); }
.pf-w { display: flex; align-items: center; justify-content: flex-end; gap: 8px; min-width: 130px; font-family: var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-w .bar { flex: 0 0 64px; height: 6px; border-radius: 3px; background: rgba(237, 243, 248, 0.08); overflow: hidden; }
.pf-w .bar i { display: block; height: 100%; border-radius: 3px; background: rgba(237, 243, 248, 0.55); }
.pf-w.hot { color: var(--pf-warn); }
.pf-w.hot .bar i { background: var(--pf-warn); }

.pf-chip { display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px; border-radius: 999px; border: 1px solid var(--eq-edge); background: rgba(237, 243, 248, 0.04); color: var(--pf-text-2); font: 600 var(--eq-text-xs)/1.3 Inter, sans-serif; white-space: nowrap; }
.pf-chip.live { color: #d2edff; background: rgba(0, 178, 252, 0.08); border-color: rgba(0, 178, 252, 0.22); }
.pf-chip.warn { color: var(--pf-warn); background: rgba(255, 107, 53, 0.08); border-color: rgba(255, 107, 53, 0.3); }
.pf-chip.bad { color: var(--pf-loss-text); background: rgba(255, 71, 87, 0.08); border-color: rgba(255, 71, 87, 0.32); }
.pf-chip.good { color: var(--eq-gain-strong); background: rgba(63, 207, 155, 0.08); border-color: rgba(63, 207, 155, 0.28); }
.pf-chip.mono { font-family: var(--pf-mono); font-weight: 500; font-variant-numeric: tabular-nums; }

.pf-notice { display: flex; align-items: flex-start; gap: 12px; margin-bottom: 12px; padding: 10px 12px; border: 1px solid var(--eq-edge-strong); border-radius: 8px; background: var(--pf-raised); font-size: var(--eq-text-sm); }
.pf-notice > .eq-icon { flex: none; margin-top: 1px; }
.pf-notice.ok { border-color: rgba(63, 207, 155, 0.38); }
.pf-notice.ok > .eq-icon { color: var(--eq-gain); }
.pf-notice.warn { border-color: rgba(255, 107, 53, 0.42); }
.pf-notice.warn > .eq-icon { color: var(--pf-warn); }
.pf-notice.err { border-color: rgba(255, 71, 87, 0.48); }
.pf-notice.err > .eq-icon { color: var(--pf-loss); }
.pf-notice ul { margin: 6px 0 0; padding-left: 18px; color: var(--pf-muted); font-size: var(--eq-text-xs); }
.pf-notice .grow { flex: 1; min-width: 0; }

.pf-ins-item { display: grid; gap: 6px; padding: 12px; border-bottom: 1px solid var(--eq-edge); }
.pf-ins-item:last-child { border-bottom: 0; }
.pf-ins-item h3 { margin: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; font: 600 var(--eq-text-md)/1.35 Inter, sans-serif; }
.pf-ins-item p { margin: 0; color: var(--pf-muted); font-size: var(--eq-text-sm); line-height: 1.5; }
.pf-ins-item .pf-btn { justify-self: start; margin-top: 2px; }

.pf-form { display: grid; gap: 14px; }
.pf-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 12px; }
.pf-field { display: grid; gap: 6px; min-width: 0; align-content: start; }
.pf-field > span { font: 600 var(--eq-text-xs)/1.3 Inter, sans-serif; color: var(--pf-text-2); }
.pf-field small { color: var(--pf-muted); font-size: var(--eq-text-xs); line-height: 1.45; }
.pf-field small.err { color: var(--pf-loss-text); }
.pf-input, .pf-select { box-sizing: border-box; width: 100%; min-height: 38px; padding: 8px 12px; border: 1px solid var(--eq-edge); border-radius: 8px; background: var(--pf-ground); color: var(--pf-text); font: 400 var(--eq-text-md)/1.3 Inter, sans-serif; color-scheme: dark; transition: border-color var(--eq-dur-fast) var(--eq-ease-out); }
.pf-input.mono { font-family: var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-input::placeholder { color: #7d8b9a; }
.pf-input:hover, .pf-select:hover { border-color: var(--eq-edge-strong); }
.pf-input:focus, .pf-select:focus { border-color: var(--eq-accent); }
.pf-input[aria-invalid="true"] { border-color: rgba(255, 71, 87, 0.65); }
.pf-form-foot { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }

.pf-choice { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 8px; }
.pf-opt { appearance: none; text-align: left; display: grid; gap: 4px; padding: 12px 14px; border: 1px solid var(--eq-edge); border-radius: 8px; background: var(--pf-ground); color: var(--pf-text); cursor: pointer; font: inherit; transition: border-color var(--eq-dur-fast) var(--eq-ease-out), background-color var(--eq-dur-fast) var(--eq-ease-out); }
.pf-opt strong { display: flex; align-items: center; gap: 8px; font: 600 var(--eq-text-md)/1.3 Inter, sans-serif; }
.pf-opt strong .eq-icon { color: var(--eq-accent-strong); }
.pf-opt span { color: var(--pf-muted); font-size: var(--eq-text-sm); line-height: 1.45; }
.pf-opt:hover { border-color: var(--eq-edge-strong); }
.pf-opt[aria-pressed="true"] { border-color: var(--eq-accent); background: rgba(0, 178, 252, 0.06); }

.pf-note { display: flex; gap: 8px; color: var(--pf-muted); font-size: var(--eq-text-xs); line-height: 1.5; }
.pf-note .eq-icon { flex: none; color: var(--eq-accent-strong); margin-top: 1px; }
.pf-note.caution .eq-icon { color: var(--pf-warn); }

.pf-empty { display: grid; justify-items: start; gap: 16px; padding: 32px 24px; }
.pf-empty h2 { margin: 0; font: 700 var(--eq-text-xl)/1.25 "Inter Tight", Inter, sans-serif; letter-spacing: -0.01em; text-wrap: balance; }
.pf-empty p { margin: 0; max-width: 60ch; color: var(--pf-muted); line-height: 1.55; }
.pf-facts { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; }
.pf-facts li { display: flex; gap: 10px; font-size: var(--eq-text-sm); color: var(--pf-text-2); }
.pf-facts .eq-icon { flex: none; margin-top: 2px; color: var(--eq-accent-strong); }
.pf-empty-sm { padding: 20px 12px; color: var(--pf-muted); font-size: var(--eq-text-sm); line-height: 1.5; }
.pf-empty-sm .pf-btn { margin-top: 10px; }

.pf-skel { height: 14px; border-radius: 4px; background: linear-gradient(90deg, rgba(237, 243, 248, 0.05), rgba(237, 243, 248, 0.11), rgba(237, 243, 248, 0.05)); background-size: 200% 100%; animation: pf-shimmer 1.4s linear infinite; }
@keyframes pf-shimmer { to { background-position: -200% 0; } }

.pf-toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; padding: 10px 12px; border-bottom: 1px solid var(--eq-edge); }
.pf-toolbar .pf-input, .pf-toolbar .pf-select { width: auto; min-height: 32px; padding: 5px 10px; font-size: var(--eq-text-sm); }
.pf-toolbar .pf-input { flex: 1 1 180px; max-width: 300px; }
.pf-check { display: inline-flex; align-items: center; gap: 6px; color: var(--pf-text-2); font-size: var(--eq-text-sm); cursor: pointer; }
.pf-check input { accent-color: var(--eq-accent); width: 15px; height: 15px; }

.pf-targets { display: grid; gap: 8px; }
.pf-target { display: grid; grid-template-columns: minmax(0, 1fr) 132px auto; gap: 8px; align-items: center; }
.pf-sum { font: 500 var(--eq-text-sm)/1.4 var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-chiprow { display: flex; flex-wrap: wrap; gap: 6px; }
.pf-kv { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px 16px; }
.pf-kv div { min-width: 0; }
.pf-kv dt { font: 600 var(--eq-text-2xs)/1.4 Inter, sans-serif; letter-spacing: var(--eq-tracking-label); text-transform: uppercase; color: var(--pf-muted); }
.pf-kv dd { margin: 2px 0 0; font: 500 var(--eq-text-sm)/1.4 var(--pf-mono); font-variant-numeric: tabular-nums; }
.pf-confirm { display: grid; gap: 10px; padding: 12px; border: 1px solid rgba(255, 107, 53, 0.42); border-radius: 8px; background: rgba(255, 107, 53, 0.06); }
.pf-confirm p { margin: 0; font-size: var(--eq-text-sm); line-height: 1.5; }
.pf-plan + .pf-plan { margin-top: 12px; }
.pf-plan .pf-panel-b { display: grid; gap: 12px; }

.pf-models { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; align-items: stretch; }
.pf-model { display: flex; flex-direction: column; }
.pf-model .pf-panel-b { display: grid; gap: 12px; align-content: start; flex: 1; }
.pf-model-for { margin: 0; color: var(--pf-text-2); font-size: var(--eq-text-sm); line-height: 1.5; max-width: 60ch; }
.pf-mix { display: flex; height: 10px; border-radius: 999px; overflow: hidden; background: var(--pf-tertiary); }
.pf-mix i { display: block; height: 100%; }
.pf-mix i + i { box-shadow: inset 2px 0 0 var(--pf-raised); }
.pf-legend { display: flex; flex-wrap: wrap; gap: 6px 14px; margin: 0; padding: 0; list-style: none; font: 500 var(--eq-text-xs)/1.3 var(--pf-mono); font-variant-numeric: tabular-nums; color: var(--pf-text-2); }
.pf-legend li { display: inline-flex; align-items: center; gap: 6px; }
.pf-legend .sw { width: 9px; height: 9px; border-radius: 2px; flex: none; }
.pf-model .pf-table { font-size: var(--eq-text-xs); }
.pf-model-foot { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding: 10px 12px; border-top: 1px solid var(--eq-edge); }
.pf-model-foot .meta { font: 400 var(--eq-text-xs)/1.4 var(--pf-mono); color: var(--pf-muted); }

.pf-lab { display: grid; gap: 14px; }
.pf-lab-controls { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 10px 12px; }
.pf-lab-h { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: 4px 12px; margin: 6px 0 0; padding-top: 12px; border-top: 1px solid var(--eq-edge); font: 600 var(--eq-text-sm)/1.3 Inter, sans-serif; color: var(--pf-text); }
.pf-lab-h .meta { font: 400 var(--eq-text-xs)/1.4 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf-lab-note { margin: 0; color: var(--pf-muted); font-size: var(--eq-text-xs); line-height: 1.5; max-width: 80ch; }
.pf-sw { display: inline-block; width: 9px; height: 9px; margin-right: 8px; border-radius: 2px; vertical-align: 0; }
.pf-sort { appearance: none; border: 0; background: none; padding: 0; color: inherit; font: inherit; text-transform: inherit; letter-spacing: inherit; cursor: pointer; text-decoration: underline dotted rgba(237, 243, 248, 0.25); text-underline-offset: 3px; }
.pf-sort:hover, .pf-sort.on { color: var(--pf-text); }
.pf-sort.on::after { content: " ↓"; }
.pf-range-h { min-width: 180px; }
.pf-range-c { min-width: 180px; }
.pf-range { position: relative; height: 12px; margin-bottom: 3px; }
.pf-range i { position: absolute; top: 0; display: block; }
.pf-range .bar { top: 3px; height: 6px; border-radius: 3px; }
.pf-range .mid { width: 2px; height: 12px; margin-left: -1px; background: var(--pf-text); box-shadow: 0 0 0 2px var(--pf-raised); }
.pf-range .start { width: 1px; height: 12px; background: var(--pf-muted); opacity: 0.6; }
.pf-range-v { font: 400 var(--eq-text-2xs)/1.3 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf-chart { display: grid; grid-template-columns: 44px minmax(0, 1fr); grid-template-rows: 220px auto; gap: 4px 6px; }
.pf-chart-y { position: relative; }
.pf-chart-y span { position: absolute; right: 0; transform: translateY(-50%); font: 400 var(--eq-text-2xs)/1 var(--pf-mono); color: var(--pf-muted); font-variant-numeric: tabular-nums; }
.pf-chart-plot { position: relative; min-width: 0; }
.pf-chart-plot svg { display: block; width: 100%; height: 100%; overflow: visible; }
.pf-chart-plot .grid { stroke: rgba(237, 243, 248, 0.07); stroke-width: 1; vector-effect: non-scaling-stroke; }
.pf-chart-plot .base { stroke: rgba(237, 243, 248, 0.28); stroke-width: 1; stroke-dasharray: 3 3; vector-effect: non-scaling-stroke; }
.pf-chart-plot .cross { stroke: rgba(237, 243, 248, 0.45); stroke-width: 1; vector-effect: non-scaling-stroke; }
.pf-chart-plot .hit { fill: transparent; }
.pf-chart-x { grid-column: 2; display: flex; justify-content: space-between; font: 400 var(--eq-text-2xs)/1 var(--pf-mono); color: var(--pf-muted); }
.pf-tip { position: absolute; top: 6px; margin-left: 10px; min-width: 190px; padding: 8px 10px; border: 1px solid var(--eq-edge-strong); border-radius: 8px; background: var(--pf-tertiary); box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4); pointer-events: none; font-size: var(--eq-text-xs); z-index: 2; }
.pf-tip.left { transform: translateX(-100%); margin-left: -10px; }
.pf-tip strong { display: block; margin-bottom: 4px; font: 600 var(--eq-text-2xs)/1.4 var(--pf-mono); color: var(--pf-text-2); }
.pf-tip .row { display: grid; grid-template-columns: 9px minmax(0, 1fr) auto; align-items: center; gap: 8px; line-height: 1.6; }
.pf-tip .sw { width: 9px; height: 9px; border-radius: 2px; }
.pf-tip .l { color: var(--pf-text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.pf-tip .v { font-family: var(--pf-mono); color: var(--pf-text); font-variant-numeric: tabular-nums; }

@media (max-width: 1100px) { .pf-grid, .pf-models { grid-template-columns: minmax(0, 1fr); } }
@media (max-width: 640px) {
    .pf { padding: 5.5rem var(--eq-space-4) var(--eq-space-12); }
    .pf-title { font-size: var(--eq-text-2xl); }
    .pf-actions { width: 100%; }
    .pf-actions .pf-btn { flex: 1 1 auto; }
    .pf-stamp { width: 100%; }
    .pf-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .pf-kpi .v { font-size: 1.05rem; }
    .pf-target { grid-template-columns: minmax(0, 1fr) 96px auto; }
}
@media (pointer: coarse) {
    .pf-btn, .pf-btn.sm, .pf-tab, .pf-input, .pf-select, .pf-toolbar .pf-input, .pf-toolbar .pf-select { min-height: 44px; }
    .pf-btn.sm:has(> .eq-icon:only-child) { width: 44px; }
    .pf-btn.sm:has(> .eq-icon:only-child) { width: 44px; }
}
@media (prefers-reduced-motion: reduce) {
    .pf-skel { animation: none; }
    .pf-btn, .pf-tab, .pf-input, .pf-select, .pf-opt { transition: none; }
}
"#;

// ───────────────────────────── shared state ──────────────────────────────────

#[derive(Clone, Default, PartialEq)]
struct PfData {
    summary: Value,
    holdings: Vec<Value>,
    sources: Vec<Value>,
    onchain: Vec<Value>,
    opportunities: Vec<Value>,
    plans: Vec<Value>,
    bots: Vec<Value>,
}

#[derive(Clone, PartialEq)]
enum Load {
    Loading,
    Ready,
    SignedOut,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Ok,
    Warn,
    Err,
}

#[derive(Clone, PartialEq)]
struct Notice {
    tone: Tone,
    text: String,
    details: Vec<String>,
}

/// Everything the sub-panels share, handed down through context so a row
/// action can refresh the page or open another tab without prop plumbing.
#[derive(Clone, Copy)]
struct Pf {
    lang: Language,
    data: Signal<PfData>,
    reload: Signal<u32>,
    notice: Signal<Option<Notice>>,
    view: Signal<&'static str>,
    /// `Some("cex" | "defi")` while the add-connection form is open.
    add_open: Signal<Option<&'static str>>,
    holdings_query: Signal<String>,
    sim_from: Signal<String>,
    /// Model-portfolio id the rebalance form should start from, set by
    /// "Use as rebalance plan" and cleared when that form closes.
    plan_seed: Signal<Option<&'static str>>,
    /// Which comparison the model lab shows; DeFi cards switch it.
    lab_set: Signal<lab::Set>,
}

impl Pf {
    fn refresh(mut self) {
        let next = *self.reload.peek() + 1;
        self.reload.set(next);
    }
    fn say(mut self, tone: Tone, text: impl Into<String>, details: Vec<String>) {
        self.notice.set(Some(Notice { tone, text: text.into(), details }));
    }
}

// ───────────────────────────── value helpers ─────────────────────────────────

fn as_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(as_num)
}

fn numz(v: &Value, key: &str) -> f64 {
    num(v, key).unwrap_or(0.0)
}

fn st<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn opt_st(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn into_list(v: Value) -> Vec<Value> {
    match v {
        Value::Array(rows) => rows,
        Value::Object(ref map) => ["bots", "items", "data", "opportunities"]
            .iter()
            .find_map(|k| map.get(*k).and_then(|x| x.as_array()).cloned())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn tf(lang: Language, key: &'static str, args: &[(&str, String)]) -> String {
    let mut out = t(lang, key).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

// ─────────────────────────── number formatting ───────────────────────────────

/// Fixed-point with the locale's separators: 1,234.56 in English and
/// 1.234,56 in Portuguese and Spanish.
fn fixed(lang: Language, x: f64, dp: usize) -> String {
    let (thousands, decimal) = match lang {
        Language::EnUs => (',', '.'),
        _ => ('.', ','),
    };
    let raw = format!("{:.*}", dp, x.abs());
    let (int_part, frac_part) = raw.split_once('.').unwrap_or((raw.as_str(), ""));
    let mut grouped = String::new();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i) % 3 == 0 {
            grouped.push(thousands);
        }
        grouped.push(ch);
    }
    let mut out = String::new();
    if x < 0.0 && raw.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('\u{2212}');
    }
    out.push_str(&grouped);
    if !frac_part.is_empty() {
        out.push(decimal);
        out.push_str(frac_part);
    }
    out
}

fn usd(lang: Language, x: f64) -> String {
    let prefix = if lang == Language::EnUs { "$" } else { "US$ " };
    let body = fixed(lang, x.abs(), 2);
    if x < 0.0 && x.abs() >= 0.005 {
        format!("\u{2212}{prefix}{body}")
    } else {
        format!("{prefix}{body}")
    }
}

fn usd_signed(lang: Language, x: f64) -> String {
    if x >= 0.005 {
        format!("+{}", usd(lang, x))
    } else {
        usd(lang, x)
    }
}

fn pct(lang: Language, x: f64, dp: usize) -> String {
    format!("{}%", fixed(lang, x, dp))
}

fn pct_signed(lang: Language, x: f64) -> String {
    if x >= 0.005 {
        format!("+{}", pct(lang, x, 2))
    } else {
        pct(lang, x, 2)
    }
}

fn qty(lang: Language, x: f64) -> String {
    let a = x.abs();
    let dp = if a >= 1000.0 { 2 } else if a >= 1.0 { 4 } else { 8 };
    let s = fixed(lang, x, dp);
    let dec = if lang == Language::EnUs { '.' } else { ',' };
    if s.contains(dec) {
        s.trim_end_matches('0').trim_end_matches(dec).to_string()
    } else {
        s
    }
}

fn sign_class(x: f64) -> &'static str {
    if x >= 0.005 {
        "pos"
    } else if x <= -0.005 {
        "neg"
    } else {
        "dim"
    }
}

// ───────────────────────────────── time ──────────────────────────────────────

fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0.0
    }
}

/// Accepts epoch milliseconds (holdings) or an RFC 3339 string (sources).
fn ts_ms(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|ms| *ms > 0.0),
        Value::String(_s) => {
            #[cfg(target_arch = "wasm32")]
            {
                let parsed = js_sys::Date::parse(_s);
                (!parsed.is_nan()).then_some(parsed)
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                None
            }
        }
        _ => None,
    }
}

fn ago(lang: Language, ms: Option<f64>) -> String {
    let Some(ms) = ms else { return t(lang, "pf.time.never").to_string() };
    let now = now_ms();
    if now <= 0.0 {
        return "—".to_string();
    }
    let secs = ((now - ms) / 1000.0).max(0.0);
    if secs < 60.0 {
        t(lang, "pf.time.now").to_string()
    } else if secs < 3600.0 {
        tf(lang, "pf.time.min", &[("n", format!("{}", (secs / 60.0) as i64))])
    } else if secs < 86_400.0 {
        tf(lang, "pf.time.hour", &[("n", format!("{}", (secs / 3600.0) as i64))])
    } else {
        tf(lang, "pf.time.day", &[("n", format!("{}", (secs / 86_400.0) as i64))])
    }
}

fn is_stale(ms: Option<f64>) -> bool {
    let now = now_ms();
    match ms {
        Some(ms) if now > 0.0 => now - ms > 30.0 * 60.0 * 1000.0,
        Some(_) => false,
        None => true,
    }
}

// ─────────────────────────── venues & sources ────────────────────────────────

/// Exchanges the sync path can read today. OKX, KuCoin and Coinbase need an
/// API passphrase, which `portfolio_sources` cannot store yet, so the bot skips
/// them with an error; the form lists them disabled instead of letting a user
/// save a connection that will never sync.
const EXCHANGES: &[(&str, &str, bool)] = &[
    ("binance_spot", "Binance (Spot)", true),
    ("binance_futures", "Binance (Futures)", true),
    ("bybit", "Bybit", true),
    ("kraken", "Kraken", true),
    ("mexc", "MEXC", true),
    ("coinex", "CoinEx", true),
    ("coinw", "CoinW", true),
    ("okx", "OKX", false),
    ("kucoin", "KuCoin", false),
    ("coinbase", "Coinbase", false),
];

const CHAINS: &[(&str, &str)] = &[
    ("ethereum", "Ethereum"),
    ("arbitrum", "Arbitrum"),
    ("base", "Base"),
    ("optimism", "Optimism"),
    ("polygon", "Polygon"),
    ("bsc", "BNB Chain"),
];

const PROTOCOLS: &[(&str, &str)] = &[
    ("all", ""),
    ("aave", "Aave"),
    ("spark", "Spark"),
    ("compound", "Compound"),
    ("venus", "Venus"),
    ("uniswap", "Uniswap V3"),
    ("sushi", "SushiSwap LP"),
    ("pancake", "PancakeSwap LP"),
    ("quickswap", "QuickSwap LP"),
];

fn venue_label(raw: &str) -> String {
    let key = raw.trim().to_ascii_lowercase();
    if let Some((_, label, _)) = EXCHANGES.iter().find(|(k, _, _)| *k == key) {
        return label.to_string();
    }
    if let Some((_, label)) = CHAINS.iter().find(|(k, _)| *k == key) {
        return label.to_string();
    }
    if let Some((_, label)) = PROTOCOLS.iter().find(|(k, l)| *k == key && !l.is_empty()) {
        return label.to_string();
    }
    let mut chars = key.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => "—".to_string(),
    }
}

fn is_defi_source(src: &Value) -> bool {
    st(src, "source_type").to_ascii_lowercase().contains("defi")
        || (opt_st(src, "wallet_address").is_some() && opt_st(src, "protocol_name").is_some())
}

fn source_type_label(lang: Language, raw: &str) -> String {
    match raw.to_ascii_lowercase().as_str() {
        "cex" | "exchange" => t(lang, "pf.type.cex").to_string(),
        r if r.contains("defi") || r.contains("onchain") => t(lang, "pf.type.defi").to_string(),
        _ => venue_label(raw),
    }
}

fn holding_venue(h: &Value) -> String {
    opt_st(h, "exchange_name")
        .or_else(|| opt_st(h, "protocol_name"))
        .or_else(|| opt_st(h, "chain"))
        .map(|v| venue_label(&v))
        .unwrap_or_else(|| "—".to_string())
}

fn short_addr(addr: &str) -> String {
    if addr.len() > 12 {
        format!("{}…{}", &addr[..6], &addr[addr.len() - 4..])
    } else {
        addr.to_string()
    }
}


fn slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(40).collect()
}

fn is_evm_address(addr: &str) -> bool {
    let a = addr.trim();
    a.len() == 42 && a.starts_with("0x") && a[2..].chars().all(|c| c.is_ascii_hexdigit())
}

fn active_onchain(rows: &[Value]) -> impl Iterator<Item = &Value> {
    rows.iter().filter(|r| {
        let status = st(r, "status").to_ascii_lowercase();
        status.is_empty() || status == "active" || status == "open"
    })
}

fn onchain_value(r: &Value) -> f64 {
    // Same basis as the summary's total: current value, rewards shown separately.
    num(r, "current_value_usd").unwrap_or(0.0)
}

// ─────────────────────────────── aggregation ─────────────────────────────────

#[derive(Clone, PartialEq)]
struct AssetRow {
    symbol: String,
    quantity: f64,
    value: f64,
    /// `None` when no contributing position has a cost basis (exchange
    /// balances), so the table shows "—" instead of a false zero.
    pnl: Option<f64>,
    venues: Vec<String>,
}

/// Collapse holdings (and active DeFi positions) to one row per asset, sorted
/// by value. `include_defi` is false for the simulator, which can only move
/// exchange balances.
fn by_asset(data: &PfData, include_defi: bool) -> (Vec<AssetRow>, f64) {
    let mut map: BTreeMap<String, AssetRow> = BTreeMap::new();
    let mut add = |symbol: &str, q: f64, v: f64, pnl: Option<f64>, venue: String| {
        let key = symbol.trim().to_uppercase();
        if key.is_empty() {
            return;
        }
        let row = map.entry(key.clone()).or_insert_with(|| AssetRow {
            symbol: key,
            quantity: 0.0,
            value: 0.0,
            pnl: None,
            venues: Vec::new(),
        });
        row.quantity += q;
        row.value += v;
        if let Some(p) = pnl {
            row.pnl = Some(row.pnl.unwrap_or(0.0) + p);
        }
        if !row.venues.contains(&venue) {
            row.venues.push(venue);
        }
    };
    for h in &data.holdings {
        let has_cost = num(h, "average_buy_price").is_some_and(|p| p > 0.0);
        let pnl = has_cost.then(|| numz(h, "unrealized_pnl"));
        add(st(h, "symbol"), numz(h, "quantity"), numz(h, "total_value_usd"), pnl, holding_venue(h));
    }
    if include_defi {
        for r in active_onchain(&data.onchain) {
            let yield_usd = r.get("metrics").and_then(|m| num(m, "yield_usd")).unwrap_or(0.0);
            add(st(r, "asset_symbol"), numz(r, "amount"), onchain_value(r), Some(yield_usd), venue_label(st(r, "protocol_name")));
        }
    }
    let mut rows: Vec<AssetRow> = map.into_values().filter(|r| r.value.abs() >= 0.005).collect();
    rows.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    let total = rows.iter().map(|r| r.value).sum();
    (rows, total)
}

fn source_value(data: &PfData, src: &Value) -> (f64, usize) {
    let id = st(src, "source_id");
    let mut value = 0.0;
    let mut count = 0;
    for h in data.holdings.iter().filter(|h| st(h, "source_id") == id) {
        value += numz(h, "total_value_usd");
        count += 1;
    }
    if let Some(wallet) = opt_st(src, "wallet_address") {
        for r in active_onchain(&data.onchain).filter(|r| st(r, "wallet_address").eq_ignore_ascii_case(&wallet)) {
            value += onchain_value(r);
            count += 1;
        }
    }
    (value, count)
}

fn last_sync_ms(data: &PfData) -> Option<f64> {
    data.sources.iter().filter_map(|s| ts_ms(s.get("last_synced_at"))).fold(None, |acc, ms| Some(acc.map_or(ms, |a: f64| a.max(ms))))
}

// ──────────────────────────────── requests ───────────────────────────────────

fn friendly_error(lang: Language, raw: &str) -> String {
    let r = raw.trim();
    if r.contains("HTTP 401") || r.contains("HTTP 403") {
        t(lang, "pf.err.auth").to_string()
    } else if r.contains("HTTP 400") || r.contains("HTTP 422") {
        t(lang, "pf.err.invalid").to_string()
    } else if r.contains("HTTP 404") {
        t(lang, "pf.err.not_found").to_string()
    } else if r.contains("HTTP 5") {
        t(lang, "pf.err.server").to_string()
    } else if r == "Request failed" || r.is_empty() {
        t(lang, "pf.err.network").to_string()
    } else {
        r.to_string()
    }
}

async fn call(method: &str, url: &str, body: Option<Value>) -> Result<Value, String> {
    let text = rest_text(method, url, body.map(|b| b.to_string())).await?;
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

async fn load_all(lang: Language, mut data: Signal<PfData>, mut load: Signal<Load>) {
    let (summary, holdings, sources, onchain, opportunities, plans, bots) = futures::join!(
        rest_json::<Value>("GET", "/api/portfolio", None),
        rest_json::<Value>("GET", "/api/portfolio/holdings", None),
        rest_json::<Value>("GET", "/api/portfolio/sources", None),
        rest_json::<Value>("GET", "/api/portfolio/onchain/investments", None),
        rest_json::<Value>("GET", "/api/portfolio/opportunities", None),
        rest_json::<Value>("GET", "/api/rebalance", None),
        rest_json::<Value>("GET", "/api/bots", None),
    );
    let summary = match summary {
        Ok(v) => v,
        Err(err) if err.contains("HTTP 401") || err.contains("HTTP 403") => {
            load.set(Load::SignedOut);
            return;
        }
        Err(err) => {
            load.set(Load::Failed(friendly_error(lang, &err)));
            return;
        }
    };
    data.set(PfData {
        summary,
        holdings: holdings.map(into_list).unwrap_or_default(),
        sources: sources.map(into_list).unwrap_or_default(),
        onchain: onchain.map(into_list).unwrap_or_default(),
        opportunities: opportunities.map(into_list).unwrap_or_default(),
        plans: plans.map(into_list).unwrap_or_default(),
        bots: bots.map(into_list).unwrap_or_default(),
    });
    load.set(Load::Ready);
}

/// Report a `SyncResponse` as a notice: success, or the per-source errors.
fn report_sync(pf: Pf, headline: String, resp: &Value) {
    let errors: Vec<String> = resp
        .get("errors")
        .and_then(|e| e.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if errors.is_empty() {
        pf.say(Tone::Ok, headline, Vec::new());
    } else {
        pf.say(Tone::Warn, t(pf.lang, "pf.sync.partial"), errors);
    }
}

// ───────────────────────────────── page ──────────────────────────────────────

#[component]
pub fn PortfolioPage(lang: Language, view: String) -> Element {
    let seo = portfolio_seo(lang);
    use_effect(move || apply_seo(&seo));
    rsx! { PortfolioWorkspace { lang, embedded: false, initial_view: view } }
}

#[component]
pub fn PortfolioWorkspace(lang: Language, embedded: bool, #[props(default)] initial_view: String) -> Element {
    let data = use_signal(PfData::default);
    let load = use_signal(|| Load::Loading);
    let reload = use_signal(|| 0u32);
    let notice = use_signal(|| None::<Notice>);
    let mut view = use_signal(|| match initial_view.as_str() {
        "holdings" => "holdings",
        "connections" | "sources" => "connections",
        "defi" => "defi",
        "rebalance" => "rebalance",
        "models" => "models",
        _ => "overview",
    });
    let add_open = use_signal(|| None::<&'static str>);
    let holdings_query = use_signal(String::new);
    let sim_from = use_signal(String::new);
    let plan_seed = use_signal(|| None::<&'static str>);
    let lab_set = use_signal(|| lab::Set::Models);
    let mut syncing = use_signal(|| false);

    let pf = use_context_provider(|| Pf {
        lang,
        data,
        reload,
        notice,
        view,
        add_open,
        holdings_query,
        sim_from,
        plan_seed,
        lab_set,
    });

    use_effect(move || {
        let _ = reload();
        spawn(load_all(lang, data, load));
    });

    let sync_all = move |_| {
        if *syncing.peek() {
            return;
        }
        syncing.set(true);
        spawn(async move {
            match call("POST", "/api/portfolio/sync", None).await {
                Ok(resp) => {
                    let n = resp.get("synced_sources").and_then(|x| x.as_i64()).unwrap_or(0);
                    report_sync(pf, tf(lang, "pf.sync.done", &[("n", n.to_string())]), &resp);
                }
                Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
            }
            syncing.set(false);
            pf.refresh();
        });
    };

    let open_add = move |_| {
        let mut add_open = pf.add_open;
        let mut view = pf.view;
        add_open.set(Some("cex"));
        view.set("connections");
    };

    let state = load.read().clone();
    let d = data.read();
    let has_sources = !d.sources.is_empty();
    let last = last_sync_ms(&d);
    let stale = has_sources && is_stale(last);
    let stamp = if has_sources {
        tf(
            lang,
            if d.sources.len() == 1 { "pf.stamp.one" } else { "pf.stamp.many" },
            &[("ago", ago(lang, last)), ("n", d.sources.len().to_string())],
        )
    } else {
        String::new()
    };
    let shell_class = if embedded { "pf embedded" } else { "pf" };
    let spin_class = if *syncing.read() { "is-spinning".to_string() } else { String::new() };

    let body = match state {
        Load::Loading => rsx! { LoadingSkeleton {} },
        Load::SignedOut => rsx! {
            div { class: "pf-panel",
                div { class: "pf-empty",
                    h2 { { t(lang, "pf.signed_out.title") } }
                    p { { t(lang, "pf.signed_out.body") } }
                    Link { class: "pf-btn primary", to: Route::LoginRoute { lang }, { t(lang, "pf.signed_out.cta") } }
                }
            }
        },
        Load::Failed(msg) => rsx! {
            div { class: "pf-notice err", role: "alert",
                Icon { name: "alert", size: 14 }
                div { class: "grow",
                    strong { { t(lang, "pf.err.load") } }
                    div { class: "dim", "{msg}" }
                }
                button { r#type: "button", class: "pf-btn sm", onclick: move |_| pf.refresh(), { t(lang, "pf.action.retry") } }
            }
        },
        Load::Ready => {
            let v = *view.read();
            let n_hold = d.holdings.iter().filter(|h| !h.get("hidden").and_then(|x| x.as_bool()).unwrap_or(false)).count();
            let n_src = d.sources.len();
            let n_defi = active_onchain(&d.onchain).count();
            let near_liq = active_onchain(&d.onchain)
                .filter(|r| r.get("metrics").and_then(|m| m.get("is_near_liquidation")).and_then(|x| x.as_bool()).unwrap_or(false))
                .count();
            let n_plans = d.plans.len();
            let tabs: [(&'static str, &'static str, usize, bool); 6] = [
                ("overview", "pf.tab.overview", 0, false),
                ("holdings", "pf.tab.holdings", n_hold, false),
                ("connections", "pf.tab.connections", n_src, false),
                ("defi", "pf.tab.defi", if near_liq > 0 { near_liq } else { n_defi }, near_liq > 0),
                ("models", "pf.tab.models", 0, false),
                ("rebalance", "pf.tab.rebalance", n_plans, false),
            ];
            // Model portfolios need no connection to browse, so they skip onboarding.
            let panel = if !has_sources && d.holdings.is_empty() && d.onchain.is_empty() && v != "connections" && v != "models" {
                rsx! { Onboarding {} }
            } else {
                match v {
                    "holdings" => rsx! { HoldingsView {} },
                    "connections" => rsx! { ConnectionsView {} },
                    "defi" => rsx! { DefiView {} },
                    "rebalance" => rsx! { RebalanceView {} },
                    "models" => rsx! { ModelsView {} },
                    _ => rsx! { OverviewView {} },
                }
            };
            rsx! {
                KpiStrip {}
                div { class: "pf-tabs", role: "tablist", "aria-label": t(lang, "pf.title"),
                    for (key, label, count, alert) in tabs {
                        button {
                            key: "{key}",
                            r#type: "button",
                            role: "tab",
                            class: "pf-tab",
                            "aria-selected": if v == key { "true" } else { "false" },
                            onclick: move |_| view.set(key),
                            { t(lang, label) }
                            if count > 0 {
                                span { class: if alert { "c warn" } else { "c" }, "{count}" }
                            }
                        }
                    }
                }
                {panel}
            }
        }
    };
    drop(d);

    rsx! {
        style { {PAGE_CSS} }
        div { class: shell_class,
            div { class: "pf-head",
                div {
                    if embedded {
                        h2 { class: "pf-title", { t(lang, "pf.title") } }
                    } else {
                        h1 { class: "pf-title", { t(lang, "pf.title") } }
                    }
                    p { class: "pf-sub", { t(lang, "pf.subtitle") } }
                }
                if *load.read() == Load::Ready {
                    div { class: "pf-actions",
                        if has_sources {
                            span { class: if stale { "pf-stamp stale" } else { "pf-stamp" },
                                span { class: "dot", "aria-hidden": "true" }
                                "{stamp}"
                            }
                        }
                        button { r#type: "button", class: "pf-btn", onclick: open_add,
                            Icon { name: "plus", size: 14 }
                            { t(lang, "pf.action.add_connection") }
                        }
                        if has_sources {
                            button {
                                r#type: "button",
                                class: "pf-btn primary",
                                disabled: *syncing.read(),
                                "aria-busy": if *syncing.read() { "true" } else { "false" },
                                onclick: sync_all,
                                Icon { name: "refresh", size: 14, class: spin_class }
                                if *syncing.read() { { t(lang, "pf.action.syncing") } } else { { t(lang, "pf.action.sync_all") } }
                            }
                        }
                    }
                }
            }
            NoticeBar {}
            {body}
        }
    }
}

#[component]
fn NoticeBar() -> Element {
    let pf = use_context::<Pf>();
    let mut notice = pf.notice;
    let Some(n) = notice.read().clone() else { return rsx! {} };
    let (class, icon) = match n.tone {
        Tone::Ok => ("pf-notice ok", "check-circle"),
        Tone::Warn => ("pf-notice warn", "alert"),
        Tone::Err => ("pf-notice err", "x-circle"),
    };
    rsx! {
        div { class, role: if n.tone == Tone::Err { "alert" } else { "status" },
            Icon { name: icon, size: 16 }
            div { class: "grow",
                div { "{n.text}" }
                if !n.details.is_empty() {
                    ul {
                        for d in n.details.iter() { li { "{d}" } }
                    }
                }
            }
            button { r#type: "button", class: "pf-btn ghost sm", "aria-label": t(pf.lang, "pf.action.dismiss"), onclick: move |_| notice.set(None),
                Icon { name: "x", size: 14 }
            }
        }
    }
}

#[component]
fn LoadingSkeleton() -> Element {
    rsx! {
        div { class: "pf-kpis", "aria-hidden": "true",
            for i in 0..6 {
                div { key: "{i}", class: "pf-kpi",
                    div { class: "pf-skel", style: "width: 60%; height: 10px;" }
                    div { class: "pf-skel", style: "width: 80%; height: 20px; margin-top: 8px;" }
                }
            }
        }
        div { class: "pf-panel", "aria-busy": "true",
            div { class: "pf-panel-h", div { class: "pf-skel", style: "width: 140px; height: 10px;" } }
            div { class: "pf-panel-b", style: "display: grid; gap: 14px;",
                for i in 0..6 {
                    div { key: "{i}", class: "pf-skel", style: "width: 100%;" }
                }
            }
        }
    }
}

// ─────────────────────────────── KPI strip ───────────────────────────────────

#[component]
fn KpiStrip() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let d = pf.data.read();
    let s = &d.summary;
    let total = numz(s, "total_value_usd");
    let unreal = numz(s, "total_unrealized_pnl");
    let realized = numz(s, "total_realized_pnl");
    let pnl_pct = numz(s, "total_pnl_percentage");
    let complete = s.get("pnl_is_complete").and_then(|x| x.as_bool()).unwrap_or(true);
    let (assets, asset_total) = by_asset(&d, true);
    let top = assets.first().cloned();
    let top_w = top.as_ref().map(|r| if asset_total > 0.0 { r.value / asset_total * 100.0 } else { 0.0 }).unwrap_or(0.0);
    let oc = s.get("on_chain_investments").cloned().unwrap_or(Value::Null);
    let defi_value = numz(&oc, "total_current_value_usd");
    let defi_yield = numz(&oc, "total_yield_usd");
    let risk = oc.get("risk").cloned().unwrap_or(Value::Null);
    let near_liq = risk.get("near_liquidation_positions").and_then(|x| x.as_i64()).unwrap_or(0);
    let holdings_n = s.get("holdings_count").and_then(|x| x.as_i64()).unwrap_or(d.holdings.len() as i64);
    let assets_n = assets.len();

    rsx! {
        div { class: "pf-kpis",
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.total") } }
                div { class: "v", "{usd(lang, total)}" }
                div { class: "m", { tf(lang, "pf.kpi.assets_holdings", &[("a", assets_n.to_string()), ("h", holdings_n.to_string())]) } }
            }
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.unrealized") } }
                div { class: "v {sign_class(unreal)}", "{usd_signed(lang, unreal)}" }
                div { class: if complete { "m" } else { "m warn" },
                    if complete { { t(lang, "pf.kpi.cost_basis") } } else { { t(lang, "pf.kpi.partial") } }
                }
            }
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.realized") } }
                div { class: "v {sign_class(realized)}", "{usd_signed(lang, realized)}" }
                div { class: "m", { t(lang, "pf.kpi.closed") } }
            }
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.pnl_pct") } }
                div { class: "v {sign_class(pnl_pct)}", "{pct_signed(lang, pnl_pct)}" }
                div { class: "m", { t(lang, "pf.kpi.of_value") } }
            }
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.largest") } }
                if let Some(top) = top {
                    div { class: if top_w >= 40.0 { "v warn" } else { "v" }, "{top.symbol} · {pct(lang, top_w, 1)}" }
                    div { class: "m", "{usd(lang, top.value)}" }
                } else {
                    div { class: "v dim", "—" }
                }
            }
            div { class: "pf-kpi",
                div { class: "l", { t(lang, "pf.kpi.defi") } }
                div { class: "v", "{usd(lang, defi_value)}" }
                if near_liq > 0 {
                    div { class: "m neg", { tf(lang, "pf.kpi.near_liq", &[("n", near_liq.to_string())]) } }
                } else {
                    div { class: "m {sign_class(defi_yield)}", { tf(lang, "pf.kpi.yield", &[("v", usd_signed(lang, defi_yield))]) } }
                }
            }
        }
    }
}

// ─────────────────────────────── onboarding ──────────────────────────────────

#[component]
fn Onboarding() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let start = move |kind: &'static str| {
        let mut add_open = pf.add_open;
        let mut view = pf.view;
        move |_| {
            add_open.set(Some(kind));
            view.set("connections");
        }
    };
    rsx! {
        div { class: "pf-panel",
            div { class: "pf-empty",
                h2 { { t(lang, "pf.onboard.title") } }
                p { { t(lang, "pf.onboard.body") } }
                ul { class: "pf-facts",
                    li { Icon { name: "eye", size: 14 } span { { t(lang, "pf.onboard.fact_read") } } }
                    li { Icon { name: "lock", size: 14 } span { { t(lang, "pf.onboard.fact_encrypt") } } }
                    li { Icon { name: "wallet", size: 14 } span { { t(lang, "pf.onboard.fact_wallet") } } }
                }
                div { class: "pf-form-foot",
                    button { r#type: "button", class: "pf-btn primary", onclick: start("cex"),
                        Icon { name: "landmark", size: 14 }
                        { t(lang, "pf.onboard.cta_exchange") }
                    }
                    button { r#type: "button", class: "pf-btn", onclick: start("defi"),
                        Icon { name: "wallet", size: 14 }
                        { t(lang, "pf.onboard.cta_wallet") }
                    }
                    button { r#type: "button", class: "pf-btn ghost", onclick: move |_| { let mut view = pf.view; view.set("models"); },
                        Icon { name: "pie-chart", size: 14 }
                        { t(lang, "pf.models.browse") }
                    }
                }
            }
        }
    }
}

// ──────────────────────────────── overview ───────────────────────────────────

#[component]
fn OverviewView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut group = use_signal(|| "asset");
    let d = pf.data.read();
    let (assets, total) = by_asset(&d, true);

    let allocation = if *group.read() == "asset" {
        let rows = assets.clone();
        rsx! {
            div { class: "pf-scroll",
                table { class: "pf-table",
                    thead {
                        tr {
                            th { { t(lang, "pf.col.asset") } }
                            th { { t(lang, "pf.col.where") } }
                            th { class: "r", { t(lang, "pf.col.quantity") } }
                            th { class: "r", { t(lang, "pf.col.price") } }
                            th { class: "r", { t(lang, "pf.col.value") } }
                            th { class: "r", { t(lang, "pf.col.weight") } }
                            th { class: "r", { t(lang, "pf.col.unrealized") } }
                        }
                    }
                    tbody {
                        for row in rows {
                            AllocationRow { key: "{row.symbol}", row: row.clone(), total }
                        }
                    }
                    tfoot {
                        tr {
                            td { { t(lang, "pf.col.total") } }
                            td {}
                            td {}
                            td {}
                            td { class: "num", "{usd(lang, total)}" }
                            td { class: "num", "{pct(lang, 100.0, 1)}" }
                            td {}
                        }
                    }
                }
            }
        }
    } else {
        let mut rows: Vec<(Value, f64, usize)> = d.sources.iter().map(|s| { let (v, n) = source_value(&d, s); (s.clone(), v, n) }).collect();
        rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let conn_total: f64 = rows.iter().map(|r| r.1).sum();
        rsx! {
            div { class: "pf-scroll",
                table { class: "pf-table",
                    thead {
                        tr {
                            th { { t(lang, "pf.col.connection") } }
                            th { { t(lang, "pf.col.type") } }
                            th { class: "r", { t(lang, "pf.col.positions") } }
                            th { class: "r", { t(lang, "pf.col.value") } }
                            th { class: "r", { t(lang, "pf.col.weight") } }
                            th { class: "r", { t(lang, "pf.col.synced") } }
                        }
                    }
                    tbody {
                        for (src, value, n) in rows {
                            {
                                let id = st(&src, "source_id").to_string();
                                let w = if conn_total > 0.0 { value / conn_total * 100.0 } else { 0.0 };
                                let synced = ts_ms(src.get("last_synced_at"));
                                let detail = if is_defi_source(&src) {
                                    opt_st(&src, "wallet_address").map(|a| short_addr(&a)).unwrap_or_default()
                                } else {
                                    opt_st(&src, "exchange_name").map(|e| venue_label(&e)).unwrap_or_default()
                                };
                                rsx! {
                                    tr { key: "{id}",
                                        td { strong { "{id}" } span { class: "pf-cell-sub", "{detail}" } }
                                        td { { source_type_label(lang, st(&src, "source_type")) } }
                                        td { class: "num", "{n}" }
                                        td { class: "num", "{usd(lang, value)}" }
                                        td { class: "r", WeightBar { lang, w } }
                                        td { class: if is_stale(synced) { "num warn" } else { "num dim" }, "{ago(lang, synced)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    let meta = tf(lang, "pf.alloc.meta", &[("n", assets.len().to_string())]);
    drop(d);

    rsx! {
        div { class: "pf-stack",
            div { class: "pf-col",
                section { class: "pf-panel", "aria-labelledby": "pf-alloc-h",
                    div { class: "pf-panel-h",
                        h2 { id: "pf-alloc-h", { t(lang, "pf.alloc.title") } }
                        div { style: "display: flex; align-items: center; gap: 12px;",
                            span { class: "meta", "{meta}" }
                            div { class: "pf-seg", role: "group", "aria-label": t(lang, "pf.alloc.group_by"),
                                button { r#type: "button", "aria-pressed": if *group.read() == "asset" { "true" } else { "false" }, onclick: move |_| group.set("asset"), { t(lang, "pf.alloc.by_asset") } }
                                button { r#type: "button", "aria-pressed": if *group.read() == "connection" { "true" } else { "false" }, onclick: move |_| group.set("connection"), { t(lang, "pf.alloc.by_connection") } }
                            }
                        }
                    }
                    if total <= 0.0 {
                        div { class: "pf-empty-sm", { t(lang, "pf.alloc.empty") } }
                    } else {
                        {allocation}
                    }
                }
            }
            div { class: "pf-grid",
                InsightsPanel {}
                SimulatorPanel {}
            }
        }
    }
}

#[component]
fn WeightBar(lang: Language, w: f64) -> Element {
    let hot = w >= 40.0;
    let width = w.clamp(0.0, 100.0);
    rsx! {
        span { class: if hot { "pf-w hot" } else { "pf-w" },
            span { class: "bar", "aria-hidden": "true", i { style: "width: {width:.1}%;" } }
            "{pct(lang, w, 1)}"
        }
    }
}

#[component]
fn AllocationRow(row: AssetRow, total: f64) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let w = if total > 0.0 { row.value / total * 100.0 } else { 0.0 };
    let price = if row.quantity.abs() > 0.0 { Some(row.value / row.quantity) } else { None };
    let venues = row.venues.join(", ");
    let symbol = row.symbol.clone();
    let open = move |_| {
        let mut q = pf.holdings_query;
        let mut v = pf.view;
        q.set(symbol.clone());
        v.set("holdings");
    };
    rsx! {
        tr { class: "click", onclick: open, title: t(lang, "pf.alloc.drill"),
            td {
                span { class: "pf-asset",
                    "{row.symbol}"
                }
            }
            td { class: "dim", "{venues}" }
            td { class: "num", "{qty(lang, row.quantity)}" }
            td { class: "num", { price.map(|p| usd(lang, p)).unwrap_or_else(|| "—".into()) } }
            td { class: "num", "{usd(lang, row.value)}" }
            td { class: "r", WeightBar { lang, w } }
            match row.pnl {
                Some(p) => rsx! { td { class: "num {sign_class(p)}", "{usd_signed(lang, p)}" } },
                None => rsx! { td { class: "num dim", "—" } },
            }
        }
    }
}

// ──────────────────────────────── insights ───────────────────────────────────

#[component]
fn InsightsPanel() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let rows = pf.data.read().opportunities.clone();
    rsx! {
        section { class: "pf-panel", "aria-labelledby": "pf-ins-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-ins-h", { t(lang, "pf.ins.title") } }
                span { class: "meta", { t(lang, "pf.ins.meta") } }
            }
            if rows.is_empty() {
                div { class: "pf-empty-sm", { t(lang, "pf.ins.empty") } }
            } else {
                div {
                    for (i, row) in rows.into_iter().enumerate() {
                        InsightItem { key: "{i}", row }
                    }
                }
            }
        }
    }
}

#[component]
fn InsightItem(row: Value) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let kind = st(&row, "kind").to_string();
    let (chip, chip_label) = match st(&row, "severity") {
        "high" => ("pf-chip bad", t(lang, "pf.sev.high")),
        "medium" => ("pf-chip warn", t(lang, "pf.sev.medium")),
        _ => ("pf-chip", t(lang, "pf.sev.info")),
    };
    let asset = st(&row, "asset").to_string();
    let action: Option<(&'static str, &'static str)> = match kind.as_str() {
        "concentration" | "idle_cash" => Some(("pf.ins.act_simulate", "sim")),
        "defi_health" => Some(("pf.ins.act_defi", "defi")),
        "setup" => Some(("pf.ins.act_connect", "connect")),
        _ => None,
    };
    let go = move |target: &'static str| {
        let asset = asset.clone();
        move |_| {
            let mut view = pf.view;
            match target {
                "sim" => {
                    let mut from = pf.sim_from;
                    from.set(asset.clone());
                    #[cfg(target_arch = "wasm32")]
                    if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("pf-sim")) {
                        el.scroll_into_view();
                    }
                }
                "defi" => view.set("defi"),
                _ => {
                    let mut add = pf.add_open;
                    add.set(Some("cex"));
                    view.set("connections");
                }
            }
        }
    };
    rsx! {
        div { class: "pf-ins-item",
            h3 { span { class: chip, "{chip_label}" } "{st(&row, \"title\")}" }
            p { "{st(&row, \"detail\")}" }
            if let Some((label, target)) = action {
                button { r#type: "button", class: "pf-btn sm", onclick: go(target), { t(lang, label) } }
            }
        }
    }
}

// ─────────────────────────────── simulator ───────────────────────────────────

#[component]
fn SimulatorPanel() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut from = pf.sim_from;
    let mut to = use_signal(String::new);
    let mut amount = use_signal(String::new);
    let mut result = use_signal(|| None::<Value>);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let d = pf.data.read();
    let (cex, cex_total) = by_asset(&d, false);
    drop(d);
    let available = cex.iter().find(|r| r.symbol == from.read().to_uppercase()).map(|r| r.value);
    let amount_val = amount.read().replace(',', ".").trim().parse::<f64>().ok();
    let over = matches!((amount_val, available), (Some(a), Some(av)) if a > av + 0.005);
    let can_run = !from.read().trim().is_empty()
        && !to.read().trim().is_empty()
        && from.read().trim().to_uppercase() != to.read().trim().to_uppercase()
        && amount_val.is_some_and(|a| a > 0.0)
        && !over
        && !*busy.read();

    let run = move |_| {
        let body = json!({
            "from_symbol": from.peek().trim().to_uppercase(),
            "to_symbol": to.peek().trim().to_uppercase(),
            "amount_usd": amount.peek().replace(',', ".").trim(),
        });
        busy.set(true);
        error.set(None);
        spawn(async move {
            match call("POST", "/api/portfolio/opportunities/simulate", Some(body)).await {
                Ok(v) if v.is_object() => result.set(Some(v)),
                Ok(_) => error.set(Some(t(lang, "pf.err.server").to_string())),
                Err(err) => error.set(Some(friendly_error(lang, &err))),
            }
            busy.set(false);
        });
    };

    let quick = |share: f64| {
        move |_| {
            if let Some(av) = available {
                amount.set(format!("{:.2}", av * share));
            }
        }
    };

    let before: BTreeMap<String, f64> = cex
        .iter()
        .map(|r| (r.symbol.clone(), if cex_total > 0.0 { r.value / cex_total * 100.0 } else { 0.0 }))
        .collect();
    let result_view = result.read().clone().map(|v| {
        let b = numz(&v, "max_concentration_before_pct");
        let a = numz(&v, "max_concentration_after_pct");
        let alloc: Vec<Value> = v.get("allocation").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let mut symbols: Vec<String> = alloc.iter().map(|r| st(r, "symbol").to_string()).collect();
        for s in before.keys() {
            if !symbols.contains(s) {
                symbols.push(s.clone());
            }
        }
        let after: BTreeMap<String, f64> = alloc.iter().map(|r| (st(r, "symbol").to_string(), numz(r, "weight_pct"))).collect();
        let rows: Vec<(String, f64, f64)> = symbols
            .into_iter()
            .map(|s| (s.clone(), before.get(&s).copied().unwrap_or(0.0), after.get(&s).copied().unwrap_or(0.0)))
            .filter(|(_, b, a)| (a - b).abs() >= 0.05 || *a >= 0.05)
            .collect();
        rsx! {
            div { style: "display: grid; gap: 10px; margin-top: 4px;",
                div { class: "pf-kv",
                    div { dt { { t(lang, "pf.sim.max_before") } } dd { "{pct(lang, b, 1)}" } }
                    div { dt { { t(lang, "pf.sim.max_after") } } dd { class: if a < b { "pos" } else if a > b { "warn" } else { "" }, "{pct(lang, a, 1)}" } }
                }
                div { class: "pf-scroll",
                    table { class: "pf-table",
                        thead { tr {
                            th { { t(lang, "pf.col.asset") } }
                            th { class: "r", { t(lang, "pf.sim.before") } }
                            th { class: "r", { t(lang, "pf.sim.after") } }
                            th { class: "r", { t(lang, "pf.sim.change") } }
                        } }
                        tbody {
                            for (s, b, a) in rows {
                                tr { key: "{s}",
                                    td { "{s}" }
                                    td { class: "num", "{pct(lang, b, 1)}" }
                                    td { class: "num", "{pct(lang, a, 1)}" }
                                    td { class: "num dim", { if (a - b).abs() < 0.05 { "—".to_string() } else { format!("{}{}", if a > b { "+" } else { "" }, pct(lang, a - b, 1)) } } }
                                }
                            }
                        }
                    }
                }
                div { class: "pf-note caution",
                    Icon { name: "info", size: 14 }
                    span { { t(lang, "pf.sim.assumptions") } }
                }
            }
        }
    });

    rsx! {
        section { class: "pf-panel", id: "pf-sim", "aria-labelledby": "pf-sim-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-sim-h", { t(lang, "pf.sim.title") } }
                span { class: "pf-chip live", { t(lang, "pf.sim.no_order") } }
            }
            div { class: "pf-panel-b",
                if cex.is_empty() {
                    div { class: "dim", style: "font-size: var(--eq-text-sm);", { t(lang, "pf.sim.empty") } }
                } else {
                    div { class: "pf-form",
                        div { class: "pf-fields",
                            label { class: "pf-field",
                                span { { t(lang, "pf.sim.from") } }
                                select { class: "pf-select", value: "{from}", onchange: move |e| { from.set(e.value()); result.set(None); },
                                    option { value: "", { t(lang, "pf.sim.pick") } }
                                    for r in cex.iter() {
                                        option { key: "{r.symbol}", value: "{r.symbol}", selected: from.read().to_uppercase() == r.symbol, "{r.symbol} · {usd(lang, r.value)}" }
                                    }
                                }
                            }
                            label { class: "pf-field",
                                span { { t(lang, "pf.sim.to") } }
                                input { class: "pf-input", list: "pf-sim-assets", placeholder: "USDT", value: "{to}", autocomplete: "off", oninput: move |e| { to.set(e.value()); result.set(None); } }
                                datalist { id: "pf-sim-assets",
                                    for r in cex.iter() { option { key: "{r.symbol}", value: "{r.symbol}" } }
                                    option { value: "USDT" }
                                }
                            }
                        }
                        label { class: "pf-field",
                            span { { t(lang, "pf.sim.amount") } }
                            input { class: "pf-input mono", inputmode: "decimal", placeholder: "0.00", value: "{amount}", "aria-invalid": if over { "true" } else { "false" }, oninput: move |e| { amount.set(e.value()); result.set(None); } }
                            if let Some(av) = available {
                                if over {
                                    small { class: "err", { tf(lang, "pf.sim.over", &[("v", usd(lang, av))]) } }
                                } else {
                                    small { { tf(lang, "pf.sim.available", &[("v", usd(lang, av))]) } }
                                }
                            }
                        }
                        if available.is_some() {
                            div { class: "pf-chiprow",
                                button { r#type: "button", class: "pf-btn sm", onclick: quick(0.1), "10%" }
                                button { r#type: "button", class: "pf-btn sm", onclick: quick(0.25), "25%" }
                                button { r#type: "button", class: "pf-btn sm", onclick: quick(0.5), "50%" }
                                button { r#type: "button", class: "pf-btn sm", onclick: quick(1.0), { t(lang, "pf.sim.all") } }
                            }
                        }
                        div { class: "pf-form-foot",
                            button { r#type: "button", class: "pf-btn primary", disabled: !can_run, onclick: run,
                                if *busy.read() { { t(lang, "pf.sim.running") } } else { { t(lang, "pf.sim.run") } }
                            }
                        }
                        if let Some(e) = error.read().clone() {
                            div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { "{e}" } }
                        }
                        {result_view}
                    }
                }
            }
        }
    }
}

// ──────────────────────────────── holdings ───────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum SortKey {
    Asset,
    Connection,
    Quantity,
    Price,
    Value,
    Pnl,
    PnlPct,
    Synced,
}

#[component]
fn HoldingsView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut query = pf.holdings_query;
    let mut source = use_signal(String::new);
    let mut hide_dust = use_signal(|| true);
    let mut show_hidden = use_signal(|| false);
    let mut sort = use_signal(|| (SortKey::Value, true));

    let d = pf.data.read();
    let total: f64 = d.holdings.iter().map(|h| numz(h, "total_value_usd")).sum();
    let q = query.read().trim().to_uppercase();
    let src = source.read().clone();
    let mut rows: Vec<Value> = d
        .holdings
        .iter()
        .filter(|h| {
            let hidden = h.get("hidden").and_then(|x| x.as_bool()).unwrap_or(false);
            (*show_hidden.read() || !hidden)
                && (!*hide_dust.read() || numz(h, "total_value_usd").abs() >= 1.0)
                && (src.is_empty() || st(h, "source_id") == src)
                && (q.is_empty()
                    || st(h, "symbol").to_uppercase().contains(&q)
                    || st(h, "source_id").to_uppercase().contains(&q)
                    || holding_venue(h).to_uppercase().contains(&q))
        })
        .cloned()
        .collect();
    let (key, desc) = *sort.read();
    rows.sort_by(|a, b| {
        let ord = match key {
            SortKey::Asset => st(a, "symbol").cmp(st(b, "symbol")),
            SortKey::Connection => st(a, "source_id").cmp(st(b, "source_id")),
            _ => {
                let f = |h: &Value| match key {
                    SortKey::Quantity => numz(h, "quantity"),
                    SortKey::Price => numz(h, "current_price"),
                    SortKey::Pnl => numz(h, "unrealized_pnl"),
                    SortKey::PnlPct => numz(h, "unrealized_pnl_percentage"),
                    SortKey::Synced => ts_ms(h.get("last_synced_at")).unwrap_or(0.0),
                    _ => numz(h, "total_value_usd"),
                };
                f(a).partial_cmp(&f(b)).unwrap_or(std::cmp::Ordering::Equal)
            }
        };
        if desc { ord.reverse() } else { ord }
    });
    let shown_value: f64 = rows.iter().map(|h| numz(h, "total_value_usd")).sum();
    let sources: Vec<String> = d.sources.iter().map(|s| st(s, "source_id").to_string()).collect();
    let hidden_n = d.holdings.iter().filter(|h| h.get("hidden").and_then(|x| x.as_bool()).unwrap_or(false)).count();
    let all_n = d.holdings.len();
    drop(d);

    let header = move |label: &'static str, k: SortKey, right: bool| {
        let (cur, desc) = *sort.read();
        let on = cur == k;
        let aria = if on { if desc { "descending" } else { "ascending" } } else { "none" };
        let arrow = if on { if desc { "arrow-down" } else { "arrow-up" } } else { "" };
        rsx! {
            th { class: if right { "r" } else { "" }, "aria-sort": aria,
                button { r#type: "button", class: if on { "sort on" } else { "sort" },
                    onclick: move |_| {
                        let (cur, desc) = *sort.peek();
                        sort.set(if cur == k { (k, !desc) } else { (k, !matches!(k, SortKey::Asset | SortKey::Connection)) });
                    },
                    { t(lang, label) }
                    if !arrow.is_empty() { Icon { name: arrow, size: 11 } }
                }
            }
        }
    };

    rsx! {
        section { class: "pf-panel", "aria-labelledby": "pf-hold-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-hold-h", { t(lang, "pf.hold.title") } }
                span { class: "meta", { tf(lang, "pf.hold.meta", &[("n", rows.len().to_string()), ("all", all_n.to_string()), ("v", usd(lang, shown_value))]) } }
            }
            div { class: "pf-toolbar",
                input { class: "pf-input", r#type: "search", placeholder: t(lang, "pf.hold.search"), "aria-label": t(lang, "pf.hold.search"), value: "{query}", oninput: move |e| query.set(e.value()) }
                if sources.len() > 1 {
                    select { class: "pf-select", "aria-label": t(lang, "pf.hold.filter_conn"), value: "{source}", onchange: move |e| source.set(e.value()),
                        option { value: "", { t(lang, "pf.hold.all_conn") } }
                        for s in sources { option { key: "{s}", value: "{s}", "{s}" } }
                    }
                }
                label { class: "pf-check", input { r#type: "checkbox", checked: *hide_dust.read(), onchange: move |e| hide_dust.set(e.checked()) } { t(lang, "pf.hold.hide_dust") } }
                if hidden_n > 0 {
                    label { class: "pf-check", input { r#type: "checkbox", checked: *show_hidden.read(), onchange: move |e| show_hidden.set(e.checked()) } { tf(lang, "pf.hold.show_hidden", &[("n", hidden_n.to_string())]) } }
                }
            }
            if rows.is_empty() {
                div { class: "pf-empty-sm",
                    if all_n == 0 { { t(lang, "pf.hold.empty") } } else { { t(lang, "pf.hold.no_match") } }
                }
            } else {
                div { class: "pf-scroll",
                    table { class: "pf-table",
                        thead { tr {
                            {header("pf.col.asset", SortKey::Asset, false)}
                            {header("pf.col.connection", SortKey::Connection, false)}
                            {header("pf.col.quantity", SortKey::Quantity, true)}
                            {header("pf.col.price", SortKey::Price, true)}
                            th { class: "r", { t(lang, "pf.col.avg_cost") } }
                            {header("pf.col.value", SortKey::Value, true)}
                            th { class: "r", { t(lang, "pf.col.weight") } }
                            {header("pf.col.unrealized", SortKey::Pnl, true)}
                            {header("pf.col.pnl_pct", SortKey::PnlPct, true)}
                            {header("pf.col.synced", SortKey::Synced, true)}
                            th { class: "r", span { class: "sr-only", { t(lang, "pf.col.actions") } } }
                        } }
                        tbody {
                            for h in rows {
                                HoldingRow { key: "{st(&h, \"holding_id\")}", h: h.clone(), total }
                            }
                        }
                    }
                }
                div { class: "pf-note", style: "padding: 10px 12px;",
                    Icon { name: "info", size: 14 }
                    span { { t(lang, "pf.hold.cost_note") } }
                }
            }
        }
    }
}

#[component]
fn HoldingRow(h: Value, total: f64) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut confirm = use_signal(|| false);
    let mut editing = use_signal(|| false);
    let mut note = use_signal(|| opt_st(&h, "notes").unwrap_or_default());
    let mut busy = use_signal(|| false);

    let id = st(&h, "holding_id").to_string();
    let hidden = h.get("hidden").and_then(|x| x.as_bool()).unwrap_or(false);
    let value = numz(&h, "total_value_usd");
    let w = if total > 0.0 { value / total * 100.0 } else { 0.0 };
    let avg = num(&h, "average_buy_price").filter(|p| *p > 0.0);
    let pnl = numz(&h, "unrealized_pnl");
    let pnl_pct = numz(&h, "unrealized_pnl_percentage");
    let synced = ts_ms(h.get("last_synced_at"));
    let symbol = st(&h, "symbol").to_string();
    let notes = opt_st(&h, "notes");

    let patch = {
        let id = id.clone();
        move |body: Value| {
            let id = id.clone();
            busy.set(true);
            spawn(async move {
                match call("PATCH", &format!("/api/portfolio/holdings/{id}"), Some(body)).await {
                    Ok(_) => pf.refresh(),
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
                editing.set(false);
            });
        }
    };
    let toggle_hidden = {
        let mut patch = patch.clone();
        move |_| patch(json!({ "hidden": !hidden }))
    };
    let save_note = {
        let mut patch = patch.clone();
        move |_| patch(json!({ "notes": note.peek().trim() }))
    };
    let remove = {
        let id = id.clone();
        let symbol = symbol.clone();
        move |_| {
            let id = id.clone();
            let symbol = symbol.clone();
            busy.set(true);
            spawn(async move {
                match call("DELETE", &format!("/api/portfolio/holdings/{id}"), None).await {
                    Ok(_) => {
                        pf.say(Tone::Ok, tf(lang, "pf.hold.removed", &[("s", symbol)]), Vec::new());
                        pf.refresh();
                    }
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
            });
        }
    };

    let eye_icon: &'static str = if hidden { "eye" } else { "eye-off" };

    rsx! {
        tr { class: if hidden { "muted" } else { "" },
            td {
                span { class: "pf-asset",
                    span {
                        "{symbol}"
                        if let Some(n) = notes.clone() { span { class: "pf-cell-sub", title: "{n}", style: "max-width: 180px; overflow: hidden; text-overflow: ellipsis;", "{n}" } }
                    }
                    if hidden { span { class: "pf-chip", { t(lang, "pf.hold.hidden") } } }
                }
            }
            td { "{st(&h, \"source_id\")}" span { class: "pf-cell-sub", "{holding_venue(&h)}" } }
            td { class: "num", "{qty(lang, numz(&h, \"quantity\"))}" }
            td { class: "num", "{usd(lang, numz(&h, \"current_price\"))}" }
            td { class: "num dim", { avg.map(|p| usd(lang, p)).unwrap_or_else(|| "—".into()) } }
            td { class: "num", "{usd(lang, value)}" }
            td { class: "r", WeightBar { lang, w } }
            td { class: if avg.is_some() { format!("num {}", sign_class(pnl)) } else { "num dim".into() }, { if avg.is_some() { usd_signed(lang, pnl) } else { "—".into() } } }
            td { class: if avg.is_some() { format!("num {}", sign_class(pnl_pct)) } else { "num dim".into() }, { if avg.is_some() { pct_signed(lang, pnl_pct) } else { "—".into() } } }
            td { class: if is_stale(synced) { "num warn" } else { "num dim" }, "{ago(lang, synced)}" }
            td { class: "r",
                if *confirm.read() {
                    span { class: "pf-row-actions",
                        button { r#type: "button", class: "pf-btn danger sm", disabled: *busy.read(), onclick: remove, { t(lang, "pf.action.confirm_remove") } }
                        button { r#type: "button", class: "pf-btn ghost sm", onclick: move |_| confirm.set(false), { t(lang, "pf.action.cancel") } }
                    }
                } else if *editing.read() {
                    span { class: "pf-row-actions",
                        input { class: "pf-input", style: "min-height: 28px; padding: 4px 8px; width: 180px; font-size: var(--eq-text-xs);", placeholder: t(lang, "pf.hold.note_ph"), "aria-label": t(lang, "pf.hold.note"), value: "{note}", maxlength: "200", oninput: move |e| note.set(e.value()) }
                        button { r#type: "button", class: "pf-btn sm", disabled: *busy.read(), onclick: save_note, { t(lang, "pf.action.save") } }
                        button { r#type: "button", class: "pf-btn ghost sm", onclick: move |_| editing.set(false), { t(lang, "pf.action.cancel") } }
                    }
                } else {
                    span { class: "pf-row-actions",
                        button { r#type: "button", class: "pf-btn ghost sm", title: t(lang, "pf.hold.note"), "aria-label": t(lang, "pf.hold.note"), onclick: move |_| editing.set(true), Icon { name: "pencil", size: 14 } }
                        button { r#type: "button", class: "pf-btn ghost sm", disabled: *busy.read(),
                            title: if hidden { t(lang, "pf.hold.unhide") } else { t(lang, "pf.hold.hide") },
                            "aria-label": if hidden { t(lang, "pf.hold.unhide") } else { t(lang, "pf.hold.hide") },
                            onclick: toggle_hidden,
                            Icon { name: eye_icon, size: 14 }
                        }
                        button { r#type: "button", class: "pf-btn ghost sm", title: t(lang, "pf.hold.remove"), "aria-label": t(lang, "pf.hold.remove"), onclick: move |_| confirm.set(true), Icon { name: "trash", size: 14 } }
                    }
                }
            }
        }
    }
}

// ────────────────────────────── connections ──────────────────────────────────

#[component]
fn ConnectionsView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut add_open = pf.add_open;
    let d = pf.data.read();
    let rows: Vec<(Value, f64, usize)> = d.sources.iter().map(|s| { let (v, n) = source_value(&d, s); (s.clone(), v, n) }).collect();
    drop(d);
    let open = add_open.read().is_some() || rows.is_empty();

    rsx! {
        div { class: "pf-stack",
            if open {
                AddConnection {}
            }
            section { class: "pf-panel", "aria-labelledby": "pf-conn-h",
                div { class: "pf-panel-h",
                    h2 { id: "pf-conn-h", { t(lang, "pf.conn.title") } }
                    if !open {
                        button { r#type: "button", class: "pf-btn sm", onclick: move |_| add_open.set(Some("cex")),
                            Icon { name: "plus", size: 14 }
                            { t(lang, "pf.action.add_connection") }
                        }
                    }
                }
                if rows.is_empty() {
                    div { class: "pf-empty-sm", { t(lang, "pf.conn.empty") } }
                } else {
                    div { class: "pf-scroll",
                        table { class: "pf-table",
                            thead { tr {
                                th { { t(lang, "pf.col.connection") } }
                                th { { t(lang, "pf.col.type") } }
                                th { { t(lang, "pf.col.account") } }
                                th { { t(lang, "pf.col.access") } }
                                th { class: "r", { t(lang, "pf.col.positions") } }
                                th { class: "r", { t(lang, "pf.col.value") } }
                                th { class: "r", { t(lang, "pf.col.synced") } }
                                th { class: "r", span { class: "sr-only", { t(lang, "pf.col.actions") } } }
                            } }
                            tbody {
                                for (src, value, n) in rows {
                                    ConnectionRow { key: "{st(&src, \"source_id\")}", src: src.clone(), value, n }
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
fn ConnectionRow(src: Value, value: f64, n: usize) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut confirm = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let id = st(&src, "source_id").to_string();
    let defi = is_defi_source(&src);
    let synced = ts_ms(src.get("last_synced_at"));
    let account = if defi {
        let chain = opt_st(&src, "chain").map(|c| venue_label(&c)).unwrap_or_else(|| t(lang, "pf.conn.auto_chain").to_string());
        let protocol = opt_st(&src, "protocol_name").filter(|p| p != "all").map(|p| venue_label(&p)).unwrap_or_else(|| t(lang, "pf.conn.all_protocols").to_string());
        (opt_st(&src, "wallet_address").map(|a| short_addr(&a)).unwrap_or_default(), format!("{chain} · {protocol}"))
    } else {
        (opt_st(&src, "exchange_name").map(|e| venue_label(&e)).unwrap_or_else(|| venue_label(st(&src, "source_type"))), String::new())
    };
    let spin_class = if *busy.read() { "is-spinning".to_string() } else { String::new() };
    let has_key = src.get("has_api_key").and_then(|x| x.as_bool()).unwrap_or(false);
    let access = if defi {
        ("pf-chip live", t(lang, "pf.conn.address_only"))
    } else if has_key {
        ("pf-chip live", t(lang, "pf.conn.key_stored"))
    } else {
        ("pf-chip warn", t(lang, "pf.conn.no_key"))
    };

    let sync_one = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            busy.set(true);
            spawn(async move {
                match call("POST", &format!("/api/portfolio/sources/{id}/sync"), Some(json!({}))).await {
                    Ok(resp) => report_sync(pf, tf(lang, "pf.sync.one", &[("s", id.clone())]), &resp),
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
                pf.refresh();
            });
        }
    };
    let remove = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            busy.set(true);
            spawn(async move {
                match call("DELETE", &format!("/api/portfolio/sources/{id}"), None).await {
                    Ok(_) => pf.say(Tone::Ok, tf(lang, "pf.conn.removed", &[("s", id.clone())]), Vec::new()),
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
                pf.refresh();
            });
        }
    };

    rsx! {
        tr {
            td { strong { "{id}" } }
            td { { if defi { t(lang, "pf.type.defi") } else { t(lang, "pf.type.cex") } } }
            td { "{account.0}" if !account.1.is_empty() { span { class: "pf-cell-sub", "{account.1}" } } }
            td { span { class: access.0, "{access.1}" } }
            td { class: "num", "{n}" }
            td { class: "num", "{usd(lang, value)}" }
            td { class: if is_stale(synced) { "num warn" } else { "num dim" }, "{ago(lang, synced)}" }
            td { class: "r",
                if *confirm.read() {
                    span { class: "pf-row-actions",
                        button { r#type: "button", class: "pf-btn danger sm", disabled: *busy.read(), onclick: remove, { t(lang, "pf.action.confirm_remove") } }
                        button { r#type: "button", class: "pf-btn ghost sm", onclick: move |_| confirm.set(false), { t(lang, "pf.action.cancel") } }
                    }
                } else {
                    span { class: "pf-row-actions",
                        button { r#type: "button", class: "pf-btn sm", disabled: *busy.read(), onclick: sync_one,
                            Icon { name: "refresh", size: 14, class: spin_class }
                            { t(lang, "pf.action.sync") }
                        }
                        button { r#type: "button", class: "pf-btn ghost sm", title: t(lang, "pf.conn.remove"), "aria-label": t(lang, "pf.conn.remove"), onclick: move |_| confirm.set(true), Icon { name: "trash", size: 14 } }
                    }
                }
            }
        }
    }
}

#[component]
fn AddConnection() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut add_open = pf.add_open;
    let kind = add_open.read().unwrap_or("cex");
    let mut exchange = use_signal(|| "binance_spot".to_string());
    let mut api_key = use_signal(String::new);
    let mut api_secret = use_signal(String::new);
    let mut wallet = use_signal(String::new);
    let mut chain = use_signal(|| "ethereum".to_string());
    let mut protocol = use_signal(|| "all".to_string());
    let mut label = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let existing: Vec<String> = pf.data.read().sources.iter().map(|s| st(s, "source_id").to_string()).collect();
    let suggested = {
        let base = if kind == "cex" { slug(&exchange.read().replace('_', "-")) } else { slug(&format!("{}-wallet", chain.read())) };
        let mut candidate = base.clone();
        let mut i = 2;
        while existing.contains(&candidate) {
            candidate = format!("{base}-{i}");
            i += 1;
        }
        candidate
    };
    let final_label = if label.read().trim().is_empty() { suggested.clone() } else { slug(&label.read()) };
    let dup = existing.contains(&final_label);
    let submit_label = final_label.clone();
    let wallet_ok = is_evm_address(&wallet.read());
    let wallet_err = !wallet.read().trim().is_empty() && !wallet_ok;
    let ready = !*busy.read()
        && !final_label.is_empty()
        && !dup
        && if kind == "cex" { !api_key.read().trim().is_empty() && !api_secret.read().trim().is_empty() } else { wallet_ok };
    let has_existing = !existing.is_empty();

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        if !ready {
            return;
        }
        let id = submit_label.clone();
        let body = if kind == "cex" {
            json!({
                "source_type": "cex",
                "source_id": id,
                "exchange_name": exchange.peek().clone(),
                "api_key": api_key.peek().trim(),
                "api_secret": api_secret.peek().trim(),
            })
        } else {
            json!({
                "source_type": "defi",
                "source_id": id,
                "wallet_address": wallet.peek().trim(),
                "chain": chain.peek().clone(),
                "protocol_name": protocol.peek().clone(),
            })
        };
        busy.set(true);
        error.set(None);
        spawn(async move {
            match call("POST", "/api/portfolio/sources", Some(body)).await {
                Ok(_) => {
                    // Credentials are only held by the bot now; drop our copy.
                    api_key.set(String::new());
                    api_secret.set(String::new());
                    match call("POST", &format!("/api/portfolio/sources/{id}/sync"), Some(json!({}))).await {
                        Ok(resp) => report_sync(pf, tf(lang, "pf.conn.added", &[("s", id.clone())]), &resp),
                        Err(_) => pf.say(Tone::Warn, tf(lang, "pf.conn.added_no_sync", &[("s", id.clone())]), Vec::new()),
                    }
                    add_open.set(None);
                    pf.refresh();
                }
                Err(err) => error.set(Some(friendly_error(lang, &err))),
            }
            busy.set(false);
        });
    };

    rsx! {
        section { class: "pf-panel", "aria-labelledby": "pf-add-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-add-h", { t(lang, "pf.add.title") } }
                if has_existing {
                    button { r#type: "button", class: "pf-btn ghost sm", onclick: move |_| add_open.set(None), { t(lang, "pf.action.cancel") } }
                }
            }
            form { class: "pf-panel-b pf-form", onsubmit: submit,
                div { class: "pf-choice", role: "group", "aria-label": t(lang, "pf.add.kind"),
                    button { r#type: "button", class: "pf-opt", "aria-pressed": if kind == "cex" { "true" } else { "false" }, onclick: move |_| add_open.set(Some("cex")),
                        strong { Icon { name: "landmark", size: 14 } { t(lang, "pf.add.cex") } }
                        span { { t(lang, "pf.add.cex_desc") } }
                    }
                    button { r#type: "button", class: "pf-opt", "aria-pressed": if kind == "defi" { "true" } else { "false" }, onclick: move |_| add_open.set(Some("defi")),
                        strong { Icon { name: "wallet", size: 14 } { t(lang, "pf.add.defi") } }
                        span { { t(lang, "pf.add.defi_desc") } }
                    }
                }
                if kind == "cex" {
                    div { class: "pf-fields",
                        label { class: "pf-field",
                            span { { t(lang, "pf.add.exchange") } }
                            select { class: "pf-select", value: "{exchange}", onchange: move |e| exchange.set(e.value()),
                                for (key, name, ok) in EXCHANGES.iter() {
                                    option { key: "{key}", value: "{key}", disabled: !*ok, selected: *exchange.read() == *key,
                                        if *ok { "{name}" } else { "{name} — {t(lang, \"pf.add.passphrase_soon\")}" }
                                    }
                                }
                            }
                        }
                        label { class: "pf-field",
                            span { { t(lang, "pf.add.api_key") } }
                            input { class: "pf-input mono", autocomplete: "off", spellcheck: "false", value: "{api_key}", oninput: move |e| api_key.set(e.value()) }
                        }
                        label { class: "pf-field",
                            span { { t(lang, "pf.add.api_secret") } }
                            input { class: "pf-input mono", r#type: "password", autocomplete: "new-password", spellcheck: "false", value: "{api_secret}", oninput: move |e| api_secret.set(e.value()) }
                        }
                    }
                    div { class: "pf-note",
                        Icon { name: "shield", size: 14 }
                        span { { t(lang, "pf.add.cex_safety") } }
                    }
                } else {
                    div { class: "pf-fields",
                        label { class: "pf-field", style: "grid-column: 1 / -1;",
                            span { { t(lang, "pf.add.wallet") } }
                            input { class: "pf-input mono", placeholder: "0x…", autocomplete: "off", spellcheck: "false", value: "{wallet}", "aria-invalid": if wallet_err { "true" } else { "false" }, oninput: move |e| wallet.set(e.value()) }
                            if wallet_err { small { class: "err", { t(lang, "pf.add.wallet_err") } } }
                        }
                        label { class: "pf-field",
                            span { { t(lang, "pf.add.chain") } }
                            select { class: "pf-select", value: "{chain}", onchange: move |e| chain.set(e.value()),
                                for (key, name) in CHAINS.iter() { option { key: "{key}", value: "{key}", selected: *chain.read() == *key, "{name}" } }
                            }
                        }
                        label { class: "pf-field",
                            span { { t(lang, "pf.add.protocol") } }
                            select { class: "pf-select", value: "{protocol}", onchange: move |e| protocol.set(e.value()),
                                for (key, name) in PROTOCOLS.iter() {
                                    option { key: "{key}", value: "{key}", selected: *protocol.read() == *key,
                                        if name.is_empty() { { t(lang, "pf.add.all_protocols") } } else { "{name}" }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "pf-note",
                        Icon { name: "eye", size: 14 }
                        span { { t(lang, "pf.add.defi_safety") } }
                    }
                }
                label { class: "pf-field", style: "max-width: 360px;",
                    span { { t(lang, "pf.add.label") } }
                    input { class: "pf-input", placeholder: "{suggested}", value: "{label}", maxlength: "40", "aria-invalid": if dup { "true" } else { "false" }, oninput: move |e| label.set(e.value()) }
                    if dup {
                        small { class: "err", { t(lang, "pf.add.label_dup") } }
                    } else {
                        small { { tf(lang, "pf.add.label_hint", &[("s", final_label.clone())]) } }
                    }
                }
                if let Some(e) = error.read().clone() {
                    div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { "{e}" } }
                }
                div { class: "pf-form-foot",
                    button { r#type: "submit", class: "pf-btn primary", disabled: !ready,
                        if *busy.read() { { t(lang, "pf.add.connecting") } } else { { t(lang, "pf.add.submit") } }
                    }
                }
            }
        }
    }
}

// ─────────────────────────────────── DeFi ────────────────────────────────────

#[component]
fn DefiView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let d = pf.data.read();
    let oc = d.summary.get("on_chain_investments").cloned().unwrap_or(Value::Null);
    let risk = oc.get("risk").cloned().unwrap_or(Value::Null);
    let mut rows: Vec<Value> = active_onchain(&d.onchain).cloned().collect();
    rows.sort_by(|a, b| onchain_value(b).partial_cmp(&onchain_value(a)).unwrap_or(std::cmp::Ordering::Equal));
    drop(d);
    let near = risk.get("near_liquidation_positions").and_then(|x| x.as_i64()).unwrap_or(0);
    let high = risk.get("high_risk_positions").and_then(|x| x.as_i64()).unwrap_or(0);
    let open_defi = move |_| {
        let mut add = pf.add_open;
        let mut view = pf.view;
        add.set(Some("defi"));
        view.set("connections");
    };

    if rows.is_empty() {
        return rsx! {
            section { class: "pf-panel",
                div { class: "pf-empty",
                    h2 { { t(lang, "pf.defi.empty_title") } }
                    p { { t(lang, "pf.defi.empty_body") } }
                    button { r#type: "button", class: "pf-btn primary", onclick: open_defi,
                        Icon { name: "wallet", size: 14 }
                        { t(lang, "pf.onboard.cta_wallet") }
                    }
                }
            }
        };
    }

    rsx! {
        div { class: "pf-stack",
            section { class: "pf-panel", "aria-labelledby": "pf-risk-h",
                div { class: "pf-panel-h",
                    h2 { id: "pf-risk-h", { t(lang, "pf.defi.risk_title") } }
                    if near > 0 {
                        span { class: "pf-chip bad", { tf(lang, "pf.kpi.near_liq", &[("n", near.to_string())]) } }
                    } else if high > 0 {
                        span { class: "pf-chip warn", { tf(lang, "pf.defi.high_n", &[("n", high.to_string())]) } }
                    } else {
                        span { class: "pf-chip good", { t(lang, "pf.defi.healthy") } }
                    }
                }
                dl { class: "pf-panel-b pf-kv", style: "margin: 0;",
                    div { dt { { t(lang, "pf.defi.invested") } } dd { "{usd(lang, numz(&oc, \"total_invested_usd\"))}" } }
                    div { dt { { t(lang, "pf.defi.current") } } dd { "{usd(lang, numz(&oc, \"total_current_value_usd\"))}" } }
                    div { dt { { t(lang, "pf.defi.rewards") } } dd { "{usd(lang, numz(&oc, \"total_rewards_earned_usd\"))}" } }
                    div { dt { { t(lang, "pf.defi.yield") } } dd { class: sign_class(numz(&oc, "total_yield_usd")), "{usd_signed(lang, numz(&oc, \"total_yield_usd\"))} · {pct_signed(lang, numz(&oc, \"total_yield_percentage\"))}" } }
                    div { dt { { t(lang, "pf.defi.apy") } } dd { "{pct(lang, numz(&risk, \"weighted_average_apy\"), 2)}" } }
                    div { dt { { t(lang, "pf.defi.collateral") } } dd { "{usd(lang, numz(&risk, \"total_collateral_usd\"))}" } }
                    div { dt { { t(lang, "pf.defi.debt") } } dd { "{usd(lang, numz(&risk, \"total_debt_usd\"))}" } }
                    div { dt { { t(lang, "pf.defi.avg_risk") } } dd { "{fixed(lang, numz(&risk, \"average_risk_score\"), 0)} / 100" } }
                }
            }
            section { class: "pf-panel", "aria-labelledby": "pf-pos-h",
                div { class: "pf-panel-h",
                    h2 { id: "pf-pos-h", { t(lang, "pf.defi.positions") } }
                    span { class: "meta", { t(lang, "pf.defi.positions_meta") } }
                }
                div { class: "pf-scroll",
                    table { class: "pf-table",
                        thead { tr {
                            th { { t(lang, "pf.col.protocol") } }
                            th { { t(lang, "pf.col.asset") } }
                            th { class: "r", { t(lang, "pf.defi.invested") } }
                            th { class: "r", { t(lang, "pf.col.value") } }
                            th { class: "r", { t(lang, "pf.defi.yield") } }
                            th { class: "r", { t(lang, "pf.col.apy") } }
                            th { class: "r", { t(lang, "pf.col.ltv") } }
                            th { class: "r", { t(lang, "pf.col.liq_distance") } }
                            th { class: "r", { t(lang, "pf.col.health") } }
                            th { { t(lang, "pf.col.risk") } }
                        } }
                        tbody {
                            for (i, r) in rows.into_iter().enumerate() {
                                {
                                    let m = r.get("metrics").cloned().unwrap_or(Value::Null);
                                    let hf = num(&r, "health_factor");
                                    let hf_class = match hf { Some(h) if h <= 1.1 => "num neg", Some(h) if h < 1.5 => "num warn", Some(_) => "num", None => "num dim" };
                                    let ltv = num(&m, "current_ltv_percentage");
                                    let dist = num(&m, "liquidation_distance_percentage");
                                    let level = st(&m, "risk_level").to_string();
                                    let chip = match level.as_str() { "critical" | "high" => "pf-chip bad", "medium" => "pf-chip warn", _ => "pf-chip" };
                                    let level_label = match level.as_str() { "critical" => t(lang, "pf.risk.critical"), "high" => t(lang, "pf.risk.high"), "medium" => t(lang, "pf.risk.medium"), _ => t(lang, "pf.risk.low") };
                                    let yield_usd = numz(&m, "yield_usd");
                                    rsx! {
                                        tr { key: "{i}",
                                            td { strong { "{venue_label(st(&r, \"protocol_name\"))}" } span { class: "pf-cell-sub", "{venue_label(st(&r, \"chain\"))} · {st(&r, \"investment_type\")}" } }
                                            td { "{st(&r, \"asset_symbol\")}" }
                                            td { class: "num", "{usd(lang, numz(&r, \"amount_usd\"))}" }
                                            td { class: "num", "{usd(lang, onchain_value(&r))}" }
                                            td { class: "num {sign_class(yield_usd)}", "{usd_signed(lang, yield_usd)}" }
                                            td { class: "num", { num(&r, "estimated_apy").map(|a| pct(lang, a, 2)).unwrap_or_else(|| "—".into()) } }
                                            td { class: "num", { ltv.map(|a| pct(lang, a, 1)).unwrap_or_else(|| "—".into()) } }
                                            td { class: "num", { dist.map(|a| pct(lang, a, 1)).unwrap_or_else(|| "—".into()) } }
                                            td { class: hf_class, { hf.map(|h| fixed(lang, h, 2)).unwrap_or_else(|| "—".into()) } }
                                            td { span { class: chip, "{level_label}" } }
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

// ──────────────────────────── model portfolios ───────────────────────────────
//
// Fixed, rule-based allocations a user can start a rebalance plan from. They
// are percentages only: the money is whatever sits in the bot account the
// user picks, and nothing here reads the user's profile to suggest one. The
// shape follows the buy-and-hold research (2026-11): holding beat the active
// strategies after multiple-testing checks, and the one effect that held up
// was a smaller drawdown, so every model is a hold plus a cash reserve kept in
// place by a rebalance band. There are deliberately no DeFi models: contract,
// depeg and liquidation risk do not show up in price history.

struct ModelPortfolio {
    id: &'static str,
    name: &'static str,
    who: &'static str,
    /// "low" | "medium" | "high", relative to the other models (all crypto is volatile).
    swing: &'static str,
    /// (asset, percent); sums to 100 and the quote asset (USDT) is the cash reserve.
    targets: &'static [(&'static str, u32)],
    /// Drift, in percentage points, before the plan trades back to target.
    band_pct: u32,
    /// Holds DeFi positions: lab only, since a rebalance plan trades on an exchange.
    defi: bool,
}

const MODEL_PORTFOLIOS: &[ModelPortfolio] = &[
    ModelPortfolio {
        id: "defensive",
        name: "pf.models.defensive.name",
        who: "pf.models.defensive.who",
        swing: "low",
        targets: &[("BTC", 35), ("ETH", 15), ("USDT", 50)],
        band_pct: 5,
        defi: false,
    },
    ModelPortfolio {
        id: "btc_reserve",
        name: "pf.models.btc_reserve.name",
        who: "pf.models.btc_reserve.who",
        swing: "medium",
        targets: &[("BTC", 80), ("USDT", 20)],
        band_pct: 10,
        defi: false,
    },
    ModelPortfolio {
        id: "core",
        name: "pf.models.core.name",
        who: "pf.models.core.who",
        swing: "medium",
        targets: &[("BTC", 60), ("ETH", 30), ("USDT", 10)],
        band_pct: 5,
        defi: false,
    },
    ModelPortfolio {
        id: "core_plus",
        name: "pf.models.core_plus.name",
        who: "pf.models.core_plus.who",
        swing: "high",
        targets: &[("BTC", 50), ("ETH", 25), ("SOL", 10), ("USDT", 15)],
        band_pct: 5,
        defi: false,
    },
    // DeFi twins: same shape as an exchange model, with ETH staked through
    // Lido and cash lent on Aave, so the lab isolates what DeFi adds.
    ModelPortfolio {
        id: "defensive_earning",
        name: "pf.models.defensive_earning.name",
        who: "pf.models.defensive_earning.who",
        swing: "low",
        targets: &[("BTC", 35), ("WSTETH", 15), ("AUSDC", 50)],
        band_pct: 5,
        defi: true,
    },
    ModelPortfolio {
        id: "core_staked",
        name: "pf.models.core_staked.name",
        who: "pf.models.core_staked.who",
        swing: "medium",
        targets: &[("BTC", 60), ("WSTETH", 30), ("AUSDC", 10)],
        band_pct: 5,
        defi: true,
    },
    ModelPortfolio {
        id: "stable_yield",
        name: "pf.models.stable_yield.name",
        who: "pf.models.stable_yield.who",
        swing: "low",
        targets: &[("AUSDC", 50), ("SDAI", 50)],
        band_pct: 5,
        defi: true,
    },
];

/// The model's series color in the lab, so a card and its line match.
fn model_color(id: &str) -> &'static str {
    lab::model_color(id)
}

fn model_by_id(id: &str) -> Option<&'static ModelPortfolio> {
    MODEL_PORTFOLIOS.iter().find(|m| m.id == id)
}

/// Stablecoins all count as the model's cash reserve when comparing mixes.
fn is_cash(symbol: &str) -> bool {
    matches!(symbol, "USDT" | "USDC" | "FDUSD" | "DAI" | "TUSD" | "USDE" | "BUSD" | "USD")
}

fn asset_color(symbol: &str) -> &'static str {
    match symbol {
        "BTC" => "#f2a900",
        "ETH" | "WSTETH" | "RETH" => "#8c9eff",
        "AUSDC" | "SDAI" | "SUSDE" => "#5f8fb0",
        "SOL" => "#3fcf9b",
        "USDT" => "#6b7a8a",
        _ => "#00b2fc",
    }
}

#[component]
fn ModelsView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    // Exchange balances only, like "use current mix" in the plan form: the
    // plan can only rebalance what sits on the exchange.
    let d = pf.data.read();
    let (rows, total) = by_asset(&d, false);
    drop(d);
    let current: Vec<(String, f64)> = rows.into_iter().map(|r| (r.symbol, r.value)).collect();
    let mixes: Vec<lab::Mix> = MODEL_PORTFOLIOS
        .iter()
        .enumerate()
        .map(|(_, m)| lab::Mix {
            key: m.id.to_string(),
            label: t(lang, m.name).to_string(),
            targets: m.targets.iter().map(|(a, p)| (a.to_string(), *p as f64 / 100.0)).collect(),
            band: m.band_pct as f64 / 100.0,
            color: model_color(m.id),
        })
        .collect();
    rsx! {
        div { class: "pf-stack",
            div { class: "pf-note", style: "font-size: var(--eq-text-sm);",
                Icon { name: "info", size: 14 }
                span { { t(lang, "pf.models.explain") } }
            }
            div { class: "pf-models",
                for m in MODEL_PORTFOLIOS.iter().filter(|m| !m.defi) {
                    ModelCard { key: "{m.id}", id: m.id, current: current.clone(), total }
                }
            }
            h3 { class: "pf-lab-h", { t(lang, "pf.models.defi_title") } }
            div { class: "pf-note", style: "font-size: var(--eq-text-sm);",
                Icon { name: "layers", size: 14 }
                span { { t(lang, "pf.models.no_defi") } }
            }
            div { class: "pf-models",
                for m in MODEL_PORTFOLIOS.iter().filter(|m| m.defi) {
                    ModelCard { key: "{m.id}", id: m.id, current: current.clone(), total }
                }
            }
            lab::ModelLab { mixes, holdings: current.clone() }
            div { class: "pf-note caution",
                Icon { name: "alert", size: 14 }
                span { { t(lang, "pf.models.disclaimer") } }
            }
        }
    }
}

#[component]
fn ModelCard(id: &'static str, current: Vec<(String, f64)>, total: f64) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let Some(m) = model_by_id(id) else { return rsx! {} };
    let swing = match m.swing { "low" => t(lang, "pf.risk.low"), "high" => t(lang, "pf.risk.high"), _ => t(lang, "pf.risk.medium") };
    let swing_chip = match m.swing { "low" => "pf-chip good", "high" => "pf-chip warn", _ => "pf-chip" };

    // Today's share of each model asset; stablecoins pool into the cash line.
    let compare: Vec<(&'static str, u32, f64)> = if total > 0.0 && !m.defi {
        m.targets
            .iter()
            .map(|(a, p)| {
                let v: f64 = current.iter().filter(|(s, _)| if *a == "USDT" { is_cash(s) } else { s == a }).map(|(_, v)| v).sum();
                (*a, *p, v / total * 100.0)
            })
            .collect()
    } else {
        Vec::new()
    };
    let other = 100.0 - compare.iter().map(|c| c.2).sum::<f64>();

    let use_model = move |_| {
        let mut seed = pf.plan_seed;
        let mut view = pf.view;
        seed.set(Some(id));
        view.set("rebalance");
    };
    let test_in_lab = move |_| {
        let mut lab_set = pf.lab_set;
        lab_set.set(lab::Set::Defi);
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("pf-lab-h")) {
            el.scroll_into_view();
        }
    };

    rsx! {
        section { class: "pf-panel pf-model", "aria-labelledby": "pf-model-{id}",
            div { class: "pf-panel-h",
                h2 { id: "pf-model-{id}",
                    span { class: "pf-sw", style: "background: {model_color(id)};", "aria-hidden": "true" }
                    { t(lang, m.name) }
                }
                span { class: swing_chip, { tf(lang, "pf.models.swing", &[("v", swing.to_string())]) } }
            }
            div { class: "pf-panel-b",
                p { class: "pf-model-for", { t(lang, m.who) } }
                div { class: "pf-mix", role: "img", "aria-label": m.targets.iter().map(|(a, p)| format!("{a} {p}%")).collect::<Vec<_>>().join(", "),
                    for (a, p) in m.targets.iter() {
                        i { key: "{a}", style: "width: {p}%; background: {asset_color(a)};" }
                    }
                }
                ul { class: "pf-legend",
                    for (a, p) in m.targets.iter() {
                        li { key: "{a}",
                            span { class: "sw", style: "background: {asset_color(a)};" }
                            if *a == "USDT" { { tf(lang, "pf.models.cash", &[("a", a.to_string())]) } } else { { lab::asset_name(a) } }
                            " {pct(lang, *p as f64, 0)}"
                        }
                    }
                }
                if !compare.is_empty() {
                    div { class: "pf-scroll",
                        table { class: "pf-table",
                            thead { tr {
                                th { { t(lang, "pf.col.asset") } }
                                th { class: "r", { t(lang, "pf.models.col_model") } }
                                th { class: "r", { t(lang, "pf.models.col_yours") } }
                            } }
                            tbody {
                                for (a, p, yours) in compare.iter() {
                                    tr { key: "{a}",
                                        td { if *a == "USDT" { { t(lang, "pf.models.stables") } } else { "{a}" } }
                                        td { class: "num", "{pct(lang, *p as f64, 0)}" }
                                        td { class: "num dim", "{pct(lang, *yours, 1)}" }
                                    }
                                }
                                if other > 0.05 {
                                    tr {
                                        td { { t(lang, "pf.models.other") } }
                                        td { class: "num", "{pct(lang, 0.0, 0)}" }
                                        td { class: "num dim", "{pct(lang, other, 1)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "pf-model-foot",
                if m.defi {
                    span { class: "meta", { t(lang, "pf.models.lab_only") } }
                    button { r#type: "button", class: "pf-btn sm", onclick: test_in_lab,
                        Icon { name: "flask", size: 14 }
                        { t(lang, "pf.models.test_in_lab") }
                    }
                } else {
                    span { class: "meta", { tf(lang, "pf.models.band", &[("v", m.band_pct.to_string())]) } }
                    button { r#type: "button", class: "pf-btn primary sm", onclick: use_model,
                        Icon { name: "repeat", size: 14 }
                        { t(lang, "pf.models.use") }
                    }
                }
            }
        }
    }
}

// ──────────────────────────────── rebalance ──────────────────────────────────

fn bot_label(bots: &[Value], bot_id: &str) -> String {
    bots.iter()
        .find(|b| st(b, "id") == bot_id || st(b, "bot_id") == bot_id)
        .map(|b| {
            let name = opt_st(b, "name").unwrap_or_else(|| bot_id.chars().take(8).collect());
            match opt_st(b, "symbol") {
                Some(s) => format!("{name} · {s}"),
                None => name,
            }
        })
        .unwrap_or_else(|| bot_id.chars().take(8).collect())
}

/// `BTCUSDT` → `BTC` for display; the quote asset itself stays as is.
fn target_asset(symbol: &str, quote: &str) -> String {
    let s = symbol.to_uppercase();
    let q = quote.to_uppercase();
    for delim in ['-', '/', '_'] {
        if let Some((base, _)) = s.split_once(delim) {
            return base.to_string();
        }
    }
    if s != q {
        if let Some(base) = s.strip_suffix(&q) {
            return base.to_string();
        }
    }
    s
}

#[component]
fn RebalanceView() -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut creating = use_signal(|| false);
    let plans = pf.data.read().plans.clone();
    let open = *creating.read() || plans.is_empty() || pf.plan_seed.read().is_some();
    rsx! {
        div { class: "pf-stack",
            div { class: "pf-note", style: "font-size: var(--eq-text-sm);",
                Icon { name: "info", size: 14 }
                span { { t(lang, "pf.reb.explain") } }
            }
            if open {
                PlanForm { creating }
            } else {
                div {
                    button { r#type: "button", class: "pf-btn", onclick: move |_| creating.set(true),
                        Icon { name: "plus", size: 14 }
                        { t(lang, "pf.reb.new") }
                    }
                }
            }
            for p in plans {
                PlanCard { key: "{st(&p, \"plan_id\")}", plan: p.clone() }
            }
        }
    }
}

#[component]
fn PlanCard(plan: Value) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let mut confirm = use_signal(|| None::<&'static str>);
    let mut busy = use_signal(|| false);
    let mut report = use_signal(|| None::<Value>);

    let id = st(&plan, "plan_id").to_string();
    let name = st(&plan, "name").to_string();
    let quote = st(&plan, "quote_asset").to_string();
    let active = plan.get("is_active").and_then(|x| x.as_bool()).unwrap_or(false);
    let bot = bot_label(&pf.data.read().bots, st(&plan, "bot_id"));
    let targets: Vec<(String, f64)> = plan
        .get("targets")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().map(|t| (target_asset(st(t, "symbol"), &quote), numz(t, "weight") * 100.0)).collect())
        .unwrap_or_default();
    let targets_text = targets.iter().map(|(s, w)| format!("{s} {}", pct(lang, *w, 1))).collect::<Vec<_>>().join(" · ");
    let last_error = opt_st(&plan, "last_error");

    let set_active = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            busy.set(true);
            spawn(async move {
                if let Err(err) = call("PUT", &format!("/api/rebalance/{id}"), Some(json!({ "is_active": !active }))).await {
                    pf.say(Tone::Err, friendly_error(lang, &err), Vec::new());
                }
                busy.set(false);
                pf.refresh();
            });
        }
    };
    let execute = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            busy.set(true);
            confirm.set(None);
            spawn(async move {
                match call("POST", &format!("/api/rebalance/{id}/execute"), None).await {
                    Ok(v) => report.set(Some(v)),
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
                pf.refresh();
            });
        }
    };
    let delete = {
        let id = id.clone();
        let name = name.clone();
        move |_| {
            let id = id.clone();
            let name = name.clone();
            busy.set(true);
            spawn(async move {
                match call("DELETE", &format!("/api/rebalance/{id}"), None).await {
                    Ok(_) => pf.say(Tone::Ok, tf(lang, "pf.reb.deleted", &[("s", name)]), Vec::new()),
                    Err(err) => pf.say(Tone::Err, friendly_error(lang, &err), Vec::new()),
                }
                busy.set(false);
                pf.refresh();
            });
        }
    };

    let report_view = report.read().clone().map(|r| {
        let drift: Vec<Value> = r.get("drift").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let orders: Vec<Value> = r.get("orders").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        rsx! {
            div { style: "display: grid; gap: 10px;",
                div { class: "pf-kv",
                    div { dt { { t(lang, "pf.reb.outcome") } } dd { "{st(&r, \"event_type\")}" } }
                    div { dt { { t(lang, "pf.reb.account_value") } } dd { "{fixed(lang, numz(&r, \"total_value\"), 2)} {quote}" } }
                    div { dt { { t(lang, "pf.reb.orders") } } dd { "{orders.len()}" } }
                }
                if !drift.is_empty() {
                    div { class: "pf-scroll",
                        table { class: "pf-table",
                            thead { tr {
                                th { { t(lang, "pf.col.asset") } }
                                th { class: "r", { t(lang, "pf.reb.current") } }
                                th { class: "r", { t(lang, "pf.reb.target") } }
                                th { class: "r", { t(lang, "pf.reb.drift") } }
                            } }
                            tbody {
                                for (i, e) in drift.iter().enumerate() {
                                    tr { key: "{i}",
                                        td { "{target_asset(st(e, \"symbol\"), &quote)}" }
                                        td { class: "num", "{pct(lang, numz(e, \"current_weight\") * 100.0, 2)}" }
                                        td { class: "num", "{pct(lang, numz(e, \"target_weight\") * 100.0, 2)}" }
                                        td { class: "num", "{pct_signed(lang, numz(e, \"drift\") * 100.0)}" }
                                    }
                                }
                            }
                        }
                    }
                }
                if !orders.is_empty() {
                    div { class: "pf-scroll",
                        table { class: "pf-table",
                            thead { tr {
                                th { { t(lang, "pf.reb.symbol") } }
                                th { { t(lang, "pf.reb.side") } }
                                th { class: "r", { t(lang, "pf.col.quantity") } }
                                th { class: "r", { t(lang, "pf.col.price") } }
                                th { { t(lang, "pf.reb.status") } }
                            } }
                            tbody {
                                for (i, o) in orders.iter().enumerate() {
                                    {
                                        let err = opt_st(o, "error");
                                        let chip = if err.is_some() { "pf-chip bad" } else { "pf-chip" };
                                        let side = st(o, "side").to_ascii_lowercase();
                                        rsx! {
                                            tr { key: "{i}",
                                                td { "{st(o, \"symbol\")}" }
                                                td { class: if side.contains("buy") { "pos" } else { "neg" }, "{st(o, \"side\")}" }
                                                td { class: "num", "{qty(lang, numz(o, \"quantity\"))}" }
                                                td { class: "num", "{fixed(lang, numz(o, \"price\"), 4)}" }
                                                td { class: "wrap",
                                                    span { class: chip, "{st(o, \"status\")}" }
                                                    if let Some(e) = err { span { class: "pf-cell-sub", "{e}" } }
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
    });

    rsx! {
        section { class: "pf-panel pf-plan",
            div { class: "pf-panel-h",
                div { style: "display: flex; align-items: center; gap: 10px; flex-wrap: wrap;",
                    h2 { "{name}" }
                    span { class: if active { "pf-chip live" } else { "pf-chip" }, { if active { t(lang, "pf.reb.active") } else { t(lang, "pf.reb.paused") } } }
                }
                span { class: "pf-row-actions",
                    button { r#type: "button", class: "pf-btn execute sm", disabled: *busy.read(), onclick: move |_| confirm.set(Some("execute")),
                        Icon { name: "play", size: 14 }
                        { t(lang, "pf.reb.execute") }
                    }
                    button { r#type: "button", class: "pf-btn sm", disabled: *busy.read(), onclick: set_active, { if active { t(lang, "pf.reb.pause") } else { t(lang, "pf.reb.resume") } } }
                    button { r#type: "button", class: "pf-btn ghost sm", title: t(lang, "pf.reb.delete"), "aria-label": t(lang, "pf.reb.delete"), onclick: move |_| confirm.set(Some("delete")), Icon { name: "trash", size: 14 } }
                }
            }
            div { class: "pf-panel-b",
                div { class: "pf-chiprow",
                    for (s, w) in targets.iter() {
                        span { key: "{s}", class: "pf-chip mono", "{s} {pct(lang, *w, 1)}" }
                    }
                }
                dl { class: "pf-kv", style: "margin: 0;",
                    div { dt { { t(lang, "pf.reb.bot") } } dd { "{bot}" } }
                    div { dt { { t(lang, "pf.reb.quote") } } dd { "{quote}" } }
                    div { dt { { t(lang, "pf.reb.threshold") } } dd { "{pct(lang, numz(&plan, \"drift_threshold\") * 100.0, 1)}" } }
                    div { dt { { t(lang, "pf.reb.min_trade") } } dd { "{fixed(lang, numz(&plan, \"min_trade_value\"), 2)} {quote}" } }
                    div { dt { { t(lang, "pf.reb.cooldown") } } dd { { tf(lang, "pf.reb.minutes", &[("n", fixed(lang, numz(&plan, "cooldown_seconds") / 60.0, 0))]) } } }
                    div { dt { { t(lang, "pf.reb.last_run") } } dd { "{ago(lang, ts_ms(plan.get(\"last_rebalanced_at\")))}" } }
                    div { dt { { t(lang, "pf.reb.last_check") } } dd { "{ago(lang, ts_ms(plan.get(\"last_check_at\")))}" } }
                }
                if let Some(e) = last_error {
                    div { class: "pf-note caution", Icon { name: "alert", size: 14 } span { { tf(lang, "pf.reb.last_error", &[("e", e)]) } } }
                }
                if *confirm.read() == Some("execute") {
                    div { class: "pf-confirm", role: "alertdialog", "aria-label": t(lang, "pf.reb.confirm_title"),
                        p { strong { { t(lang, "pf.reb.confirm_title") } } }
                        p { { tf(lang, "pf.reb.confirm_body", &[("bot", bot.clone()), ("targets", targets_text.clone())]) } }
                        div { class: "pf-form-foot",
                            button { r#type: "button", class: "pf-btn primary", disabled: *busy.read(), onclick: execute, { t(lang, "pf.reb.confirm_execute") } }
                            button { r#type: "button", class: "pf-btn ghost", onclick: move |_| confirm.set(None), { t(lang, "pf.action.cancel") } }
                        }
                    }
                }
                if *confirm.read() == Some("delete") {
                    div { class: "pf-confirm",
                        p { { tf(lang, "pf.reb.delete_body", &[("s", name.clone())]) } }
                        div { class: "pf-form-foot",
                            button { r#type: "button", class: "pf-btn danger", disabled: *busy.read(), onclick: delete, { t(lang, "pf.reb.delete") } }
                            button { r#type: "button", class: "pf-btn ghost", onclick: move |_| confirm.set(None), { t(lang, "pf.action.cancel") } }
                        }
                    }
                }
                if *busy.read() && report.read().is_none() {
                    div { class: "dim", style: "font-size: var(--eq-text-sm);", { t(lang, "pf.reb.working") } }
                }
                {report_view}
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct TargetDraft {
    asset: String,
    pct: String,
}

#[component]
fn PlanForm(creating: Signal<bool>) -> Element {
    let pf = use_context::<Pf>();
    let lang = pf.lang;
    let bots = pf.data.read().bots.clone();
    let seed = pf.plan_seed.peek().and_then(model_by_id);
    let mut plan_seed = pf.plan_seed;
    let mut name = use_signal(|| seed.map(|m| t(lang, m.name).to_string()).unwrap_or_default());
    let mut bot_id = use_signal(|| bots.first().map(|b| opt_st(b, "id").or_else(|| opt_st(b, "bot_id")).unwrap_or_default()).unwrap_or_default());
    let mut quote = use_signal(|| "USDT".to_string());
    let mut targets = use_signal(|| match seed {
        Some(m) => m.targets.iter().map(|(a, p)| TargetDraft { asset: (*a).into(), pct: format!("{p}") }).collect(),
        None => vec![
            TargetDraft { asset: "BTC".into(), pct: "50".into() },
            TargetDraft { asset: "ETH".into(), pct: "30".into() },
            TargetDraft { asset: "USDT".into(), pct: "20".into() },
        ],
    });
    let mut threshold = use_signal(|| seed.map(|m| format!("{}", m.band_pct)).unwrap_or_else(|| "5".to_string()));
    let mut min_trade = use_signal(|| "10".to_string());
    // Models rebalance at most once a day; churn costs fees and buys nothing.
    let mut cooldown = use_signal(|| if seed.is_some() { "1440".to_string() } else { "5".to_string() });
    let mut start_active = use_signal(|| true);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let parse = |s: &str| s.replace(',', ".").trim().parse::<f64>().ok();
    let sum: f64 = targets.read().iter().filter_map(|t| parse(&t.pct)).sum();
    let sum_ok = (sum - 100.0).abs() < 0.01;
    let assets: Vec<String> = targets.read().iter().map(|t| t.asset.trim().to_uppercase()).collect();
    let dup = assets.iter().enumerate().any(|(i, a)| !a.is_empty() && assets[..i].contains(a));
    let threshold_v = parse(&threshold.read());
    let ready = !*busy.read()
        && !name.read().trim().is_empty()
        && !bot_id.read().is_empty()
        && !quote.read().trim().is_empty()
        && sum_ok
        && !dup
        && targets.read().iter().all(|t| !t.asset.trim().is_empty() && parse(&t.pct).is_some_and(|p| p >= 0.0))
        && threshold_v.is_some_and(|v| v > 0.0 && v <= 100.0);

    let use_current = move |_| {
        let d = pf.data.read();
        let (rows, total) = by_asset(&d, false);
        drop(d);
        if total <= 0.0 {
            return;
        }
        let top: Vec<_> = rows.into_iter().take(8).collect();
        let top_total: f64 = top.iter().map(|r| r.value).sum();
        let mut drafts: Vec<TargetDraft> = Vec::new();
        let mut used = 0.0;
        for (i, r) in top.iter().enumerate() {
            let p = if i + 1 == top.len() { 100.0 - used } else { (r.value / top_total * 100.0 * 10.0).round() / 10.0 };
            used += p;
            drafts.push(TargetDraft { asset: r.symbol.clone(), pct: format!("{:.1}", p) });
        }
        targets.set(drafts);
    };

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        if !ready {
            return;
        }
        let q = quote.peek().trim().to_uppercase();
        let drafts = targets.peek().clone();
        // Weights must sum to 1 within 0.0001: round to 6 places and give the
        // rounding remainder to the last target.
        let mut weights: Vec<f64> = drafts.iter().map(|t| (parse(&t.pct).unwrap_or(0.0) / 100.0 * 1e6).round() / 1e6).collect();
        let rest: f64 = weights[..weights.len() - 1].iter().sum();
        if let Some(last) = weights.last_mut() {
            *last = ((1.0 - rest) * 1e6).round() / 1e6;
        }
        let target_json: Vec<Value> = drafts
            .iter()
            .zip(weights)
            .map(|(t, w)| {
                let a = t.asset.trim().to_uppercase();
                let symbol = if a == q { a } else { format!("{a}{q}") };
                json!({ "symbol": symbol, "weight": format!("{w:.6}") })
            })
            .collect();
        let body = json!({
            "bot_id": bot_id.peek().clone(),
            "name": name.peek().trim(),
            "quote_asset": q,
            "targets": target_json,
            "drift_threshold": format!("{:.6}", threshold_v.unwrap_or(5.0) / 100.0),
            "min_trade_value": format!("{:.2}", parse(&min_trade.peek()).unwrap_or(0.0).max(0.0)),
            "cooldown_seconds": (parse(&cooldown.peek()).unwrap_or(5.0).max(0.0) * 60.0) as i64,
            "is_active": *start_active.peek(),
        });
        busy.set(true);
        error.set(None);
        spawn(async move {
            match call("POST", "/api/rebalance", Some(body)).await {
                Ok(_) => {
                    pf.say(Tone::Ok, t(lang, "pf.reb.created"), Vec::new());
                    creating.set(false);
                    plan_seed.set(None);
                    pf.refresh();
                }
                Err(err) => {
                    let msg = if err.contains("HTTP 400") { t(lang, "pf.reb.err_invalid").to_string() } else { friendly_error(lang, &err) };
                    error.set(Some(msg));
                }
            }
            busy.set(false);
        });
    };

    if bots.is_empty() {
        return rsx! {
            section { class: "pf-panel",
                div { class: "pf-empty",
                    h2 { { t(lang, "pf.reb.need_bot_title") } }
                    p { { t(lang, "pf.reb.need_bot_body") } }
                    Link { class: "pf-btn primary", to: Route::BotWizardRoute { lang }, { t(lang, "pf.reb.need_bot_cta") } }
                }
            }
        };
    }

    let has_plans = !pf.data.read().plans.is_empty();
    let rows = targets.read().clone();
    let n_rows = rows.len();

    rsx! {
        section { class: "pf-panel", "aria-labelledby": "pf-plan-h",
            div { class: "pf-panel-h",
                h2 { id: "pf-plan-h", { t(lang, "pf.reb.new") } }
                if has_plans || seed.is_some() {
                    button { r#type: "button", class: "pf-btn ghost sm", onclick: move |_| { creating.set(false); plan_seed.set(None); }, { t(lang, "pf.action.cancel") } }
                }
            }
            if let Some(m) = seed {
                div { class: "pf-panel-b", style: "padding-bottom: 0;",
                    div { class: "pf-note", Icon { name: "info", size: 14 } span { { tf(lang, "pf.models.seeded", &[("m", t(lang, m.name).to_string())]) } } }
                }
            }
            form { class: "pf-panel-b pf-form", onsubmit: submit,
                div { class: "pf-fields",
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.name") } }
                        input { class: "pf-input", placeholder: t(lang, "pf.reb.name_ph"), maxlength: "60", value: "{name}", oninput: move |e| name.set(e.value()) }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.bot") } }
                        select { class: "pf-select", value: "{bot_id}", onchange: move |e| bot_id.set(e.value()),
                            for b in bots.iter() {
                                {
                                    let id = opt_st(b, "id").or_else(|| opt_st(b, "bot_id")).unwrap_or_default();
                                    let label = bot_label(&bots, &id);
                                    rsx! { option { key: "{id}", value: "{id}", selected: *bot_id.read() == id, "{label}" } }
                                }
                            }
                        }
                        small { { t(lang, "pf.reb.bot_hint") } }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.quote") } }
                        input { class: "pf-input mono", maxlength: "10", value: "{quote}", oninput: move |e| quote.set(e.value().to_uppercase()) }
                    }
                }
                fieldset { class: "pf-field", style: "border: 0; padding: 0; margin: 0;",
                    legend { style: "font: 600 var(--eq-text-xs)/1.3 Inter, sans-serif; color: var(--pf-text-2); margin-bottom: 6px; padding: 0;", { t(lang, "pf.reb.targets") } }
                    div { class: "pf-targets",
                        for (i, row) in rows.into_iter().enumerate() {
                            div { key: "{i}", class: "pf-target",
                                input { class: "pf-input mono", "aria-label": t(lang, "pf.col.asset"), placeholder: "BTC", value: "{row.asset}", oninput: move |e| targets.with_mut(|v| v[i].asset = e.value().to_uppercase()) }
                                input { class: "pf-input mono", "aria-label": t(lang, "pf.col.weight"), inputmode: "decimal", value: "{row.pct}", oninput: move |e| targets.with_mut(|v| v[i].pct = e.value()) }
                                button { r#type: "button", class: "pf-btn ghost sm", disabled: n_rows <= 1, "aria-label": t(lang, "pf.reb.remove_target"), onclick: move |_| targets.with_mut(|v| { v.remove(i); }), Icon { name: "x", size: 14 } }
                            }
                        }
                    }
                    div { class: "pf-form-foot", style: "margin-top: 8px;",
                        button { r#type: "button", class: "pf-btn sm", onclick: move |_| targets.with_mut(|v| v.push(TargetDraft { asset: String::new(), pct: "0".into() })),
                            Icon { name: "plus", size: 14 }
                            { t(lang, "pf.reb.add_target") }
                        }
                        button { r#type: "button", class: "pf-btn sm", onclick: use_current, { t(lang, "pf.reb.use_current") } }
                        span { class: if sum_ok { "pf-sum pos" } else { "pf-sum warn" }, { tf(lang, "pf.reb.sum", &[("v", pct(lang, sum, 1))]) } }
                        if dup { span { class: "pf-sum neg", { t(lang, "pf.reb.dup") } } }
                    }
                }
                div { class: "pf-fields",
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.threshold") } }
                        input { class: "pf-input mono", inputmode: "decimal", value: "{threshold}", oninput: move |e| threshold.set(e.value()) }
                        small { { t(lang, "pf.reb.threshold_hint") } }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.min_trade") } }
                        input { class: "pf-input mono", inputmode: "decimal", value: "{min_trade}", oninput: move |e| min_trade.set(e.value()) }
                        small { { t(lang, "pf.reb.min_trade_hint") } }
                    }
                    label { class: "pf-field",
                        span { { t(lang, "pf.reb.cooldown_min") } }
                        input { class: "pf-input mono", inputmode: "numeric", value: "{cooldown}", oninput: move |e| cooldown.set(e.value()) }
                    }
                }
                label { class: "pf-check", input { r#type: "checkbox", checked: *start_active.read(), onchange: move |e| start_active.set(e.checked()) } { t(lang, "pf.reb.start_active") } }
                if let Some(e) = error.read().clone() {
                    div { class: "pf-note caution", role: "alert", Icon { name: "alert", size: 14 } span { "{e}" } }
                }
                div { class: "pf-form-foot",
                    button { r#type: "submit", class: "pf-btn primary", disabled: !ready,
                        if *busy.read() { { t(lang, "pf.reb.creating") } } else { { t(lang, "pf.reb.create") } }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;

    #[test]
    fn every_model_sums_to_100_with_unique_assets_and_ids() {
        for (i, m) in MODEL_PORTFOLIOS.iter().enumerate() {
            assert_eq!(m.targets.iter().map(|(_, p)| p).sum::<u32>(), 100, "{}", m.id);
            for (j, (a, _)) in m.targets.iter().enumerate() {
                assert!(!m.targets[..j].iter().any(|(b, _)| b == a), "{} repeats {a}", m.id);
            }
            assert!(m.band_pct > 0 && m.band_pct <= 100, "{}", m.id);
            assert!(!MODEL_PORTFOLIOS[..i].iter().any(|o| o.id == m.id), "duplicate id {}", m.id);
            assert!(model_by_id(m.id).is_some());
        }
    }

    #[test]
    fn defi_models_hold_only_known_feeds_and_exchange_models_hold_none() {
        for m in MODEL_PORTFOLIOS {
            let has_defi = m.targets.iter().any(|(a, _)| lab::is_defi(a));
            assert_eq!(has_defi, m.defi, "{}", m.id);
        }
    }

    #[test]
    fn every_model_string_is_translated() {
        for m in MODEL_PORTFOLIOS {
            for key in [m.name, m.who] {
                assert_ne!(t(Language::EnUs, key), key, "missing en-us copy for {key}");
            }
        }
    }
}
