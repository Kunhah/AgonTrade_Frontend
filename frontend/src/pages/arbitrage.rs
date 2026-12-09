//! Arbitrage panel.
//!
//! Front door to the `AgonTrade_Arbitrage` service — a standalone Rust
//! container that runs cross-venue spot arbitrage, maker-rebate arbitrage, and
//! the fused **cash-and-carry** (spot-perp funding) strategy. The browser calls
//! `/api/arbitrage/...` same-origin; the frontend server reverse-proxies those
//! to the container with the caller's AgonTrade session token (see
//! `backend/src/arbitrage_proxy.rs`). All data here is read live from that
//! service's Axum API (`/api/v1/...`).
//!
//! Branding follows AgonTrade's accent system (`--accent-brand` and friends)
//! so white-label tenants re-skin it for free, while the layout draws on the
//! mint/teal arbitrage design language the feature shipped with.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;
use crate::components::onchain_connect::OnChainConnectCard;
use crate::components::exchange_connect_button::ExchangeConnectButton;
use serde_json::Value;
use std::collections::BTreeMap;

use crate::i18n::{t, Language};
use crate::seo::{apply_seo, dashboard_seo};

/// `t()` with `{name}` placeholders filled in, so a translation can put the
/// values wherever its grammar needs them.
fn tf(lang: Language, key: &'static str, args: &[(&str, String)]) -> String {
    let mut out = t(lang, key).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Singular or plural key by count (`{n}` is filled in).
fn tn(lang: Language, one: &'static str, many: &'static str, n: usize) -> String {
    tf(lang, if n == 1 { one } else { many }, &[("n", n.to_string())])
}

const PAGE_CSS: &str = r#"
    /* === Arbitrage terminal ===
       The terminal desk of DESIGN.md: flat raised panels on hairlines, 8px
       corners, pill chips, sentence-case Inter for every label a person reads
       and Plex Mono only for figures, logs and symbols. Uppercase stays for
       the 11px micro-labels (table heads, buttons). Everything keys off
       --accent-brand & friends so white-label tenants re-skin it for free. */
    .arb-shell {
        --arb-accent: var(--accent-brand, #00b2fc);
        --arb-accent-strong: var(--accent-brand-light, #7fd3ff);
        --arb-accent-2: var(--accent-gold, #d0b06a);
        --arb-bg-0: #05080d;
        --arb-bg-1: #0b1118;
        --arb-bg-2: #11151e;
        --arb-line-1: rgba(211, 223, 236, 0.13);
        --arb-line-2: rgba(211, 223, 236, 0.24);
        --arb-line-3: rgba(0, 178, 252, 0.224);
        --arb-text-1: #f5f7fb;
        --arb-text-2: rgba(237, 243, 248, 0.86);
        --arb-text-3: #8a98a8;
        --arb-text-4: rgba(223, 227, 239, 0.62);
        --arb-good: #3fcf9b;
        --arb-warn: #ff8a5c;
        --arb-bad: #ff4757;
        --arb-mono: "IBM Plex Mono", "IBM Plex Mono Fallback", SFMono-Regular, Consolas, monospace;
        --arb-shadow-tile: var(--eq-elev-2, 0 2px 4px rgba(0, 0, 0, 0.30), 0 8px 24px rgba(0, 0, 0, 0.28));
        max-width: 1240px;
        margin: 0 auto;
        /* Top pad clears the fixed-top navbar — matches the other dashboards.
           (Was 1.5rem, which hid the page header behind the navbar.) */
        padding: 7rem clamp(0.85rem, 2vw, 1.6rem) 4rem;
        color: var(--arb-text-2);
        --arb-sans: "Inter", "Inter Fallback", system-ui, -apple-system, "Segoe UI", sans-serif;
        --arb-display: "Inter Tight", "Inter Tight Fallback", var(--arb-sans);
        --arb-wash-ink: #d2edff;
        --arb-r: 8px;
        --arb-r-sm: 6px;
        font-family: var(--arb-sans);
        font-size: 0.875rem;
        line-height: 1.45;
    }
    /* Mounted inside the dashboard workspace: no navbar to clear, the
       workspace sets the width, and the header shrinks to the mode switch. */
    .arb-shell.arb-shell--embedded { max-width: none; margin: 0; padding: 0.4rem 0 1rem; }
    .arb-shell--embedded .arb-hero { padding: 0; margin-bottom: 1rem; border: 0; background: none; }
    .arb-shell--embedded .arb-hero-top { justify-content: flex-end; }
    /* Page header: title and plain summary, the mode switch, plan limits. */
    .arb-hero {
        position: relative;
        overflow: hidden;
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r);
        padding: 1.5rem 1.6rem;
        margin-bottom: 1.8rem;
        background: var(--arb-bg-1);
        box-shadow: var(--arb-shadow-tile);
    }
    .arb-hero > * { position: relative; }
    .arb-h {
        font-size: clamp(1.5rem, 2.8vw, 2.1rem);
        font-weight: 700;
        letter-spacing: -0.015em;
        margin: 0 0 0.5rem 0;
        line-height: 1.1;
        color: var(--arb-text-1);
        font-family: var(--arb-display);
        text-wrap: balance;
    }
    .arb-sub {
        color: var(--arb-text-3);
        margin: 0;
        font-size: 0.9375rem;
        line-height: 1.55;
        max-width: 70ch;
    }
    .arb-plan {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.55rem 1.1rem;
        margin-top: 1.15rem;
        padding-top: 1rem;
        border-top: 1px solid var(--arb-line-1);
        font-family: var(--arb-sans);
        font-size: 0.8125rem;
        color: var(--arb-text-3);
    }
    .arb-plan .tier {
        font-weight: 700;
        color: var(--arb-bg-0);
        background: var(--arb-accent);
        padding: 0.2rem 0.7rem;
        border-radius: 999px;
        letter-spacing: 0.06em;
        font-size: 0.6875rem;
    }
    .arb-plan .meter { color: var(--arb-text-3); }
    .arb-plan .meter b { color: var(--arb-text-1); font-variant-numeric: tabular-nums; margin-left: 0.15rem; font-family: var(--arb-mono); font-weight: 600; }
    .arb-plan .live-on { color: var(--arb-accent-strong); font-weight: 700; }
    .arb-plan .live-off { color: var(--arb-warn); font-weight: 700; }
    .arb-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(248px, 1fr));
        gap: 0.9rem;
    }
    .arb-card {
        position: relative;
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r);
        padding: 1.15rem 1.2rem;
        background: var(--arb-bg-1);
        transition: border-color 160ms ease, background-color 160ms ease;
    }
    .arb-card:hover { border-color: rgba(0, 178, 252, 0.21); background: rgba(255, 255, 255, 0.04); }
    .arb-card h3 { margin: 0 0 0.4rem 0; font-size: 1rem; font-weight: 700; color: var(--arb-text-1); }
    .arb-card p { margin: 0; color: var(--arb-text-3); font-size: 0.875rem; line-height: 1.5; }
    .arb-metric { display: flex; align-items: baseline; gap: 0.5rem; margin-top: 0.7rem; }
    .arb-metric .v { font-size: 1.55rem; font-weight: 600; font-variant-numeric: tabular-nums; color: var(--arb-accent-strong); font-family: var(--arb-mono); }
    .arb-metric .l {
        color: var(--arb-text-3);
        font-size: 0.8125rem;
        font-family: var(--arb-sans);
    }
    /* Section heading inside a view. */
    .arb-section-h {
        font-family: var(--arb-sans);
        font-size: 1.125rem;
        font-weight: 650;
        color: var(--arb-text-1);
        margin: 1.7rem 0 0.8rem;
        line-height: 1.3;
        text-wrap: balance;
    }
    .arb-table {
        width: 100%;
        border-collapse: collapse;
        font-size: 0.875rem;
        border: 1px solid var(--arb-line-1);
        background: var(--arb-bg-1);
    }
    .arb-table th {
        text-align: left;
        font-family: var(--arb-sans);
        color: var(--arb-text-3);
        font-weight: 600;
        padding: 0.6rem 0.75rem;
        border-bottom: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.03);
        text-transform: uppercase;
        letter-spacing: 0.06em;
        font-size: 0.6875rem;
    }
    .arb-table td {
        padding: 0.65rem 0.75rem;
        border-bottom: 1px solid var(--arb-line-1);
        color: var(--arb-text-2);
        font-variant-numeric: tabular-nums;
    }
    .arb-table tbody tr:last-child td { border-bottom: none; }
    .arb-table tbody tr:hover td { background: rgba(255, 255, 255, 0.02); }
    /* Latency panel: keep the wide stats table scrollable on narrow screens,
       and render the probed URL as a dim monospace subtitle under each venue. */
    .arb-table-wrap { width: 100%; overflow-x: auto; margin-bottom: 1.1rem; }
    .arb-mono-sub {
        display: block;
        font-family: var(--arb-mono);
        font-size: 0.72rem;
        color: var(--arb-text-3);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        max-width: 22rem;
    }
    /* The auto-selected endpoint's region + "fastest of N" annotation. */
    .arb-pick { font-size: 0.74rem; color: var(--arb-accent); font-weight: 600; }
    /* Dim sub-row listing the losing candidate endpoints under each venue. */
    .arb-alt-row td {
        padding-top: 0.15rem;
        font-family: var(--arb-mono);
        font-size: 0.72rem;
        color: var(--arb-text-3);
        border-bottom: 1px solid var(--arb-line-1);
    }
    .arb-alt-label { color: var(--arb-text-2); }
    .arb-pill {
        display: inline-flex;
        align-items: center;
        gap: 0.35rem;
        font-family: var(--arb-sans);
        padding: 0.2rem 0.65rem;
        border-radius: 999px;
        font-size: 0.75rem;
        font-weight: 600;
        border: 1px solid transparent;
        background: color-mix(in srgb, var(--arb-good) 16%, transparent);
        color: var(--arb-good);
    }
    .arb-pill.warn {
        background: color-mix(in srgb, var(--arb-warn) 16%, transparent);
        color: var(--arb-warn);
    }
    .arb-empty {
        border: 1px dashed var(--arb-line-2);
        border-radius: var(--arb-r);
        padding: 1.8rem;
        text-align: center;
        color: var(--arb-text-2);
        font-size: 0.92rem;
        background: rgba(255, 255, 255, 0.012);
    }
    .arb-chips { display: flex; flex-wrap: wrap; gap: 0.45rem; margin-top: 0.7rem; }
    .arb-chip {
        font-family: var(--arb-sans);
        font-size: 0.75rem;
        padding: 0.28rem 0.6rem;
        border-radius: 999px;
        background: color-mix(in srgb, var(--arb-accent) 8%, transparent);
        border: 1px solid var(--arb-line-3);
        color: var(--arb-wash-ink);
    }
    .arb-note {
        margin-top: 1.5rem;
        background: rgba(255, 255, 255, 0.02);
        padding: 0.75rem 1rem;
        color: var(--arb-text-2);
        font-size: 0.86rem;
        line-height: 1.5;
        border: 1px solid var(--arb-line-2);
        border-radius: var(--arb-r);
    }
    /* Status-filter chips above the trade table — the smaller console-button
       look so the active chip matches the page's active styling everywhere. */
    .arb-filters {
        display: flex;
        flex-wrap: wrap;
        gap: 0.4rem;
        margin: 0.3rem 0 1rem;
    }
    .arb-filter {
        appearance: none;
        font-family: var(--arb-sans);
        border: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        padding: 0.4rem 0.95rem;
        border-radius: 999px;
        font-size: 0.8125rem;
        font-weight: 600;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-filter:hover { border-color: var(--arb-line-3); color: var(--arb-text-1); }
    .arb-filter.active {
        background: var(--arb-accent);
        border-color: var(--arb-accent);
        color: var(--eq-accent-ink-on, #04101f);
    }
    /* Small stat cards used by the realized-by-cause row under the PnL grid. */
    .arb-stat-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
        gap: 0.7rem;
        margin-top: 0.8rem;
    }
    .arb-stat {
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r);
        padding: 0.95rem 1rem;
        background: var(--arb-bg-1);
    }
    .arb-stat .sl {
        font-family: var(--arb-sans);
        color: var(--arb-text-3);
        font-size: 0.8125rem;
        margin: 0 0 0.4rem 0;
        font-weight: 500;
    }
    .arb-stat .sv { font-size: 1.35rem; font-weight: 650; font-variant-numeric: tabular-nums; color: var(--arb-text-1); }
    /* Figures take the mono face; word values ("Online", "Live") stay Inter. */
    .arb-stat .sv.fig { font-family: var(--arb-mono); font-weight: 600; }
    .arb-stat .sv.pos { color: var(--arb-good); }
    .arb-stat .sv.neg { color: var(--arb-bad); }
    .arb-stat .sv.flat { color: var(--arb-text-2); }
    .arb-stat .sh { color: var(--arb-text-4); font-size: 0.75rem; margin: 0.3rem 0 0 0; line-height: 1.45; }
    .arb-loadmore {
        appearance: none;
        font-family: var(--arb-sans);
        margin-top: 1rem;
        border: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        padding: 0.5rem 1.15rem;
        border-radius: var(--arb-r);
        font-size: 0.75rem;
        font-weight: 700;
        letter-spacing: 0.04em;
        text-transform: uppercase;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-loadmore:hover:not(:disabled) { border-color: var(--arb-line-3); color: var(--arb-text-1); background: rgba(255, 255, 255, 0.05); }
    .arb-loadmore:disabled { opacity: 0.5; cursor: default; }
    .arb-num { text-align: right; font-variant-numeric: tabular-nums; font-family: var(--arb-mono); font-size: 0.8125rem; }
    .arb-num.pos { color: var(--arb-good); }
    .arb-num.neg { color: var(--arb-bad); }
    .arb-num.flat { color: var(--arb-text-2); }
    .arb-table tr.bad td { background: color-mix(in srgb, var(--arb-bad) 8%, transparent); }
    .arb-drop {
        margin-left: 0.4rem;
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        font-weight: 700;
        color: var(--arb-bad);
        border: 1px solid color-mix(in srgb, var(--arb-bad) 45%, transparent);
        border-radius: 999px;
        padding: 0.05rem 0.4rem;
        letter-spacing: 0.04em;
    }
    .arb-perf-section { margin-top: 0.4rem; }
    /* Bot create/edit form. */
    .arb-form {
        position: relative;
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r);
        padding: 1.25rem 1.3rem;
        margin-bottom: 1.3rem;
        background: var(--arb-bg-1);
        box-shadow: var(--arb-shadow-tile);
    }
    .arb-form-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
        gap: 0.8rem 0.95rem;
        margin-top: 0.7rem;
    }
    .arb-field { display: flex; flex-direction: column; gap: 0.3rem; }
    .arb-field label {
        font-family: var(--arb-sans);
        color: var(--arb-text-2);
        font-size: 0.8125rem;
        font-weight: 500;
    }
    .arb-field .hint {
        color: var(--arb-text-4);
        font-size: 0.75rem;
        line-height: 1.4;
        font-family: inherit;
        text-transform: none;
        font-weight: 400;
    }
    .arb-field input,
    .arb-field select,
    .arb-field textarea {
        appearance: none;
        border: 1px solid var(--arb-line-2);
        background: var(--arb-bg-0);
        color: var(--arb-text-1);
        padding: 0.55rem 0.7rem;
        border-radius: var(--arb-r-sm);
        font-size: 0.875rem;
        font-variant-numeric: tabular-nums;
        transition: border-color 160ms ease, box-shadow 160ms ease;
        font-family: inherit;
    }
    .arb-field textarea {
        font-family: var(--arb-mono);
        line-height: 1.5;
        resize: vertical;
    }
    .arb-field select { cursor: pointer; }
    .arb-field input:focus,
    .arb-field select:focus,
    .arb-field textarea:focus {
        outline: none;
        border-color: var(--arb-accent);
        box-shadow: 0 0 0 2px var(--eq-focus-halo, #04070c), 0 0 0 4px var(--arb-accent-strong);
    }
    .arb-field input[type="checkbox"] {
        width: auto;
        margin-right: 0.45rem;
        vertical-align: middle;
    }
    .arb-form-msg.warn { color: var(--arb-warn); }
    /* Raw log tail — a mono console block with level-tinted lines. */
    .arb-log {
        border: 1px solid var(--arb-line-1);
        background: var(--arb-bg-0);
        border-radius: var(--arb-r);
        padding: 0.6rem 0.75rem;
        max-height: 22rem;
        overflow: auto;
        font-family: var(--arb-mono);
        font-size: 0.76rem;
        line-height: 1.65;
    }
    .arb-log-line { display: flex; gap: 0.7rem; white-space: pre-wrap; }
    .arb-log-line .ts { color: var(--arb-text-4); flex: 0 0 auto; }
    .arb-log-line .lvl {
        flex: 0 0 3.4rem;
        text-transform: uppercase;
        letter-spacing: 0.04em;
        color: var(--arb-text-3);
    }
    .arb-log-line .msg { color: var(--arb-text-2); }
    .arb-log-line.lvl-warn .lvl, .arb-log-line.lvl-warning .lvl { color: var(--arb-warn); }
    .arb-log-line.lvl-error .lvl { color: var(--arb-bad); }
    .arb-log-line.lvl-info .lvl { color: var(--arb-accent-strong); }
    .arb-code {
        display: block;
        margin: 0.5rem 0;
        font-family: var(--arb-mono);
        font-size: 0.78rem;
        color: var(--arb-accent-strong);
        background: var(--arb-bg-0);
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r-sm);
        padding: 0.45rem 0.6rem;
        overflow-x: auto;
        white-space: pre;
    }
    .arb-acct {
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
        font-family: var(--arb-sans);
        border: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        padding: 0.4rem 0.9rem;
        border-radius: 999px;
        font-size: 0.8125rem;
        cursor: pointer;
        margin: 0.2rem 0.3rem 0.2rem 0;
        transition: all 0.15s ease;
    }
    .arb-acct:hover { border-color: var(--arb-line-3); color: var(--arb-text-1); }
    .arb-acct.on {
        border-color: var(--arb-accent);
        color: var(--arb-text-1);
        background: color-mix(in srgb, var(--arb-accent) 12%, transparent);
        font-weight: 600;
    }
    /* Per-pair / per-exchange config cards — each item edits its own tuning. */
    .arb-cfg-card {
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r);
        background: var(--arb-bg-1);
        padding: 0.7rem 0.85rem;
        margin: 0.55rem 0;
    }
    .arb-cfg-head {
        display: flex;
        align-items: center;
        gap: 0.6rem;
        margin-bottom: 0.55rem;
    }
    .arb-cfg-title {
        flex: 1 1 auto;
        font-family: var(--arb-mono);
        font-size: 0.9rem;
        letter-spacing: 0.02em;
        text-transform: uppercase;
        border: 1px solid var(--arb-line-1);
        background: rgba(2, 5, 11, 0.85);
        color: var(--arb-text-1);
        padding: 0.4rem 0.6rem;
        border-radius: var(--arb-r-sm);
    }
    .arb-cfg-title:focus {
        outline: none;
        border-color: var(--arb-accent);
        box-shadow: 0 0 0 2px var(--eq-focus-halo, #04070c), 0 0 0 4px var(--arb-accent-strong);
    }
    .arb-cfg-name {
        flex: 1 1 auto;
        font-family: var(--arb-sans);
        font-size: 0.9375rem;
        color: var(--arb-text-1);
        font-weight: 600;
    }
    .arb-cfg-grid {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
        gap: 0.55rem 0.7rem;
    }
    .arb-cfg-grid .arb-field label { font-size: 0.75rem; }
    .arb-cfg-remove {
        flex: 0 0 auto;
        appearance: none;
        border: 1px solid var(--arb-line-1);
        background: transparent;
        color: var(--arb-text-3);
        width: 1.9rem;
        height: 1.9rem;
        border-radius: var(--arb-r-sm);
        cursor: pointer;
        font-size: 0.85rem;
        line-height: 1;
        transition: all 0.15s ease;
    }
    .arb-cfg-remove:hover { border-color: var(--arb-bad); color: var(--arb-bad); }
    .arb-add-btn {
        appearance: none;
        font-family: var(--arb-sans);
        border: 1px dashed var(--arb-line-3);
        background: transparent;
        color: var(--arb-text-2);
        padding: 0.5rem 0.9rem;
        border-radius: var(--arb-r);
        cursor: pointer;
        font-size: 0.8125rem;
        transition: all 0.15s ease;
        margin-top: 0.35rem;
        font-weight: 600;
    }
    .arb-add-btn:hover {
        border-color: var(--arb-accent);
        color: var(--arb-text-1);
        background: color-mix(in srgb, var(--arb-accent) 8%, transparent);
    }
    .arb-defaults { margin: 0.5rem 0 0.7rem; }
    .arb-defaults > summary {
        cursor: pointer;
        font-family: var(--arb-sans);
        font-size: 0.8125rem;
        font-weight: 600;
        color: var(--arb-text-2);
        padding: 0.3rem 0;
        user-select: none;
    }
    .arb-defaults > summary:hover { color: var(--arb-text-1); }
    /* Inline loading row + spinner for the async exchange list. */
    .arb-loading { display: inline-flex; align-items: center; gap: 0.5rem; }
    .arb-spinner {
        display: inline-block;
        width: 0.85rem;
        height: 0.85rem;
        border: 2px solid var(--arb-line-2);
        border-top-color: var(--arb-accent);
        border-radius: 50%;
        animation: arb-spin 0.7s linear infinite;
    }
    @keyframes arb-spin { to { transform: rotate(360deg); } }
    /* Warning-tinted note (e.g. live trading mode). */
    .arb-note.warn {
        color: var(--arb-warn);
        border-color: color-mix(in srgb, var(--arb-warn) 45%, transparent);
        background: color-mix(in srgb, var(--arb-warn) 7%, transparent);
    }
    .arb-btn {
        appearance: none;
        font-family: var(--arb-sans);
        border: 1px solid var(--arb-accent);
        background: var(--arb-accent);
        color: var(--eq-accent-ink-on, #04101f);
        padding: 0.6rem 1.15rem;
        border-radius: var(--arb-r);
        font-size: 0.75rem;
        font-weight: 700;
        letter-spacing: 0.04em;
        text-transform: uppercase;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-btn:hover:not(:disabled) { background: var(--arb-accent-strong); border-color: var(--arb-accent-strong); }
    .arb-btn:disabled { opacity: 0.5; cursor: default; }
    .arb-btn.ghost {
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        border-color: var(--arb-line-2);
    }
    .arb-btn.ghost:hover:not(:disabled) {
        background: rgba(255, 255, 255, 0.06);
        color: var(--arb-text-1);
        border-color: var(--arb-line-3);
    }
    .arb-form-actions { display: flex; gap: 0.6rem; align-items: center; margin-top: 1rem; flex-wrap: wrap; }
    .arb-form-msg { font-size: 0.82rem; font-family: var(--arb-sans); }
    .arb-form-msg.ok { color: var(--arb-good); }
    .arb-form-msg.err { color: var(--arb-bad); }
    .arb-card-actions { margin-top: 0.7rem; display: flex; gap: 0.5rem; flex-wrap: wrap; }
    /* History tab: clickable main row + a muted "what happened" narrative row
       underneath, mirroring the source dashboard's two-row trade layout. */
    .arb-history-main td { border-bottom: none; }
    .arb-history-note td {
        padding: 0 0.7rem 0.7rem;
        border-bottom: 1px solid var(--arb-line-1);
        font-size: 0.78rem;
        line-height: 1.5;
        color: var(--arb-text-3);
    }
    .arb-history-note .what { color: var(--arb-text-4); }
    .arb-history-note .phrase { color: var(--arb-text-3); }
    .arb-history tbody tr:hover td { background: rgba(255, 255, 255, 0.02); }
    /* Clickable trade row → opens the calculation-breakdown modal. */
    .arb-row-click { cursor: pointer; }
    .arb-seecalc { color: var(--arb-accent-strong); font-weight: 600; white-space: nowrap; }
    .arb-mtm-legend {
        margin: 0.4rem 0 0;
        color: var(--arb-text-4);
        font-size: 0.74rem;
        line-height: 1.5;
    }
    /* Trade-detail modal — full calculation breakdown over a dimmed backdrop. */
    .arb-modal-overlay {
        position: fixed;
        inset: 0;
        z-index: 1000;
        display: flex;
        align-items: flex-start;
        justify-content: center;
        padding: 6vh 1rem 4vh;
        background: rgba(2, 5, 11, 0.72);
        backdrop-filter: blur(2px);
        overflow-y: auto;
    }
    .arb-modal {
        width: min(620px, 100%);
        border: 1px solid var(--arb-line-2);
        border-radius: var(--arb-r);
        background: var(--arb-bg-1);
        box-shadow: var(--eq-elev-3, 0 4px 8px rgba(0, 0, 0, 0.32), 0 18px 48px rgba(0, 0, 0, 0.36));
    }
    .arb-modal-head {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 1rem;
        padding: 1.1rem 1.2rem;
        border-bottom: 1px solid var(--arb-line-1);
    }
    .arb-modal-head h3 { margin: 0; font-size: 1.15rem; font-weight: 700; color: var(--arb-text-1); }
    .arb-modal-head p { margin: 0.3rem 0 0; font-size: 0.8rem; color: var(--arb-text-3); font-family: var(--arb-sans); }
    .arb-modal-close {
        appearance: none;
        border: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        width: 2rem;
        height: 2rem;
        flex: 0 0 auto;
        border-radius: var(--arb-r-sm);
        cursor: pointer;
        font-size: 0.9rem;
        line-height: 1;
    }
    .arb-modal-close:hover { border-color: var(--arb-line-3); color: var(--arb-text-1); }
    .arb-modal-section { padding: 0.9rem 1.2rem; border-bottom: 1px solid var(--arb-line-1); }
    .arb-modal-section:last-child { border-bottom: none; }
    .arb-modal-section h4 {
        margin: 0 0 0.55rem;
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--arb-text-3);
    }
    .arb-kv {
        display: flex;
        align-items: baseline;
        justify-content: space-between;
        gap: 1rem;
        padding: 0.22rem 0;
        font-size: 0.86rem;
    }
    .arb-kv-k { color: var(--arb-text-3); }
    .arb-kv-v { color: var(--arb-text-1); font-variant-numeric: tabular-nums; text-align: right; font-family: var(--arb-mono); font-size: 0.8125rem; }
    .arb-kv-v.pos { color: var(--arb-good); }
    .arb-kv-v.neg { color: var(--arb-bad); }
    .arb-modal-phrase { margin: 0; color: var(--arb-text-2); font-size: 0.86rem; line-height: 1.6; }

    /* Opportunity / held cards — the reference dashboard renders these as cards
       (not bare table rows), with a big edge/PnL number and a buy→sell route. */
    .arb-opp-head {
        display: flex;
        align-items: baseline;
        justify-content: space-between;
        gap: 0.6rem;
    }
    .arb-opp-head h3 { margin: 0; font-size: 1.05rem; font-weight: 700; color: var(--arb-text-1); }
    .arb-opp-sub { margin: 0.15rem 0 0; font-size: 0.8125rem; color: var(--arb-text-3); font-family: var(--arb-sans); }
    .arb-opp-edge { font-size: 1.45rem; font-weight: 600; font-variant-numeric: tabular-nums; color: var(--arb-text-1); font-family: var(--arb-mono); }
    .arb-opp-edge.pos { color: var(--arb-good); }
    .arb-opp-edge.neg { color: var(--arb-bad); }
    .arb-route {
        display: grid;
        grid-template-columns: 1fr auto 1fr;
        gap: 0.6rem;
        align-items: center;
        margin-top: 0.95rem;
    }
    .arb-route .leg {
        border: 1px solid var(--arb-line-1);
        border-radius: var(--arb-r-sm);
        padding: 0.55rem 0.65rem;
        background: rgba(255, 255, 255, 0.02);
    }
    .arb-route .leg .l {
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--arb-text-3);
        display: block;
    }
    .arb-route .leg .v { color: var(--arb-text-1); font-size: 0.92rem; font-weight: 700; }
    .arb-route .leg .p { color: var(--arb-text-2); font-size: 0.82rem; font-variant-numeric: tabular-nums; display: block; margin-top: 0.15rem; font-family: var(--arb-mono); }
    .arb-route .arrow { color: var(--arb-accent); font-size: 1.1rem; text-align: center; }
    /* Neg-risk baskets / binary sets have a variable number of outcome legs,
       so the prediction cards wrap them instead of the fixed buy→sell grid. */
    .arb-route.arb-route-wrap { display: flex; flex-wrap: wrap; grid-template-columns: none; }
    .arb-route.arb-route-wrap .leg { flex: 1 1 7rem; }
    .arb-opp-sub .arb-badge {
        display: inline-block;
        margin-left: 0.5rem;
        padding: 0.05rem 0.4rem;
        border: 1px solid var(--arb-accent);
        border-radius: 999px;
        color: var(--arb-accent);
        font-size: 0.6875rem;
    }
    /* Prediction-bot create form. */
    .arb-pred-form { margin-top: 1.1rem; }
    .arb-form-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
        gap: 0.75rem;
        margin: 0.85rem 0;
    }
    .arb-form-grid label {
        display: flex;
        flex-direction: column;
        gap: 0.3rem;
        font-size: 0.8125rem;
        color: var(--arb-text-2);
        font-family: var(--arb-sans);
    }
    .arb-form-grid input {
        background: rgba(255, 255, 255, 0.03);
        border: 1px solid var(--arb-line-2);
        border-radius: var(--arb-r-sm);
        padding: 0.5rem 0.6rem;
        color: var(--arb-text-1);
        font-size: 0.9rem;
    }
    .arb-kpi {
        display: flex;
        flex-wrap: wrap;
        gap: 0.4rem 1.1rem;
        margin-top: 0.95rem;
        padding-top: 0.7rem;
        border-top: 1px solid var(--arb-line-1);
        font-size: 0.8125rem;
        color: var(--arb-text-3);
        font-family: var(--arb-sans);
    }
    .arb-kpi b { color: var(--arb-text-1); font-variant-numeric: tabular-nums; margin-left: 0.25rem; font-weight: 700; font-family: var(--arb-mono); }
    .arb-kpi b.pos { color: var(--arb-good); }
    .arb-kpi b.neg { color: var(--arb-bad); }

    /* Inline "?" help marker + hover tooltip on a parameter label. */
    .arb-help {
        position: relative;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.05rem;
        height: 1.05rem;
        margin-left: 0.4rem;
        border: 1px solid var(--arb-line-2);
        border-radius: 50%;
        font-size: 0.6875rem;
        font-weight: 700;
        color: var(--arb-text-3);
        cursor: help;
        vertical-align: middle;
        font-family: var(--arb-sans);
    }
    .arb-help:hover { border-color: var(--arb-accent); color: var(--arb-accent); }
    .arb-tip {
        position: absolute;
        bottom: 145%;
        left: 50%;
        transform: translateX(-50%);
        width: 260px;
        background: var(--arb-bg-0);
        border: 1px solid var(--arb-line-2);
        border-radius: var(--arb-r-sm);
        padding: 0.55rem 0.65rem;
        font-size: 0.8125rem;
        line-height: 1.5;
        color: var(--arb-text-2);
        text-transform: none;
        font-weight: 400;
        font-family: var(--arb-sans, inherit);
        opacity: 0;
        pointer-events: none;
        transition: opacity 0.12s ease;
        z-index: 60;
        box-shadow: 0 10px 28px rgba(0, 0, 0, 0.5);
    }
    .arb-tip::after {
        content: "";
        position: absolute;
        top: 100%;
        left: 50%;
        transform: translateX(-50%);
        border: 5px solid transparent;
        border-top-color: var(--arb-line-2);
    }
    .arb-help:hover .arb-tip { opacity: 1; }

    /* Preset chips — one click fills the tuning fields with a tested profile. */
    .arb-presets { display: flex; flex-wrap: wrap; gap: 0.5rem; margin: 0.5rem 0 0.3rem; }
    .arb-preset {
        appearance: none;
        font-family: var(--arb-sans);
        border: 1px solid var(--arb-line-2);
        background: rgba(255, 255, 255, 0.02);
        color: var(--arb-text-2);
        padding: 0.4rem 0.85rem;
        border-radius: 999px;
        font-size: 0.8125rem;
        font-weight: 600;
        cursor: pointer;
        transition: all 0.15s ease;
    }
    .arb-preset:hover { border-color: var(--arb-accent); color: var(--arb-text-1); background: color-mix(in srgb, var(--arb-accent) 10%, transparent); }

    /* Bot picker bar — dropdown + per-bot actions above the always-open editor. */
    .arb-botbar {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-end;
        gap: 1rem 1.5rem;
        margin: 1.5rem 0 2rem;
        padding-bottom: 1.5rem;
        border-bottom: 1px solid var(--arb-line-1);
    }
    .arb-botbar .arb-field { min-width: 260px; flex: 1 1 280px; }
    .arb-botbar-actions { display: flex; align-items: center; gap: 0.7rem; flex-wrap: wrap; }

    /* Re-skin the shared exchange-connect buttons to the console look — they ship
       with the site's rounded branded style, which clashed inside the dark
       arbitrage shell. Scoped to `.arb-shell` so the rest of the site is intact. */
    .arb-shell .btn-primary-custom,
    .arb-shell .btn-outline-custom {
        font-family: var(--arb-sans);
        border-radius: var(--arb-r);
        letter-spacing: 0.04em;
        text-transform: uppercase;
        font-size: 0.75rem;
        font-weight: 700;
        box-shadow: none;
    }
    .arb-shell .btn-primary-custom {
        background: var(--arb-accent);
        border: 1px solid var(--arb-accent);
        color: var(--arb-bg-0);
    }
    .arb-shell .btn-primary-custom:hover {
        background: var(--arb-accent-strong);
        border-color: var(--arb-accent-strong);
    }
    .arb-shell .btn-outline-custom {
        background: rgba(255, 255, 255, 0.02);
        border: 1px solid var(--arb-line-2);
        color: var(--arb-text-2);
    }
    .arb-shell .btn-outline-custom:hover {
        border-color: var(--arb-line-3);
        color: var(--arb-text-1);
        background: rgba(255, 255, 255, 0.05);
    }

    /* === Extra breathing room ===
       The tabs felt cramped — widen the vertical rhythm between sections,
       cards, form rows, and stat grids so each block can breathe. */
    .arb-section-h { margin: 2.5rem 0 0.75rem; }
    .arb-section-h + .arb-sub { margin-bottom: 1rem; }
    .arb-table { margin-bottom: 1.1rem; }
    .arb-grid { gap: 1.5rem; margin: 0.4rem 0 1rem; }
    .arb-stat-grid { gap: 1.2rem; margin: 1.5rem 0 1.2rem; }
    .arb-form { padding: 1.9rem 1.8rem; margin: 0.6rem 0 2.4rem; }
    .arb-form-grid { gap: 1.5rem 1.25rem; margin: 1.3rem 0 0.6rem; }
    .arb-field { gap: 0.45rem; }
    .arb-form-actions { margin-top: 2rem; gap: 0.85rem; }
    .arb-plan { gap: 0.7rem 1.4rem; margin-top: 1.1rem; }
    .arb-filters { margin: 0.6rem 0 1.7rem; gap: 0.55rem; }
    .arb-note { margin-top: 1.8rem; line-height: 1.6; }
    .arb-perf-section { margin-top: 1.9rem; }
    .arb-card { padding: 1.45rem 1.5rem; }
    .arb-card h3 { margin-bottom: 0.6rem; }
    .arb-empty { padding: 2.4rem; margin: 1rem 0 1.4rem; line-height: 1.6; }
    .arb-card-actions { margin-top: 1rem; gap: 0.6rem; }
    .arb-sub { line-height: 1.65; }

    /* Strategy presets, bot focus and workspace panels. */
    .arb-preset.active { border-color: var(--arb-accent); color: var(--arb-text-1); background: color-mix(in srgb, var(--arb-accent) 14%, transparent); }
    .arb-preset.run { border-color: var(--arb-accent); color: var(--arb-accent-strong); background: color-mix(in srgb, var(--arb-accent) 10%, transparent); }
    .arb-preset:disabled { opacity: 0.45; cursor: not-allowed; }
    .arb-preset-group { display: inline-flex; gap: 0.25rem; }
    .arb-preset-row { border: 1px solid var(--arb-line-1); background: var(--arb-bg-1); padding: 0.9rem 1.1rem; margin: 0.6rem 0; border-radius: var(--arb-r); }
    .arb-preset-row > summary { cursor: pointer; font-family: var(--arb-sans); font-size: 0.9375rem; color: var(--arb-text-1); font-weight: 600; }
    .arb-preset-row .hint, .arb-venue-pairs .hint { display: block; font-size: 0.76rem; color: var(--arb-text-3); margin: 0.45rem 0; line-height: 1.5; }
    .arb-venue-pairs { margin-top: 0.6rem; }
    .arb-venue-pairs > summary { cursor: pointer; font-size: 0.78rem; color: var(--arb-text-3); }
    .arb-focus { margin-bottom: 1.2rem; }
    .arb-focus-side { display: grid; gap: 0.6rem; min-width: 12rem; }
    .arb-chips { display: flex; flex-wrap: wrap; gap: 0.4rem; margin: 0.8rem 0; }
    .arb-dot {
        display: inline-block;
        width: 0.6rem;
        height: 0.6rem;
        border-radius: 50%;
        margin-right: 0.55rem;
        background: var(--arb-text-4);
        vertical-align: middle;
    }
    .arb-dot.on { background: var(--arb-good); }
    .arb-dot.warn { background: var(--arb-warn); }
    .arb-bar { height: 6px; background: var(--arb-line-1); margin: 0.6rem 0 0.2rem; overflow: hidden; }
    .arb-bar .fill { height: 100%; }
    .arb-bar .fill.good { background: var(--arb-good); }
    .arb-bar .fill.warn { background: var(--arb-warn); }
    .arb-bar .fill.bad { background: var(--arb-bad); }
    .arb-stat .sv.warn { color: var(--arb-warn); }
    .arb-opp-sub.warn { color: var(--arb-warn); }
    .arb-note.err { border-color: var(--arb-bad); color: var(--arb-bad); background: color-mix(in srgb, var(--arb-bad) 7%, transparent); }
    .arb-btn.danger { border-color: var(--arb-bad); color: var(--arb-bad); background: transparent; }

    /* === Layout: grouped side nav + one main column ===
       The views are grouped by job (monitor, build, markets, setup) instead of
       ten equal tabs; every view gets the same page header, and bot-scoped
       views share one focus bar. */
    .arb-layout {
        display: grid;
        grid-template-columns: 200px minmax(0, 1fr);
        gap: 2rem;
        align-items: start;
    }
    .arb-main { min-width: 0; }
    .arb-nav {
        position: sticky;
        top: 6rem;
        display: flex;
        flex-direction: column;
        gap: 1.3rem;
    }
    .arb-nav-h {
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        font-weight: 600;
        letter-spacing: 0.08em;
        text-transform: uppercase;
        color: var(--arb-text-3);
        margin: 0 0 0.35rem 0.8rem;
    }
    .arb-nav-item {
        appearance: none;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 0.5rem;
        width: 100%;
        text-align: left;
        background: transparent;
        border: 0;
        border-left: 0;
        padding: 0.55rem 0.8rem;
        color: var(--arb-text-3);
        font: inherit;
        font-size: 0.9rem;
        font-weight: 500;
        cursor: pointer;
        transition: color 0.15s ease, background-color 0.15s ease, border-color 0.15s ease;
        border-radius: var(--arb-r);
    }
    .arb-nav-item:hover { color: var(--arb-text-1); background: rgba(255, 255, 255, 0.03); }
    .arb-nav-item.active {
        color: var(--arb-wash-ink);
        background: color-mix(in srgb, var(--arb-accent) 12%, transparent);
        font-weight: 600;
        box-shadow: inset 0 0 0 1px var(--arb-line-3);
    }
    .arb-nav-item:focus-visible { outline: 2px solid var(--arb-accent); outline-offset: -2px; }
    .arb-nav-badge {
        font-family: var(--arb-mono);
        font-size: 0.6875rem;
        font-weight: 600;
        padding: 0.05rem 0.45rem;
        border: 1px solid var(--arb-line-2);
        color: var(--arb-text-3);
        font-variant-numeric: tabular-nums;
        border-radius: 999px;
    }
    .arb-nav-badge.live { border-color: var(--arb-line-3); color: var(--arb-accent-strong); }

    .arb-page-head {
        margin-bottom: 1.4rem;
        padding-bottom: 1.1rem;
        border-bottom: 1px solid var(--arb-line-1);
    }
    .arb-page-head h2 {
        margin: 0 0 0.4rem 0;
        font-size: 1.5rem;
        font-weight: 700;
        color: var(--arb-text-1);
        font-family: var(--arb-display);
        text-wrap: balance;
    }
    .arb-page-head p { margin: 0; color: var(--arb-text-2); font-size: 0.9375rem; line-height: 1.6; max-width: 72ch; }

    /* Bot focus bar - pinned above Overview, Bots, Live Feed and History. */
    .arb-focusbar {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.9rem 1.4rem;
        padding: 0.9rem 1.1rem;
        margin-bottom: 1.8rem;
        border: 1px solid var(--arb-line-1);
        background: var(--arb-bg-1);
        border-radius: var(--arb-r);
    }
    .arb-focusbar-id { display: flex; align-items: center; gap: 0.2rem; flex: 1 1 280px; min-width: 0; }
    .arb-focusbar-id .arb-field { flex: 1; min-width: 0; }
    .arb-focusbar-id .arb-field label { font-size: 0.75rem; }
    .arb-focusbar-chips { margin: 0; }
    .arb-focusbar-k {
        margin: 0 0 0.2rem 0;
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--arb-text-3);
    }
    .arb-focusbar-v { margin: 0; color: var(--arb-text-1); font-size: 0.9375rem; }

    /* Overview setup checklist. */
    .arb-steps {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
        gap: 0.7rem;
        margin-bottom: 0.4rem;
    }
    .arb-step {
        appearance: none;
        display: flex;
        flex-direction: column;
        gap: 0.3rem;
        text-align: left;
        font: inherit;
        padding: 1rem 1.1rem;
        border: 1px solid var(--arb-line-1);
        background: var(--arb-bg-1);
        color: var(--arb-text-2);
        cursor: pointer;
        transition: border-color 0.15s ease, background-color 0.15s ease;
        border-radius: var(--arb-r);
    }
    .arb-step:hover { border-color: var(--arb-line-3); }
    .arb-step .n {
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--arb-text-4);
    }
    .arb-step .t { font-weight: 700; color: var(--arb-text-1); }
    .arb-step .d { font-size: 0.8125rem; line-height: 1.45; color: var(--arb-text-3); }
    .arb-step.done .n { color: var(--arb-good); }
    .arb-step.done .t { color: var(--arb-text-3); }
    .arb-step.current { border-color: var(--arb-accent); background: color-mix(in srgb, var(--arb-accent) 8%, transparent); }
    .arb-step.current .n { color: var(--arb-accent-strong); }

    /* Results-window toggle heading the P&L and performance sections. */
    .arb-scopebar {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 0.6rem 1rem;
        margin-top: 2.6rem;
        padding: 0.7rem 0;
        border-top: 1px solid var(--arb-line-1);
        border-bottom: 1px solid var(--arb-line-1);
    }
    .arb-scopebar .arb-filters { margin: 0; }
    .arb-scopebar-k {
        font-family: var(--arb-sans);
        font-size: 0.6875rem;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--arb-text-3);
    }

    /* Right-aligned actions row at the top of a view (e.g. Latency refresh). */
    .arb-toolbar { display: flex; justify-content: flex-end; gap: 0.6rem; margin-bottom: 1rem; }

    @media (max-width: 900px) {
        .arb-layout { grid-template-columns: 1fr; gap: 1.2rem; }
        .arb-nav {
            position: static;
            flex-direction: row;
            gap: 1rem;
            overflow-x: auto;
            padding-bottom: 0.4rem;
            border-bottom: 1px solid var(--arb-line-1);
            scrollbar-width: thin;
        }
        .arb-nav-group { display: flex; align-items: center; flex: none; gap: 0.1rem; }
        .arb-nav-h { margin: 0 0.35rem 0 0; }
        .arb-nav-item { width: auto; white-space: nowrap; }
        /* Without its row context the current tab needs more weight. */
        .arb-nav-item.active { font-weight: 700; background: color-mix(in srgb, var(--arb-accent) 16%, transparent); }
        .arb-hero { padding: 1.2rem 1.1rem; }
        .arb-mode { width: 100%; }
    }

    /* Simple / advanced switch, top right of the header. */
    .arb-hero-top {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-start;
        justify-content: space-between;
        gap: 1rem 2rem;
    }
    .arb-hero-top > div:first-child { flex: 1 1 28rem; min-width: 0; }
    .arb-mode {
        appearance: none;
        display: flex;
        align-items: center;
        gap: 0.75rem;
        flex: 0 0 auto;
        padding: 0.7rem 0.95rem;
        border: 1px solid var(--arb-line-2);
        border-radius: var(--arb-r);
        background: var(--arb-bg-0);
        color: var(--arb-text-2);
        font: inherit;
        text-align: left;
        cursor: pointer;
        transition: border-color var(--eq-dur-fast, 160ms) ease, background-color var(--eq-dur-fast, 160ms) ease;
    }
    .arb-mode:hover { border-color: var(--arb-line-3); }
    .arb-mode-track {
        position: relative;
        flex: 0 0 auto;
        width: 2.25rem;
        height: 1.3rem;
        border-radius: 999px;
        background: var(--arb-line-2);
        transition: background-color var(--eq-dur-fast, 160ms) ease;
    }
    .arb-mode-thumb {
        position: absolute;
        top: 0.15rem;
        left: 0.15rem;
        width: 1rem;
        height: 1rem;
        border-radius: 50%;
        background: var(--arb-text-1);
        box-shadow: 0 1px 2px rgba(0, 0, 0, 0.4);
        transition: transform var(--eq-dur-base, 240ms) var(--eq-ease-out, ease-out);
    }
    .arb-mode[aria-checked="true"] { border-color: var(--arb-line-3); background: color-mix(in srgb, var(--arb-accent) 8%, var(--arb-bg-0)); }
    .arb-mode[aria-checked="true"] .arb-mode-track { background: var(--arb-accent); }
    .arb-mode[aria-checked="true"] .arb-mode-thumb { transform: translateX(0.95rem); background: var(--eq-accent-ink-on, #04101f); }
    .arb-mode-text { display: flex; flex-direction: column; gap: 0.1rem; }
    .arb-mode-label { font-weight: 600; color: var(--arb-text-1); }
    .arb-mode-hint { font-size: 0.75rem; color: var(--arb-text-3); }

    /* Bot-form fields: the label reads inline with its "?" marker (the
       prediction form's column labels above are for its bare inputs), and
       checkboxes keep their native control instead of the text-field skin. */
    .arb-form-grid .arb-field label { display: block; }
    .arb-field input[type="checkbox"] {
        appearance: auto;
        width: 1rem;
        height: 1rem;
        min-height: 0;
        padding: 0;
        border: 0;
        background: none;
        box-shadow: none;
    }
    .arb-form > .arb-section-h:first-child { margin-top: 0; }

    /* Simple mode's "there is more here" row. */
    .arb-more {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 0.75rem 1.5rem;
        margin: 2rem 0 0.5rem;
        padding: 0.85rem 1rem;
        border: 1px dashed var(--arb-line-2);
        border-radius: var(--arb-r);
    }
    .arb-more p { margin: 0; flex: 1 1 22rem; color: var(--arb-text-3); font-size: 0.8125rem; line-height: 1.55; }

    /* Browser surfaces: focus, selection, scrollbars. */
    .arb-shell :is(button, summary, select, input, textarea, [role="switch"]):focus-visible {
        outline: var(--eq-focus-width, 2px) solid var(--eq-focus-color, #7fd3ff);
        outline-offset: var(--eq-focus-offset, 2px);
        box-shadow: 0 0 0 2px var(--eq-focus-halo, #04070c);
    }
    .arb-shell ::selection { background: color-mix(in srgb, var(--arb-accent) 38%, transparent); color: var(--arb-text-1); }
    .arb-shell { scrollbar-color: var(--arb-line-2) transparent; }
    .arb-shell input::placeholder { color: #7d8b9a; }
    .arb-shell input[type="checkbox"] { accent-color: var(--arb-accent); }

    @media (pointer: coarse) {
        .arb-btn, .arb-filter, .arb-acct, .arb-preset, .arb-nav-item, .arb-mode, .arb-field select, .arb-field input { min-height: 44px; }
    }
    @media (prefers-reduced-motion: reduce) {
        .arb-shell *, .arb-shell *::before, .arb-shell *::after { transition-duration: 0.01ms !important; animation-duration: 0.01ms !important; }
    }
"#;

mod prediction_extra;
mod dex_routes;
mod funding;
mod p2p;
mod p2p_paper;
mod presets;
mod scanners;
mod risk;
mod workspace;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArbTab {
    Terminal,
    Overview,
    Bots,
    Scanners,
    Accounts,
    Feed,
    Prediction,
    Latency,
    History,
    Backtest,
    Sweep,
}

impl ArbTab {
    const ALL: [ArbTab; 11] = [
        ArbTab::Terminal,
        ArbTab::Overview,
        ArbTab::Bots,
        ArbTab::Scanners,
        ArbTab::Accounts,
        ArbTab::Feed,
        ArbTab::Prediction,
        ArbTab::Latency,
        ArbTab::History,
        ArbTab::Backtest,
        ArbTab::Sweep,
    ];

    /// URL fragment, so a view can be linked to and survives a reload.
    fn slug(self) -> &'static str {
        match self {
            ArbTab::Terminal => "terminal",
            ArbTab::Overview => "overview",
            ArbTab::Bots => "bots",
            ArbTab::Scanners => "scanners",
            ArbTab::Accounts => "accounts",
            ArbTab::Feed => "feed",
            ArbTab::Prediction => "prediction",
            ArbTab::Latency => "latency",
            ArbTab::History => "history",
            ArbTab::Backtest => "backtest",
            ArbTab::Sweep => "sweep",
        }
    }

    fn from_slug(slug: &str) -> Option<ArbTab> {
        ArbTab::ALL.into_iter().find(|t| t.slug() == slug)
    }

    fn label(self, lang: Language) -> &'static str {
        t(lang, match self {
            ArbTab::Terminal => "arbitrage.tab.terminal",
            ArbTab::Overview => "arbitrage.tab.overview",
            ArbTab::Bots => "arbitrage.tab.bots",
            ArbTab::Scanners => "arbitrage.tab.scanners",
            ArbTab::Accounts => "arbitrage.tab.accounts",
            ArbTab::Feed => "arbitrage.tab.feed",
            ArbTab::Prediction => "arbitrage.tab.prediction",
            ArbTab::Latency => "arbitrage.tab.latency",
            ArbTab::History => "arbitrage.tab.history",
            ArbTab::Backtest => "arbitrage.tab.backtest",
            ArbTab::Sweep => "arbitrage.tab.sweep",
        })
    }

    /// Page header title; the Prediction and Latency views keep their longer
    /// descriptive titles.
    fn title(self, lang: Language) -> &'static str {
        match self {
            ArbTab::Prediction => t(lang, "arbitrage.prediction.title"),
            ArbTab::Latency => t(lang, "arbitrage.latency.title"),
            ArbTab::Bots => t(lang, "arbitrage.bots.title"),
            ArbTab::Accounts => t(lang, "arbitrage.accounts.title"),
            other => other.label(lang),
        }
    }

    /// Simple mode trades the operator's description of a view for a plain
    /// one; advanced views keep theirs (simple mode never shows them).
    fn subtitle(self, lang: Language, advanced: bool) -> &'static str {
        if !advanced {
            let simple = match self {
                ArbTab::Overview => Some("arbitrage.overview.subtitle_simple"),
                ArbTab::Accounts => Some("arbitrage.accounts.subtitle_simple"),
                ArbTab::Bots => Some("arbitrage.bots.subtitle_simple"),
                ArbTab::Feed => Some("arbitrage.feed.subtitle_simple"),
                ArbTab::History => Some("arbitrage.history.subtitle_simple"),
                _ => None,
            };
            if let Some(key) = simple {
                return t(lang, key);
            }
        }
        t(lang, match self {
            ArbTab::Terminal => "arbitrage.terminal.subtitle",
            ArbTab::Overview => "arbitrage.overview.subtitle",
            ArbTab::Bots => "arbitrage.bots.subtitle",
            ArbTab::Scanners => "arbitrage.scanners.subtitle",
            ArbTab::Accounts => "arbitrage.accounts.subtitle",
            ArbTab::Feed => "arbitrage.feed.subtitle",
            ArbTab::Prediction => "arbitrage.prediction.subtitle",
            ArbTab::Latency => "arbitrage.latency.subtitle",
            ArbTab::History => "arbitrage.history.subtitle",
            ArbTab::Backtest => "arbitrage.backtest.subtitle",
            ArbTab::Sweep => "arbitrage.sweep.subtitle",
        })
    }

    /// Views that read one bot's slice of the service; the focus bar sits
    /// above them so the bot they follow is always visible and switchable.
    fn bot_scoped(self) -> bool {
        matches!(self, ArbTab::Overview | ArbTab::Bots | ArbTab::Feed | ArbTab::History)
    }

    /// Market screens, diagnostics and service plumbing: views a first bot
    /// doesn't need, listed only once advanced mode is on.
    fn advanced_only(self) -> bool {
        matches!(
            self,
            ArbTab::Terminal | ArbTab::Scanners | ArbTab::Prediction | ArbTab::Latency | ArbTab::Backtest | ArbTab::Sweep
        )
    }
}

/// Simple-mode nav: one list in the order a first bot is built - connect,
/// create, watch, review - so the sidebar doubles as the checklist.
const SIMPLE_NAV: &[ArbTab] = &[ArbTab::Overview, ArbTab::Accounts, ArbTab::Bots, ArbTab::Feed, ArbTab::History];

/// Remembers the simple/advanced choice per browser.
const ADVANCED_KEY: &str = "agon.arb.advanced";

#[cfg(target_arch = "wasm32")]
fn load_advanced() -> bool {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(ADVANCED_KEY).ok().flatten())
        .is_some_and(|v| v == "1")
}

#[cfg(not(target_arch = "wasm32"))]
fn load_advanced() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
fn save_advanced(on: bool) {
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = storage.set_item(ADVANCED_KEY, if on { "1" } else { "0" });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_advanced(_on: bool) {}

/// Sidebar sections, in operating order: watch what is running, build bots,
/// read the markets, then the account plumbing underneath.
/// Market research and diagnostics that the dashboard lists under Markets
/// instead of inside the arbitrage terminal.
const MOVED_TO_MARKETS: [ArbTab; 2] = [ArbTab::Scanners, ArbTab::Latency];

/// Set by a link elsewhere in the dashboard so the scanners open on the
/// funding screen the next time they mount.
pub static OPEN_FUNDING_SCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const NAV_GROUPS: &[(&str, &[ArbTab])] = &[
    ("arbitrage.nav.monitor", &[ArbTab::Terminal, ArbTab::Overview, ArbTab::Feed, ArbTab::History]),
    ("arbitrage.nav.build", &[ArbTab::Bots, ArbTab::Scanners, ArbTab::Backtest]),
    ("arbitrage.nav.markets", &[ArbTab::Prediction, ArbTab::Latency]),
    ("arbitrage.nav.setup", &[ArbTab::Accounts, ArbTab::Sweep]),
];

/// The view a deep link (`/arbitrage#history`) asked for. Read from the
/// fragment captured at boot, since the router strips it on launch.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn tab_from_url() -> Option<ArbTab> {
    ArbTab::from_slug(&crate::take_boot_hash()?)
}

#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
fn tab_from_url() -> Option<ArbTab> {
    None
}

/// Mirror the open view into the URL fragment without adding history entries.
#[cfg(target_arch = "wasm32")]
fn tab_to_url(tab: ArbTab) {
    let Some(window) = web_sys::window() else { return };
    let location = window.location();
    let path = format!(
        "{}{}#{}",
        location.pathname().unwrap_or_default(),
        location.search().unwrap_or_default(),
        tab.slug()
    );
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&path));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn tab_to_url(_tab: ArbTab) {}

/// Page-wide state shared by the tabs, so they read as one workspace: which bot
/// is in focus (Overview, Bots, Live Feed and History all follow it), what the
/// bot editor is showing, and hand-offs into the editor from other tabs
/// (scanner candidates, presets, duplicate).
#[derive(Clone, Copy)]
struct ArbCtx {
    tab: Signal<ArbTab>,
    /// Focused bot (`profile_id`); "" = none.
    selected: Signal<String>,
    /// Bot loaded in the editor; "" = a new bot.
    editing: Signal<String>,
    /// A full profile body the editor should open instead of the saved bot
    /// (scanner seed, preset stack, duplicate). Remounts the editor.
    draft: Signal<Option<Value>>,
    /// Bumped to remount the editor with a fresh seed.
    draft_version: Signal<u64>,
    /// Preset-style field set to stack onto the editor's current form.
    pending_fields: Signal<Option<Value>>,
    /// Save the freshly seeded editor immediately ("run now").
    autosave: Signal<bool>,
    /// A message for the editor to show (e.g. preset venues with no account).
    notice: Signal<Option<String>>,
    /// Advanced mode: every view, setting and diagnostic. Off = the beginner
    /// path, which hides tuning but never drops a hidden setting's value.
    advanced: Signal<bool>,
    profiles: Resource<Option<Value>>,
    accounts: Resource<Option<Value>>,
}

#[component]
pub fn ArbitragePage(
    lang: Language,
    /// Mounted inside the dashboard's workspace instead of as its own page:
    /// the page title, meta tags and address bar stay the dashboard's, and
    /// the page heading is dropped (the workspace tab already names it).
    #[props(default)] embedded: bool,
    /// Show a single view (by its slug) with no terminal navigation around
    /// it. The dashboard uses this to list the scanners under Markets.
    #[props(default)] only: Option<&'static str>,
) -> Element {
    let home = only.and_then(ArbTab::from_slug);
    let seo = dashboard_seo(lang);
    use_effect(move || {
        if !embedded {
            apply_seo(&seo);
        }
    });

    // A deep link to an advanced view opens advanced mode rather than a
    // view the nav doesn't list.
    let url_tab = use_hook(move || if home.is_some() { None } else { tab_from_url() });
    let mut advanced = use_signal(|| load_advanced() || url_tab.is_some_and(ArbTab::advanced_only));
    let mut tab = use_signal(|| home.or(url_tab).unwrap_or(if *advanced.peek() { ArbTab::Terminal } else { ArbTab::Overview }));
    // The dashboard reuses this component when it switches between the
    // single-view tabs, so follow the view it now asks for.
    let mut shown_home = use_signal(|| home);
    if *shown_home.peek() != home {
        shown_home.set(home);
        tab.set(home.unwrap_or(if *advanced.peek() { ArbTab::Terminal } else { ArbTab::Overview }));
    }
    use_effect(move || {
        let open = tab();
        if !embedded {
            tab_to_url(open);
        }
    });
    use_effect(move || {
        let on = advanced();
        if home.is_some() {
            return;
        }
        save_advanced(on);
        if !on && tab.peek().advanced_only() {
            tab.set(ArbTab::Overview);
        }
    });
    let entitlement = use_resource(|| async move { fetch("/api/arbitrage/api/v1/entitlement").await });
    let profiles = use_resource(|| async move { fetch("/api/arbitrage/api/v1/profiles").await });
    let accounts = use_resource(|| async move { fetch("/api/arbitrage/api/v1/accounts").await });
    let ctx = use_context_provider(|| ArbCtx {
        tab,
        selected: Signal::new(String::new()),
        editing: Signal::new(String::new()),
        draft: Signal::new(None),
        draft_version: Signal::new(0),
        pending_fields: Signal::new(None),
        autosave: Signal::new(false),
        notice: Signal::new(None),
        advanced,
        profiles,
        accounts,
    });
    // Keep a bot in focus: the first running one, else the first saved one,
    // and drop a selection whose bot was deleted.
    use_effect(move || {
        let mut selected = ctx.selected;
        let bots: Vec<Value> = profiles
            .read()
            .as_ref()
            .and_then(|o| o.as_ref())
            .map(top_array)
            .unwrap_or_default();
        let current = selected.peek().clone();
        if !current.is_empty() && bots.iter().any(|b| str_field(b, "profile_id") == current) {
            return;
        }
        let pick = bots
            .iter()
            .find(|b| bool_field(b, "is_active"))
            .or_else(|| bots.first())
            .map(|b| str_field(b, "profile_id"))
            .unwrap_or_default();
        if pick != current {
            selected.set(pick);
        }
    });

    // Nav badges: saved/active bots and connected accounts, from the shared lists.
    let bots = workspace::profile_list(&ctx);
    let active_bots = bots.iter().filter(|b| bool_field(b, "is_active")).count();
    let account_count = workspace::account_list(&ctx).len();
    let badge = move |this: ArbTab| -> Option<(String, bool)> {
        match this {
            ArbTab::Bots if !bots.is_empty() => Some((format!("{active_bots}/{}", bots.len()), active_bots > 0)),
            ArbTab::Accounts if account_count > 0 => Some((account_count.to_string(), false)),
            _ => None,
        }
    };
    let current = tab();
    let is_advanced = advanced();

    if let Some(home) = home {
        // One view on its own. A scanner row can still hand a draft to the
        // bot builder, which then opens here with a way back.
        return rsx! {
            style { {PAGE_CSS} }
            div { class: "arb-shell arb-shell--embedded",
                main { class: "arb-main",
                    if current != home {
                        button {
                            class: "arb-btn ghost",
                            r#type: "button",
                            style: "margin-bottom: 0.8rem;",
                            onclick: move |_| tab.set(home),
                            i { class: "fas fa-arrow-left", style: "margin-right:.45rem;", "aria-hidden": "true" }
                            { home.label(lang) }
                        }
                        div { class: "arb-page-head",
                            h2 { { current.title(lang) } }
                        }
                    }
                    if current.bot_scoped() {
                        workspace::FocusBar { lang }
                    }
                    { render_view(current, lang) }
                }
            }
        };
    }
    let listed = move |this: &ArbTab| !embedded || !MOVED_TO_MARKETS.contains(this);

    rsx! {
        style { {PAGE_CSS} }
        div { class: if embedded { "arb-shell arb-shell--embedded" } else { "arb-shell" },
            header { class: "arb-hero",
                div { class: "arb-hero-top",
                    div {
                        if !embedded {
                            h1 { class: "arb-h", { t(lang, "arbitrage.hero.title") } }
                            p { class: "arb-sub",
                                { t(lang, if is_advanced { "arbitrage.hero.subtitle" } else { "arbitrage.hero.subtitle_simple" }) }
                            }
                        }
                    }
                    button {
                        class: "arb-mode",
                        r#type: "button",
                        role: "switch",
                        aria_checked: if is_advanced { "true" } else { "false" },
                        onclick: move |_| advanced.set(!is_advanced),
                        span { class: "arb-mode-track", span { class: "arb-mode-thumb" } }
                        span { class: "arb-mode-text",
                            span { class: "arb-mode-label", { t(lang, "arbitrage.mode.advanced") } }
                            span { class: "arb-mode-hint",
                                { t(lang, if is_advanced { "arbitrage.mode.advanced_on" } else { "arbitrage.mode.advanced_off" }) }
                            }
                        }
                    }
                }
                { render_plan(lang, &entitlement) }
            }

            div { class: "arb-layout",
                nav { class: "arb-nav",
                    if is_advanced {
                        for (group, tabs) in NAV_GROUPS.iter() {
                            div { class: "arb-nav-group",
                                p { class: "arb-nav-h", { t(lang, group) } }
                                for this in tabs.iter().copied().filter(listed) {
                                    ArbNavItem { tab, this, label: this.label(lang).to_string(), badge: badge(this) }
                                }
                            }
                        }
                    } else {
                        div { class: "arb-nav-group",
                            for this in SIMPLE_NAV.iter().copied() {
                                ArbNavItem { tab, this, label: this.label(lang).to_string(), badge: badge(this) }
                            }
                        }
                    }
                }

                main { class: "arb-main",
                    div { class: "arb-page-head",
                        h2 { { current.title(lang) } }
                        p { { current.subtitle(lang, is_advanced) } }
                    }
                    if current.bot_scoped() {
                        workspace::FocusBar { lang }
                    }
                    { render_view(current, lang) }
                }
            }
        }
    }
}

fn render_view(current: ArbTab, lang: Language) -> Element {
    match current {
        ArbTab::Terminal => rsx!( crate::components::terminal::arb::ArbTerminal { lang, variant: crate::components::terminal::bot::Variant::Full } ),
        ArbTab::Overview => rsx!( OverviewTab { lang } ),
        ArbTab::Bots => rsx!( BotsTab { lang } ),
        ArbTab::Scanners => rsx!( scanners::ScannersTab { lang } ),
        ArbTab::Accounts => rsx!( AccountsTab { lang } ),
        ArbTab::Feed => rsx!( LiveFeedTab { lang } ),
        ArbTab::Prediction => rsx!( PredictionTab { lang } ),
        ArbTab::Latency => rsx!( LatencyTab { lang } ),
        ArbTab::History => rsx!( HistoryTab { lang } ),
        ArbTab::Backtest => rsx!( BacktestTab { lang } ),
        ArbTab::Sweep => rsx!( AutoSweepTab { lang } ),
    }
}

/// One sidebar entry, with an optional count badge (`live` = something running).
#[component]
fn ArbNavItem(mut tab: Signal<ArbTab>, this: ArbTab, label: String, badge: Option<(String, bool)>) -> Element {
    let active = tab() == this;
    rsx! {
        button {
            class: if active { "arb-nav-item active" } else { "arb-nav-item" },
            r#type: "button",
            aria_current: if active { "page" } else { "false" },
            onclick: move |_| tab.set(this),
            span { "{label}" }
            if let Some((text, live)) = badge {
                span { class: if live { "arb-nav-badge live" } else { "arb-nav-badge" }, "{text}" }
            }
        }
    }
}

/// Whether the page is in advanced mode. Outside the arbitrage page (a panel
/// embedded elsewhere) there is no simple mode, so everything shows.
fn use_advanced() -> bool {
    try_use_context::<ArbCtx>().map(|c| (c.advanced)()).unwrap_or(true)
}

/// Simple mode's pointer to what it left out: one line naming the hidden
/// detail and a button that turns advanced mode on. Renders nothing in
/// advanced mode.
#[component]
fn AdvancedHint(lang: Language, text: String) -> Element {
    let Some(mut ctx) = try_use_context::<ArbCtx>() else { return rsx!() };
    if (ctx.advanced)() {
        return rsx!();
    }
    rsx! {
        div { class: "arb-more",
            p { "{text}" }
            button {
                class: "arb-btn ghost",
                r#type: "button",
                onclick: move |_| ctx.advanced.set(true),
                { t(lang, "arbitrage.mode.show_advanced") }
            }
        }
    }
}

#[component]
fn OverviewTab(lang: Language) -> Element {
    rsx! {
        // Setup checklist and live health for the bot in focus.
        workspace::OverviewStatus { lang }

        // Realized PnL breakdown + projected return + per-pair/-exchange performance.
        PnlBreakdownPanel { lang }
        AdvancedHint { lang, text: t(lang, "arbitrage.mode.hint_overview").to_string() }

        details { class: "arb-preset-row", style: "margin-top: 2rem;",
            summary { { t(lang, "arbitrage.overview.strategies") } }
            div { class: "arb-grid", style: "margin-top: 1rem;",
                div { class: "arb-card",
                    h3 { { t(lang, "arbitrage.overview.crossvenue.title") } }
                    p { { t(lang, "arbitrage.overview.crossvenue.body") } }
                }
                div { class: "arb-card",
                    h3 { { t(lang, "arbitrage.overview.maker.title") } }
                    p { { t(lang, "arbitrage.overview.maker.body") } }
                }
                div { class: "arb-card",
                    h3 { { t(lang, "arbitrage.overview.riskgated.title") } }
                    p { { t(lang, "arbitrage.overview.riskgated.body") } }
                }
                div { class: "arb-card",
                    h3 { { t(lang, "arbitrage.overview.paperfirst.title") } }
                    p { { t(lang, "arbitrage.overview.paperfirst.body") } }
                }
            }
        }
    }
}

/// Poll cadence for the Polymarket prediction-arb feed. The backend scanner
/// records opportunities every ~30s; 10s here keeps the table fresh without
/// hammering the proxy.
const PREDICTION_POLL_MS: u32 = 10_000;

/// Map a backend `strategy` slug to its (static) i18n key. Kept as a match —
/// not a formatted key — because `t()` requires `&'static str`.
fn strategy_key(strategy: &str) -> &'static str {
    match strategy {
        "binary_underpriced" => "arbitrage.prediction.strategy.binary_underpriced",
        "binary_overpriced" => "arbitrage.prediction.strategy.binary_overpriced",
        "neg_risk_basket" => "arbitrage.prediction.strategy.neg_risk_basket",
        _ => "arbitrage.prediction.strategy.unknown",
    }
}

/// Per-user prediction bots: create + configure + activate, and list existing
/// ones with a pause/delete control. Paper-first — a new bot defaults to paper
/// (detect only). Flipping a bot to Live still requires server-side operator
/// creds + `POLYMARKET_LIVE_ENABLED`, so the form alone can't place real orders.
#[component]
fn PredictionBotsPanel(lang: Language) -> Element {
    let mut bots = use_resource(|| async move { fetch("/api/arbitrage/api/v1/prediction/bots").await });

    // --- create-form state ---
    let mut name = use_signal(String::new);
    let mut paper = use_signal(|| true);
    let mut enable_binary = use_signal(|| true);
    let mut enable_neg_risk = use_signal(|| true);
    let mut include_sell = use_signal(|| true);
    let mut min_edge = use_signal(|| "50".to_string());
    let mut fee = use_signal(|| "200".to_string());
    let mut gas = use_signal(|| "1".to_string());
    let mut max_notional = use_signal(|| "500".to_string());
    let mut min_liq = use_signal(|| "1000".to_string());
    let mut universe = use_signal(|| "300".to_string());
    let mut status = use_signal(String::new);

    let submit = move |_| {
        let n = name().trim().to_string();
        if n.is_empty() {
            status.set(t(lang, "arbitrage.prediction.form.needname").to_string());
            return;
        }
        let universe_num: u64 = universe().trim().parse().unwrap_or(300);
        // Decimal fields go as strings — rust_decimal deserializes strings.
        let body = serde_json::json!({
            "name": n,
            "paper": paper(),
            "is_active": false,
            "config": {
                "min_edge_bps": min_edge().trim(),
                "fee_bps": fee().trim(),
                "gas_cushion_usd": gas().trim(),
                "max_notional_usd": max_notional().trim(),
                "min_liquidity_usd": min_liq().trim(),
                "universe_limit": universe_num,
                "enable_binary": enable_binary(),
                "enable_neg_risk": enable_neg_risk(),
                "include_sell_side": include_sell(),
            }
        })
        .to_string();
        spawn(async move {
            match post_json("/api/arbitrage/api/v1/prediction/bots", body).await {
                Ok(_) => {
                    name.set(String::new());
                    status.set(String::new());
                    bots.restart();
                }
                Err(e) => status.set(e),
            }
        });
    };

    rsx! {
        // Existing bots.
        {
            render_resource(lang, &bots, t(lang, "arbitrage.prediction.loading"), move |v| {
                let rows = v.as_array().cloned().unwrap_or_default();
                if rows.is_empty() {
                    return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.prediction.bots.empty") } } );
                }
                rsx! {
                    div { class: "arb-grid",
                        for bot in rows {
                            {
                                let id = str_field(&bot, "bot_id");
                                let active = bool_field(&bot, "is_active");
                                let is_paper = bool_field(&bot, "paper");
                                let cfg = bot.get("config").cloned().unwrap_or(Value::Null);
                                let id_toggle = id.clone();
                                let id_del = id.clone();
                                rsx! {
                                    div { class: "arb-card",
                                        div { class: "arb-opp-head",
                                            h3 { { str_field(&bot, "name") } }
                                            span {
                                                class: if is_paper { "arb-pill" } else { "arb-pill warn" },
                                                { if is_paper { t(lang, "arbitrage.prediction.form.paper") } else { t(lang, "arbitrage.prediction.form.live") } }
                                            }
                                        }
                                        div { class: "arb-opp-sub",
                                            span {
                                                class: if active { "arb-pill" } else { "arb-pill warn" },
                                                { if active { t(lang, "arbitrage.prediction.bots.active") } else { t(lang, "arbitrage.prediction.bots.paused") } }
                                            }
                                        }
                                        div { class: "arb-kpi",
                                            span { { t(lang, "arbitrage.prediction.form.minedge") } " " b { { str_field(&cfg, "min_edge_bps") } } }
                                            span { { t(lang, "arbitrage.prediction.form.maxnotional") } " " b { "$" { str_field(&cfg, "max_notional_usd") } } }
                                            span { { t(lang, "arbitrage.prediction.form.minliq") } " " b { "$" { str_field(&cfg, "min_liquidity_usd") } } }
                                        }
                                        prediction_extra::PredictionPaperPerformance { bot_id: id.clone() }
                                        div { class: "arb-botbar-actions",
                                            button {
                                                class: if active { "arb-btn ghost" } else { "arb-btn" },
                                                onclick: move |_| {
                                                    let body = serde_json::json!({ "is_active": !active }).to_string();
                                                    let path = format!("/api/arbitrage/api/v1/prediction/bots/{id_toggle}/activation");
                                                    spawn(async move {
                                                        if post_json(&path, body).await.is_ok() { bots.restart(); }
                                                    });
                                                },
                                                { if active { t(lang, "arbitrage.prediction.bots.pause") } else { t(lang, "arbitrage.prediction.bots.start") } }
                                            }
                                            button {
                                                class: "arb-btn ghost",
                                                onclick: move |_| {
                                                    let path = format!("/api/arbitrage/api/v1/prediction/bots/{id_del}");
                                                    spawn(async move {
                                                        if send_json("DELETE", &path, String::new()).await.is_ok() { bots.restart(); }
                                                    });
                                                },
                                                { t(lang, "arbitrage.prediction.bots.delete") }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            })
        }

        // Create form.
        div { class: "arb-card arb-pred-form",
            h3 { { t(lang, "arbitrage.prediction.form.title") } }
            div { class: "arb-form-grid",
                label { { t(lang, "arbitrage.prediction.form.name") }
                    input { r#type: "text", value: "{name}", oninput: move |e| name.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.minedge") }
                    input { r#type: "number", value: "{min_edge}", oninput: move |e| min_edge.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.fee") }
                    input { r#type: "number", value: "{fee}", oninput: move |e| fee.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.gas") }
                    input { r#type: "number", value: "{gas}", oninput: move |e| gas.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.maxnotional") }
                    input { r#type: "number", value: "{max_notional}", oninput: move |e| max_notional.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.minliq") }
                    input { r#type: "number", value: "{min_liq}", oninput: move |e| min_liq.set(e.value()) } }
                label { { t(lang, "arbitrage.prediction.form.universe") }
                    input { r#type: "number", value: "{universe}", oninput: move |e| universe.set(e.value()) } }
            }
            div { class: "arb-filters",
                button {
                    class: if enable_binary() { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| { let v = enable_binary(); enable_binary.set(!v); },
                    { t(lang, "arbitrage.prediction.form.binary") }
                }
                button {
                    class: if enable_neg_risk() { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| { let v = enable_neg_risk(); enable_neg_risk.set(!v); },
                    { t(lang, "arbitrage.prediction.form.negrisk") }
                }
                button {
                    class: if include_sell() { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| { let v = include_sell(); include_sell.set(!v); },
                    { t(lang, "arbitrage.prediction.form.sellside") }
                }
                button {
                    class: if paper() { "arb-filter active" } else { "arb-filter warn" },
                    onclick: move |_| { let v = paper(); paper.set(!v); },
                    { if paper() { t(lang, "arbitrage.prediction.form.paper") } else { t(lang, "arbitrage.prediction.form.live") } }
                }
            }
            div { class: "arb-note", { t(lang, "arbitrage.prediction.bots.livewarn") } }
            div { class: "arb-botbar-actions",
                button { class: "arb-btn", onclick: submit, { t(lang, "arbitrage.prediction.form.create") } }
                if !status().is_empty() {
                    span { class: "arb-num neg", { status() } }
                }
            }
        }
    }
}

/// Polymarket prediction-market arbitrage opportunities found by the backend
/// scanner. Two settlement-guaranteed shapes: binary "YES + NO ≠ $1" and the
/// neg-risk basket. Read-only / paper — the panel surfaces detections; it does
/// not place orders. Rendered as edge-forward cards, one per opportunity, with
/// each outcome leg and the sizing/profit KPIs.
#[component]
fn PredictionTab(lang: Language) -> Element {
    // Interval tick drives the resource to re-fetch so the feed stays live
    // (same pattern as the live-feed / latency tabs).
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            sleep_ms(PREDICTION_POLL_MS).await;
            tick += 1;
        }
    });
    // Scope: empty = the whole feed (system scanner rows included), otherwise
    // one of the user's own bots. The backend re-checks ownership, so a bot id
    // that isn't the caller's simply matches nothing.
    let scope = use_signal(String::new);
    // Bot list for the scope picker. Separate from PredictionBotsPanel's own
    // resource: this one only needs (id, name) and shouldn't re-render the
    // create form when the feed ticks.
    let scope_bots =
        use_resource(|| async move { fetch("/api/arbitrage/api/v1/prediction/bots").await });

    let opps = use_resource(move || {
        let bot_id = scope();
        async move {
            let _ = tick();
            let path = if bot_id.is_empty() {
                "/api/arbitrage/api/v1/prediction/opportunities?limit=100&min_net_edge_bps=0"
                    .to_string()
            } else {
                format!(
                    "/api/arbitrage/api/v1/prediction/opportunities?limit=100&min_net_edge_bps=0&bot_id={bot_id}"
                )
            };
            fetch(&path).await
        }
    });

    rsx! {
        div { class: "arb-note", style: "margin-top: 0;", { t(lang, "arbitrage.prediction.paper") } }

        // Creates/resumes both safe paper bots so their measurements can be
        // compared without configuring each form first.
        prediction_extra::QuickPaperTests { lang }

        // Does the recorded scanner data show a real, fillable edge - and the
        // non-custodial wallet a live bot would trade.
        prediction_extra::EdgeVerdict { lang }
        prediction_extra::DelegationCard { lang }

        // Per-user bots: create/configure/activate. Paper-first.
        PredictionBotsPanel { lang }

        h3 { class: "arb-section-h", { t(lang, "arbitrage.prediction.opps.title") } }
        div { class: "arb-field",
            label { { t(lang, "arbitrage.prediction.scope.label") }
                select {
                    value: "{scope()}",
                    onchange: {
                        let mut scope = scope;
                        move |e: Event<FormData>| scope.set(e.value())
                    },
                    option { value: "", { t(lang, "arbitrage.prediction.scope.all") } }
                    {
                        // Read-through: an unloaded / errored bot list just
                        // leaves the picker with the "all" option.
                        let bots = scope_bots.read().clone().flatten().unwrap_or(Value::Null);
                        let rows = bots.as_array().cloned().unwrap_or_default();
                        rsx! {
                            for b in rows {
                                {
                                    let id = str_field(&b, "bot_id");
                                    let name = str_field(&b, "name");
                                    rsx!( option { value: "{id}", "{name}" } )
                                }
                            }
                        }
                    }
                }
            }
        }
        {
            render_resource(lang, &opps, t(lang, "arbitrage.prediction.loading"), move |v| {
                let rows = array_at(v, "opportunities");
                if rows.is_empty() {
                    return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.prediction.empty") } } );
                }
                rsx! {
                    div { class: "arb-grid",
                        for o in rows {
                            {
                                let edge = num_opt(&o, "net_edge_bps");
                                let edge_tone = match edge {
                                    Some(x) if x > 0.0 => "arb-opp-edge pos",
                                    Some(x) if x < 0.0 => "arb-opp-edge neg",
                                    _ => "arb-opp-edge",
                                };
                                let strat = str_field(&o, "strategy");
                                let legs = array_at(&o, "legs");
                                rsx! {
                                    div { class: "arb-card",
                                        div { class: "arb-opp-head",
                                            h3 { { str_field(&o, "question") } }
                                            span { class: "{edge_tone}", { format_bps_as_percent(edge) } }
                                        }
                                        div { class: "arb-opp-sub",
                                            span { { t(lang, strategy_key(&strat)) } }
                                            if bool_field(&o, "neg_risk") {
                                                span { class: "arb-badge", { t(lang, "arbitrage.prediction.negrisk") } }
                                            }
                                        }
                                        div { class: "arb-route arb-route-wrap",
                                            for leg in legs {
                                                div { class: "leg",
                                                    span { class: "l", { str_field(&leg, "label") } }
                                                    span { class: "v", { str_field(&leg, "side") } }
                                                    span { class: "p", { format_price(num_opt(&leg, "price").unwrap_or(0.0)) } }
                                                }
                                            }
                                        }
                                        div { class: "arb-kpi",
                                            span { { t(lang, "arbitrage.prediction.col.cost") } b { "$" { format_price(num_opt(&o, "cost_per_set").unwrap_or(0.0)) } } }
                                            span { { t(lang, "arbitrage.prediction.col.sets") } b { { format_quantity(num_opt(&o, "sets")) } } }
                                            span { { t(lang, "arbitrage.prediction.col.notional") } b { "$" { format_price(num_opt(&o, "notional_usd").unwrap_or(0.0)) } } }
                                            span { { t(lang, "arbitrage.prediction.col.profit") } b { "$" { format_price(num_opt(&o, "est_profit_usd").unwrap_or(0.0)) } } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            })
        }
    }
}

/// Arbitrage-tradeable centralized venues offered in the Accounts "add exchange"
/// picker. `slug` is the snake_case broker id stored in the shared AgonTrade
/// Vault — it works for the trading bot AND, via the arbitrage service's
/// `canonical_exchange_type` normalization, for the arbitrage engine. The bool
/// flags venues that require an API passphrase (Coinbase, OKX, KuCoin, Bitget,
/// BloFin, and BitMart's key "memo").
const ARB_CEX_VENUES: &[(&str, &str, bool)] = &[
    ("binance_spot", "Binance Spot", false),
    ("binance_futures", "Binance Futures", false),
    ("bybit", "Bybit", false),
    ("okx", "OKX", true),
    ("coinbase", "Coinbase", true),
    ("kraken", "Kraken", false),
    ("kucoin", "KuCoin", true),
    ("mexc", "MEXC", false),
    ("coinex", "CoinEx", false),
    ("coinw", "CoinW", false),
    ("gate", "Gate", false),
    ("bitget", "Bitget", true),
    ("htx", "HTX", false),
    ("bitfinex", "Bitfinex", false),
    ("bitstamp", "Bitstamp", false),
    ("gemini", "Gemini", false),
    ("cryptocom", "Crypto.com", false),
    ("bingx", "BingX", false),
    ("bitmart", "BitMart", true),
    ("poloniex", "Poloniex", false),
    ("xt", "XT", false),
    ("whitebit", "WhiteBIT", false),
    ("blofin", "BloFin (USDT-M perps)", true),
];

/// Sentinel venue value that switches the add-account form to the non-custodial
/// on-chain wallet flow instead of an API-key entry.
const ONCHAIN_VENUE: &str = "__onchain";

#[component]
fn AccountsTab(lang: Language) -> Element {
    let mut accounts = use_resource(|| async move { fetch("/api/arbitrage/api/v1/accounts").await });

    rsx! {
        // Add-an-exchange console: connect any supported centralized venue with
        // API keys, or a non-custodial on-chain wallet. New CEX connections land
        // in the accounts list below and can be assigned to any arbitrage bot.
        AddArbitrageAccount { lang, on_added: move |_| accounts.restart() }

        h3 { class: "arb-section-h", { t(lang, "arbitrage.accounts.connected") } }
        { render_resource(lang, &accounts, t(lang, "arbitrage.accounts.loading"), move |v| {
            let rows = top_array(v);
            if rows.is_empty() {
                rsx!( div { class: "arb-empty", { t(lang, "arbitrage.accounts.empty") } } )
            } else {
                rsx! {
                    // Editable account cards — rotate keys or remove each account.
                    div { class: "arb-grid",
                        for a in rows {
                            AccountCard {
                                key: "{str_field(&a, \"account_id\")}",
                                lang,
                                account: a.clone(),
                                on_changed: move |_| accounts.restart(),
                            }
                        }
                    }
                }
            }
        }) }
    }
}

/// "Add an exchange" console for the Accounts tab. Connects ANY supported venue:
///
///  - **Centralized exchanges** (Binance, OKX, Bybit, …) — the user pastes API
///    key / secret / passphrase, which we store in the shared AgonTrade Vault
///    via `POST /api/credentials` (the same vault the trading bot uses). The
///    arbitrage service reads those credentials read-only and normalizes the
///    broker slug onto its `ExchangeType`, so the new account is immediately
///    assignable to any arbitrage bot.
///  - **On-chain (non-custodial)** — falls back to the `OnChainConnectCard`:
///    connect a wallet and approve the ArbitrageExecutor; custody never leaves
///    the wallet. (On-chain authorizations are tracked separately from the CEX
///    accounts list.)
#[component]
fn AddArbitrageAccount(lang: Language, on_added: EventHandler<()>) -> Element {
    let mut venue = use_signal(|| ARB_CEX_VENUES[0].0.to_string());
    let mut label = use_signal(String::new);
    let mut api_key = use_signal(String::new);
    let mut secret_key = use_signal(String::new);
    let mut passphrase = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut msg = use_signal(|| None::<(bool, String)>);
    // The on-chain route (wallet + executor approval) is advanced-only.
    let advanced = use_advanced();

    let venue_slug = venue();
    let is_onchain = venue_slug == ONCHAIN_VENUE;
    let needs_pass = ARB_CEX_VENUES
        .iter()
        .find(|(s, _, _)| *s == venue_slug)
        .map(|(_, _, p)| *p)
        .unwrap_or(false);

    let submit = move |_| {
        let slug = venue();
        let lbl = label().trim().to_string();
        let ak = api_key().trim().to_string();
        let sk = secret_key().trim().to_string();
        let pp = passphrase().trim().to_string();
        if lbl.is_empty() {
            msg.set(Some((false, t(lang, "arbitrage.accounts.add.err.label").to_string())));
            return;
        }
        if ak.is_empty() || sk.is_empty() {
            msg.set(Some((false, t(lang, "arbitrage.accounts.add.err.keys").to_string())));
            return;
        }
        let mut body = serde_json::Map::new();
        body.insert("broker".into(), Value::from(slug));
        body.insert("label".into(), Value::from(lbl));
        body.insert("api_key".into(), Value::from(ak));
        body.insert("secret_key".into(), Value::from(sk));
        if !pp.is_empty() {
            body.insert("passphrase".into(), Value::from(pp));
        }
        let payload = Value::Object(body).to_string();
        saving.set(true);
        msg.set(None);
        spawn(async move {
            match create_credential(payload).await {
                Ok(_) => {
                    saving.set(false);
                    msg.set(Some((true, t(lang, "arbitrage.accounts.add.ok").to_string())));
                    label.set(String::new());
                    api_key.set(String::new());
                    secret_key.set(String::new());
                    passphrase.set(String::new());
                    on_added.call(());
                }
                Err(e) => {
                    saving.set(false);
                    msg.set(Some((false, e)));
                }
            }
        });
    };

    rsx! {
        div { class: "arb-form",
            h3 { class: "arb-section-h", { t(lang, "arbitrage.accounts.add.title") } }
            p { class: "arb-sub", { t(lang, "arbitrage.accounts.add.hint") } }

            div { class: "arb-field",
                label { { t(lang, "arbitrage.accounts.add.venue") } }
                select {
                    value: "{venue_slug}",
                    onchange: move |e| {
                        venue.set(e.value());
                        msg.set(None);
                    },
                    for (slug, name, _) in ARB_CEX_VENUES.iter().copied() {
                        option { value: "{slug}", "{name}" }
                    }
                    if advanced || is_onchain {
                        option { value: "{ONCHAIN_VENUE}", { t(lang, "arbitrage.accounts.add.onchain_opt") } }
                    }
                }
            }

            if is_onchain {
                // Non-custodial wallet flow: connect + approve the executor.
                OnChainConnectCard { lang }
            } else {
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.accounts.add.label") } }
                        input {
                            value: "{label}",
                            placeholder: t(lang, "arbitrage.accounts.add.label_ph"),
                            oninput: move |e| label.set(e.value()),
                        }
                    }
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.accounts.add.apikey") } }
                        input {
                            r#type: "password",
                            autocomplete: "off",
                            value: "{api_key}",
                            placeholder: t(lang, "arbitrage.accounts.add.apikey_ph"),
                            oninput: move |e| api_key.set(e.value()),
                        }
                    }
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.accounts.add.secret") } }
                        input {
                            r#type: "password",
                            autocomplete: "off",
                            value: "{secret_key}",
                            placeholder: t(lang, "arbitrage.accounts.add.secret_ph"),
                            oninput: move |e| secret_key.set(e.value()),
                        }
                    }
                    if needs_pass {
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.accounts.add.passphrase") } }
                            input {
                                r#type: "password",
                                autocomplete: "off",
                                value: "{passphrase}",
                                placeholder: t(lang, "arbitrage.accounts.add.passphrase_ph"),
                                oninput: move |e| passphrase.set(e.value()),
                            }
                        }
                    }
                }

                // Per-exchange setup guide: opens the venue's API-key page and
                // shows the required permissions / IP-whitelist checklist.
                ExchangeConnectButton { language: lang, broker_slug: venue_slug.clone() }

                div { class: "arb-form-actions",
                    button { class: "arb-btn", disabled: saving(), onclick: submit,
                        if saving() {
                            { t(lang, "arbitrage.accounts.add.saving") }
                        } else {
                            { t(lang, "arbitrage.accounts.add.save") }
                        }
                    }
                    if let Some((ok, text)) = msg() {
                        span { class: if ok { "arb-form-msg ok" } else { "arb-form-msg err" }, "{text}" }
                    }
                }
            }
        }
    }
}

/// POST a new exchange credential to the shared AgonTrade Vault (same-origin
/// `/api/credentials`, proxied to the bot service which encrypts + stores it).
/// Uses the text transport (like the brokers form) so an empty 2xx body counts
/// as success. Browser-only; on native/SSR builds this is never reached.
#[cfg(target_arch = "wasm32")]
async fn create_credential(body: String) -> Result<(), String> {
    grpc_text("POST", "/api/credentials", Some(body)).await.map(|_| ())
}

#[cfg(not(target_arch = "wasm32"))]
async fn create_credential(_body: String) -> Result<(), String> {
    Err("Connecting an exchange is only available in the web build.".to_string())
}

/// Rotate a stored credential's keys (same-origin `/api/credentials/{id}/rotate`).
#[cfg(target_arch = "wasm32")]
async fn rotate_credential(id: &str, body: String) -> Result<(), String> {
    grpc_text("POST", &format!("/api/credentials/{id}/rotate"), Some(body)).await.map(|_| ())
}
#[cfg(not(target_arch = "wasm32"))]
async fn rotate_credential(_id: &str, _body: String) -> Result<(), String> {
    Err("Editing an exchange is only available in the web build.".to_string())
}

/// Revoke (remove) a stored credential (same-origin `DELETE /api/credentials/{id}`).
#[cfg(target_arch = "wasm32")]
async fn delete_credential(id: &str) -> Result<(), String> {
    grpc_text("DELETE", &format!("/api/credentials/{id}"), None).await.map(|_| ())
}
#[cfg(not(target_arch = "wasm32"))]
async fn delete_credential(_id: &str) -> Result<(), String> {
    Err("Removing an exchange is only available in the web build.".to_string())
}

/// One exchange-account card: shows the venue + mode, and lets the user rotate
/// its API keys or remove it. The account is a shared Vault credential
/// (`account_id` = credential_id), so edits go to `/api/credentials/{id}`.
#[component]
fn AccountCard(lang: Language, account: Value, on_changed: EventHandler<()>) -> Element {
    let a = account;
    let id = str_field(&a, "account_id");
    let label = {
        let l = str_field(&a, "label");
        if l == "—" || l.is_empty() { str_field(&a, "exchange_type") } else { l }
    };
    let testnet = bool_field(&a, "is_testnet");

    let mut editing = use_signal(|| false);
    let mut confirm_del = use_signal(|| false);
    let mut api_key = use_signal(String::new);
    let mut secret_key = use_signal(String::new);
    let mut passphrase = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut msg = use_signal(|| None::<(bool, String)>);

    let id_rot = id.clone();
    let rotate = move |_| {
        let ak = api_key().trim().to_string();
        let sk = secret_key().trim().to_string();
        if ak.is_empty() || sk.is_empty() {
            msg.set(Some((false, t(lang, "arbitrage.accounts.add.err.keys").to_string())));
            return;
        }
        let pp = passphrase().trim().to_string();
        let mut body = serde_json::Map::new();
        body.insert("api_key".into(), Value::from(ak));
        body.insert("secret_key".into(), Value::from(sk));
        if !pp.is_empty() {
            body.insert("passphrase".into(), Value::from(pp));
        }
        let payload = Value::Object(body).to_string();
        let id = id_rot.clone();
        busy.set(true);
        msg.set(None);
        spawn(async move {
            match rotate_credential(&id, payload).await {
                Ok(_) => {
                    busy.set(false);
                    editing.set(false);
                    api_key.set(String::new());
                    secret_key.set(String::new());
                    passphrase.set(String::new());
                    msg.set(Some((true, t(lang, "arbitrage.accounts.edit.ok").to_string())));
                    on_changed.call(());
                }
                Err(e) => {
                    busy.set(false);
                    msg.set(Some((false, e)));
                }
            }
        });
    };

    let id_del = id.clone();
    let remove = move |_| {
        let id = id_del.clone();
        busy.set(true);
        msg.set(None);
        spawn(async move {
            match delete_credential(&id).await {
                Ok(_) => {
                    busy.set(false);
                    on_changed.call(());
                }
                Err(e) => {
                    busy.set(false);
                    msg.set(Some((false, e)));
                }
            }
        });
    };

    rsx! {
        div { class: "arb-card",
            div { class: "arb-opp-head",
                h3 { "{label}" }
                if testnet {
                    span { class: "arb-pill warn", { t(lang, "arbitrage.accounts.testnet") } }
                } else {
                    span { class: "arb-pill", { t(lang, "arbitrage.accounts.livekeys") } }
                }
            }
            p { class: "arb-opp-sub", { str_field(&a, "exchange_type") } }

            div { class: "arb-card-actions",
                button {
                    class: "arb-btn ghost",
                    onclick: move |_| { let e = editing(); editing.set(!e); msg.set(None); },
                    { if editing() { t(lang, "arbitrage.accounts.edit.cancel") } else { t(lang, "arbitrage.accounts.edit.keys") } }
                }
                if confirm_del() {
                    button { class: "arb-btn", disabled: busy(), onclick: remove, { t(lang, "arbitrage.accounts.edit.confirm_remove") } }
                    button { class: "arb-btn ghost", onclick: move |_| confirm_del.set(false), { t(lang, "arbitrage.accounts.edit.keep") } }
                } else {
                    button { class: "arb-btn ghost", onclick: move |_| confirm_del.set(true), { t(lang, "arbitrage.accounts.edit.remove") } }
                }
            }

            if editing() {
                div { class: "arb-form-grid", style: "margin-top: 0.8rem;",
                    div { class: "arb-field",
                        { label_help(lang, "arbitrage.accounts.add.apikey") }
                        input { r#type: "password", autocomplete: "off", value: "{api_key}", placeholder: t(lang, "arbitrage.accounts.add.apikey_ph"), oninput: move |e| api_key.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arbitrage.accounts.add.secret") }
                        input { r#type: "password", autocomplete: "off", value: "{secret_key}", placeholder: t(lang, "arbitrage.accounts.add.secret_ph"), oninput: move |e| secret_key.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arbitrage.accounts.add.passphrase") }
                        input { r#type: "password", autocomplete: "off", value: "{passphrase}", placeholder: t(lang, "arbitrage.accounts.add.passphrase_ph"), oninput: move |e| passphrase.set(e.value()) }
                    }
                }
                div { class: "arb-form-actions",
                    button { class: "arb-btn", disabled: busy(), onclick: rotate,
                        { if busy() { t(lang, "arbitrage.accounts.edit.saving") } else { t(lang, "arbitrage.accounts.edit.save") } }
                    }
                    span { class: "hint", { t(lang, "arbitrage.accounts.edit.hint") } }
                }
            }

            if let Some((ok, text)) = msg() {
                div { style: "margin-top: 0.6rem;",
                    span { class: if ok { "arb-form-msg ok" } else { "arb-form-msg err" }, "{text}" }
                }
            }
        }
    }
}

#[component]
fn BotsTab(lang: Language) -> Element {
    let mut ctx = use_context::<ArbCtx>();

    // `None` = the accounts fetch hasn't resolved yet (still loading); the form
    // shows a spinner instead of a misleading "no exchanges" empty state.
    let accounts_loading = ctx.accounts.read().is_none();
    let accts = workspace::account_list(&ctx);
    let bots = workspace::profile_list(&ctx);

    // What the editor shows: a hand-off draft (preset stack, scanner seed,
    // duplicate) wins; else the bot being edited; else a blank new bot.
    let editing_id = (ctx.editing)();
    let seed = match (ctx.draft)() {
        Some(draft) => Some(draft),
        None if !editing_id.is_empty() => bots
            .iter()
            .find(|b| str_field(b, "profile_id") == editing_id)
            .cloned(),
        None => None,
    };
    let editing_name = seed
        .as_ref()
        .filter(|s| s.get("profile_id").is_some())
        .map(|s| str_field(s, "name"));
    // Remount the editor when its subject changes, and once when the accounts
    // list arrives so seeded venues pick up their labels.
    // The saved bot's `updated_at_ms` is part of the key so the editor reseeds
    // once a save's refreshed profile arrives.
    let seed_stamp = seed
        .as_ref()
        .and_then(|s| s.get("updated_at_ms"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let form_key = format!(
        "{}:{}:{}:{}",
        editing_id,
        (ctx.draft_version)(),
        seed_stamp,
        if accounts_loading { "loading" } else { "ready" }
    );

    rsx! {
        // The focused bot's saved configuration and actions.
        workspace::BotWorkspace { lang }

        // The editor is ALWAYS open, below the workspace. `key` remounts it
        // when its subject changes so the fields reseed.
        div { class: "arb-botbar",
            p { class: "arb-sub", style: "margin: 0;",
                match editing_name {
                    Some(name) => rsx! { { t(lang, "arbitrage.form.editing_pre") } b { "{name}" } { t(lang, "arbitrage.form.editing_post") } },
                    None => rsx! { { t(lang, "arbitrage.form.new_bot") } },
                }
            }
        }
        // Its own block so the key sits on the block's first node (Dioxus
        // ignores a key anywhere else, and the editor would never reseed).
        {rsx! {
        BotForm {
            key: "{form_key}",
            lang,
            accounts: accts.clone(),
            accounts_loading,
            seed,
            on_done: move |saved: Option<String>| {
                ctx.draft.set(None);
                match saved {
                    Some(id) => {
                        if !id.is_empty() && id != "—" {
                            ctx.selected.set(id.clone());
                            ctx.editing.set(id);
                        }
                        ctx.profiles.restart();
                    }
                    None => {
                        // Cancel → drop back to a fresh new bot.
                        ctx.editing.set(String::new());
                    }
                }
                ctx.draft_version += 1;
            },
        }
        }}
    }
}

/// Read a number/string at a JSON path into a display string ("" if absent).
fn seed_str(seed: &Option<Value>, path: &[&str]) -> String {
    let mut cur = match seed {
        Some(v) => v,
        None => return String::new(),
    };
    for key in path {
        match cur.get(*key) {
            Some(next) => cur = next,
            None => return String::new(),
        }
    }
    match cur {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// Read the first element of an array field, then a key inside it, as a string.
fn seed_arr0_str(seed: &Option<Value>, arr: &str, key: &str) -> String {
    let v = match seed {
        Some(v) => v,
        None => return String::new(),
    };
    match v.get(arr).and_then(|a| a.as_array()).and_then(|a| a.first()) {
        Some(first) => seed_str(&Some(first.clone()), &[key]),
        None => String::new(),
    }
}

/// A boolean field at `path` in the seed profile, defaulting when absent.
fn seed_bool(seed: &Option<Value>, path: &[&str], default: bool) -> bool {
    let mut cur = match seed {
        Some(v) => v,
        None => return default,
    };
    for key in path {
        match cur.get(*key) {
            Some(next) => cur = next,
            None => return default,
        }
    }
    cur.as_bool().unwrap_or(default)
}

/// A triangular leg field (`symbol`/`side`) from `execution.triangles[0].legs[idx]`.
fn seed_tri_leg(seed: &Option<Value>, idx: usize, key: &str) -> String {
    seed.as_ref()
        .and_then(|v| v.get("execution"))
        .and_then(|e| e.get("triangles"))
        .and_then(|t| t.as_array())
        .and_then(|a| a.first())
        .and_then(|t| t.get("legs"))
        .and_then(|l| l.as_array())
        .and_then(|l| l.get(idx))
        .and_then(|leg| leg.get(key))
        .and_then(|v| v.as_str())
        .map(String::from)
        .unwrap_or_default()
}

/// A triangular leg's side, defaulting when absent.
fn seed_tri_side(seed: &Option<Value>, idx: usize, default: &str) -> String {
    let s = seed_tri_leg(seed, idx, "side");
    if s.is_empty() { default.to_string() } else { s }
}

/// JSON integer from a numeric input string; `None` when blank/unparseable.
fn jint(raw: &str) -> Option<Value> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<i64>().ok().map(Value::from)
}

/// JSON (decimal) number from a numeric input string; `None` when
/// blank/unparseable. The bot's `Decimal` serde accepts plain JSON numbers.
fn jdec(raw: &str) -> Option<Value> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map(Value::Number)
}

/// A one-click tuning preset for the bot form.
#[derive(Clone, Copy)]
struct BotPreset {
    name: &'static str,
    exec: &'static str,
    min_edge: &'static str,
    quote_age: &'static str,
    slippage: &'static str,
    min_success: &'static str,
    min_edge_exp: &'static str,
    miss_penalty: &'static str,
    concurrent: &'static str,
    notional: &'static str,
}

/// Tested tuning presets — a superset of the original dashboard's
/// (Balanced / Selective / Volume / Cushion / Latency), plus stablecoin-maker,
/// conservative, triangular, and funding-carry starters. One click fills the
/// tuning fields; the user still picks symbols + accounts.
/// i18n key for a tuning preset's button label.
fn bot_preset_key(name: &str) -> &'static str {
    match name {
        "Balanced" => "arbitrage.form.preset.balanced",
        "Selective" => "arbitrage.form.preset.selective",
        "High volume" => "arbitrage.form.preset.high_volume",
        "Cushioned" => "arbitrage.form.preset.cushioned",
        "Low latency" => "arbitrage.form.preset.low_latency",
        "Stablecoin maker" => "arbitrage.form.preset.stable_maker",
        "Conservative" => "arbitrage.form.preset.conservative",
        "Triangular" => "arbitrage.form.preset.triangular",
        _ => "arbitrage.form.preset.funding_carry",
    }
}

const BOT_PRESETS: &[BotPreset] = &[
    BotPreset { name: "Balanced",         exec: "taker",      min_edge: "12", quote_age: "400", slippage: "5",  min_success: "0.40", min_edge_exp: "1",  miss_penalty: "6",  concurrent: "16", notional: "50" },
    BotPreset { name: "Selective",        exec: "taker",      min_edge: "18", quote_age: "300", slippage: "4",  min_success: "0.55", min_edge_exp: "4",  miss_penalty: "12", concurrent: "8",  notional: "50" },
    BotPreset { name: "High volume",      exec: "taker",      min_edge: "8",  quote_age: "500", slippage: "6",  min_success: "0.30", min_edge_exp: "0",  miss_penalty: "4",  concurrent: "24", notional: "50" },
    BotPreset { name: "Cushioned",        exec: "taker",      min_edge: "12", quote_age: "400", slippage: "10", min_success: "0.45", min_edge_exp: "10", miss_penalty: "6",  concurrent: "12", notional: "50" },
    BotPreset { name: "Low latency",      exec: "taker",      min_edge: "10", quote_age: "200", slippage: "3",  min_success: "0.40", min_edge_exp: "1",  miss_penalty: "8",  concurrent: "16", notional: "50" },
    BotPreset { name: "Stablecoin maker", exec: "maker",      min_edge: "4",  quote_age: "400", slippage: "2",  min_success: "0.50", min_edge_exp: "1",  miss_penalty: "6",  concurrent: "8",  notional: "100" },
    BotPreset { name: "Conservative",     exec: "taker",      min_edge: "25", quote_age: "300", slippage: "3",  min_success: "0.60", min_edge_exp: "8",  miss_penalty: "15", concurrent: "4",  notional: "50" },
    BotPreset { name: "Triangular",       exec: "triangular", min_edge: "15", quote_age: "400", slippage: "5",  min_success: "0.40", min_edge_exp: "2",  miss_penalty: "6",  concurrent: "8",  notional: "50" },
    BotPreset { name: "Funding carry",    exec: "carry",      min_edge: "0",  quote_age: "400", slippage: "5",  min_success: "0.40", min_edge_exp: "0",  miss_penalty: "0",  concurrent: "4",  notional: "100" },
];

/// One pair's full per-symbol tuning, edited as its own card. Mirrors the
/// backend's `ProfileSymbolRequest` so every pair carries independent edge,
/// size and scale settings instead of one block shared across the whole set.
#[derive(Clone, PartialEq)]
struct PairCfg {
    symbol: String,
    min_edge: String,
    notional: String,
    quote_age: String,
    price_scale: String,
    qty_scale: String,
    slippage: String,
    trade_size: String,
}

/// One exchange account's full per-venue tuning, edited as its own card.
/// Mirrors `ProfileExchangeRequest` — independent taker/maker fees, poll
/// cadence and the shadow-latency knob (previously not surfaced at all).
#[derive(Clone, PartialEq)]
struct ExchCfg {
    account_id: String,
    label: String,
    exchange_type: String,
    taker_fee: String,
    maker_fee: String,
    poll: String,
    latency: String,
    /// Canonical pairs NOT traded on this venue (per-exchange opt-out). Every
    /// pair trades on every venue by default; unticking one here stops it on
    /// this venue only, e.g. a thin or phantom feed, while keeping the rest.
    excluded: Vec<String>,
}

/// A string field from a JSON object, falling back to `dflt` when absent/blank.
/// Numbers are stringified so the (text) inputs round-trip cleanly.
fn vfield(o: &Value, key: &str, dflt: &str) -> String {
    let s = seed_str(&Some(o.clone()), &[key]);
    if s.is_empty() { dflt.to_string() } else { s }
}

/// Build a `PairCfg` from a seeded `symbols[]` entry (edit mode).
fn pair_from_json(o: &Value) -> PairCfg {
    PairCfg {
        symbol: vfield(o, "symbol", ""),
        min_edge: vfield(o, "min_edge_bps", "8"),
        notional: vfield(o, "trade_notional_usd", "50"),
        quote_age: vfield(o, "max_quote_age_ms", "400"),
        price_scale: vfield(o, "price_scale", "4"),
        qty_scale: vfield(o, "quantity_scale", "4"),
        slippage: vfield(o, "slippage_tolerance_bps", "5"),
        trade_size: vfield(o, "trade_size", "0"),
    }
}

/// Build an `ExchCfg` from a seeded `exchanges[]` entry, pulling the human
/// label/type from the connected-accounts list (edit mode). A venue whose
/// symbol bindings omit some of the profile's pairs had those pairs opted out;
/// an empty binding list means "every pair" (how scanner seeds arrive).
fn exch_from_json(e: &Value, accounts: &[Value], all_symbols: &[String]) -> ExchCfg {
    let bound: Vec<String> = e
        .get("symbols")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|b| str_field(b, "canonical_symbol").to_uppercase())
                .filter(|s| !s.is_empty() && s != "—")
                .collect()
        })
        .unwrap_or_default();
    let excluded = if bound.is_empty() {
        Vec::new()
    } else {
        all_symbols
            .iter()
            .filter(|s| !bound.iter().any(|b| b.eq_ignore_ascii_case(s)))
            .cloned()
            .collect()
    };
    let account_id = str_field(e, "account_id");
    let acc = accounts
        .iter()
        .find(|a| str_field(a, "account_id") == account_id);
    let exchange_type = acc.map(|a| str_field(a, "exchange_type")).unwrap_or_default();
    let label = {
        let l = acc.map(|a| str_field(a, "label")).unwrap_or_default();
        if l.is_empty() { exchange_type.clone() } else { l }
    };
    ExchCfg {
        account_id,
        label,
        exchange_type,
        taker_fee: vfield(e, "taker_fee_bps", "10"),
        maker_fee: vfield(e, "maker_fee_bps", ""),
        poll: vfield(e, "poll_every_ms", "250"),
        latency: vfield(e, "shadow_latency_ms", ""),
        excluded,
    }
}

/// REST fallback cadence per exchange. The quote streams carry a bot; REST only
/// refills a pair whose stream has gone quiet, one pair after another. At 250 ms
/// that is harmless for a handful of pairs and a rate-limit ban for a hundred
/// quiet alts, so the interval grows with the pair count - ~1.4 s at 120 pairs -
/// while small bots keep the snappy default.
fn rest_poll_every_ms(pair_count: usize) -> u64 {
    (pair_count as u64 * 12).clamp(250, 3000)
}

/// Canonical exchange type for an account's `exchange_type`, matching the
/// arbitrage service's `canonical_exchange_type` so a vault slug
/// (`binance_spot`, `gateio`, `crypto_com`) and a bot type (`BinanceSpot`) name
/// the same venue.
fn canonical_exchange_type(raw: &str) -> String {
    let key = raw.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    let canonical = match key.as_str() {
        "binancespot" | "binance_spot" | "binance" => "BinanceSpot",
        "binancefutures" | "binance_futures" => "BinanceFutures",
        "bybit" => "Bybit",
        "bybitfutures" | "bybit_futures" | "bybit_linear" => "BybitFutures",
        "pacifica" | "solana_perps" | "solanaperps" => "Pacifica",
        "coinbase" | "coinbase_pro" | "coinbase_advanced" => "Coinbase",
        "mexc" => "MEXC",
        "okx" => "OKX",
        "blofin" => "BloFin",
        "kraken" | "kraken_spot" => "Kraken",
        "krakenfutures" | "kraken_futures" => "KrakenFutures",
        "kucoin" => "KuCoin",
        "coinex" => "CoinEx",
        "coinw" => "CoinW",
        "gate" | "gateio" | "gate_io" => "Gate",
        "bitget" | "bitget_spot" => "Bitget",
        "htx" | "huobi" => "HTX",
        "bitfinex" => "Bitfinex",
        "bitstamp" => "Bitstamp",
        "gemini" => "Gemini",
        "cryptocom" | "crypto_com" | "crypto.com" => "CryptoCom",
        "bingx" => "BingX",
        "bitmart" => "BitMart",
        "poloniex" => "Poloniex",
        "xt" | "xt_com" | "xt.com" => "XT",
        "whitebit" => "WhiteBIT",
        "onchain" | "on_chain" => "OnChain",
        "gmxv2" | "gmx_v2" | "gmx" => "GmxV2",
        _ => return raw.trim().to_string(),
    };
    canonical.to_string()
}

/// Base-tier retail taker fee (bps) per venue - no VIP tier, no token discount.
fn default_taker_fee_bps(exchange_type: &str) -> f64 {
    match canonical_exchange_type(exchange_type).as_str() {
        "BinanceSpot" | "OKX" | "Bybit" | "Bitget" | "BingX" | "WhiteBIT" => 10.0,
        "BinanceFutures" => 7.5,
        "Coinbase" | "CryptoCom" | "BitMart" => 25.0,
        "MEXC" => 5.0,
        "KuCoin" | "GmxV2" => 8.0,
        "CoinEx" | "CoinW" | "Gate" | "HTX" | "Bitfinex" | "Poloniex" | "XT" => 20.0,
        "Bitstamp" | "Gemini" => 40.0,
        "BloFin" => 6.0,
        "Pacifica" => 4.0,
        "Kraken" | "KrakenFutures" => 26.0,
        "OnChain" => 0.0,
        _ => 10.0,
    }
}

/// Base-tier retail maker fee (bps) per venue. Only MEXC is a durable 0% maker;
/// CoinEx's 0% applies to its AMM stablecoin market, not the order book.
fn default_maker_fee_bps(exchange_type: &str) -> f64 {
    match canonical_exchange_type(exchange_type).as_str() {
        "BinanceSpot" | "BinanceFutures" => 7.5,
        "OKX" | "KuCoin" | "GmxV2" => 8.0,
        "Bybit" | "Bitget" | "BingX" | "WhiteBIT" | "Bitfinex" => 10.0,
        "Coinbase" | "CryptoCom" | "BitMart" | "Kraken" | "KrakenFutures" => 25.0,
        "MEXC" | "OnChain" => 0.0,
        "CoinEx" => 16.0,
        "CoinW" | "Gate" | "HTX" | "Poloniex" | "XT" | "Gemini" => 20.0,
        "Bitstamp" => 30.0,
        "BloFin" => 2.0,
        "Pacifica" => 1.5,
        _ => 8.0,
    }
}

/// A parameter label with an inline "?" that reveals an explanation on hover.
/// Falls back to a plain label when the parameter has no registered help text.
fn label_help(lang: Language, key: &'static str) -> Element {
    let help = param_help_key(key).map(|k| t(lang, k)).unwrap_or("");
    rsx! {
        label {
            { t(lang, key) }
            if !help.is_empty() {
                span { class: "arb-help",
                    "?"
                    span { class: "arb-tip", "{help}" }
                }
            }
        }
    }
}

/// Explanation for each bot-form parameter, keyed by its i18n label key:
/// returns the tooltip's own i18n key (`<label key>.tip`).
fn param_help_key(key: &str) -> Option<&'static str> {
    Some(match key {
        "arb_botform.label.name" => "arb_botform.label.name.tip",
        "arb_botform.label.description" => "arb_botform.label.description.tip",
        "arb_botform.label.symbols" => "arb_botform.label.symbols.tip",
        "arb_botform.label.min_edge" => "arb_botform.label.min_edge.tip",
        "arb_botform.label.trade_notional" => "arb_botform.label.trade_notional.tip",
        "arb_botform.label.price_scale" => "arb_botform.label.price_scale.tip",
        "arb_botform.label.quantity_scale" => "arb_botform.label.quantity_scale.tip",
        "arb_botform.label.max_quote_age" => "arb_botform.label.max_quote_age.tip",
        "arb_botform.label.slippage_tolerance" => "arb_botform.label.slippage_tolerance.tip",
        "arb_botform.label.trade_size" => "arb_botform.label.trade_size.tip",
        "arb_botform.label.taker_fee" => "arb_botform.label.taker_fee.tip",
        "arb_botform.label.maker_fee" => "arb_botform.label.maker_fee.tip",
        "arb_botform.label.poll_every" => "arb_botform.label.poll_every.tip",
        "arb_botform.label.latency" => "arb_botform.label.latency.tip",
        "arb_botform.label.max_concurrent" => "arb_botform.label.max_concurrent.tip",
        "arb_botform.label.maker_ttl" => "arb_botform.label.maker_ttl.tip",
        "arb_botform.label.maker_improve" => "arb_botform.label.maker_improve.tip",
        "arb_botform.label.maker_reprice" => "arb_botform.label.maker_reprice.tip",
        "arb_botform.label.maker_grace" => "arb_botform.label.maker_grace.tip",
        "arb_botform.label.maker_buffer" => "arb_botform.label.maker_buffer.tip",
        "arb_botform.label.min_success" => "arb_botform.label.min_success.tip",
        "arb_botform.label.min_expected_edge" => "arb_botform.label.min_expected_edge.tip",
        "arb_botform.label.miss_penalty" => "arb_botform.label.miss_penalty.tip",
        "arb_botform.label.warmup" => "arb_botform.label.warmup.tip",
        "arb_botform.risk.breakeven_safety" => "arb_botform.risk.breakeven_safety.tip",
        "arb_botform.risk.max_held" => "arb_botform.risk.max_held.tip",
        "arb_botform.limits.max_trade" => "arb_botform.limits.max_trade.tip",
        "arb_botform.limits.daily_loss" => "arb_botform.limits.daily_loss.tip",
        "arb_botform.limits.drawdown" => "arb_botform.limits.drawdown.tip",
        "arb_botform.limits.total" => "arb_botform.limits.total.tip",
        "arb_botform.limits.symbol" => "arb_botform.limits.symbol.tip",
        "arb_botform.limits.venue" => "arb_botform.limits.venue.tip",
        "arb_botform.limits.streak" => "arb_botform.limits.streak.tip",
        "arb_botform.limits.streak_cooldown" => "arb_botform.limits.streak_cooldown.tip",
        "arb_botform.limits.route_cooldown" => "arb_botform.limits.route_cooldown.tip",
        "arb_botform.risk.edge_sizing_mult" => "arb_botform.risk.edge_sizing_mult.tip",
        "arb_botform.risk.hold_stop_loss" => "arb_botform.risk.hold_stop_loss.tip",
        "arb_botform.risk.max_hold_secs" => "arb_botform.risk.max_hold_secs.tip",
        "arb_botform.risk.hold_ladder" => "arb_botform.risk.hold_ladder.tip",
        "arb_botform.tri.venue" => "arb_botform.tri.venue.tip",
        "arb_botform.tri.base" => "arb_botform.tri.base.tip",
        "arb_botform.tri.leg1" => "arb_botform.tri.leg1.tip",
        "arb_botform.tri.leg2" => "arb_botform.tri.leg2.tip",
        "arb_botform.tri.leg3" => "arb_botform.tri.leg3.tip",
        _ => return None,
    })
}

/// The arbitrage bot create/edit form. Builds a `CreateArbitrageProfileRequest`
/// and POSTs it to `/api/v1/profiles` (upsert — `profile_id` present = edit).
/// The four new maker knobs are surfaced here, gated on maker mode and
/// blank-defaulted (blank → the bot's serde default). Symbol/execution params
/// are shared across symbols/venues to keep the form tractable.
#[component]
fn BotForm(
    lang: Language,
    accounts: Vec<Value>,
    #[props(default = false)] accounts_loading: bool,
    seed: Option<Value>,
    /// `Some(profile_id)` after a successful save, `None` on cancel.
    on_done: EventHandler<Option<String>>,
) -> Element {
    let editing = seed.as_ref().and_then(|s| s.get("profile_id")).is_some();

    // --- Basics ---
    let mut name = use_signal(|| seed_str(&seed, &["name"]));
    let mut description = use_signal(|| seed_str(&seed, &["description"]));
    let mut is_active = use_signal(|| {
        seed.as_ref()
            .and_then(|s| s.get("is_active"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    });

    // --- Pair defaults: pre-fill new pair cards and the triangular cycle. Every
    //     pair below is still independently overridable; presets write these and
    //     cascade to the existing cards. ---
    let mut min_edge_bps = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "min_edge_bps");
        if s.is_empty() { "8".to_string() } else { s }
    });
    let mut price_scale = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "price_scale");
        if s.is_empty() { "4".to_string() } else { s }
    });
    let mut max_quote_age_ms = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "max_quote_age_ms");
        if s.is_empty() { "400".to_string() } else { s }
    });
    let mut trade_notional_usd = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "trade_notional_usd");
        if s.is_empty() { "50".to_string() } else { s }
    });
    let mut trade_size = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "trade_size");
        if s.is_empty() { "0".to_string() } else { s }
    });
    let mut quantity_scale = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "quantity_scale");
        if s.is_empty() { "4".to_string() } else { s }
    });
    let mut slippage_bps = use_signal(|| {
        let s = seed_arr0_str(&seed, "symbols", "slippage_tolerance_bps");
        if s.is_empty() { "5".to_string() } else { s }
    });

    // --- Exchange defaults: pre-fill new exchange cards. ---
    let mut taker_fee = use_signal(|| {
        let s = seed_arr0_str(&seed, "exchanges", "taker_fee_bps");
        if s.is_empty() { "10".to_string() } else { s }
    });
    let mut maker_fee = use_signal(|| seed_arr0_str(&seed, "exchanges", "maker_fee_bps"));
    let mut poll_every_ms = use_signal(|| {
        let s = seed_arr0_str(&seed, "exchanges", "poll_every_ms");
        if s.is_empty() { "250".to_string() } else { s }
    });
    let mut def_latency = use_signal(|| seed_arr0_str(&seed, "exchanges", "shadow_latency_ms"));

    // --- Pairs: one card per symbol, each with its own full tuning. New bots
    //     start with a single default pair; edits rehydrate every pair faithfully. ---
    let mut pairs = use_signal(|| {
        let from_seed: Vec<PairCfg> = seed
            .as_ref()
            .and_then(|s| s.get("symbols"))
            .and_then(|a| a.as_array())
            .map(|arr| arr.iter().map(pair_from_json).collect())
            .unwrap_or_default();
        if from_seed.is_empty() {
            vec![PairCfg {
                symbol: String::new(),
                min_edge: "8".to_string(),
                notional: "50".to_string(),
                quote_age: "400".to_string(),
                price_scale: "4".to_string(),
                qty_scale: "4".to_string(),
                slippage: "5".to_string(),
                trade_size: "0".to_string(),
            }]
        } else {
            from_seed
        }
    });

    // --- Exchanges: one card per selected account, each with its own fees, poll
    //     cadence and shadow latency. The account chips toggle membership here. ---
    let seed_symbols: Vec<String> = seed
        .as_ref()
        .and_then(|s| s.get("symbols"))
        .and_then(Value::as_array)
        .map(|rows| rows.iter().map(|r| str_field(r, "symbol").to_uppercase()).collect())
        .unwrap_or_default();
    let mut exchanges = use_signal(|| {
        seed.as_ref()
            .and_then(|s| s.get("exchanges"))
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|e| exch_from_json(e, &accounts, &seed_symbols))
                    .collect::<Vec<ExchCfg>>()
            })
            .unwrap_or_default()
    });

    // --- Trading mode: "paper" (real market data, simulated fills, NO real
    //     orders) vs "live" (real orders). Persisted in metadata.paper_trading /
    //     metadata.mode. New bots default to paper for safety; on edit we keep a
    //     genuinely-live bot live (mode == "live" and not flagged paper) and map
    //     everything else (paper or legacy simulation) to paper — neither of
    //     which places real orders, so this never silently arms a bot. ---
    let mut trade_mode = use_signal(|| {
        let meta = seed.as_ref().and_then(|s| s.get("metadata"));
        let paper_flag = meta.and_then(|m| m.get("paper_trading")).and_then(|v| v.as_bool()) == Some(true);
        let mode_live = meta.and_then(|m| m.get("mode")).and_then(|v| v.as_str()) == Some("live");
        // Live ONLY when the profile is explicitly mode=="live" and not paper-
        // flagged. Anything else (paper, legacy simulation, or a brand-new bot)
        // maps to paper, so editing never silently arms a bot for real orders.
        if mode_live && !paper_flag { "live".to_string() } else { "paper".to_string() }
    });

    // --- Execution ---
    let mut exec_style = use_signal(|| {
        // Maker-then-hedge by default: on any venue pair it pays one taker fee
        // and one slippage cushion instead of two, and earns the resting
        // venue's spread instead of paying it, so it clears every gap taker
        // clears and more. Only the new-bot default - saved profiles keep
        // their stored style.
        let s = seed_str(&seed, &["execution", "execution_style"]);
        if s.is_empty() { "maker".to_string() } else { s }
    });
    let mut max_concurrent = use_signal(|| {
        let s = seed_str(&seed, &["execution", "max_concurrent_executions"]);
        if s.is_empty() { "16".to_string() } else { s }
    });
    // The four maker knobs (+ TTL) — blank → bot default.
    let mut maker_ttl = use_signal(|| seed_str(&seed, &["execution", "maker_resting_ttl_ms"]));
    let mut maker_improve = use_signal(|| seed_str(&seed, &["execution", "maker_improve_ticks"]));
    let mut maker_reprice = use_signal(|| seed_str(&seed, &["execution", "maker_reprice_ticks"]));
    let mut maker_grace =
        use_signal(|| seed_str(&seed, &["execution", "maker_edge_exit_grace_polls"]));
    let mut maker_buffer =
        use_signal(|| seed_str(&seed, &["execution", "maker_edge_exit_buffer_bps"]));

    // --- Scoring (sensible defaults) ---
    let mut sc_min_success = use_signal(|| {
        let s = seed_str(&seed, &["scoring", "min_success_rate"]);
        if s.is_empty() { "0.35".to_string() } else { s }
    });
    let mut sc_min_edge = use_signal(|| {
        let s = seed_str(&seed, &["scoring", "min_expected_edge_bps"]);
        if s.is_empty() { "1".to_string() } else { s }
    });
    let mut sc_miss_penalty = use_signal(|| {
        let s = seed_str(&seed, &["scoring", "miss_penalty_bps"]);
        if s.is_empty() { "6".to_string() } else { s }
    });
    let mut sc_warmup = use_signal(|| {
        let s = seed_str(&seed, &["scoring", "warmup_attempts"]);
        if s.is_empty() { "3".to_string() } else { s }
    });

    // --- Triangular (single-venue 3-leg cycle) ---
    // Venue is chosen from the selected accounts (by account_id); on edit we seed
    // the legs/base from the first triangle but leave the venue for re-selection.
    let mut tri_venue = use_signal(String::new);
    let mut tri_base = use_signal(|| seed_str(&seed, &["execution", "triangles", "0", "base_asset"]));
    let mut tri_l1_sym = use_signal(|| seed_tri_leg(&seed, 0, "symbol"));
    let mut tri_l1_side = use_signal(|| seed_tri_side(&seed, 0, "buy"));
    let mut tri_l2_sym = use_signal(|| seed_tri_leg(&seed, 1, "symbol"));
    let mut tri_l2_side = use_signal(|| seed_tri_side(&seed, 1, "buy"));
    let mut tri_l3_sym = use_signal(|| seed_tri_leg(&seed, 2, "symbol"));
    let mut tri_l3_side = use_signal(|| seed_tri_side(&seed, 2, "sell"));

    // --- Risk & holds (mirrors the original dashboard's hold/half-fill knobs) ---
    let mut hold_on_fail = use_signal(|| seed_bool(&seed, &["execution", "hold_on_failed_sell"], true));
    let mut auto_resell = use_signal(|| seed_bool(&seed, &["execution", "auto_resell_held_breakeven"], true));
    let mut breakeven_safety = use_signal(|| {
        let s = seed_str(&seed, &["execution", "breakeven_safety_bps"]);
        if s.is_empty() { "3".to_string() } else { s }
    });
    let mut prevent_half = use_signal(|| seed_bool(&seed, &["execution", "prevent_half_fills"], true));
    let mut require_breakeven = use_signal(|| seed_bool(&seed, &["execution", "require_breakeven_edge"], true));
    let mut allow_derivative_arb =
        use_signal(|| seed_bool(&seed, &["execution", "allow_derivative_instant_arb"], false));
    // Pre-trade risk limits, stored in metadata.risk (the bot's RiskConfig).
    // Blank or 0 = off, matching the bot.
    let risk_seed = |key: &str| {
        let s = seed_str(&seed, &["metadata", "risk", key]);
        if s == "0" { String::new() } else { s }
    };
    let mut risk_max_trade = use_signal(|| risk_seed("max_trade_usd"));
    let mut risk_daily_loss = use_signal(|| risk_seed("daily_loss_limit_usd"));
    let mut risk_drawdown = use_signal(|| risk_seed("max_intraday_drawdown_usd"));
    let mut risk_total = use_signal(|| risk_seed("max_total_open_notional_usd"));
    let mut risk_symbol = use_signal(|| risk_seed("max_open_notional_usd_per_symbol"));
    let mut risk_venue = use_signal(|| risk_seed("max_open_notional_usd_per_venue"));
    let mut risk_streak = use_signal(|| risk_seed("max_consecutive_losses"));
    let mut risk_streak_cooldown = use_signal(|| risk_seed("loss_streak_cooldown_secs"));
    let mut risk_route_cooldown = use_signal(|| risk_seed("route_cooldown_secs"));
    let mut risk_kill = use_signal(|| seed_bool(&seed, &["metadata", "risk", "kill_switch"], false));
    let mut max_held = use_signal(|| {
        let s = seed_str(&seed, &["execution", "max_held_positions"]);
        if s.is_empty() { "10".to_string() } else { s }
    });
    // Edge-proportional sizing cap: an edge N× the entry bar sizes up to N×
    // the base notional (still clamped by depth / filters / max_trade_usd).
    // Blank → bot default (1 = flat legacy sizing).
    let mut edge_sizing_mult =
        use_signal(|| seed_str(&seed, &["execution", "edge_sizing_max_multiplier"]));
    // Held-position backstops + advanced exit strategies (mirror the bot's
    // ExecutionConfig.hold_exit + hold_stop_loss_bps/max_hold_secs).
    let mut hold_stop_loss = use_signal(|| {
        let s = seed_str(&seed, &["execution", "hold_stop_loss_bps"]);
        if s.is_empty() { "50".to_string() } else { s }
    });
    let mut max_hold_secs = use_signal(|| {
        let s = seed_str(&seed, &["execution", "max_hold_secs"]);
        if s.is_empty() { "3600".to_string() } else { s }
    });
    let mut hold_decay = use_signal(|| seed_bool(&seed, &["execution", "hold_decay_to_stop"], false));
    let mut hold_vol_stop =
        use_signal(|| seed_bool(&seed, &["execution", "hold_volatility_aware_stop"], false));
    let mut hold_reverse_netting =
        use_signal(|| seed_bool(&seed, &["execution", "hold_reverse_arb_netting"], false));
    let mut hold_ladder = use_signal(|| {
        let s = seed_str(&seed, &["execution", "hold_ladder_tranches"]);
        if s.is_empty() { "0".to_string() } else { s }
    });
    // The grid exit rests in front of the resistance wall rather than waiting
    // for the bid to climb to it, with a day to fill - matching the bot's
    // shipped defaults so a fresh form and a retuned one describe the same
    // strategy.
    let mut stablecoin_maker_exit =
        use_signal(|| seed_bool(&seed, &["execution", "stablecoin_maker_exit"], true));
    let mut stablecoin_maker_exit_age = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_maker_exit_max_age_secs"]);
        if s.is_empty() { "86400".to_string() } else { s }
    });
    // Separate age cap for stablecoin inventory: a peg position needs days, not
    // the hour a volatile hold gets. Default 3 days.
    let mut stablecoin_max_hold = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_max_hold_secs"]);
        if s.is_empty() { "259200".to_string() } else { s }
    });
    // Route-aware sizing: scale each pair+venue route 0.1x-5x from its own
    // clean-fill and retained-edge history. Off by default - enable once there
    // is a meaningful base-size sample.
    let mut adaptive_alloc =
        use_signal(|| seed_bool(&seed, &["execution", "adaptive_allocation_enabled"], false));
    // Intentional volatile mean-reversion entries. Explicit opt-in because
    // these hold directional inventory instead of closing both legs now.
    let mut delayed_enabled =
        use_signal(|| seed_bool(&seed, &["execution", "delayed_exit_enabled"], false));
    let mut stablecoin_repeg_enabled =
        use_signal(|| seed_bool(&seed, &["execution", "stablecoin_repeg_enabled"], false));
    let mut stablecoin_consensus_venues = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_min_consensus_venues"]);
        if s.is_empty() { "3".to_string() } else { s }
    });
    let mut stablecoin_consensus_deviation = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_max_consensus_deviation_bps"]);
        if s.is_empty() { "100".to_string() } else { s }
    });
    let mut stablecoin_grid_levels = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_grid_levels"]);
        if s.is_empty() { "3".to_string() } else { s }
    });
    let mut stablecoin_wall_multiple = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_wall_multiple"]);
        if s.is_empty() { "3".to_string() } else { s }
    });
    let mut stablecoin_min_wall_notional = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_min_wall_notional"]);
        if s.is_empty() { "10000".to_string() } else { s }
    });
    let mut stablecoin_grid_ttl = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_grid_order_ttl_secs"]);
        if s.is_empty() { "3600".to_string() } else { s }
    });
    // The grid's own touch-spread limit. It used to share the volatile path's
    // 25 bps limit, which refused exactly the wide-spread books it earns most on.
    let mut stablecoin_max_local_spread = use_signal(|| {
        let s = seed_str(&seed, &["execution", "stablecoin_max_local_spread_bps"]);
        if s.is_empty() { "60".to_string() } else { s }
    });
    let mut delayed_min_discount = use_signal(|| {
        let s = seed_str(&seed, &["execution", "delayed_min_entry_discount_bps"]);
        if s.is_empty() { "40".to_string() } else { s }
    });
    let mut delayed_max_discount = use_signal(|| {
        let s = seed_str(&seed, &["execution", "delayed_max_entry_discount_bps"]);
        if s.is_empty() { "150".to_string() } else { s }
    });
    let mut delayed_persistence = use_signal(|| {
        let s = seed_str(&seed, &["execution", "delayed_persistence_ticks"]);
        if s.is_empty() { "3".to_string() } else { s }
    });
    let mut delayed_max_spread = use_signal(|| {
        let s = seed_str(&seed, &["execution", "delayed_max_local_spread_bps"]);
        if s.is_empty() { "25".to_string() } else { s }
    });

    let mut saving = use_signal(|| false);
    let mut msg = use_signal(|| None::<(bool, String)>);

    // Kept in signals (which are `Copy`) so `build_body` below is a `Copy`
    // closure that both Save and the preset stacker can call.
    let profile_id_sig = use_signal(|| {
        seed.as_ref()
            .and_then(|s| s.get("profile_id"))
            .and_then(|v| v.as_str())
            .map(String::from)
    });
    let seed_metadata = use_signal(|| {
        seed.as_ref()
            .and_then(|s| s.get("metadata"))
            .and_then(|m| m.as_object())
            .cloned()
            .unwrap_or_default()
    });
    let is_maker = exec_style() == "maker";
    let is_tri = exec_style() == "triangular";
    let is_carry = exec_style() == "carry";

    // The pair cards to persist: blank-symbol cards dropped, symbols
    // canonicalized upper, and (triangular) any leg symbol not already its own
    // card merged in with the current pair defaults so every venue streams it.
    let collect_pairs = move || -> Vec<PairCfg> {
        let mut pair_list: Vec<PairCfg> = pairs()
            .into_iter()
            .filter(|p| !p.symbol.trim().is_empty())
            .map(|mut p| {
                p.symbol = p.symbol.trim().to_uppercase();
                p
            })
            .collect();
        if exec_style() == "triangular" {
            for sym in [tri_l1_sym(), tri_l2_sym(), tri_l3_sym()] {
                let sym = sym.trim().to_uppercase();
                if !sym.is_empty() && !pair_list.iter().any(|p| p.symbol.eq_ignore_ascii_case(&sym)) {
                    pair_list.push(PairCfg {
                        symbol: sym,
                        min_edge: min_edge_bps(),
                        notional: trade_notional_usd(),
                        quote_age: max_quote_age_ms(),
                        price_scale: price_scale(),
                        qty_scale: quantity_scale(),
                        slippage: slippage_bps(),
                        trade_size: trade_size(),
                    });
                }
            }
        }
        pair_list
    };

    // The full `CreateArbitrageProfileRequest` body for the form as it stands,
    // unvalidated. Save validates first; the preset stacker uses it as the
    // "current form" a preset folds into.
    let build_body = move || -> Value {
        let style = exec_style();
        let is_tri = style == "triangular";
        let is_carry = style == "carry";
        let pair_list = collect_pairs();
        let tri_legs = [
            (tri_l1_sym().trim().to_uppercase(), tri_l1_side()),
            (tri_l2_sym().trim().to_uppercase(), tri_l2_side()),
            (tri_l3_sym().trim().to_uppercase(), tri_l3_side()),
        ];
        let exch_list = exchanges();
        let maker = style == "maker";

        // Per-symbol request objects (each pair's own params). Venue bindings
        // are built per exchange below so a pair can be opted out per venue
        // (exchange_symbol = canonical without the slash).
        let mut symbol_objs: Vec<Value> = Vec::new();
        for p in &pair_list {
            let mut o = serde_json::Map::new();
            o.insert("symbol".into(), Value::from(p.symbol.clone()));
            o.insert("min_edge_bps".into(), jdec(&p.min_edge).unwrap_or(Value::from(8)));
            o.insert("max_quote_age_ms".into(), jint(&p.quote_age).unwrap_or(Value::from(400)));
            o.insert("price_scale".into(), jint(&p.price_scale).unwrap_or(Value::from(4)));
            o.insert("trade_size".into(), jdec(&p.trade_size).unwrap_or(Value::from(0)));
            if let Some(n) = jdec(&p.notional) {
                o.insert("trade_notional_usd".into(), n);
            }
            if let Some(n) = jint(&p.qty_scale) {
                o.insert("quantity_scale".into(), n);
            }
            if let Some(n) = jdec(&p.slippage) {
                o.insert("slippage_tolerance_bps".into(), n);
            }
            symbol_objs.push(Value::Object(o));
        }

        // One exchange entry per selected account, each with its own fees, poll
        // cadence and shadow latency. We also remember each account's unique
        // exchange_id slug so a triangular profile can point its `venue` at it.
        let mut exchange_objs: Vec<Value> = Vec::new();
        let mut used_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut slug_by_account: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        let default_poll = rest_poll_every_ms(pair_list.len());
        for ex in &exch_list {
            let ex_type = if ex.exchange_type.is_empty() { "exchange" } else { ex.exchange_type.as_str() };
            let mut slug = ex_type.to_lowercase();
            let mut i = 2;
            while used_ids.contains(&slug) {
                slug = format!("{}-{}", ex_type.to_lowercase(), i);
                i += 1;
            }
            used_ids.insert(slug.clone());
            slug_by_account.insert(ex.account_id.clone(), slug.clone());

            let mut o = serde_json::Map::new();
            o.insert("account_id".into(), Value::from(ex.account_id.clone()));
            o.insert("exchange_id".into(), Value::from(slug));
            o.insert("taker_fee_bps".into(), jdec(&ex.taker_fee).unwrap_or(Value::from(10)));
            if maker {
                // Blank in maker mode sends the venue's realistic maker rate
                // rather than nothing: absent, the bot falls back to the (much
                // higher) taker fee, which silently defeats maker mode on tight
                // stablecoin spreads.
                let fee = jdec(&ex.maker_fee).or_else(|| {
                    serde_json::Number::from_f64(default_maker_fee_bps(&ex.exchange_type))
                        .map(Value::Number)
                });
                if let Some(n) = fee {
                    o.insert("maker_fee_bps".into(), n);
                }
            }
            o.insert(
                "poll_every_ms".into(),
                jint(&ex.poll).unwrap_or(Value::from(default_poll)),
            );
            if let Some(n) = jint(&ex.latency) {
                o.insert("shadow_latency_ms".into(), n);
            }
            let bindings: Vec<Value> = pair_list
                .iter()
                .filter(|p| !ex.excluded.iter().any(|x| x.eq_ignore_ascii_case(&p.symbol)))
                .map(|p| {
                    serde_json::json!({
                        "canonical_symbol": p.symbol,
                        "exchange_symbol": p.symbol.replace('/', ""),
                    })
                })
                .collect();
            o.insert("symbols".into(), Value::Array(bindings));
            exchange_objs.push(Value::Object(o));
        }

        // Execution: required fields always; maker knobs only when non-blank so
        // a blank input falls back to the bot's serde default.
        let mut execution = serde_json::Map::new();
        execution.insert(
            "max_concurrent_executions".into(),
            jint(&max_concurrent()).unwrap_or(Value::from(16)),
        );
        execution.insert("execution_style".into(), Value::from(style.clone()));
        for (key, raw, is_int) in [
            ("maker_resting_ttl_ms", maker_ttl(), true),
            ("maker_improve_ticks", maker_improve(), true),
            ("maker_reprice_ticks", maker_reprice(), true),
            ("maker_edge_exit_grace_polls", maker_grace(), true),
            ("maker_edge_exit_buffer_bps", maker_buffer(), false),
        ] {
            let parsed = if is_int { jint(&raw) } else { jdec(&raw) };
            if let Some(v) = parsed {
                execution.insert(key.into(), v);
            }
        }

        // Risk & holds (mirrors the original dashboard's hold/half-fill knobs).
        execution.insert("hold_on_failed_sell".into(), Value::from(hold_on_fail()));
        execution.insert("auto_resell_held_breakeven".into(), Value::from(auto_resell()));
        execution.insert("prevent_half_fills".into(), Value::from(prevent_half()));
        execution.insert("require_breakeven_edge".into(), Value::from(require_breakeven()));
        execution.insert(
            "allow_derivative_instant_arb".into(),
            Value::from(allow_derivative_arb()),
        );
        execution.insert(
            "adaptive_allocation_enabled".into(),
            Value::from(adaptive_alloc()),
        );
        if let Some(n) = jdec(&breakeven_safety()) {
            execution.insert("breakeven_safety_bps".into(), n);
        }
        if let Some(n) = jint(&max_held()) {
            execution.insert("max_held_positions".into(), n);
        }
        // Edge-proportional sizing cap (Decimal; blank → bot default 1).
        if let Some(n) = jdec(&edge_sizing_mult()) {
            execution.insert("edge_sizing_max_multiplier".into(), n);
        }
        // Held-position backstops + advanced exit strategies.
        if let Some(n) = jdec(&hold_stop_loss()) {
            execution.insert("hold_stop_loss_bps".into(), n);
        }
        if let Some(n) = jint(&max_hold_secs()) {
            execution.insert("max_hold_secs".into(), n);
        }
        execution.insert("hold_decay_to_stop".into(), Value::from(hold_decay()));
        execution.insert(
            "hold_volatility_aware_stop".into(),
            Value::from(hold_vol_stop()),
        );
        execution.insert(
            "hold_reverse_arb_netting".into(),
            Value::from(hold_reverse_netting()),
        );
        if let Some(n) = jint(&hold_ladder()) {
            execution.insert("hold_ladder_tranches".into(), n);
        }
        execution.insert(
            "stablecoin_maker_exit".into(),
            Value::from(stablecoin_maker_exit()),
        );
        if let Some(n) = jint(&stablecoin_maker_exit_age()) {
            execution.insert("stablecoin_maker_exit_max_age_secs".into(), n);
        }
        if let Some(n) = jint(&stablecoin_max_hold()) {
            execution.insert("stablecoin_max_hold_secs".into(), n);
        }
        execution.insert(
            "delayed_exit_enabled".into(),
            Value::from(delayed_enabled() && style == "taker"),
        );
        execution.insert(
            "stablecoin_repeg_enabled".into(),
            // The grid runs under taker *and* maker style — it is itself a
            // maker strategy (post-only entry, optional resting exit), and the
            // bot dispatches it from both branches. Silently clearing the flag
            // on a maker profile gave the operator a bot that looked configured
            // and could never trade, with no near-miss to explain it.
            // Triangular and carry genuinely do not run it.
            Value::from(stablecoin_repeg_enabled() && (style == "taker" || style == "maker")),
        );
        if let Some(n) = jint(&stablecoin_consensus_venues()) {
            execution.insert("stablecoin_min_consensus_venues".into(), n);
        }
        if let Some(n) = jdec(&stablecoin_consensus_deviation()) {
            execution.insert("stablecoin_max_consensus_deviation_bps".into(), n);
        }
        if let Some(n) = jint(&stablecoin_grid_levels()) {
            execution.insert("stablecoin_grid_levels".into(), n);
        }
        if let Some(n) = jdec(&stablecoin_wall_multiple()) {
            execution.insert("stablecoin_wall_multiple".into(), n);
        }
        if let Some(n) = jdec(&stablecoin_min_wall_notional()) {
            execution.insert("stablecoin_min_wall_notional".into(), n);
        }
        if let Some(n) = jint(&stablecoin_grid_ttl()) {
            execution.insert("stablecoin_grid_order_ttl_secs".into(), n);
        }
        if let Some(n) = jdec(&stablecoin_max_local_spread()) {
            execution.insert("stablecoin_max_local_spread_bps".into(), n);
        }
        if let Some(n) = jdec(&delayed_min_discount()) {
            execution.insert("delayed_min_entry_discount_bps".into(), n);
        }
        if let Some(n) = jdec(&delayed_max_discount()) {
            execution.insert("delayed_max_entry_discount_bps".into(), n);
        }
        if let Some(n) = jint(&delayed_persistence()) {
            execution.insert("delayed_persistence_ticks".into(), n);
        }
        if let Some(n) = jdec(&delayed_max_spread()) {
            execution.insert("delayed_max_local_spread_bps".into(), n);
        }

        // Triangular: one single-venue cycle pointing at the chosen account's
        // exchange_id, with its three legs. Reuses the shared edge/notional/
        // slippage/quote-age inputs (same as the original dashboard).
        if is_tri {
            let venue_slug = slug_by_account.get(&tri_venue()).cloned().unwrap_or_default();
            let legs: Vec<Value> = tri_legs
                .iter()
                .map(|(sym, side)| serde_json::json!({ "symbol": sym, "side": side }))
                .collect();
            let mut tri = serde_json::Map::new();
            tri.insert("venue".into(), Value::from(venue_slug));
            tri.insert("legs".into(), Value::Array(legs));
            tri.insert("base_asset".into(), Value::from(tri_base().trim().to_uppercase()));
            tri.insert("min_edge_bps".into(), jdec(&min_edge_bps()).unwrap_or(Value::from(8)));
            if let Some(n) = jdec(&trade_notional_usd()) {
                tri.insert("trade_notional_usd".into(), n);
            }
            if let Some(n) = jdec(&slippage_bps()) {
                tri.insert("slippage_tolerance_bps".into(), n);
            }
            tri.insert("max_quote_age_ms".into(), jint(&max_quote_age_ms()).unwrap_or(Value::from(400)));
            execution.insert("triangles".into(), Value::Array(vec![Value::Object(tri)]));
        }
        let _ = is_carry; // carry needs no extra execution fields — style alone drives it.

        let scoring = serde_json::json!({
            "min_success_rate": jdec(&sc_min_success()).unwrap_or(Value::from(0.35)),
            "min_expected_edge_bps": jdec(&sc_min_edge()).unwrap_or(Value::from(1)),
            "miss_penalty_bps": jdec(&sc_miss_penalty()).unwrap_or(Value::from(6)),
            "warmup_attempts": jint(&sc_warmup()).unwrap_or(Value::from(3)),
        });

        // Trading mode lives in metadata (jsonb, no migration). Paper trading
        // wraps every venue in a shadow decorator: real market data, simulated
        // fills, NO real orders. Live places real orders. We preserve any other
        // metadata the profile already carries (e.g. risk limits) on edit.
        let paper = trade_mode() == "paper";
        let mut metadata = seed_metadata();
        metadata.insert("paper_trading".into(), Value::from(paper));
        metadata.insert("mode".into(), Value::from(if paper { "simulation" } else { "live" }));
        // Merge onto the stored limits so a key this form doesn't know about
        // survives an edit.
        let mut risk = metadata
            .get("risk")
            .and_then(|r| r.as_object())
            .cloned()
            .unwrap_or_default();
        for (key, value) in [
            ("max_trade_usd", jdec(&risk_max_trade())),
            ("daily_loss_limit_usd", jdec(&risk_daily_loss())),
            ("max_intraday_drawdown_usd", jdec(&risk_drawdown())),
            ("max_total_open_notional_usd", jdec(&risk_total())),
            ("max_open_notional_usd_per_symbol", jdec(&risk_symbol())),
            ("max_open_notional_usd_per_venue", jdec(&risk_venue())),
            ("max_consecutive_losses", jint(&risk_streak())),
            ("loss_streak_cooldown_secs", jint(&risk_streak_cooldown())),
            ("route_cooldown_secs", jint(&risk_route_cooldown())),
        ] {
            risk.insert(key.into(), value.unwrap_or(Value::from(0)));
        }
        risk.insert("kill_switch".into(), Value::from(risk_kill()));
        metadata.insert("risk".into(), Value::Object(risk));

        let mut body = serde_json::Map::new();
        if let Some(id) = profile_id_sig() {
            body.insert("profile_id".into(), Value::from(id));
        }
        body.insert("name".into(), Value::from(name().trim().to_string()));
        let desc = description();
        if !desc.trim().is_empty() {
            body.insert("description".into(), Value::from(desc));
        }
        body.insert("is_active".into(), Value::from(is_active()));
        body.insert("symbols".into(), Value::Array(symbol_objs));
        body.insert("exchanges".into(), Value::Array(exchange_objs));
        body.insert("execution".into(), Value::Object(execution));
        body.insert("scoring".into(), scoring);
        body.insert("metadata".into(), Value::Object(metadata));
        Value::Object(body)
    };

    let mut save = move |_: ()| {
        let style = exec_style();
        let is_tri = style == "triangular";
        let pair_list = collect_pairs();
        let tri_legs = [tri_l1_sym(), tri_l2_sym(), tri_l3_sym()];
        let exch_list = exchanges();
        if name().trim().is_empty() {
            msg.set(Some((false, t(lang, "arb_botform.err.name_required").to_string())));
            return;
        }
        // Triangular legs supply their own symbols; other styles need a pair.
        if pair_list.is_empty() {
            msg.set(Some((false, t(lang, "arb_botform.err.symbol_required").to_string())));
            return;
        }
        // Triangular and the stablecoin grid are single-venue (≥1 account);
        // cross-venue taker/maker/carry need ≥2.
        let single_venue = is_tri || (stablecoin_repeg_enabled() && (style == "taker" || style == "maker"));
        let min_accounts = if single_venue { 1 } else { 2 };
        if exch_list.len() < min_accounts {
            let key = if single_venue { "arb_botform.err.one_account" } else { "arb_botform.err.two_accounts" };
            msg.set(Some((false, t(lang, key).to_string())));
            return;
        }
        if is_tri && tri_legs.iter().any(|s| s.trim().is_empty()) {
            msg.set(Some((false, t(lang, "arb_botform.err.tri_legs").to_string())));
            return;
        }
        if is_tri && tri_venue().is_empty() {
            msg.set(Some((false, t(lang, "arb_botform.err.tri_venue").to_string())));
            return;
        }
        let payload = build_body().to_string();

        saving.set(true);
        msg.set(None);
        spawn(async move {
            match post_json("/api/arbitrage/api/v1/profiles", payload).await {
                Ok(saved) => {
                    saving.set(false);
                    msg.set(Some((true, t(lang, "arb_botform.status.saved").to_string())));
                    on_done.call(Some(str_field(&saved, "profile_id")));
                }
                Err(e) => {
                    saving.set(false);
                    msg.set(Some((false, format!("{}: {e}", t(lang, "arb_botform.err.save_failed")))));
                }
            }
        });
    };

    // Whole-strategy presets and scanner hand-offs fold into the form as it
    // stands (`build_body`) and remount it from the merged draft, so stacking
    // several presets builds one combined watchlist.
    let ctx = try_use_context::<ArbCtx>();
    let stack_fields = {
        let accounts = accounts.clone();
        move |fields: Value| {
            if let Some(mut c) = ctx {
                let (merged, missing) = presets::stack_preset(&build_body(), &fields, &accounts);
                c.notice.set(presets::missing_note(lang, &missing));
                c.draft.set(Some(merged));
                c.draft_version += 1;
            }
        }
    };
    // A scanner's "use in paper" lands here: consume it once accounts are known.
    {
        let stack_fields = stack_fields.clone();
        use_effect(move || {
            let Some(mut c) = ctx else { return };
            if accounts_loading || c.pending_fields.read().is_none() {
                return;
            }
            let taken = c.pending_fields.write().take();
            if let Some(fields) = taken {
                stack_fields(fields);
            }
        });
    }
    // "Run now" re-seeds the form from a blank one plus the preset, then saves
    // it here so it goes through the same validation as a manual save.
    use_effect(move || {
        let Some(mut c) = ctx else { return };
        if accounts_loading || !*c.autosave.read() {
            return;
        }
        c.autosave.set(false);
        save(());
    });
    let launch_preset = {
        let accounts = accounts.clone();
        move |preset: Value| {
            let Some(mut c) = ctx else { return };
            let blank = serde_json::json!({
                "name": str_field(&preset, "label"),
                "is_active": true,
                "symbols": [],
                "exchanges": [],
                "execution": {},
                "scoring": {},
                "metadata": { "paper_trading": true, "mode": "simulation" },
            });
            let fields = preset.get("fields").cloned().unwrap_or(Value::Null);
            let (merged, missing) = presets::stack_preset(&blank, &fields, &accounts);
            c.notice.set(presets::missing_note(lang, &missing));
            c.editing.set(String::new());
            c.draft.set(Some(merged));
            c.autosave.set(true);
            c.draft_version += 1;
        }
    };
    let notice = ctx.and_then(|c| c.notice.read().clone());
    // Simple mode shows the choices a first bot needs (strategy, name, mode,
    // pairs, venues, style, the two loss limits). Everything else stays
    // mounted-out but keeps its value, so a save never resets hidden tuning.
    let advanced = ctx.map(|c| (c.advanced)()).unwrap_or(true);

    rsx! {
        div { class: "arb-form",
            h3 { class: "arb-section-h",
                if editing { { t(lang, "arb_botform.title.edit") } } else { { t(lang, "arb_botform.title.new") } }
            }

            if accounts.is_empty() && !accounts_loading {
                div { class: "arb-empty", { t(lang, "arb_botform.empty.connect_accounts") } }
            }
            if let Some(note) = notice {
                div { class: "arb-note warn",
                    "{note} "
                    button {
                        class: "arb-btn ghost",
                        r#type: "button",
                        onclick: move |_| { if let Some(mut c) = ctx { c.notice.set(None); } },
                        { t(lang, "arbitrage.form.dismiss") }
                    }
                }
            }

            // Whole-strategy presets, ported from the source dashboard. Each
            // stacks onto the form (pairs and venues union, thresholds take the
            // preset's value); venues map onto the accounts you have connected.
            h4 { class: "arb-section-h", { t(lang, "arbitrage.form.strategy_presets") } }
            presets::PresetRow {
                lang,
                title: t(lang, "arbitrage.form.alt.title").to_string(),
                help: t(lang, "arbitrage.form.alt.help").to_string(),
                group: "alt_universe".to_string(),
                open: true,
                launchable: true,
                on_apply: {
                    let f = stack_fields.clone();
                    move |fields: Value| f(fields)
                },
                on_launch: {
                    let f = launch_preset.clone();
                    move |preset: Value| f(preset)
                },
            }
            presets::PresetRow {
                lang,
                title: t(lang, "arbitrage.form.stable.title").to_string(),
                help: t(lang, "arbitrage.form.stable.help").to_string(),
                group: "stablecoin_cex".to_string(),
                on_apply: {
                    let f = stack_fields.clone();
                    move |fields: Value| f(fields)
                },
            }
            if advanced {
            {
                let retune = presets::grid_retune();
                let retune_fields = retune.get("fields").cloned().unwrap_or(Value::Null);
                let retune_label = presets::localized(lang, &retune, "label");
                let retune_blurb = presets::localized(lang, &retune, "blurb");
                let f = stack_fields.clone();
                let grid_on = stablecoin_repeg_enabled();
                let retune_title = if grid_on {
                    retune_blurb.clone()
                } else {
                    t(lang, "arbitrage.form.retune.off").to_string()
                };
                rsx! {
                    details { class: "arb-preset-row",
                        summary { { t(lang, "arbitrage.form.retune.title") } }
                        p { class: "hint", { t(lang, "arbitrage.form.retune.help") } }
                        button {
                            class: "arb-preset",
                            r#type: "button",
                            disabled: !grid_on,
                            title: "{retune_title}",
                            onclick: move |_| f(retune_fields.clone()),
                            "{retune_label}"
                        }
                        p { class: "arb-note", "{retune_blurb}" }
                    }
                }
            }
            }

            // Presets — one click fills the tuning fields with a tested profile.
            if advanced {
            label { { t(lang, "arb_botform.presets") } }
            div { class: "arb-presets",
                for preset in BOT_PRESETS.iter() {
                    {
                        let p = *preset;
                        rsx! {
                            button {
                                class: "arb-preset",
                                r#type: "button",
                                onclick: move |_| {
                                    exec_style.set(p.exec.to_string());
                                    min_edge_bps.set(p.min_edge.to_string());
                                    max_quote_age_ms.set(p.quote_age.to_string());
                                    slippage_bps.set(p.slippage.to_string());
                                    sc_min_success.set(p.min_success.to_string());
                                    sc_min_edge.set(p.min_edge_exp.to_string());
                                    sc_miss_penalty.set(p.miss_penalty.to_string());
                                    max_concurrent.set(p.concurrent.to_string());
                                    trade_notional_usd.set(p.notional.to_string());
                                    // Cascade the preset's tuning onto every existing pair card
                                    // (keeping each pair's symbol) so the preset visibly applies.
                                    let mut ps = pairs();
                                    for pc in ps.iter_mut() {
                                        pc.min_edge = p.min_edge.to_string();
                                        pc.quote_age = p.quote_age.to_string();
                                        pc.slippage = p.slippage.to_string();
                                        pc.notional = p.notional.to_string();
                                    }
                                    pairs.set(ps);
                                },
                                { t(lang, bot_preset_key(p.name)) }
                            }
                        }
                    }
                }
            }
            p { class: "arb-sub", style: "margin: 0.35rem 0 0; font-size: 0.78rem;",
                { t(lang, "arb_botform.presets.hint") }
            }
            }

            // Basics
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.name") }
                    input { value: "{name}", oninput: move |e| name.set(e.value()) }
                }
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.description") }
                    input { value: "{description}", oninput: move |e| description.set(e.value()) }
                }
            }

            // Trading mode — paper (safe default) vs live. A prominent choice
            // since it decides whether real orders are ever placed.
            h4 { class: "arb-section-h", { t(lang, "arb_botform.section.mode") } }
            div { class: "arb-filters",
                button {
                    class: if trade_mode() == "paper" { "arb-filter active" } else { "arb-filter" },
                    r#type: "button",
                    onclick: move |_| trade_mode.set("paper".to_string()),
                    { t(lang, "arb_botform.mode.paper") }
                }
                button {
                    class: if trade_mode() == "live" { "arb-filter active" } else { "arb-filter" },
                    r#type: "button",
                    onclick: move |_| trade_mode.set("live".to_string()),
                    { t(lang, "arb_botform.mode.live") }
                }
            }
            p {
                class: if trade_mode() == "live" { "arb-note warn" } else { "arb-sub" },
                style: "margin: 0.1rem 0 0.2rem; font-size: 0.8rem;",
                {
                    let key = if trade_mode() == "live" { "arb_botform.mode.live.desc" } else { "arb_botform.mode.paper.desc" };
                    t(lang, key)
                }
            }

            // Pairs — one card per symbol, each with its own full tuning. The
            // "defaults" block pre-fills new pair cards; every value is overridable.
            h4 { class: "arb-section-h", { t(lang, "arb_botform.section.pairs") } }
            p { class: "arb-sub", style: "margin: 0 0 0.4rem; font-size: 0.78rem;",
                { t(lang, "arb_botform.hint.pairs") }
            }
            if advanced {
            details { class: "arb-defaults",
                summary { { t(lang, "arb_botform.defaults.summary") } }
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.min_edge") }
                        input { value: "{min_edge_bps}", oninput: move |e| min_edge_bps.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.trade_notional") }
                        input { value: "{trade_notional_usd}", oninput: move |e| trade_notional_usd.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.max_quote_age") }
                        input { value: "{max_quote_age_ms}", oninput: move |e| max_quote_age_ms.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.price_scale") }
                        input { value: "{price_scale}", oninput: move |e| price_scale.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.quantity_scale") }
                        input { value: "{quantity_scale}", oninput: move |e| quantity_scale.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.slippage_tolerance") }
                        input { value: "{slippage_bps}", oninput: move |e| slippage_bps.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.trade_size") }
                        input { value: "{trade_size}", oninput: move |e| trade_size.set(e.value()) }
                    }
                }
            }
            }
            for (idx, p) in pairs().into_iter().enumerate() {
                div { class: "arb-cfg-card",
                    div { class: "arb-cfg-head",
                        input {
                            class: "arb-cfg-title",
                            value: "{p.symbol}",
                            placeholder: "BTC/USDT",
                            oninput: move |e| { let mut v = pairs(); v[idx].symbol = e.value(); pairs.set(v); },
                        }
                        if pairs().len() > 1 {
                            button {
                                class: "arb-cfg-remove",
                                r#type: "button",
                                title: "{t(lang, \"arb_botform.btn.remove\")}",
                                onclick: move |_| { let mut v = pairs(); v.remove(idx); pairs.set(v); },
                                "✕"
                            }
                        }
                    }
                    if advanced {
                    div { class: "arb-cfg-grid",
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.min_edge") }
                            input { value: "{p.min_edge}", oninput: move |e| { let mut v = pairs(); v[idx].min_edge = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.trade_notional") }
                            input { value: "{p.notional}", oninput: move |e| { let mut v = pairs(); v[idx].notional = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.max_quote_age") }
                            input { value: "{p.quote_age}", oninput: move |e| { let mut v = pairs(); v[idx].quote_age = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.price_scale") }
                            input { value: "{p.price_scale}", oninput: move |e| { let mut v = pairs(); v[idx].price_scale = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.quantity_scale") }
                            input { value: "{p.qty_scale}", oninput: move |e| { let mut v = pairs(); v[idx].qty_scale = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.slippage_tolerance") }
                            input { value: "{p.slippage}", oninput: move |e| { let mut v = pairs(); v[idx].slippage = e.value(); pairs.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.trade_size") }
                            input { value: "{p.trade_size}", oninput: move |e| { let mut v = pairs(); v[idx].trade_size = e.value(); pairs.set(v); } }
                        }
                    }
                    }
                }
            }
            button {
                class: "arb-add-btn",
                r#type: "button",
                onclick: move |_| {
                    let mut v = pairs();
                    v.push(PairCfg {
                        symbol: String::new(),
                        min_edge: min_edge_bps(),
                        notional: trade_notional_usd(),
                        quote_age: max_quote_age_ms(),
                        price_scale: price_scale(),
                        qty_scale: quantity_scale(),
                        slippage: slippage_bps(),
                        trade_size: trade_size(),
                    });
                    pairs.set(v);
                },
                { t(lang, "arb_botform.btn.add_pair") }
            }

            // Exchange accounts — click a chip to include it, then tune each
            // venue's own fees, poll cadence and (paper-mode) shadow latency.
            h4 { class: "arb-section-h", { t(lang, "arb_botform.section.exchange_accounts") } }
            p { class: "arb-sub", style: "margin: 0 0 0.4rem; font-size: 0.78rem;",
                { t(lang, "arb_botform.hint.exchanges") }
            }
            // Connected exchanges can take a moment to load — show a spinner
            // rather than an empty panel that reads as "no exchanges".
            if accounts_loading && accounts.is_empty() {
                p { class: "arb-sub arb-loading", style: "margin: 0.4rem 0; font-size: 0.82rem;",
                    span { class: "arb-spinner" }
                    { t(lang, "arb_botform.exchanges.loading") }
                }
            }
            div {
                for a in accounts.iter().cloned() {
                    {
                        let acc_id = str_field(&a, "account_id");
                        let ex_type = str_field(&a, "exchange_type");
                        let label = {
                            let l = str_field(&a, "label");
                            if l.is_empty() { ex_type.clone() } else { l }
                        };
                        let on = exchanges().iter().any(|e| e.account_id == acc_id);
                        let label_for_add = label.clone();
                        rsx! {
                            span {
                                class: if on { "arb-acct on" } else { "arb-acct" },
                                onclick: move |_| {
                                    let mut cur = exchanges();
                                    if let Some(pos) = cur.iter().position(|x| x.account_id == acc_id) {
                                        cur.remove(pos);
                                    } else {
                                        cur.push(ExchCfg {
                                            account_id: acc_id.clone(),
                                            label: label_for_add.clone(),
                                            exchange_type: ex_type.clone(),
                                            taker_fee: taker_fee(),
                                            maker_fee: maker_fee(),
                                            poll: poll_every_ms(),
                                            latency: def_latency(),
                                            excluded: Vec::new(),
                                        });
                                    }
                                    exchanges.set(cur);
                                },
                                "{label}"
                            }
                        }
                    }
                }
            }
            if exchanges().is_empty() {
                p { class: "arb-sub", style: "margin: 0.4rem 0; font-size: 0.78rem;",
                    { t(lang, "arb_botform.hint.no_exchanges") }
                }
            }
            if advanced {
            for (idx, ex) in exchanges().into_iter().enumerate() {
                div { class: "arb-cfg-card",
                    div { class: "arb-cfg-head",
                        span { class: "arb-cfg-name", "{ex.label}" }
                        button {
                            class: "arb-cfg-remove",
                            r#type: "button",
                            title: "{t(lang, \"arb_botform.btn.remove\")}",
                            onclick: move |_| { let mut v = exchanges(); v.remove(idx); exchanges.set(v); },
                            "✕"
                        }
                    }
                    div { class: "arb-cfg-grid",
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.taker_fee") }
                            input { value: "{ex.taker_fee}", oninput: move |e| { let mut v = exchanges(); v[idx].taker_fee = e.value(); exchanges.set(v); } }
                        }
                        if is_maker {
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.label.maker_fee") }
                                input { value: "{ex.maker_fee}", oninput: move |e| { let mut v = exchanges(); v[idx].maker_fee = e.value(); exchanges.set(v); } }
                                span { class: "hint", { t(lang, "arb_botform.hint.maker_fee_blank") } }
                            }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.poll_every") }
                            input { value: "{ex.poll}", oninput: move |e| { let mut v = exchanges(); v[idx].poll = e.value(); exchanges.set(v); } }
                        }
                        div { class: "arb-field",
                            { label_help(lang, "arb_botform.label.latency") }
                            input { value: "{ex.latency}", oninput: move |e| { let mut v = exchanges(); v[idx].latency = e.value(); exchanges.set(v); } }
                            span { class: "hint", { t(lang, "arb_botform.hint.latency_blank") } }
                        }
                    }
                    // Per-exchange pair opt-out: every pair trades on every venue
                    // by default; untick one to stop it here only (e.g. a thin or
                    // phantom feed) while keeping it on the others.
                    {
                        let form_pairs: Vec<String> = pairs()
                            .iter()
                            .map(|p| p.symbol.trim().to_uppercase())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let excluded_count = ex.excluded.iter().filter(|x| form_pairs.contains(x)).count();
                        rsx! {
                            if form_pairs.len() > 1 {
                                details { class: "arb-venue-pairs",
                                    summary {
                                        { tf(lang, "arbitrage.form.venue_pairs", &[("on", (form_pairs.len() - excluded_count).to_string()), ("total", form_pairs.len().to_string())]) }
                                    }
                                    div { class: "arb-presets",
                                        for sym in form_pairs.iter().cloned() {
                                            {
                                                let on = !ex.excluded.iter().any(|x| x.eq_ignore_ascii_case(&sym));
                                                let sym_toggle = sym.clone();
                                                rsx! {
                                                    button {
                                                        class: if on { "arb-preset active" } else { "arb-preset" },
                                                        r#type: "button",
                                                        onclick: move |_| {
                                                            let mut v = exchanges();
                                                            let list = &mut v[idx].excluded;
                                                            if let Some(pos) = list.iter().position(|x| x.eq_ignore_ascii_case(&sym_toggle)) {
                                                                list.remove(pos);
                                                            } else {
                                                                list.push(sym_toggle.clone());
                                                            }
                                                            exchanges.set(v);
                                                        },
                                                        if on { "✓ {sym}" } else { "✕ {sym}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    p { class: "hint", { t(lang, "arbitrage.form.venue_pairs_hint") } }
                                }
                            }
                        }
                    }
                }
            }
            }

            // Execution
            h4 { class: "arb-section-h", { t(lang, "arb_botform.section.execution") } }
            div { class: "arb-filters",
                // Maker first: it is the new-bot default.
                button {
                    class: if exec_style() == "maker" { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| exec_style.set("maker".to_string()),
                    { t(lang, "arb_botform.exec.maker") }
                }
                button {
                    class: if exec_style() == "taker" { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| exec_style.set("taker".to_string()),
                    { t(lang, "arb_botform.exec.taker") }
                }
                button {
                    class: if exec_style() == "triangular" { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| exec_style.set("triangular".to_string()),
                    { t(lang, "arb_botform.exec.triangular") }
                }
                button {
                    class: if exec_style() == "carry" { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| exec_style.set("carry".to_string()),
                    { t(lang, "arb_botform.exec.carry") }
                }
            }
            // Per-style explainer so operators know what each mode does.
            p { class: "arb-sub", style: "margin: 0 0 0.6rem;",
                {
                    let key = if is_tri { "arb_botform.exec.triangular.desc" }
                        else if is_carry { "arb_botform.exec.carry.desc" }
                        else if is_maker { "arb_botform.exec.maker.desc" }
                        else { "arb_botform.exec.taker.desc" };
                    t(lang, key)
                }
            }

            // Triangular cycle config — single venue + three legs + base asset.
            if is_tri {
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.tri.venue") }
                        select {
                            value: "{tri_venue}",
                            onchange: move |e| tri_venue.set(e.value()),
                            option { value: "", { t(lang, "arb_botform.tri.venue.pick") } }
                            // Only venues the user actually selected above can host
                            // the cycle (they're the configured `exchanges`).
                            for ex in exchanges() {
                                option { value: "{ex.account_id}", "{ex.label}" }
                            }
                        }
                        span { class: "hint", { t(lang, "arb_botform.tri.venue.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.tri.base") }
                        input { value: "{tri_base}", placeholder: "USDT", oninput: move |e| tri_base.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.tri.base.hint") } }
                    }
                }
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.tri.leg1") }
                        input { value: "{tri_l1_sym}", placeholder: "BTC/USDT", oninput: move |e| tri_l1_sym.set(e.value()) }
                        select { value: "{tri_l1_side}", onchange: move |e| tri_l1_side.set(e.value()),
                            option { value: "buy", { t(lang, "arb_botform.tri.buy") } }
                            option { value: "sell", { t(lang, "arb_botform.tri.sell") } }
                        }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.tri.leg2") }
                        input { value: "{tri_l2_sym}", placeholder: "ETH/BTC", oninput: move |e| tri_l2_sym.set(e.value()) }
                        select { value: "{tri_l2_side}", onchange: move |e| tri_l2_side.set(e.value()),
                            option { value: "buy", { t(lang, "arb_botform.tri.buy") } }
                            option { value: "sell", { t(lang, "arb_botform.tri.sell") } }
                        }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.tri.leg3") }
                        input { value: "{tri_l3_sym}", placeholder: "ETH/USDT", oninput: move |e| tri_l3_sym.set(e.value()) }
                        select { value: "{tri_l3_side}", onchange: move |e| tri_l3_side.set(e.value()),
                            option { value: "buy", { t(lang, "arb_botform.tri.buy") } }
                            option { value: "sell", { t(lang, "arb_botform.tri.sell") } }
                        }
                    }
                }
            }

            // Cash-and-carry needs a spot venue + a perpetual/futures venue.
            if is_carry {
                div { class: "arb-note", { t(lang, "arb_botform.carry.note") } }
            }
            if advanced {
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.max_concurrent") }
                    input { value: "{max_concurrent}", oninput: move |e| max_concurrent.set(e.value()) }
                }
                // Maker knobs — only meaningful (and shown) in maker mode.
                // Blank → the bot's serde default.
                if is_maker {
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.maker_ttl") }
                        input { value: "{maker_ttl}", oninput: move |e| maker_ttl.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.hint.maker_ttl") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.maker_improve") }
                        input { value: "{maker_improve}", oninput: move |e| maker_improve.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.hint.maker_improve") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.maker_reprice") }
                        input { value: "{maker_reprice}", oninput: move |e| maker_reprice.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.hint.maker_reprice") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.maker_grace") }
                        input { value: "{maker_grace}", oninput: move |e| maker_grace.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.hint.maker_grace") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.label.maker_buffer") }
                        input { value: "{maker_buffer}", oninput: move |e| maker_buffer.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.hint.maker_buffer") } }
                    }
                }
            }
            }

            // Pre-trade risk limits (metadata.risk). Not shown for carry, which
            // runs its own delta-neutral risk gate.
            if !is_carry {
                h4 { class: "arb-section-h", { t(lang, "arb_botform.section.limits") } }
                p { class: "arb-sub", { t(lang, "arb_botform.limits.intro") } }
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.max_trade") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_max_trade}", oninput: move |e| risk_max_trade.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.daily_loss") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_daily_loss}", oninput: move |e| risk_daily_loss.set(e.value()) }
                    }
                    if advanced {
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.drawdown") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_drawdown}", oninput: move |e| risk_drawdown.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.total") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_total}", oninput: move |e| risk_total.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.symbol") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_symbol}", oninput: move |e| risk_symbol.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.venue") }
                        input { inputmode: "decimal", placeholder: "0", value: "{risk_venue}", oninput: move |e| risk_venue.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.streak") }
                        input { inputmode: "numeric", placeholder: "0", value: "{risk_streak}", oninput: move |e| risk_streak.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.streak_cooldown") }
                        input { inputmode: "numeric", placeholder: "0", value: "{risk_streak_cooldown}", oninput: move |e| risk_streak_cooldown.set(e.value()) }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.limits.route_cooldown") }
                        input { inputmode: "numeric", placeholder: "0", value: "{risk_route_cooldown}", oninput: move |e| risk_route_cooldown.set(e.value()) }
                    }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: risk_kill(), oninput: move |e| risk_kill.set(e.checked()) }
                            { t(lang, "arb_botform.limits.kill") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.limits.kill.hint") } }
                    }
                }
            }

            // Risk & holds — the original dashboard's hold/half-fill controls.
            // Not shown for carry, which runs its own delta-neutral risk gate.
            if !is_carry && advanced {
                h4 { class: "arb-section-h", { t(lang, "arb_botform.section.risk") } }
                presets::PresetRow {
                    lang,
                    title: t(lang, "arbitrage.form.hold.title").to_string(),
                    help: t(lang, "arbitrage.form.hold.help").to_string(),
                    group: "hold_exit".to_string(),
                    on_apply: {
                        let f = stack_fields.clone();
                        move |fields: Value| f(fields)
                    },
                }
                div { class: "arb-form-grid",
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: hold_on_fail(), oninput: move |e| hold_on_fail.set(e.checked()) }
                            { t(lang, "arb_botform.risk.hold_on_fail") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_on_fail.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: auto_resell(), oninput: move |e| auto_resell.set(e.checked()) }
                            { t(lang, "arb_botform.risk.auto_resell") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.auto_resell.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: prevent_half(), oninput: move |e| prevent_half.set(e.checked()) }
                            { t(lang, "arb_botform.risk.prevent_half") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.prevent_half.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: require_breakeven(), oninput: move |e| require_breakeven.set(e.checked()) }
                            { t(lang, "arb_botform.risk.require_breakeven") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.require_breakeven.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: allow_derivative_arb(), oninput: move |e| allow_derivative_arb.set(e.checked()) }
                            { t(lang, "arb_botform.risk.allow_derivative_arb") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.allow_derivative_arb.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: adaptive_alloc(), oninput: move |e| adaptive_alloc.set(e.checked()) }
                            { t(lang, "arbitrage.form.adaptive") }
                        }
                        span { class: "hint", { t(lang, "arbitrage.form.adaptive_hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.breakeven_safety") }
                        input { value: "{breakeven_safety}", oninput: move |e| breakeven_safety.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.breakeven_safety.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.max_held") }
                        input { value: "{max_held}", oninput: move |e| max_held.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.max_held.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.edge_sizing_mult") }
                        input { value: "{edge_sizing_mult}", oninput: move |e| edge_sizing_mult.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.edge_sizing_mult.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.hold_stop_loss") }
                        input { value: "{hold_stop_loss}", oninput: move |e| hold_stop_loss.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_stop_loss.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.max_hold_secs") }
                        input { value: "{max_hold_secs}", oninput: move |e| max_hold_secs.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.max_hold_secs.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: hold_decay(), oninput: move |e| hold_decay.set(e.checked()) }
                            { t(lang, "arb_botform.risk.hold_decay") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_decay.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: hold_vol_stop(), oninput: move |e| hold_vol_stop.set(e.checked()) }
                            { t(lang, "arb_botform.risk.hold_vol_stop") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_vol_stop.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: hold_reverse_netting(), oninput: move |e| hold_reverse_netting.set(e.checked()) }
                            { t(lang, "arb_botform.risk.hold_reverse") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_reverse.hint") } }
                    }
                    div { class: "arb-field",
                        label {
                            input { r#type: "checkbox", checked: stablecoin_maker_exit(), oninput: move |e| stablecoin_maker_exit.set(e.checked()) }
                            { t(lang, "arb_botform.risk.stablecoin_maker_exit") }
                        }
                        span { class: "hint", { t(lang, "arb_botform.risk.stablecoin_maker_exit.hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.stablecoin_maker_exit_age") }
                        input { value: "{stablecoin_maker_exit_age}", oninput: move |e| stablecoin_maker_exit_age.set(e.value()) }
                    }
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.form.stable_max_hold") } }
                        input { value: "{stablecoin_max_hold}", oninput: move |e| stablecoin_max_hold.set(e.value()) }
                        span { class: "hint", { t(lang, "arbitrage.form.stable_max_hold_hint") } }
                    }
                    div { class: "arb-field",
                        { label_help(lang, "arb_botform.risk.hold_ladder") }
                        input { value: "{hold_ladder}", oninput: move |e| hold_ladder.set(e.value()) }
                        span { class: "hint", { t(lang, "arb_botform.risk.hold_ladder.hint") } }
                    }
                    // The stablecoin grid runs under taker AND maker style (it is
                    // itself a post-only strategy); the directional delayed exit
                    // is taker-only.
                    if !is_tri && !is_carry {
                        if !is_maker {
                        div { class: "arb-field",
                            label {
                                input {
                                    r#type: "checkbox",
                                    checked: delayed_enabled(),
                                    oninput: move |e| {
                                        let enabled = e.checked();
                                        delayed_enabled.set(enabled);
                                        // Selecting directional mode also arms its required
                                        // bounded-exit controls. The backend validates these
                                        // again, so the form cannot save an unbounded hold.
                                        if enabled {
                                            auto_resell.set(true);
                                            if max_held().trim().parse::<u64>().unwrap_or(0) == 0 {
                                                max_held.set("10".to_string());
                                            }
                                            if max_hold_secs().trim().parse::<u64>().unwrap_or(0) == 0 {
                                                max_hold_secs.set("3600".to_string());
                                            }
                                            if hold_stop_loss().trim().parse::<f64>().unwrap_or(0.0) <= 0.0 {
                                                hold_stop_loss.set("50".to_string());
                                            }
                                        }
                                    }
                                }
                                { t(lang, "arb_botform.delayed.enabled") }
                            }
                            span { class: "hint", { t(lang, "arb_botform.delayed.enabled.hint") } }
                        }
                        }
                        div { class: "arb-field",
                            label {
                                input {
                                    r#type: "checkbox",
                                    checked: stablecoin_repeg_enabled(),
                                    oninput: move |e| {
                                        let enabled = e.checked();
                                        stablecoin_repeg_enabled.set(enabled);
                                        if enabled {
                                            auto_resell.set(true);
                                            if delayed_max_discount().trim().parse::<f64>().unwrap_or(0.0) < 500.0 {
                                                delayed_max_discount.set("500".to_string());
                                            }
                                        }
                                    }
                                }
                                { t(lang, "arb_botform.repeg.enabled") }
                            }
                            span { class: "hint", { t(lang, "arb_botform.repeg.enabled.hint") } }
                        }
                        if stablecoin_repeg_enabled() {
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.repeg.consensus_venues") }
                                input { r#type: "number", min: "1", value: "{stablecoin_consensus_venues}", oninput: move |e| stablecoin_consensus_venues.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.consensus_hint") } }
                            }
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.repeg.consensus_deviation") }
                                input { value: "{stablecoin_consensus_deviation}", oninput: move |e| stablecoin_consensus_deviation.set(e.value()) }
                                span { class: "hint", { t(lang, "arb_botform.repeg.consensus_deviation.hint") } }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.form.grid_levels") } }
                                input { r#type: "number", min: "2", max: "4", step: "1", value: "{stablecoin_grid_levels}", oninput: move |e| stablecoin_grid_levels.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.grid_levels_hint") } }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.form.wall_multiple") } }
                                input { r#type: "number", min: "1", step: "0.1", value: "{stablecoin_wall_multiple}", oninput: move |e| stablecoin_wall_multiple.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.wall_multiple_hint") } }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.form.min_wall") } }
                                input { r#type: "number", min: "1", step: "100", value: "{stablecoin_min_wall_notional}", oninput: move |e| stablecoin_min_wall_notional.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.min_wall_hint") } }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.form.grid_ttl") } }
                                input { r#type: "number", min: "1", step: "1", value: "{stablecoin_grid_ttl}", oninput: move |e| stablecoin_grid_ttl.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.grid_ttl_hint") } }
                            }
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.form.grid_spread") } }
                                input { r#type: "number", min: "1", step: "1", value: "{stablecoin_max_local_spread}", oninput: move |e| stablecoin_max_local_spread.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.form.grid_spread_hint") } }
                            }
                        }
                        if delayed_enabled() || stablecoin_repeg_enabled() {
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.delayed.min_discount") }
                                input { value: "{delayed_min_discount}", oninput: move |e| delayed_min_discount.set(e.value()) }
                                span { class: "hint", { t(lang, "arb_botform.delayed.min_discount.hint") } }
                            }
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.delayed.max_discount") }
                                input { value: "{delayed_max_discount}", oninput: move |e| delayed_max_discount.set(e.value()) }
                                span { class: "hint", { t(lang, "arb_botform.delayed.max_discount.hint") } }
                            }
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.delayed.persistence") }
                                input { value: "{delayed_persistence}", oninput: move |e| delayed_persistence.set(e.value()) }
                                span { class: "hint", { t(lang, "arb_botform.delayed.persistence.hint") } }
                            }
                            div { class: "arb-field",
                                { label_help(lang, "arb_botform.delayed.max_spread") }
                                input { value: "{delayed_max_spread}", oninput: move |e| delayed_max_spread.set(e.value()) }
                                span { class: "hint", { t(lang, "arb_botform.delayed.max_spread.hint") } }
                            }
                        }
                    }
                }
            }

            // Scoring
            if advanced {
            h4 { class: "arb-section-h", { t(lang, "arb_botform.section.scoring") } }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.min_success") }
                    input { r#type: "number", min: "0", max: "1", step: "0.01", value: "{sc_min_success}", oninput: move |e| sc_min_success.set(e.value()) }
                }
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.min_expected_edge") }
                    input { r#type: "number", min: "0", step: "0.1", value: "{sc_min_edge}", oninput: move |e| sc_min_edge.set(e.value()) }
                }
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.miss_penalty") }
                    input { r#type: "number", min: "0", step: "0.1", value: "{sc_miss_penalty}", oninput: move |e| sc_miss_penalty.set(e.value()) }
                }
                div { class: "arb-field",
                    { label_help(lang, "arb_botform.label.warmup") }
                    input { r#type: "number", min: "0", step: "1", value: "{sc_warmup}", oninput: move |e| sc_warmup.set(e.value()) }
                }
            }
            }
            AdvancedHint { lang, text: t(lang, "arbitrage.mode.hint_botform").to_string() }

            div { class: "arb-field",
                label {
                    input {
                        r#type: "checkbox",
                        checked: is_active(),
                        oninput: move |e| is_active.set(e.checked()),
                    }
                    { t(lang, "arb_botform.checkbox.active") }
                }
            }

            div { class: "arb-form-actions",
                button { class: "arb-btn", disabled: saving(), onclick: move |_| save(()),
                    if saving() { { t(lang, "arb_botform.btn.saving") } } else if editing { { t(lang, "arb_botform.btn.save_changes") } } else { { t(lang, "arb_botform.btn.create") } }
                }
                button {
                    class: "arb-btn ghost",
                    onclick: move |_| on_done.call(None),
                    { t(lang, "arb_botform.btn.cancel") }
                }
                if let Some((ok, text)) = msg() {
                    span { class: if ok { "arb-form-msg ok" } else { "arb-form-msg err" }, "{text}" }
                }
            }
        }
    }
}

// === Live Feed tab ===
//
// The operator's real-time window into a running bot: connection status, the
// lifetime counters, the quotes the bot is watching, free balances per venue,
// the opportunities and executions streaming by, money locked in held lots,
// the near-misses that explain why a pair *isn't* trading, and the raw log
// tail. All of it is one `GET /state` snapshot (Redis-backed); the panel polls
// it so the view stays live without a manual refresh.

/// Foreground poll interval for the live snapshot, in milliseconds. Matches the
/// source dashboard's ~1Hz feed cadence.
const FEED_POLL_MS: u32 = 2_000;

#[component]
fn LiveFeedTab(lang: Language) -> Element {
    // A monotonically-bumped tick drives the resource to re-fetch on an interval
    // so the feed stays live. `use_resource` re-runs whenever a signal it reads
    // changes, so reading `tick` inside it subscribes the fetch to the timer.
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            sleep_ms(FEED_POLL_MS).await;
            tick += 1;
        }
    });
    // Scoped to the bot in focus, so every figure below is that bot's alone.
    let ctx = use_context::<ArbCtx>();
    let snapshot = use_resource(move || {
        let profile = (ctx.selected)();
        let _ = tick();
        async move { fetch(&workspace::scoped(workspace::STATE_PATH, &profile)).await }
    });
    let profile = workspace::find_profile(&ctx, &(ctx.selected)());
    let advanced = (ctx.advanced)();

    rsx! {
        {
            match snapshot.read().as_ref() {
                None => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.feed.loading") } } ),
                Some(None) => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } } ),
                Some(Some(Value::Null)) => {
                    rsx!( div { class: "arb-empty", { t(lang, "arbitrage.feed.idle") } } )
                }
                Some(Some(v)) => rsx! {
                    workspace::FeedBotHero { lang, state: v.clone() }
                    risk::RiskPanel { lang, state: v.clone() }
                    { render_live_feed(lang, v, profile.as_ref(), advanced) }
                    AdvancedHint { lang, text: t(lang, "arbitrage.mode.hint_feed").to_string() }
                },
            }
        }
    }
}

/// Card grid of currently-held positions — inventory the bot bought but
/// couldn't immediately sell (the sell leg missed), each card showing the
/// unrealized P&L up top and quantity / buy price / break-even / current bid
/// below. Shared by the Live Feed and the History tab so both render inventory
/// identically. `held` is the `held_positions` array from the `/state`
/// snapshot; callers guard against the empty case.
fn held_positions_grid(lang: Language, held: &[Value]) -> Element {
    rsx! {
        div { class: "arb-grid",
            for h in held.iter().cloned() {
                {
                    let upnl = num_opt(&h, "unrealized_pnl_quote");
                    let tone = match upnl {
                        Some(p) if p > 0.0 => "arb-opp-edge pos",
                        Some(p) if p < 0.0 => "arb-opp-edge neg",
                        _ => "arb-opp-edge",
                    };
                    rsx! {
                        div { class: "arb-card",
                            div { class: "arb-opp-head",
                                div {
                                    h3 { { str_field(&h, "symbol") } }
                                    p { class: "arb-opp-sub", { str_field(&h, "venue") } }
                                }
                                span { class: "{tone}", { str_field(&h, "unrealized_pnl_quote") } }
                            }
                            { kv(t(lang, "arbitrage.feed.col.qty"), str_field(&h, "quantity"), "") }
                            { kv(t(lang, "arbitrage.feed.col.buyprice"), str_field(&h, "buy_executed_price"), "") }
                            { kv(t(lang, "arbitrage.feed.col.breakeven"), str_field(&h, "breakeven_sell_price"), "") }
                            { kv(t(lang, "arbitrage.feed.col.bid"), str_field(&h, "current_bid"), "") }
                        }
                    }
                }
            }
        }
    }
}

/// Render a resolved `/state` snapshot into the live-feed layout. Simple mode
/// keeps what a beginner reads - money on each venue and the trades made -
/// and leaves counters, analytics and the raw market stream to advanced.
fn render_live_feed(lang: Language, v: &Value, profile: Option<&Value>, advanced: bool) -> Element {
    let mode = str_field(v, "mode");
    let status = str_field(v, "status");
    let updated = fmt_time(&str_field(v, "updated_at"));
    let totals = v.get("totals").cloned().unwrap_or(Value::Null);

    let quotes = array_at(v, "quotes");
    let exchanges = array_at(v, "exchanges");
    let opportunities = array_at(v, "opportunities");
    let executions = array_at(v, "executions");

    let live_mode = mode.eq_ignore_ascii_case("live");
    let running = status.eq_ignore_ascii_case("running") || status.eq_ignore_ascii_case("active");

    rsx! {
        if advanced {
        // Status strip + lifetime counters.
        div { class: "arb-plan",
            span { class: if live_mode { "tier" } else { "tier" }, { mode } }
            span {
                class: if running { "live-on" } else { "live-off" },
                { status }
            }
            span { class: "meter", { t(lang, "arbitrage.feed.updated") } " " b { "{updated}" } }
        }
        div { class: "arb-stat-grid",
            { count_card(lang, t(lang, "arbitrage.feed.totals.detected"), &totals, "opportunities_detected") }
            { count_card(lang, t(lang, "arbitrage.feed.totals.attempts"), &totals, "execution_attempts") }
            { count_card(lang, t(lang, "arbitrage.feed.totals.successes"), &totals, "execution_successes") }
            { count_card(lang, t(lang, "arbitrage.feed.totals.hedged"), &totals, "hedged_failures") }
            { count_card(lang, t(lang, "arbitrage.feed.totals.hard"), &totals, "hard_failures") }
        }

        // Account summary surfaced at the top of the feed (above the live market
        // data) so the operator sees performance, P&L and risk before scrolling
        // through quotes/opportunities. `feed_variant` orders the sections to
        // match the source dashboard: Performance (per-pair / per-exchange tables)
        // → Risk & limits → PnL breakdown, all off one scope toggle + ledger fetch.
        PnlBreakdownPanel { lang, feed_variant: true }

        // Live market & feed health metrics — win rate, avg captured edge,
        // quote freshness, and the largest live cross-venue gap right now.
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.metrics.title") } }
        { feed_market_metrics(lang, &quotes, &executions, &totals) }

        { workspace::route_allocation_panel_v2(lang, &executions, profile) }

        // Quotes the bot is watching — with each venue's distance from the best
        // price and how fresh the quote is.
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.quotes.title") } }
        { render_quotes_table(lang, &quotes) }
        }

        // Free balances per venue.
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.balances.title") } }
        if exchanges.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.balances.empty") } }
        } else {
            div { class: "arb-grid",
                for ex in exchanges {
                    div { class: "arb-card",
                        h3 { { str_field(&ex, "exchange") } }
                        {
                            let balances = array_at(&ex, "balances");
                            if balances.is_empty() {
                                rsx!( p { { t(lang, "arbitrage.feed.balances.none") } } )
                            } else {
                                rsx! {
                                    table { class: "arb-table",
                                        tbody {
                                            for b in balances {
                                                tr {
                                                    td { { str_field(&b, "asset") } }
                                                    td { class: "arb-num", { str_field(&b, "free") } }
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

        // Opportunities streaming by — rendered as cards (reference style): a
        // big net-edge number and a buy→sell route, instead of a dense table.
        if advanced {
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.opps.title") } }
        if opportunities.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.opps.empty") } }
        } else {
            div { class: "arb-grid",
                for o in opportunities {
                    {
                        let edge = num_opt(&o, "net_edge_bps");
                        let edge_tone = match edge {
                            Some(v) if v > 0.0 => "arb-opp-edge pos",
                            Some(v) if v < 0.0 => "arb-opp-edge neg",
                            _ => "arb-opp-edge",
                        };
                        rsx! {
                            div { class: "arb-card",
                                div { class: "arb-opp-head",
                                    h3 { { str_field(&o, "symbol") } }
                                    span { class: "{edge_tone}", { format_bps_as_percent(edge) } }
                                }
                                div { class: "arb-route",
                                    div { class: "leg",
                                        span { class: "l", { t(lang, "arbitrage.trades.col.buyvenue") } }
                                        span { class: "v", { str_field(&o, "buy_exchange") } }
                                        span { class: "p", { str_field(&o, "buy_price") } }
                                    }
                                    div { class: "arrow", "→" }
                                    div { class: "leg",
                                        span { class: "l", { t(lang, "arbitrage.trades.col.sellvenue") } }
                                        span { class: "v", { str_field(&o, "sell_exchange") } }
                                        span { class: "p", { str_field(&o, "sell_price") } }
                                    }
                                }
                                div { class: "arb-kpi",
                                    span { { t(lang, "arbitrage.feed.col.qty") } b { { str_field(&o, "quantity") } } }
                                    span { { t(lang, "arbitrage.feed.col.detected") } b { { fmt_time(&str_field(&o, "detected_at")) } } }
                                }
                            }
                        }
                    }
                }
            }
        }

        }

        // Recent executions. Status reads as the same badge History uses, and
        // the captured edge as a percentage of the trade, not raw bps.
        h3 { class: "arb-section-h", { t(lang, "arbitrage.feed.exec.title") } }
        if executions.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.feed.exec.empty") } }
        } else {
            div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead { tr {
                    th { { t(lang, "arbitrage.feed.col.symbol") } }
                    th { { t(lang, "arbitrage.trades.col.buyvenue") } }
                    th { { t(lang, "arbitrage.trades.col.sellvenue") } }
                    th { class: "arb-num", { t(lang, "arbitrage.trades.col.realedge") } }
                    th { { t(lang, "arbitrage.trades.col.status") } }
                    th { { t(lang, "arbitrage.feed.col.recorded") } }
                } }
                tbody {
                    for e in executions {
                        {
                            let status = str_field(&e, "status");
                            let edge = num_opt(&e, "realized_edge_bps");
                            let tone = match edge {
                                Some(v) if v > 0.0 => "arb-num pos",
                                Some(v) if v < 0.0 => "arb-num neg",
                                _ => "arb-num",
                            };
                            rsx! {
                                tr {
                                    td { { str_field(&e, "symbol") } }
                                    td { { str_field(&e, "buy_exchange") } }
                                    td { { str_field(&e, "sell_exchange") } }
                                    td { class: "{tone}", { format_bps_as_percent(edge) } }
                                    td { span { class: status_badge_class(&status), { status_badge_label(lang, &status, from_hold(&e)) } } }
                                    td { class: "arb-num", { fmt_time(&str_field(&e, "recorded_at")) } }
                                }
                            }
                        }
                    }
                }
            }
            }
        }

        // Held positions, near-misses and the event log live in History,
        // alongside the executed record they explain.
    }
}

/// One lifetime-counter stat card pulled from the snapshot `totals` blob.
fn count_card(_lang: Language, label: &str, totals: &Value, key: &str) -> Element {
    let value = totals
        .get(key)
        .and_then(|x| x.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "0".into());
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "sv flat", "{value}" }
        }
    }
}

/// How often the latency panel re-reads the cached sweep from the service.
const LATENCY_POLL_MS: u32 = 15_000;

/// Round-trip latency from the arbitrage service to every supported exchange
/// REST endpoint and blockchain RPC. The service probes them on a background
/// timer; this panel reads the cached rolling stats (`GET /latency`) and offers
/// a "Refresh now" button that forces a fresh inline sweep (`?refresh=true`).
#[component]
fn LatencyTab(lang: Language) -> Element {
    // Periodic re-read of the cached sweep, same tick pattern as the live feed.
    let mut tick = use_signal(|| 0u32);
    use_future(move || async move {
        loop {
            sleep_ms(LATENCY_POLL_MS).await;
            tick += 1;
        }
    });
    let mut refreshing = use_signal(|| false);
    let snapshot = use_resource(move || async move {
        let _ = tick();
        fetch("/api/arbitrage/api/v1/latency").await
    });

    rsx! {
        div { class: "arb-toolbar",
            button {
                class: "arb-btn",
                disabled: refreshing(),
                onclick: move |_| {
                    if refreshing() {
                        return;
                    }
                    refreshing.set(true);
                    spawn(async move {
                        // Force an inline sweep, then bump the tick so the cached
                        // read picks up the fresh numbers.
                        let _ = fetch("/api/arbitrage/api/v1/latency?refresh=true").await;
                        tick += 1;
                        refreshing.set(false);
                    });
                },
                if refreshing() {
                    { t(lang, "arbitrage.latency.refreshing") }
                } else {
                    { t(lang, "arbitrage.latency.refresh") }
                }
            }
        }
        {
            match snapshot.read().as_ref() {
                None => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.feed.loading") } } ),
                Some(None) => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } } ),
                Some(Some(v)) => render_latency(lang, v),
            }
        }
    }
}

/// Render the resolved `/latency` payload: an optimizer summary strip, then an
/// Exchanges table and a Blockchain RPCs table. Each row is a venue showing the
/// auto-selected fastest endpoint, with the losing candidates listed beneath.
fn render_latency(lang: Language, v: &Value) -> Element {
    let exchanges = array_at(v, "exchanges");
    let blockchains = array_at(v, "blockchains");

    if exchanges.is_empty() && blockchains.is_empty() {
        return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.latency.empty") } } );
    }

    let summary = v.get("summary").cloned().unwrap_or(Value::Null);
    let endpoints = num_text(&summary, "endpoints");
    let venues = num_text(&summary, "venues");
    let auto_rpc = bool_field(&summary, "auto_rpc");
    let auto_cex = bool_field(&summary, "auto_cex_endpoint");

    rsx! {
        // Optimizer status strip — what's being raced and how many routes are live.
        div { class: "arb-plan",
            span { class: "live-on", { t(lang, "arbitrage.latency.optimizing") } }
            span { class: "meter",
                { t(lang, "arbitrage.latency.summary.endpoints") } " " b { "{endpoints}" }
            }
            span { class: "meter",
                { t(lang, "arbitrage.latency.summary.venues") } " " b { "{venues}" }
            }
            // On-chain reads actively routed through the fastest node (ARB_AUTO_RPC).
            if auto_rpc {
                span { class: "live-on", { t(lang, "arbitrage.latency.routing") } }
            } else {
                span { class: "meter", { t(lang, "arbitrage.latency.routing_off") } }
            }
            // CEX REST adapters adopting the fastest measured host (ARB_AUTO_CEX_ENDPOINT).
            if auto_cex {
                span { class: "live-on", { t(lang, "arbitrage.latency.cex_routing") } }
            } else {
                span { class: "meter", { t(lang, "arbitrage.latency.cex_routing_off") } }
            }
        }

        h3 { class: "arb-section-h", { t(lang, "arbitrage.latency.exchanges") } }
        { latency_table(lang, &exchanges, false) }

        h3 { class: "arb-section-h", { t(lang, "arbitrage.latency.blockchains") } }
        { latency_table(lang, &blockchains, true) }
    }
}

/// Build one latency table over venues. Each venue's main row reflects its
/// auto-selected (fastest healthy) endpoint; `show_block` adds the RPC
/// block-height column.
fn latency_table(lang: Language, venues: &[Value], show_block: bool) -> Element {
    if venues.is_empty() {
        return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.latency.empty") } } );
    }

    // Fastest-first by the selected endpoint's headline latency; unhealthy last.
    let mut sorted: Vec<Value> = venues.to_vec();
    sorted.sort_by(|a, b| {
        let key = |x: &Value| -> f64 { num_opt(x, "best_ms").unwrap_or(f64::MAX) };
        key(a)
            .partial_cmp(&key(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let col_count = if show_block { 9 } else { 8 };

    rsx! {
        div { class: "arb-table-wrap",
            table { class: "arb-table",
                thead {
                    tr {
                        th { { t(lang, "arbitrage.latency.col.venue") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.last") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.p50") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.p95") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.min") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.max") } }
                        th { class: "arb-num", { t(lang, "arbitrage.latency.col.success") } }
                        if show_block {
                            th { class: "arb-num", { t(lang, "arbitrage.latency.col.block") } }
                        }
                        th { { t(lang, "arbitrage.latency.col.status") } }
                    }
                }
                tbody {
                    for venue in sorted {
                        {
                            // Stats come from the auto-selected endpoint.
                            let sel = venue.get("selected").cloned().unwrap_or(Value::Null);
                            let ok = bool_field(&sel, "last_ok");
                            let last = num_opt(&sel, "last_ms");
                            let region = str_field(&venue, "selected_region");
                            let url = str_field(&venue, "selected_url");
                            let all = array_at(&venue, "endpoints");
                            let n = all.len();
                            let status_label = if ok {
                                let code = sel.get("last_http_status").and_then(|x| x.as_u64());
                                code.map(|c| format!("{c}"))
                                    .unwrap_or_else(|| t(lang, "arbitrage.latency.reachable").to_string())
                            } else {
                                str_field(&sel, "last_error")
                            };
                            // Losing candidates, shown dim beneath the pick.
                            let alts: Vec<String> = all
                                .iter()
                                .filter(|e| !bool_field(e, "selected"))
                                .map(|e| {
                                    format!(
                                        "{} {} ({})",
                                        str_field(e, "region"),
                                        fmt_ms(num_opt(e, "p50_ms").or_else(|| num_opt(e, "last_ms"))),
                                        fmt_pct(num_opt(e, "success_rate"))
                                    )
                                })
                                .collect();
                            rsx! {
                                tr {
                                    td {
                                        b { { str_field(&venue, "label") } }
                                        if n > 1 {
                                            span { class: "arb-pick",
                                                " · {region} · " { t(lang, "arbitrage.latency.fastestof") } " {n}"
                                            }
                                        } else {
                                            span { class: "arb-pick", " · {region}" }
                                        }
                                        span { class: "arb-mono-sub", title: "{url}", "{url}" }
                                    }
                                    td { class: "arb-num", style: "color: {latency_color(last, ok)}", { fmt_ms(last) } }
                                    td { class: "arb-num", { fmt_ms(num_opt(&sel, "p50_ms")) } }
                                    td { class: "arb-num", { fmt_ms(num_opt(&sel, "p95_ms")) } }
                                    td { class: "arb-num", { fmt_ms(num_opt(&sel, "min_ms")) } }
                                    td { class: "arb-num", { fmt_ms(num_opt(&sel, "max_ms")) } }
                                    td { class: "arb-num", { fmt_pct(num_opt(&sel, "success_rate")) } }
                                    if show_block {
                                        td { class: "arb-num",
                                            { sel.get("last_block_height").and_then(|x| x.as_u64())
                                                .map(|n| n.to_string()).unwrap_or_else(|| "—".into()) }
                                        }
                                    }
                                    td {
                                        span {
                                            class: if ok { "live-on" } else { "live-off" },
                                            "{status_label}"
                                        }
                                    }
                                }
                                if !alts.is_empty() {
                                    tr { class: "arb-alt-row",
                                        td { colspan: "{col_count}",
                                            span { class: "arb-alt-label", { t(lang, "arbitrage.latency.alternatives") } ": " }
                                            { alts.join("   ·   ") }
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

/// Format an optional millisecond latency as `12.3 ms`, or `—` when absent.
fn fmt_ms(v: Option<f64>) -> String {
    match v {
        Some(ms) => format!("{ms:.1} ms"),
        None => "—".to_string(),
    }
}

/// Format a 0.0–1.0 success rate as a whole-number percentage.
fn fmt_pct(v: Option<f64>) -> String {
    match v {
        Some(r) => format!("{:.0}%", (r * 100.0).round()),
        None => "—".to_string(),
    }
}

/// Colour a latency cell green/amber/red by round-trip thresholds (ms). An
/// unreachable venue is always red regardless of the (capped) elapsed time.
fn latency_color(ms: Option<f64>, ok: bool) -> &'static str {
    if !ok {
        return "var(--danger, #e5534b)";
    }
    match ms {
        Some(v) if v < 100.0 => "var(--success-color, #3fcf9b)",
        Some(v) if v < 300.0 => "var(--accent-gold, #d0b06a)",
        Some(_) => "var(--danger, #e5534b)",
        None => "inherit",
    }
}

/// A quote is "stale" once it's older than this many seconds — the bot won't
/// trade off it. No per-symbol freshness config is exposed on `/state`, so this
/// is a conservative shared default used purely for the feed's visual flag.
const FEED_STALE_SECS: f64 = 5.0;

/// Best (most aggressive) top-of-book per symbol across all venues in the
/// snapshot: highest bid, lowest ask. Powers the Δ-vs-best column and the
/// cross-venue gap metric. Missing sides stay at the `MIN`/`MAX` sentinels.
fn best_tob(quotes: &[Value]) -> std::collections::HashMap<String, (f64, f64)> {
    let mut m: std::collections::HashMap<String, (f64, f64)> = std::collections::HashMap::new();
    for q in quotes {
        let sym = str_field(q, "symbol");
        let e = m.entry(sym).or_insert((f64::MIN, f64::MAX));
        if let Some(b) = num_opt(q, "best_bid") {
            if b > e.0 {
                e.0 = b;
            }
        }
        if let Some(a) = num_opt(q, "best_ask") {
            if a > 0.0 && a < e.1 {
                e.1 = a;
            }
        }
    }
    m
}

/// Quote age in seconds (`now − observed_at`). `None` off-wasm (no clock) or
/// when the timestamp can't be parsed.
fn quote_age_secs(q: &Value) -> Option<f64> {
    let obs = parse_iso_ms(&str_field(q, "observed_at"))?;
    let now = now_ms();
    if now <= 0.0 {
        return None;
    }
    Some(((now - obs) / 1000.0).max(0.0))
}

/// Δ of a venue's price from the best top-of-book, in bps of mid. `is_bid=true`
/// → best is the highest bid (worse when lower); `false` → best is the lowest
/// ask (worse when higher). "best" (green) when this venue IS the best price.
fn vs_best(
    price: Option<f64>,
    best: Option<f64>,
    mid: Option<f64>,
    is_bid: bool,
    lang: Language,
) -> (String, &'static str) {
    let (Some(p), Some(b), Some(m)) = (price, best, mid) else {
        return ("—".to_string(), "arb-num");
    };
    if m <= 0.0 {
        return ("—".to_string(), "arb-num");
    }
    let diff = if is_bid { b - p } else { p - b };
    let bps = diff / m * 10_000.0;
    if bps.abs() < 0.05 {
        (t(lang, "arbitrage.feed.best").to_string(), "arb-num pos")
    } else {
        (format!("−{bps:.1} bps"), "arb-num")
    }
}

/// The quotes table: each venue's bid/ask, its distance from the best price, and
/// the quote age (flagged when stale). Handles the empty case internally.
fn render_quotes_table(lang: Language, quotes: &[Value]) -> Element {
    if quotes.is_empty() {
        return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.feed.quotes.empty") } } );
    }
    let best = best_tob(quotes);
    rsx! {
        table { class: "arb-table",
            thead { tr {
                th { { t(lang, "arbitrage.feed.col.exchange") } }
                th { { t(lang, "arbitrage.feed.col.symbol") } }
                th { class: "arb-num", { t(lang, "arbitrage.feed.col.bid") } }
                th { class: "arb-num", { t(lang, "arbitrage.feed.col.vsbest") } }
                th { class: "arb-num", { t(lang, "arbitrage.feed.col.ask") } }
                th { class: "arb-num", { t(lang, "arbitrage.feed.col.vsbest") } }
                th { class: "arb-num", { t(lang, "arbitrage.feed.col.age") } }
            } }
            tbody {
                for q in quotes.iter() {
                    {
                        let sym = str_field(q, "symbol");
                        let bid = num_opt(q, "best_bid");
                        let ask = num_opt(q, "best_ask");
                        let (best_bid, best_ask) =
                            best.get(&sym).copied().unwrap_or((f64::MIN, f64::MAX));
                        let best_bid_opt = (best_bid > 0.0 && best_bid.is_finite()).then_some(best_bid);
                        let best_ask_opt = (best_ask < f64::MAX && best_ask > 0.0).then_some(best_ask);
                        let mid = match (best_bid_opt, best_ask_opt) {
                            (Some(b), Some(a)) => Some((b + a) / 2.0),
                            _ => None,
                        };
                        let (vbid_txt, vbid_cls) = vs_best(bid, best_bid_opt, mid, true, lang);
                        let (vask_txt, vask_cls) = vs_best(ask, best_ask_opt, mid, false, lang);
                        let (age_txt, age_cls) = match quote_age_secs(q) {
                            Some(s) if s > FEED_STALE_SECS => (format!("{s:.0}s ⚠"), "arb-num neg"),
                            Some(s) => (format!("{s:.0}s"), "arb-num"),
                            None => (fmt_time(&str_field(q, "observed_at")), "arb-num"),
                        };
                        rsx! {
                            tr {
                                td { { str_field(q, "exchange") } }
                                td { "{sym}" }
                                td { class: "arb-num", { bid.map(format_price).unwrap_or_else(|| "—".into()) } }
                                td { class: "{vbid_cls}", "{vbid_txt}" }
                                td { class: "arb-num", { ask.map(format_price).unwrap_or_else(|| "—".into()) } }
                                td { class: "{vask_cls}", "{vask_txt}" }
                                td { class: "{age_cls}", "{age_txt}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Live market & feed-health metric cards: win rate, average captured edge,
/// quote freshness, and the largest live cross-venue gap right now.
fn feed_market_metrics(
    lang: Language,
    quotes: &[Value],
    executions: &[Value],
    totals: &Value,
) -> Element {
    let attempts = totals
        .get("execution_attempts")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    let successes = totals
        .get("execution_successes")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    let win_rate = (attempts > 0.0).then(|| successes / attempts * 100.0);

    // Average realized edge across recorded executions (bps → %).
    let edges: Vec<f64> = executions
        .iter()
        .filter_map(|e| num_opt(e, "realized_edge_bps"))
        .filter(|x| x.is_finite())
        .collect();
    let avg_edge_pct =
        (!edges.is_empty()).then(|| edges.iter().sum::<f64>() / edges.len() as f64 / 100.0);

    // Average quote age (freshness) in seconds.
    let ages: Vec<f64> = quotes.iter().filter_map(quote_age_secs).collect();
    let freshness = (!ages.is_empty()).then(|| ages.iter().sum::<f64>() / ages.len() as f64);

    // Largest live cross-venue gap (best bid − best ask) in bps of mid.
    let best_gap = best_tob(quotes)
        .values()
        .filter_map(|(b, a)| {
            if b.is_finite() && *a < f64::MAX && *b > 0.0 {
                let mid = (b + a) / 2.0;
                (mid > 0.0).then(|| (b - a) / mid * 10_000.0)
            } else {
                None
            }
        })
        .fold(None, |acc: Option<f64>, x| Some(acc.map_or(x, |m| m.max(x))));

    rsx! {
        div { class: "arb-stat-grid",
            { feed_stat(t(lang, "arbitrage.feed.metric.winrate"), pct_or_dash(win_rate), t(lang, "arbitrage.feed.metric.winrate.hint")) }
            { feed_stat(t(lang, "arbitrage.feed.metric.avgedge"), signed_pct_or_dash(avg_edge_pct), t(lang, "arbitrage.feed.metric.avgedge.hint")) }
            { feed_stat(t(lang, "arbitrage.feed.metric.freshness"), secs_or_dash(freshness), t(lang, "arbitrage.feed.metric.freshness.hint")) }
            { feed_stat(t(lang, "arbitrage.feed.metric.bestgap"), bps_or_dash(best_gap), t(lang, "arbitrage.feed.metric.bestgap.hint")) }
        }
    }
}

/// A neutral feed metric card: mono label, value, one-line hint.
fn feed_stat(label: &str, value: String, hint: &str) -> Element {
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "sv flat", "{value}" }
            p { class: "sh", "{hint}" }
        }
    }
}

fn pct_or_dash(v: Option<f64>) -> String {
    v.map(|n| format!("{n:.0}%")).unwrap_or_else(|| "—".into())
}
fn signed_pct_or_dash(v: Option<f64>) -> String {
    v.map(format_signed_pct).unwrap_or_else(|| "—".into())
}
fn secs_or_dash(v: Option<f64>) -> String {
    v.map(|n| format!("{n:.1}s")).unwrap_or_else(|| "—".into())
}
fn bps_or_dash(v: Option<f64>) -> String {
    v.map(|n| format!("{n:+.1} bps")).unwrap_or_else(|| "—".into())
}

// === Backtest tab (stub) ===
//
// In the standalone site the Backtest tab spawns the bot binary in replay mode
// against recorded order-book captures. The `AgonTrade_Arbitrage` container
// exposes backtest only as a CLI run-mode (`ARB_RUN_MODE=backtest`), with no
// HTTP endpoint yet — so this surfaces the tab and how to run a replay today,
// rather than pretending an in-dashboard run exists.

#[component]
fn BacktestTab(lang: Language) -> Element {
    rsx! {
        div { class: "arb-empty",
            p { { t(lang, "arbitrage.backtest.body") } }
        }
        div { class: "arb-note",
            { t(lang, "arbitrage.backtest.howto") }
            code { class: "arb-code", "ARB_RUN_MODE=record" }
            { t(lang, "arbitrage.backtest.howto2") }
            code { class: "arb-code", "ARB_RUN_MODE=backtest ARB_BACKTEST_IN=<recording.jsonl> ARB_BACKTEST_OUT=<report.json>" }
            { t(lang, "arbitrage.backtest.howto3") }
        }
    }
}

// === Auto-sweep tab ===
//
// Per-account configuration for the background worker that converts idle,
// non-stable balances into a target stablecoin so capital isn't stranded
// between arbitrage legs. Full parity with the source panel: a settings editor
// (`GET`/`PUT /auto-sweep/:account_id`), a one-off manual conversion
// (`POST /convert`), and the paginated conversion ledger (`GET /conversions`).

/// Stablecoins the sweep worker accepts as a target. Mirrors `SWEEP_TARGET_STABLES`
/// in the source dashboard / `STABLE_ASSETS` in the bot's `auto_sweep.rs`.
const SWEEP_TARGET_STABLES: &[&str] = &["USDT", "USDC", "FDUSD", "DAI", "TUSD", "USDP", "USDD"];

/// How many conversion-ledger rows one page pulls.
const CONVERSIONS_PAGE_LIMIT: u64 = 50;

#[component]
fn AutoSweepTab(lang: Language) -> Element {
    let accounts = use_resource(|| async move { fetch("/api/arbitrage/api/v1/accounts").await });
    let accts: Vec<Value> = accounts
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(top_array)
        .unwrap_or_default();

    // Selected account id; defaults to the first once accounts resolve.
    let mut selected = use_signal(String::new);
    let current = {
        let sel = selected();
        let exists = accts
            .iter()
            .any(|a| str_field(a, "account_id") == sel && !sel.is_empty());
        if exists {
            sel
        } else {
            accts
                .first()
                .map(|a| str_field(a, "account_id"))
                .unwrap_or_default()
        }
    };

    rsx! {

        { match accounts.read().as_ref() {
            Some(Some(_)) if accts.is_empty() => {
                rsx!( div { class: "arb-empty", { t(lang, "arbitrage.sweep.noaccounts") } } )
            }
            Some(None) => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } } ),
            None => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.sweep.loading") } } ),
            Some(Some(_)) => {
                let current_for_select = current.clone();
                rsx! {
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.sweep.account") } }
                        select {
                            value: "{current_for_select}",
                            onchange: move |e| selected.set(e.value()),
                            for a in accts.iter().cloned() {
                                {
                                    let id = str_field(&a, "account_id");
                                    let label = {
                                        let l = str_field(&a, "label");
                                        let ex = str_field(&a, "exchange_type");
                                        let testnet = if bool_field(&a, "is_testnet") { " (testnet)" } else { "" };
                                        format!("{} · {}{}", if l == "—" { ex.clone() } else { l }, ex, testnet)
                                    };
                                    rsx!( option { value: "{id}", "{label}" } )
                                }
                            }
                        }
                    }
                    if !current.is_empty() {
                        // One keyed wrapper so switching accounts remounts the
                        // whole group (Dioxus only honours `key` on the first
                        // node of a block), resetting each section's state.
                        SweepForAccount { key: "{current}", lang, account_id: current.clone() }
                    }
                }
            }
        } }
    }
}

/// Render a JSON map ({"USDT":"500"}) back into the `ASSET=amount` textarea form.
fn map_to_lines(v: &Value) -> String {
    v.as_object()
        .map(|m| {
            m.iter()
                .map(|(k, val)| format!("{k}={}", value_text(val)))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// Parse an `ASSET=amount` block (newline/comma separated) into a JSON object,
/// keeping only entries with a finite numeric value. Keys upper-cased.
fn parse_reserves(raw: &str) -> Value {
    let mut map = serde_json::Map::new();
    for line in raw.split(['\n', ',']) {
        let mut parts = line.splitn(2, '=');
        let key = parts.next().unwrap_or("").trim().to_uppercase();
        let val = parts.next().unwrap_or("").trim();
        if !key.is_empty() && !val.is_empty() && val.parse::<f64>().is_ok() {
            map.insert(key, Value::from(val.to_string()));
        }
    }
    Value::Object(map)
}

/// Parse a comma/newline ticker list into an upper-cased JSON string array.
fn parse_asset_list(raw: &str) -> Value {
    let list: Vec<Value> = raw
        .split(['\n', ','])
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .map(Value::from)
        .collect();
    Value::Array(list)
}

/// Read a comma-joined string array field into the excluded-assets text input.
fn arr_to_csv(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// The per-account auto-sweep group: settings editor, manual conversion, and
/// the conversion ledger. Rendered under a single `key` so changing the account
/// remounts all three and clears their internal state.
#[component]
fn SweepForAccount(lang: Language, account_id: String) -> Element {
    rsx! {
        SweepSettings { lang, account_id: account_id.clone() }
        ManualConvert { lang, account_id: account_id.clone() }
        ConversionsHistory { lang, account_id: account_id.clone() }
    }
}

#[component]
fn SweepSettings(lang: Language, account_id: String) -> Element {
    let acct = account_id.clone();
    let settings = use_resource(move || {
        let acct = acct.clone();
        async move { fetch(&format!("/api/arbitrage/api/v1/auto-sweep/{acct}")).await }
    });

    // Form fields seeded once the settings resolve. We seed lazily inside the
    // render via a one-shot guard so the inputs stay editable thereafter.
    let mut seeded = use_signal(|| false);
    let mut enabled = use_signal(|| false);
    let mut target_stable = use_signal(|| "USDT".to_string());
    let mut threshold = use_signal(String::new);
    let mut min_notional = use_signal(String::new);
    let mut excluded = use_signal(String::new);
    let mut reserves = use_signal(String::new);
    let mut min_sell_prices = use_signal(String::new);
    let mut safety_bps = use_signal(String::new);
    let mut taker_override = use_signal(String::new);
    let mut interval_secs = use_signal(|| "300".to_string());
    let mut hold_age_secs = use_signal(|| "0".to_string());
    let mut convert_style = use_signal(|| "market".to_string());
    let mut maker_ttl = use_signal(|| "5".to_string());

    let mut saving = use_signal(|| false);
    let mut msg = use_signal(|| None::<(bool, String)>);

    // Seed the form from the fetched settings exactly once, when they resolve.
    use_effect(move || {
        if seeded() {
            return;
        }
        if let Some(Some(s)) = settings.read().as_ref() {
            enabled.set(bool_field(s, "enabled"));
            target_stable.set({
                let t = str_field(s, "target_stable");
                if t == "—" || t.is_empty() { "USDT".to_string() } else { t }
            });
            threshold.set(plain_str(s, "threshold_usd"));
            min_notional.set(plain_str(s, "min_notional_usd"));
            excluded.set(arr_to_csv(s, "excluded_assets"));
            reserves.set(s.get("min_reserves").map(map_to_lines).unwrap_or_default());
            min_sell_prices.set(s.get("min_sell_prices").map(map_to_lines).unwrap_or_default());
            safety_bps.set(plain_str(s, "breakeven_safety_bps"));
            taker_override.set(plain_str(s, "taker_fee_bps_override"));
            interval_secs.set(int_str(s, "sweep_interval_secs", 300));
            hold_age_secs.set(int_str(s, "min_hold_age_secs", 0));
            convert_style.set({
                let c = str_field(s, "convert_style");
                if c == "—" || c.is_empty() { "market".to_string() } else { c }
            });
            maker_ttl.set(int_str(s, "maker_ttl_secs", 5));
            seeded.set(true);
        }
    });

    let acct_for_save = account_id.clone();
    let save = move |_| {
        let mut body = serde_json::Map::new();
        body.insert("enabled".into(), Value::from(enabled()));
        body.insert("target_stable".into(), Value::from(target_stable()));
        if let Some(n) = jdec(&threshold()) { body.insert("threshold_usd".into(), n); }
        if let Some(n) = jdec(&min_notional()) { body.insert("min_notional_usd".into(), n); }
        body.insert("excluded_assets".into(), parse_asset_list(&excluded()));
        body.insert("min_reserves".into(), parse_reserves(&reserves()));
        body.insert("min_sell_prices".into(), parse_reserves(&min_sell_prices()));
        if let Some(n) = jdec(&safety_bps()) { body.insert("breakeven_safety_bps".into(), n); }
        // Empty override → negative sentinel clears it back to the venue default.
        let override_val = match jdec(&taker_override()) {
            Some(v) => v,
            None => Value::from(-1),
        };
        body.insert("taker_fee_bps_override".into(), override_val);
        body.insert("sweep_interval_secs".into(), jint(&interval_secs()).unwrap_or(Value::from(300)));
        body.insert("min_hold_age_secs".into(), jint(&hold_age_secs()).unwrap_or(Value::from(0)));
        body.insert("convert_style".into(), Value::from(convert_style()));
        body.insert("maker_ttl_secs".into(), jint(&maker_ttl()).unwrap_or(Value::from(5)));
        let payload = Value::Object(body).to_string();
        let path = format!("/api/arbitrage/api/v1/auto-sweep/{acct_for_save}");

        saving.set(true);
        msg.set(None);
        spawn(async move {
            match send_json("PUT", &path, payload).await {
                Ok(_) => {
                    saving.set(false);
                    msg.set(Some((true, t(lang, "arbitrage.sweep.saved").to_string())));
                }
                Err(e) => {
                    saving.set(false);
                    msg.set(Some((false, format!("{}: {e}", t(lang, "arbitrage.sweep.savefailed")))));
                }
            }
        });
    };

    let is_maker = convert_style() == "maker";

    rsx! {
        div { class: "arb-form",
            h3 { class: "arb-section-h", { t(lang, "arbitrage.sweep.settings.title") } }
            p { class: "arb-sub", { t(lang, "arbitrage.sweep.settings.hint") } }

            { match settings.read().as_ref() {
                None => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.sweep.loading") } } ),
                Some(None) => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } } ),
                Some(Some(_)) => rsx! {
                    div { class: "arb-field",
                        label {
                            input {
                                r#type: "checkbox",
                                checked: enabled(),
                                oninput: move |e| enabled.set(e.checked()),
                            }
                            { t(lang, "arbitrage.sweep.enable") }
                        }
                    }

                    div { class: "arb-form-grid",
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.target") } }
                            select {
                                value: "{target_stable}",
                                onchange: move |e| target_stable.set(e.value()),
                                for s in SWEEP_TARGET_STABLES.iter().copied() {
                                    option { value: "{s}", "{s}" }
                                }
                            }
                            span { class: "hint", { t(lang, "arbitrage.sweep.target.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.threshold") } }
                            input { r#type: "number", value: "{threshold}", placeholder: "25", oninput: move |e| threshold.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.threshold.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.minnotional") } }
                            input { r#type: "number", value: "{min_notional}", placeholder: "10", oninput: move |e| min_notional.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.minnotional.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.excluded") } }
                            input { value: "{excluded}", placeholder: "BTC, ETH", oninput: move |e| excluded.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.excluded.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.safety") } }
                            input { r#type: "number", value: "{safety_bps}", placeholder: "0", oninput: move |e| safety_bps.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.safety.hint") } }
                        }
                    }

                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.sweep.reserves") } }
                        textarea { rows: "3", value: "{reserves}", placeholder: "USDT=500\nETH=0.1", oninput: move |e| reserves.set(e.value()) }
                        span { class: "hint", { t(lang, "arbitrage.sweep.reserves.hint") } }
                    }
                    div { class: "arb-field",
                        label { { t(lang, "arbitrage.sweep.floors") } }
                        textarea { rows: "3", value: "{min_sell_prices}", placeholder: "SOL=140\nMATIC=0.6", oninput: move |e| min_sell_prices.set(e.value()) }
                        span { class: "hint", { t(lang, "arbitrage.sweep.floors.hint") } }
                    }

                    div { class: "arb-form-grid",
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.takeroverride") } }
                            input { r#type: "number", value: "{taker_override}", placeholder: "default", oninput: move |e| taker_override.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.takeroverride.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.interval") } }
                            input { r#type: "number", value: "{interval_secs}", placeholder: "300", oninput: move |e| interval_secs.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.interval.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.holdage") } }
                            input { r#type: "number", value: "{hold_age_secs}", placeholder: "0", oninput: move |e| hold_age_secs.set(e.value()) }
                            span { class: "hint", { t(lang, "arbitrage.sweep.holdage.hint") } }
                        }
                        div { class: "arb-field",
                            label { { t(lang, "arbitrage.sweep.style") } }
                            select {
                                value: "{convert_style}",
                                onchange: move |e| convert_style.set(e.value()),
                                option { value: "market", { t(lang, "arbitrage.sweep.style.market") } }
                                option { value: "maker", { t(lang, "arbitrage.sweep.style.maker") } }
                            }
                            span { class: "hint", { t(lang, "arbitrage.sweep.style.hint") } }
                        }
                        if is_maker {
                            div { class: "arb-field",
                                label { { t(lang, "arbitrage.sweep.makerttl") } }
                                input { r#type: "number", value: "{maker_ttl}", placeholder: "5", oninput: move |e| maker_ttl.set(e.value()) }
                                span { class: "hint", { t(lang, "arbitrage.sweep.makerttl.hint") } }
                            }
                        }
                    }

                    div { class: "arb-form-actions",
                        button { class: "arb-btn", disabled: saving(), onclick: save,
                            if saving() { { t(lang, "arbitrage.sweep.saving") } } else { { t(lang, "arbitrage.sweep.save") } }
                        }
                        if let Some((ok, text)) = msg() {
                            span { class: if ok { "arb-form-msg ok" } else { "arb-form-msg err" }, "{text}" }
                        }
                    }
                },
            } }
        }
    }
}

#[component]
fn ManualConvert(lang: Language, account_id: String) -> Element {
    let mut from_asset = use_signal(String::new);
    let mut amount = use_signal(String::new);
    let mut target = use_signal(|| "USDT".to_string());
    let mut submitting = use_signal(|| false);
    // (tone, text, can_force)
    let mut message = use_signal(|| None::<(String, String, bool)>);

    let acct = account_id.clone();
    let submit = move |force: bool| {
        let acct = acct.clone();
        let body = serde_json::json!({
            "account_id": acct,
            "from_asset": from_asset(),
            "amount": jdec(&amount()).unwrap_or(Value::from(0)),
            "target_stable": target(),
            "force": force,
        })
        .to_string();
        submitting.set(true);
        message.set(None);
        spawn(async move {
            match post_json("/api/arbitrage/api/v1/convert", body).await {
                Ok(v) => {
                    submitting.set(false);
                    let status = str_field(&v, "status");
                    let reason = v.get("failure_reason").and_then(|r| r.as_str()).unwrap_or("").to_string();
                    if status == "success" {
                        let id = str_field(&v, "conversion_id");
                        message.set(Some(("good".into(), format!("{} #{id}", t(lang, "arbitrage.sweep.convert.ok")), false)));
                        from_asset.set(String::new());
                        amount.set(String::new());
                    } else if status == "skipped" {
                        let can_force = reason.contains("break-even") || reason.contains("no cost basis");
                        let text = if reason.is_empty() { t(lang, "arbitrage.sweep.convert.skipped").to_string() } else { reason };
                        message.set(Some(("warn".into(), text, can_force)));
                    } else {
                        let text = if reason.is_empty() { t(lang, "arbitrage.sweep.convert.failed").to_string() } else { reason };
                        message.set(Some(("bad".into(), text, false)));
                    }
                }
                Err(e) => {
                    submitting.set(false);
                    message.set(Some(("bad".into(), e, false)));
                }
            }
        });
    };

    let mut submit_normal = submit.clone();
    let mut submit_force = submit.clone();
    let can_submit = !from_asset().trim().is_empty()
        && amount().trim().parse::<f64>().map(|n| n > 0.0).unwrap_or(false)
        && !submitting();

    rsx! {
        div { class: "arb-form",
            h3 { class: "arb-section-h", { t(lang, "arbitrage.sweep.manual.title") } }
            p { class: "arb-sub", { t(lang, "arbitrage.sweep.manual.hint") } }
            div { class: "arb-form-grid",
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.sweep.manual.from") } }
                    input { value: "{from_asset}", placeholder: "SOL", oninput: move |e| from_asset.set(e.value().to_uppercase()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.sweep.manual.amount") } }
                    input { r#type: "number", value: "{amount}", placeholder: "1.5", oninput: move |e| amount.set(e.value()) }
                }
                div { class: "arb-field",
                    label { { t(lang, "arbitrage.sweep.manual.into") } }
                    select {
                        value: "{target}",
                        onchange: move |e| target.set(e.value()),
                        for s in SWEEP_TARGET_STABLES.iter().copied() {
                            option { value: "{s}", "{s}" }
                        }
                    }
                }
            }
            div { class: "arb-form-actions",
                button {
                    class: "arb-btn",
                    disabled: !can_submit,
                    onclick: move |_| submit_normal(false),
                    if submitting() { { t(lang, "arbitrage.sweep.manual.converting") } } else { { t(lang, "arbitrage.sweep.manual.convert") } }
                }
                if let Some((tone, text, can_force)) = message() {
                    span {
                        class: match tone.as_str() {
                            "good" => "arb-form-msg ok",
                            "warn" => "arb-form-msg warn",
                            _ => "arb-form-msg err",
                        },
                        "{text}"
                    }
                    if can_force {
                        button {
                            class: "arb-btn ghost",
                            disabled: submitting(),
                            onclick: move |_| submit_force(true),
                            { t(lang, "arbitrage.sweep.manual.anyway") }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ConversionsHistory(lang: Language, account_id: String) -> Element {
    let mut rows = use_signal(Vec::<Value>::new);
    let mut cursor = use_signal(|| None::<i64>);
    let mut loading = use_signal(|| false);
    let mut reached_end = use_signal(|| false);

    let acct = account_id.clone();
    // Initial load on mount (and whenever the account key remounts this).
    use_effect(move || {
        let acct = acct.clone();
        rows.set(Vec::new());
        cursor.set(None);
        reached_end.set(false);
        loading.set(true);
        spawn(async move {
            let page = fetch_conversions(&acct, None).await;
            apply_conversions_page(page, true, rows, cursor, reached_end);
            loading.set(false);
        });
    });

    let current_rows = rows();
    let is_loading = loading();
    let at_end = reached_end();
    let has_more = cursor().is_some() && !at_end;
    let acct_more = account_id.clone();

    rsx! {
        div {
            h3 { class: "arb-section-h", { t(lang, "arbitrage.sweep.history.title") } }
            if current_rows.is_empty() {
                if is_loading {
                    div { class: "arb-empty", { t(lang, "arbitrage.sweep.history.loading") } }
                } else {
                    div { class: "arb-empty", { t(lang, "arbitrage.sweep.history.empty") } }
                }
            } else {
                table { class: "arb-table",
                    thead { tr {
                        th { { t(lang, "arbitrage.sweep.history.when") } }
                        th { { t(lang, "arbitrage.sweep.history.route") } }
                        th { class: "arb-num", { t(lang, "arbitrage.sweep.history.requested") } }
                        th { class: "arb-num", { t(lang, "arbitrage.sweep.history.executed") } }
                        th { { t(lang, "arbitrage.sweep.history.source") } }
                        th { { t(lang, "arbitrage.trades.col.status") } }
                    } }
                    tbody {
                        for r in current_rows.iter().cloned() {
                            tr {
                                td { { fmt_time(&str_field(&r, "recorded_at")) } }
                                td { { str_field(&r, "from_asset") } " → " { str_field(&r, "to_asset") } }
                                td { class: "arb-num", { str_field(&r, "requested_amount") } }
                                td { class: "arb-num", { r.get("executed_amount").filter(|v| !v.is_null()).map(value_text).unwrap_or_else(|| "—".into()) } }
                                td { { let s = str_field(&r, "source"); if s == "auto_sweep" { "auto".to_string() } else { s } } }
                                td {
                                    span {
                                        class: match str_field(&r, "status").as_str() {
                                            "success" => "arb-pill",
                                            "failed" => "arb-pill warn",
                                            _ => "arb-pill warn",
                                        },
                                        { str_field(&r, "status") }
                                    }
                                }
                            }
                        }
                    }
                }
                if has_more {
                    button {
                        class: "arb-loadmore",
                        disabled: is_loading,
                        onclick: move |_| {
                            if loading() { return; }
                            let acct = acct_more.clone();
                            let before = cursor();
                            loading.set(true);
                            spawn(async move {
                                let page = fetch_conversions(&acct, before).await;
                                apply_conversions_page(page, false, rows, cursor, reached_end);
                                loading.set(false);
                            });
                        },
                        if is_loading { { t(lang, "arbitrage.loadingshort") } } else { { t(lang, "arbitrage.loadmore") } }
                    }
                } else {
                    div { class: "arb-note", { t(lang, "arbitrage.sweep.history.end") } }
                }
            }
        }
    }
}

/// Fetch one page of the conversion ledger for an account, threading the cursor.
async fn fetch_conversions(account_id: &str, before: Option<i64>) -> Option<Value> {
    let mut path = format!(
        "/api/arbitrage/api/v1/conversions?accountId={account_id}&limit={CONVERSIONS_PAGE_LIMIT}"
    );
    if let Some(c) = before {
        path.push_str("&before=");
        path.push_str(&c.to_string());
    }
    fetch(&path).await
}

/// Merge a conversions page into the accumulating row list (mirrors the trades
/// pager). A short page, null cursor, or unreachable service ends pagination.
/// Append `incoming` page rows onto `dst`, skipping any whose primary `id_key`
/// is already present. Keyset pagination can re-return boundary rows if a
/// backend's ORDER BY and cursor column disagree; deduping by id before these
/// rows get summed for realized P&L means a duplicate can never be counted
/// twice — a defensive backstop even if some backend still overlaps pages.
fn extend_dedup_by_id(dst: &mut Vec<Value>, incoming: Vec<Value>, id_key: &str) {
    let mut seen: std::collections::HashSet<i64> = dst
        .iter()
        .filter_map(|r| r.get(id_key).and_then(|v| v.as_i64()))
        .collect();
    for row in incoming {
        match row.get(id_key).and_then(|v| v.as_i64()) {
            // Already seen on an earlier page — drop it so it isn't summed twice.
            Some(id) if !seen.insert(id) => {}
            _ => dst.push(row),
        }
    }
}

fn apply_conversions_page(
    page: Option<Value>,
    reset: bool,
    mut rows: Signal<Vec<Value>>,
    mut cursor: Signal<Option<i64>>,
    mut reached_end: Signal<bool>,
) {
    let Some(page) = page else {
        reached_end.set(true);
        return;
    };
    let incoming = array_at(&page, "conversions");
    let next = page.get("next_cursor").and_then(|v| v.as_i64());
    let short_page = incoming.len() < CONVERSIONS_PAGE_LIMIT as usize;
    if reset {
        rows.set(incoming);
    } else {
        let mut current = rows();
        extend_dedup_by_id(&mut current, incoming, "conversion_id");
        rows.set(current);
    }
    cursor.set(next);
    if next.is_none() || short_page {
        reached_end.set(true);
    }
}

/// The status-filter chips shown above the trade table, in display order.
///
/// `value` is the EXACT lowercase status string the bot persists; it is passed
/// straight through as the `status` query param the backend chain threads to
/// the Rust `/api/v1/trades` `TradeFilter.status` (`AND status = $n`). The
/// "All" chip uses an empty value, which we map to *no* `status` param.
///
/// Buy hedge / Sell hedge are TWO separate chips — the backend filter is a
/// single exact match, so there is no combined "Hedged" chip. No counts on the
/// chips (they'd mislead under cursor pagination).
/// Tuple: (status query value, i18n key for the chip label).
const TRADE_STATUS_FILTERS: &[(&str, &str)] = &[
    ("", "arbitrage.filter.all"),
    ("success", "arbitrage.filter.success"),
    ("skipped", "arbitrage.filter.skipped"),
    ("buy_only_held", "arbitrage.filter.held"),
    ("buy_only_hedged", "arbitrage.filter.buyhedge"),
    ("sell_only_hedged", "arbitrage.filter.sellhedge"),
    ("failed", "arbitrage.filter.failed"),
];

/// How many trades a page pulls. Matches the source dashboard's page size and
/// is also the "is there more?" probe: a short page means we hit the end.
const TRADES_PAGE_LIMIT: u64 = 50;

#[component]
fn HistoryTab(lang: Language) -> Element {
    // Active status filter (the chip's exact lowercase value; "" = All).
    let mut status_filter = use_signal(String::new);
    // Accumulated rows across pages, the cursor for the next page, and the
    // loading / reached-end flags. Mirrors the source `load()` state machine.
    let mut rows = use_signal(Vec::<Value>::new);
    let mut cursor = use_signal(|| None::<i64>);
    let mut loading = use_signal(|| false);
    let mut reached_end = use_signal(|| false);
    // Bumped to force the initial-load effect to re-run when the filter
    // changes; the effect resets the list and fetches page one.
    let reset_token = use_signal(|| 0u32);
    // The trade whose full calculation breakdown is open in the detail modal.
    let mut selected = use_signal(|| None::<Value>);

    // Everything on this tab is the focused bot's: its ledger, holds,
    // near-misses and log.
    let ctx = use_context::<ArbCtx>();
    let profile_sel = ctx.selected;
    let bot_name = workspace::find_profile(&ctx, &profile_sel())
        .map(|p| str_field(&p, "name"))
        .unwrap_or_default();

    // Live snapshot — its current bids let us mark-to-market still-held lots
    // (status `buy_only_held`), whose realized P&L isn't booked yet. Absent /
    // unreachable → held rows simply show "—" in the P&L column.
    let state = use_resource(move || {
        let profile = profile_sel();
        async move { fetch(&workspace::scoped(workspace::STATE_PATH, &profile)).await }
    });
    let bid_map = state
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(quote_bid_map)
        .unwrap_or_default();

    // Currently-held inventory, from the SAME live snapshot as `bid_map`. This
    // is the authoritative "positions open right now" source — the trades
    // ledger is append-only, so a `buy_only_held` row is never mutated when the
    // lot is later resold and can't be filtered down to still-open holds.
    // Rendered as its own panel below the ledger so History doubles as a
    // standing-exposure view, not just the executed record.
    let held = state
        .read()
        .as_ref()
        .and_then(|o| o.as_ref())
        .map(|v| array_at(v, "held_positions"))
        .unwrap_or_default();

    // Reset + load page one whenever the active filter changes. Server-side
    // filtering: the new status value is sent as the `status` query param.
    use_effect(move || {
        let status = status_filter();
        let profile = profile_sel();
        let _ = reset_token(); // subscribe so a manual bump also re-runs
        rows.set(Vec::new());
        cursor.set(None);
        reached_end.set(false);
        loading.set(true);
        spawn(async move {
            let page = fetch_trades(&status, None, &profile).await;
            apply_trades_page(page, true, rows, cursor, reached_end);
            loading.set(false);
        });
    });

    let active = status_filter();
    let active_label_key = TRADE_STATUS_FILTERS
        .iter()
        .find(|(value, _)| *value == active.as_str())
        .map(|(_, key)| *key)
        .unwrap_or("arbitrage.filter.all");
    let active_label = t(lang, active_label_key);
    let current_rows = rows();
    let is_loading = loading();
    let at_end = reached_end();
    let has_more = cursor().is_some() && !at_end;

    let snapshot = state.read().as_ref().and_then(|o| o.clone()).unwrap_or(Value::Null);
    let near_misses = array_at(&snapshot, "near_misses");
    let logs = array_at(&snapshot, "logs");
    let opportunities = array_at(&snapshot, "opportunities");
    // Simple mode keeps the outcome columns and the plain-language line;
    // quantity and the edge decomposition are a click away in the modal.
    let advanced = (ctx.advanced)();
    let cols = if advanced { "8" } else { "5" };

    rsx! {
        h3 { class: "arb-section-h", style: "margin-top: 0;", { t(lang, "arbitrage.trades.title") } }

        // Status-filter chips — isolate a single execution status server-side.
        div { class: "arb-filters",
            for (value, key) in TRADE_STATUS_FILTERS.iter().copied() {
                button {
                    class: if active == value { "arb-filter active" } else { "arb-filter" },
                    onclick: move |_| status_filter.set(value.to_string()),
                    { t(lang, key) }
                }
            }
        }

        if current_rows.is_empty() {
            if is_loading {
                div { class: "arb-empty", { t(lang, "arbitrage.trades.loading") } }
            } else if active.is_empty() {
                div { class: "arb-empty", { t(lang, "arbitrage.trades.empty") } }
            } else {
                div { class: "arb-empty", { format!("{} {} {}", t(lang, "arbitrage.trades.emptyfilter.prefix"), active_label, t(lang, "arbitrage.trades.emptyfilter.suffix")) } }
            }
        } else {
            // Same columns + per-trade narrative row as the source History tab.
            div { class: "arb-table-wrap",
            table { class: "arb-table arb-history",
                thead { tr {
                    th { { t(lang, "arbitrage.trades.col.when") } }
                    th { { t(lang, "arbitrage.trades.col.symbol") } }
                    th { { t(lang, "arbitrage.trades.col.route") } }
                    if advanced {
                        th { class: "arb-num", { t(lang, "arbitrage.trades.col.qty") } }
                        th { class: "arb-num", { t(lang, "arbitrage.trades.col.expedge") } }
                        th { class: "arb-num", { t(lang, "arbitrage.trades.col.realedge") } }
                    }
                    th { class: "arb-num", { t(lang, "arbitrage.trades.col.pnl") } }
                    th { { t(lang, "arbitrage.trades.col.status") } }
                } }
                tbody {
                    for row in current_rows.iter().cloned() {
                        {
                            let status = str_field(&row, "status");
                            let held = status == "buy_only_held";
                            // Held lots aren't booked yet → mark-to-market off the
                            // live bid; a trailing "*" flags the unrealized figure.
                            let (pnl_text, pnl_tone) = if held {
                                match held_mtm(&row, &bid_map) {
                                    Some(p) => {
                                        let (txt, tone) = pnl_label(Some(p), &quote_ccy(&str_field(&row, "symbol")));
                                        (format!("{txt}*"), tone)
                                    }
                                    None => ("—".to_string(), "flat"),
                                }
                            } else {
                                pnl_label(trade_pnl(&row), &quote_ccy(&str_field(&row, "symbol")))
                            };
                            let real_tone = match num_opt(&row, "realized_edge_bps") {
                                Some(v) if v > 0.0 => "arb-num pos",
                                Some(v) if v < 0.0 => "arb-num neg",
                                _ => "arb-num",
                            };
                            let from_hold = from_hold(&row);
                            let row_for_modal = row.clone();
                            rsx! {
                                tr {
                                    class: "arb-history-main arb-row-click",
                                    onclick: move |_| selected.set(Some(row_for_modal.clone())),
                                    td { { fmt_datetime(&str_field(&row, "recorded_at")) } }
                                    td { { str_field(&row, "symbol") } }
                                    td { { str_field(&row, "buy_exchange") } " → " { str_field(&row, "sell_exchange") } }
                                    if advanced {
                                        td { class: "arb-num", { format_quantity(num_opt(&row, "quantity")) } }
                                        td { class: "arb-num", { format_bps_as_percent(num_opt(&row, "expected_edge_bps")) } }
                                        td { class: "{real_tone}", { format_bps_as_percent(num_opt(&row, "realized_edge_bps")) } }
                                    }
                                    td { class: "arb-num {pnl_tone}", "{pnl_text}" }
                                    td {
                                        span {
                                            class: status_badge_class(&status),
                                            { status_badge_label(lang, &status, from_hold) }
                                        }
                                    }
                                }
                                tr { class: "arb-history-note",
                                    td { colspan: cols,
                                        span { class: "what", { t(lang, "arbitrage.trades.what") } }
                                        " "
                                        span { class: "phrase", { describe_trade_phrase(lang, &row) } }
                                        " "
                                        span { class: "arb-seecalc", { t(lang, "arbitrage.trades.seecalc") } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            }
            p { class: "arb-mtm-legend", { t(lang, "arbitrage.trades.mtm_legend") } }

            // "Load more" keeps the active filter (it reuses `status_filter`)
            // and threads the cursor so pagination composes with filtering.
            if has_more {
                button {
                    class: "arb-loadmore",
                    disabled: is_loading,
                    onclick: move |_| {
                        if loading() { return; }
                        let status = status_filter();
                        let before = cursor();
                        let profile = profile_sel();
                        loading.set(true);
                        spawn(async move {
                            let page = fetch_trades(&status, before, &profile).await;
                            apply_trades_page(page, false, rows, cursor, reached_end);
                            loading.set(false);
                        });
                    },
                    if is_loading { { t(lang, "arbitrage.loadingshort") } } else { { t(lang, "arbitrage.loadmore") } }
                }
            } else if !current_rows.is_empty() {
                div { class: "arb-note", { t(lang, "arbitrage.trades.endofhistory") } }
            }
        }

        // Held positions — every lot the bot is currently sitting on, from the
        // same live snapshot that marks-to-market the ledger above. Adds a
        // summary line and an explicit empty state so History is a complete
        // standing-exposure view, not just the executed record.
        h3 { class: "arb-section-h", { t(lang, "arbitrage.trades.held.title") } }
        p { class: "arb-sub", { t(lang, "arbitrage.trades.held.subtitle") } }
        if held.is_empty() {
            div { class: "arb-empty", { t(lang, "arbitrage.trades.held.empty") } }
        } else {
            {
                // Summary: open count, locked notional (Σ qty×buy price), and
                // cumulative unrealized P&L across lots that have a live bid.
                let count = held.len();
                let mut locked = 0.0_f64;
                let mut unrealized = 0.0_f64;
                let mut have_unrealized = false;
                for h in held.iter() {
                    if let (Some(q), Some(b)) =
                        (num_opt(h, "quantity"), num_opt(h, "buy_executed_price"))
                    {
                        locked += q * b;
                    }
                    if let Some(p) = num_opt(h, "unrealized_pnl_quote") {
                        unrealized += p;
                        have_unrealized = true;
                    }
                }
                let summary = if have_unrealized {
                    let sign = if unrealized >= 0.0 { "+" } else { "−" };
                    format!(
                        "{} {} · {} ${:.2} · {} {}${:.2}",
                        count,
                        t(lang, "arbitrage.trades.held.open"),
                        t(lang, "arbitrage.trades.held.locked"),
                        locked,
                        t(lang, "arbitrage.trades.held.unrealized"),
                        sign,
                        unrealized.abs(),
                    )
                } else {
                    format!(
                        "{} {} · {} ${:.2}",
                        count,
                        t(lang, "arbitrage.trades.held.open"),
                        t(lang, "arbitrage.trades.held.locked"),
                        locked,
                    )
                };
                rsx! {
                    p { class: "arb-sub arb-held-summary", { summary } }
                    { held_positions_grid(lang, &held) }
                }
            }
        }

        // Why the bot didn't trade, what it said, and what it saw.
        if advanced {
            workspace::NearMissPanel { lang, rows: near_misses }
            workspace::ActivityLog { lang, logs, bot_name: bot_name.clone() }
            { workspace::detected_opportunities(lang, &opportunities, &bot_name) }
        }
        AdvancedHint { lang, text: t(lang, "arbitrage.mode.hint_history").to_string() }

        // Per-trade calculation breakdown — opens when a row is clicked.
        if let Some(row) = selected() {
            { trade_detail_modal(lang, &row, &bid_map, move |_| selected.set(None)) }
        }
    }
}

/// Full per-trade calculation breakdown shown in a modal: amount, the four
/// prices + slippage, the edge/fee decomposition, realized (or mark-to-market)
/// P&L with a verdict, the plain-language decision, and the reference IDs. A
/// faithful port of the standalone dashboard's trade-detail dialog.
fn trade_detail_modal(
    lang: Language,
    row: &Value,
    bids: &std::collections::HashMap<String, f64>,
    on_close: impl FnMut(MouseEvent) + Clone + 'static,
) -> Element {
    let symbol = str_field(row, "symbol");
    let quote = quote_ccy(&symbol);
    let status = str_field(row, "status");
    let held = status == "buy_only_held";

    let qty = num_opt(row, "quantity");
    let buy_det = num_opt(row, "buy_price");
    let sell_det = num_opt(row, "sell_price");
    let buy_fill = num_opt(row, "buy_executed_price");
    let sell_fill = num_opt(row, "sell_executed_price");
    let buy_fee = meta_num(row, "buy_fee_bps");
    let sell_fee = meta_num(row, "sell_fee_bps");

    // Gross spread at detection (bps) and the total fee drag.
    let gross_bps = match (buy_det, sell_det) {
        (Some(b), Some(s)) if b > 0.0 => Some((s - b) / b * 10_000.0),
        _ => None,
    };
    let total_fee = match (buy_fee, sell_fee) {
        (Some(b), Some(s)) => Some(b + s),
        _ => None,
    };
    let notional_det = match (qty, buy_det) {
        (Some(q), Some(b)) => Some(q * b),
        _ => None,
    };
    let notional_fill = match (qty, buy_fill) {
        (Some(q), Some(b)) => Some(q * b),
        _ => None,
    };
    let buy_slip = match (buy_fill, buy_det) {
        (Some(f), Some(d)) => Some(f - d),
        _ => None,
    };
    let sell_slip = match (sell_fill, sell_det) {
        (Some(f), Some(d)) => Some(f - d),
        _ => None,
    };

    // Realized (or, for a still-held lot, mark-to-market) P&L + verdict.
    let pnl = if held { held_mtm(row, bids) } else { trade_pnl(row) };
    let (pnl_text, _pnl_tone) = pnl_label(pnl, &quote);
    let verdict_key = match pnl {
        Some(p) if p > 0.0 => "arbitrage.trades.detail.verdict.profit",
        Some(p) if p < 0.0 => "arbitrage.trades.detail.verdict.loss",
        Some(_) => "arbitrage.trades.detail.verdict.breakeven",
        None => "arbitrage.trades.detail.verdict.none",
    };

    let opp_id = row
        .get("opportunity_id")
        .filter(|v| !v.is_null())
        .map(value_text);

    let price = |v: Option<f64>| v.map(format_price).unwrap_or_else(|| "—".into());
    let bps = |v: Option<f64>| match v {
        Some(n) if n.is_finite() => format!("{n:+.2} bps"),
        _ => "—".to_string(),
    };

    rsx! {
        div {
            class: "arb-modal-overlay",
            onclick: on_close.clone(),
            div {
                class: "arb-modal",
                // Swallow clicks inside the panel so they don't close it.
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "arb-modal-head",
                    div {
                        h3 { "{symbol}" }
                        p { { str_field(row, "buy_exchange") } " → " { str_field(row, "sell_exchange") } " · " { fmt_datetime(&str_field(row, "recorded_at")) } }
                    }
                    button { class: "arb-modal-close", onclick: on_close, "✕" }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.amount") } }
                    { kv(t(lang, "arbitrage.trades.col.qty"), format_quantity(qty), "") }
                    { kv(t(lang, "arbitrage.trades.detail.notional_det"), money(notional_det, &quote), "") }
                    { kv(t(lang, "arbitrage.trades.detail.notional_fill"), money(notional_fill, &quote), "") }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.prices") } }
                    { kv(t(lang, "arbitrage.trades.detail.buy_det"), price(buy_det), "") }
                    { kv(t(lang, "arbitrage.trades.detail.sell_det"), price(sell_det), "") }
                    { kv(t(lang, "arbitrage.trades.detail.buy_fill"), price(buy_fill), "") }
                    { kv(t(lang, "arbitrage.trades.detail.sell_fill"), price(sell_fill), "") }
                    { kv(t(lang, "arbitrage.trades.detail.buy_slip"), price(buy_slip), "") }
                    { kv(t(lang, "arbitrage.trades.detail.sell_slip"), price(sell_slip), "") }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.edgefees") } }
                    { kv(t(lang, "arbitrage.trades.detail.gross"), bps(gross_bps), "") }
                    { kv(t(lang, "arbitrage.trades.detail.buyfee"), bps(buy_fee), "") }
                    { kv(t(lang, "arbitrage.trades.detail.sellfee"), bps(sell_fee), "") }
                    { kv(t(lang, "arbitrage.trades.detail.totalfee"), bps(total_fee), "") }
                    { kv(t(lang, "arbitrage.trades.col.expedge"), format_bps_as_percent(num_opt(row, "expected_edge_bps")), "") }
                    { kv(t(lang, "arbitrage.trades.col.realedge"), format_bps_as_percent(num_opt(row, "realized_edge_bps")), "") }
                    // Expected net edge is not gross − fees: the engine also
                    // subtracts gas and a slippage/volatility cushion (one leg's
                    // worth for a resting entry, two for a crossing one).
                    p { class: "arb-modal-phrase", { t(lang, "arbitrage.form.exp_edge_note") } }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.pnl") } }
                    { kv(if held { t(lang, "arbitrage.trades.detail.mtm") } else { t(lang, "arbitrage.trades.detail.realized") }, pnl_text, _pnl_tone) }
                    { kv(t(lang, "arbitrage.trades.detail.verdict"), t(lang, verdict_key).to_string(), "") }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.decision") } }
                    p { class: "arb-modal-phrase", { describe_trade_phrase(lang, row) } }
                }

                section { class: "arb-modal-section",
                    h4 { { t(lang, "arbitrage.trades.detail.reference") } }
                    { kv(t(lang, "arbitrage.trades.detail.tradeid"), str_field(row, "trade_id"), "") }
                    if let Some(oid) = opp_id {
                        { kv(t(lang, "arbitrage.trades.detail.oppid"), oid, "") }
                    }
                }
            }
        }
    }
}

/// One label/value row inside the trade-detail modal. `tone` is "pos"/"neg"/""
/// to tint the value.
fn kv(label: &str, value: String, tone: &str) -> Element {
    let cls = if tone.is_empty() {
        "arb-kv-v".to_string()
    } else {
        format!("arb-kv-v {tone}")
    };
    rsx! {
        div { class: "arb-kv",
            span { class: "arb-kv-k", "{label}" }
            span { class: "{cls}", "{value}" }
        }
    }
}

/// A signed money amount in the pair's quote currency; "—" when absent.
fn money(v: Option<f64>, quote: &str) -> String {
    match v {
        Some(n) if n.is_finite() => {
            let dp = if n.abs() >= 1.0 { 2 } else { 4 };
            let q = if quote.is_empty() { String::new() } else { format!(" {quote}") };
            format!("{:.*}{q}", dp, n)
        }
        _ => "—".to_string(),
    }
}

/// Build a `"{exchange}|{symbol}" → best_bid` map from a live `/state` snapshot,
/// used to mark-to-market still-held lots in the History tab.
fn quote_bid_map(state: &Value) -> std::collections::HashMap<String, f64> {
    let mut map = std::collections::HashMap::new();
    for q in array_at(state, "quotes") {
        let ex = str_field(&q, "exchange");
        let sym = str_field(&q, "symbol");
        if let Some(bid) = num_opt(&q, "best_bid") {
            if bid > 0.0 {
                map.insert(format!("{ex}|{sym}"), bid);
            }
        }
    }
    map
}

/// Mark-to-market P&L for a still-held lot: what it would net if sold right now
/// at the buy venue's current bid (fee-adjusted). `None` when the inputs or a
/// live bid are missing.
fn held_mtm(row: &Value, bids: &std::collections::HashMap<String, f64>) -> Option<f64> {
    let qty = num_opt(row, "quantity")?;
    let buy_exec = num_opt(row, "buy_executed_price")?;
    let buy_fee = meta_num(row, "buy_fee_bps")?;
    let sell_fee = meta_num(row, "sell_fee_bps").unwrap_or(buy_fee);
    let venue = str_field(row, "buy_exchange");
    let symbol = str_field(row, "symbol");
    let bid = *bids.get(&format!("{venue}|{symbol}"))?;
    let pnl = qty * (bid * (1.0 - sell_fee / 10_000.0) - buy_exec * (1.0 + buy_fee / 10_000.0));
    pnl.is_finite().then_some(pnl)
}

/// How many pages of trades the PnL breakdown walks back (cursor pagination,
/// no `since` on the endpoint). 200/page × 20 pages = up to 4,000 most-recent
/// trades — enough for the realized ledger without an unbounded crawl.
const BREAKDOWN_PAGE_LIMIT: u64 = 200;
const BREAKDOWN_MAX_PAGES: usize = 20;

/// Scope windows shared by every analytics section. Rolling windows off `now`
/// ("Today" = last 24h — avoids per-timezone midnight math). "all" = no cutoff.
/// Tuple: (scope value, i18n key for the toggle label).
const ANALYTICS_SCOPES: &[(&str, &str)] = &[
    ("today", "arbitrage.scope.today"),
    ("7d", "arbitrage.scope.7d"),
    ("30d", "arbitrage.scope.30d"),
    ("all", "arbitrage.scope.all"),
];

/// Assets treated as ≈ $1 when valuing free balances into deployed capital.
const USD_STABLES: &[&str] = &[
    "USDT", "USDC", "USD", "DAI", "FDUSD", "TUSD", "BUSD", "USDD", "USDP", "PYUSD",
];

/// Overview analytics panel: realized PnL breakdown by cause, a projected-return
/// estimate, and per-pair / per-exchange performance — all computed client-side
/// off ONE fetched trades ledger, filtered by the shared scope toggle.
///
/// `feed_variant` reorders the sections to mirror the source dashboard's Live
/// Feed layout (Performance → Risk & limits → PnL breakdown) and injects the
/// Risk & limits panel between the performance tables and the PnL breakdown.
/// Default (Overview) keeps PnL breakdown first, then the performance tables.
///
/// Bucketing ORDER MATTERS in the by-cause split: the hedge statuses are tested
/// FIRST, then `from_hold`, then everything else falls through to Arbitrage — so
/// a deferred resell (also `status == "success"`) isn't miscounted.
#[component]
fn PnlBreakdownPanel(lang: Language, #[props(default = false)] feed_variant: bool) -> Element {
    // Shared scope toggle for every section below.
    let mut scope = use_signal(|| "all".to_string());

    // In the Live Feed these figures are the focused bot's; on Overview they
    // stay account-wide.
    let ctx = try_use_context::<ArbCtx>();
    let scope_profile = move || -> String {
        if feed_variant {
            ctx.map(|c| (c.selected)()).unwrap_or_default()
        } else {
            String::new()
        }
    };

    // Walk the trades ledger back over a bounded number of pages on mount.
    let ledger = use_resource(move || {
        let profile = scope_profile();
        async move {
        let mut collected: Vec<Value> = Vec::new();
        let mut before: Option<i64> = None;
        let mut reachable = false;
        for _ in 0..BREAKDOWN_MAX_PAGES {
            let mut path = workspace::scoped(
                &format!("/api/arbitrage/api/v1/trades?limit={BREAKDOWN_PAGE_LIMIT}"),
                &profile,
            );
            if let Some(c) = before {
                path.push_str("&before=");
                path.push_str(&c.to_string());
            }
            let Some(page) = fetch(&path).await else { break };
            reachable = true;
            let incoming = array_at(&page, "trades");
            let next = page.get("next_cursor").and_then(|v| v.as_i64());
            let short = incoming.len() < BREAKDOWN_PAGE_LIMIT as usize;
            // Dedup by trade_id before these rows feed the realized-P&L sum, so a
            // boundary row re-returned across pages can never be counted twice.
            extend_dedup_by_id(&mut collected, incoming, "trade_id");
            before = next;
            if next.is_none() || short {
                break;
            }
        }
        if reachable {
            Some(collected)
        } else {
            None
        }
        }
    });

    // Live snapshot — only used for the projection denominator (deployed capital
    // = free balances valued in USD). Absent → projection degrades gracefully.
    let state = use_resource(move || {
        let profile = scope_profile();
        async move { fetch(&workspace::scoped(workspace::STATE_PATH, &profile)).await }
    });

    let ledger_read = ledger.read();
    let trades_all = match ledger_read.as_ref() {
        Some(Some(trades)) => trades,
        Some(None) => return rsx!(),
        None => return rsx!( div { class: "arb-empty", { t(lang, "arbitrage.pnl.loading") } } ),
    };

    // Filter the fetched ledger by the active scope window (client-side; the
    // endpoint has no `since`). "all" keeps everything.
    let active = scope();
    let now = now_ms();
    let window = scope_window_ms(&active);
    let trades: Vec<Value> = match window {
        Some(w) => trades_all
            .iter()
            .filter(|t| trade_ts_ms(t).map(|ts| now - ts <= w).unwrap_or(false))
            .cloned()
            .collect(),
        None => trades_all.clone(),
    };
    let scope_label_key = ANALYTICS_SCOPES
        .iter()
        .find(|(v, _)| *v == active.as_str())
        .map(|(_, k)| *k)
        .unwrap_or("arbitrage.scope.all");
    let scope_label = t(lang, scope_label_key);

    // One pass over the scoped ledger feeds every section.
    let breakdown = compute_breakdown(&trades);
    let state_read = state.read();
    let capital = state_read
        .as_ref()
        .and_then(|opt| opt.as_ref())
        .and_then(total_capital_usd);
    let estimate = compute_return_estimate(&trades, breakdown.realized, capital, now);
    let pair_perf = compute_pair_perf(&trades);
    let exchange_perf = compute_exchange_perf(&trades);

    // Pre-build the movable section fragments so the two layout variants below
    // can order them without duplicating the (verbose) table calls. Each is used
    // exactly once per branch, so the conditional move across the arms is fine.
    let perf_sections = rsx! {
        section { class: "arb-perf-section",
            { perf_table(
                lang,
                t(lang, "arbitrage.perf.bypair.title"),
                t(lang, "arbitrage.perf.bypair.caption"),
                &pair_perf,
                capital,
                t(lang, "arbitrage.perf.col.pair"),
            ) }
        }
        section { class: "arb-perf-section",
            { perf_table(
                lang,
                t(lang, "arbitrage.perf.byexchange.title"),
                t(lang, "arbitrage.perf.byexchange.caption"),
                &exchange_perf,
                capital,
                t(lang, "arbitrage.perf.col.exchange"),
            ) }
        }
    };
    // Simple mode: the one realized figure. The by-cause split, the
    // extrapolated return and the performance tables are analysis.
    let advanced = ctx.map(|c| (c.advanced)()).unwrap_or(true);
    let breakdown_section =
        render_breakdown_section(lang, &breakdown, &estimate, scope_label, capital, advanced);
    let perf_sections = if advanced { perf_sections } else { rsx!() };

    rsx! {
        // Shared scope toggle - labelled, since it windows every section below.
        div { class: "arb-scopebar",
            span { class: "arb-scopebar-k", { t(lang, "arbitrage.pnl.window") } }
            div { class: "arb-filters",
                for (value, key) in ANALYTICS_SCOPES.iter().copied() {
                    button {
                        class: if active == value { "arb-filter active" } else { "arb-filter" },
                        onclick: move |_| scope.set(value.to_string()),
                        { t(lang, key) }
                    }
                }
            }
        }

        if feed_variant {
            // Live Feed layout mirrors the source dashboard's account summary:
            // Performance → Risk & limits → PnL breakdown.
            { perf_sections }
            if advanced {
                crate::components::risk_management_panel::RiskManagementPanel { lang }
                crate::components::agon_risk_desk_panel::AgonRiskDeskPanel { lang }
            }
            { breakdown_section }
        } else {
            // Overview layout: PnL breakdown first, then the performance tables.
            { breakdown_section }
            { perf_sections }
        }
    }
}

/// By-cause subtotals of a scoped realized ledger. The four cause buckets sum
/// back to `realized` exactly (only non-zero-P&L rows are counted).
struct Breakdown {
    realized: f64,
    realized_count: u32,
    arb_usd: f64,
    arb_count: u32,
    hold_usd: f64,
    hold_count: u32,
    buy_hedge_usd: f64,
    buy_hedge_count: u32,
    sell_hedge_usd: f64,
    sell_hedge_count: u32,
}

fn compute_breakdown(trades: &[Value]) -> Breakdown {
    let mut b = Breakdown {
        realized: 0.0,
        realized_count: 0,
        arb_usd: 0.0,
        arb_count: 0,
        hold_usd: 0.0,
        hold_count: 0,
        buy_hedge_usd: 0.0,
        buy_hedge_count: 0,
        sell_hedge_usd: 0.0,
        sell_hedge_count: 0,
    };
    for trade in trades {
        // Only non-zero realized-P&L rows count, so the buckets sum to the
        // realized total exactly (matches the source's win/loss split).
        let Some(pnl) = trade_pnl(trade) else { continue };
        if pnl == 0.0 {
            continue;
        }
        b.realized += pnl;
        b.realized_count += 1;

        // ORDER MATTERS: hedge statuses first, then from-hold, then arbitrage.
        let status = str_field(trade, "status");
        if status == "buy_only_hedged" {
            b.buy_hedge_usd += pnl;
            b.buy_hedge_count += 1;
        } else if status == "sell_only_hedged" {
            b.sell_hedge_usd += pnl;
            b.sell_hedge_count += 1;
        } else if from_hold(trade) {
            b.hold_usd += pnl;
            b.hold_count += 1;
        } else {
            b.arb_usd += pnl;
            b.arb_count += 1;
        }
    }
    b
}

/// Render the PnL-breakdown section (composition + by-cause cards) with the
/// projected-return block appended inside it.
fn render_breakdown_section(
    lang: Language,
    b: &Breakdown,
    estimate: &Option<ReturnEstimate>,
    scope_label: &str,
    capital: Option<f64>,
    full: bool,
) -> Element {
    rsx! {
        h2 { class: "arb-section-h", { t(lang, "arbitrage.pnl.title") } }
        p { class: "arb-sub",
            { t(lang, "arbitrage.pnl.subtitle") }
        }

        div { class: "arb-stat-grid",
            { stat_card(lang, t(lang, "arbitrage.pnl.realized.label"), b.realized, Some(b.realized_count), t(lang, "arbitrage.pnl.realized.hint")) }
        }
        if full {
        div { class: "arb-stat-grid",
            { stat_card(lang, t(lang, "arbitrage.pnl.arbitrage.label"), b.arb_usd, Some(b.arb_count), t(lang, "arbitrage.pnl.arbitrage.hint")) }
            { stat_card(lang, t(lang, "arbitrage.pnl.holding.label"), b.hold_usd, Some(b.hold_count), t(lang, "arbitrage.pnl.holding.hint")) }
            { stat_card(lang, t(lang, "arbitrage.pnl.buyhedge.label"), b.buy_hedge_usd, Some(b.buy_hedge_count), t(lang, "arbitrage.pnl.buyhedge.hint")) }
            { stat_card(lang, t(lang, "arbitrage.pnl.sellhedge.label"), b.sell_hedge_usd, Some(b.sell_hedge_count), t(lang, "arbitrage.pnl.sellhedge.hint")) }
        }

        { render_projection(lang, estimate, scope_label, capital) }
        }
    }
}

/// Linear extrapolation of the window's realized net P&L to a daily / monthly /
/// yearly rate off current deployed capital. `None` when capital ≤ 0 or there
/// are no realized trades; the day/month/year cards show "—" under ~1h.
struct ReturnEstimate {
    period_pct: f64,
    daily_pct: Option<f64>,
    monthly_pct: Option<f64>,
    yearly_pct: Option<f64>,
    trades: u32,
    elapsed_days: f64,
}

fn compute_return_estimate(
    trades: &[Value],
    net_usd: f64,
    capital: Option<f64>,
    now: f64,
) -> Option<ReturnEstimate> {
    let capital = capital?;
    if capital <= 0.0 {
        return None;
    }
    // Count realized rows + find the earliest scored trade in the window.
    let mut count = 0u32;
    let mut earliest: Option<f64> = None;
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        count += 1;
        if let Some(ts) = trade_ts_ms(t) {
            earliest = Some(earliest.map_or(ts, |e| e.min(ts)));
        }
    }
    if count == 0 {
        return None;
    }
    let period_pct = net_usd / capital * 100.0;
    // Real accrual span = now − earliest scored trade (captures idle time too).
    let elapsed_days = match earliest {
        Some(e) if now > e => (now - e) / 86_400_000.0,
        _ => 0.0,
    };
    // Under ~1h of history the rate is meaningless — show the period only.
    let (daily, monthly, yearly) = if elapsed_days >= 1.0 / 24.0 {
        let d = period_pct / elapsed_days;
        (Some(d), Some(d * 30.0), Some(d * 365.0))
    } else {
        (None, None, None)
    };
    Some(ReturnEstimate {
        period_pct,
        daily_pct: daily,
        monthly_pct: monthly,
        yearly_pct: yearly,
        trades: count,
        elapsed_days,
    })
}

fn render_projection(
    lang: Language,
    estimate: &Option<ReturnEstimate>,
    scope_label: &str,
    capital: Option<f64>,
) -> Element {
    match estimate {
        Some(e) => {
            let basis = format!(
                "{} {} {} ≈{}. {}",
                t(lang, "arbitrage.projection.basis.prefix"),
                e.trades,
                t(lang, "arbitrage.projection.basis.mid"),
                format_span(lang, e.elapsed_days),
                t(lang, "arbitrage.projection.basis.suffix"),
            );
            rsx! {
                h3 { class: "arb-section-h", { t(lang, "arbitrage.projection.title") } }
                p { class: "arb-sub", "{basis}" }
                div { class: "arb-stat-grid",
                    { pct_card(lang, &format!("{} ({scope_label})", t(lang, "arbitrage.projection.return")), Some(e.period_pct), t(lang, "arbitrage.projection.return.hint")) }
                    { pct_card(lang, t(lang, "arbitrage.projection.perday"), e.daily_pct, t(lang, "arbitrage.projection.perday.hint")) }
                    { pct_card(lang, t(lang, "arbitrage.projection.permonth"), e.monthly_pct, t(lang, "arbitrage.projection.permonth.hint")) }
                    { pct_card(lang, t(lang, "arbitrage.projection.peryear"), e.yearly_pct, t(lang, "arbitrage.projection.peryear.hint")) }
                }
            }
        }
        None => {
            let reason = match capital {
                None => t(lang, "arbitrage.projection.reason.nobalances"),
                Some(c) if c <= 0.0 => t(lang, "arbitrage.projection.reason.zerocapital"),
                _ => t(lang, "arbitrage.projection.reason.notrades"),
            };
            let note = format!(
                "{} {}. {}",
                t(lang, "arbitrage.projection.unavailable.prefix"),
                reason,
                t(lang, "arbitrage.projection.unavailable.suffix"),
            );
            rsx! {
                h3 { class: "arb-section-h", { t(lang, "arbitrage.projection.title") } }
                p { class: "arb-note", "{note}" }
            }
        }
    }
}

/// One realized-performance group (a pair or a venue).
struct PerfRow {
    name: String,
    net_usd: f64,
    wins: u32,
    losses: u32,
    count: u32,
}

#[derive(Default)]
struct PerfAccum {
    net: f64,
    wins: u32,
    losses: u32,
    count: u32,
}

impl PerfAccum {
    fn add(&mut self, pnl: f64) {
        self.net += pnl;
        self.count += 1;
        if pnl > 0.0 {
            self.wins += 1;
        } else if pnl < 0.0 {
            self.losses += 1;
        }
    }
}

fn accum_to_rows(map: std::collections::HashMap<String, PerfAccum>) -> Vec<PerfRow> {
    let mut rows: Vec<PerfRow> = map
        .into_iter()
        .map(|(name, a)| PerfRow {
            name,
            net_usd: a.net,
            wins: a.wins,
            losses: a.losses,
            count: a.count,
        })
        .collect();
    // Worst-first so removal candidates surface at the top.
    rows.sort_by(|a, b| {
        a.net_usd
            .partial_cmp(&b.net_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows
}

/// Group the realized ledger by `symbol` — one bucket per pair so the nets
/// reconcile with the realized total.
fn compute_pair_perf(trades: &[Value]) -> Vec<PerfRow> {
    let mut map: std::collections::HashMap<String, PerfAccum> = std::collections::HashMap::new();
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        let symbol = str_field(t, "symbol");
        if symbol.is_empty() {
            continue;
        }
        map.entry(symbol).or_default().add(pnl);
    }
    accum_to_rows(map)
}

/// Group the realized ledger by venue, crediting each trade to BOTH its buy and
/// sell venue (participation attribution). A same-venue guard avoids counting
/// one exchange twice on a single trade — so the nets don't sum to the total.
fn compute_exchange_perf(trades: &[Value]) -> Vec<PerfRow> {
    let mut map: std::collections::HashMap<String, PerfAccum> = std::collections::HashMap::new();
    for t in trades {
        let Some(pnl) = trade_pnl(t) else { continue };
        if pnl == 0.0 {
            continue;
        }
        let buy = str_field(t, "buy_exchange");
        let sell = str_field(t, "sell_exchange");
        if !buy.is_empty() {
            map.entry(buy.clone()).or_default().add(pnl);
        }
        if !sell.is_empty() && sell != buy {
            map.entry(sell).or_default().add(pnl);
        }
    }
    accum_to_rows(map)
}

/// Render a performance table (pair or exchange). Net-negative rows are tinted
/// and tagged "drop?". `Return %` (when capital is known) is the group's share
/// of whole-book return.
fn perf_table(
    lang: Language,
    title: &str,
    caption: &str,
    rows: &[PerfRow],
    capital: Option<f64>,
    name_header: &str,
) -> Element {
    if rows.is_empty() {
        return rsx! {
            h3 { class: "arb-section-h", "{title}" }
            div { class: "arb-empty", { t(lang, "arbitrage.perf.empty") } }
        };
    }
    rsx! {
        h3 { class: "arb-section-h", "{title}" }
        p { class: "arb-sub", "{caption}" }
        table { class: "arb-table",
            thead { tr {
                th { "{name_header}" }
                th { class: "arb-num", { t(lang, "arbitrage.perf.col.net") } }
                th { class: "arb-num", { t(lang, "arbitrage.perf.col.winrate") } }
                th { class: "arb-num", { t(lang, "arbitrage.perf.col.returnpct") } }
                th { class: "arb-num", { t(lang, "arbitrage.perf.col.trades") } }
            } }
            tbody {
                for r in rows.iter() {
                    { perf_row(lang, r, capital) }
                }
            }
        }
    }
}

fn perf_row(lang: Language, r: &PerfRow, capital: Option<f64>) -> Element {
    let bad = r.net_usd < 0.0;
    let tone = if r.net_usd > 0.0 {
        "pos"
    } else if r.net_usd < 0.0 {
        "neg"
    } else {
        "flat"
    };
    let win_rate = if r.count > 0 {
        r.wins as f64 / r.count as f64 * 100.0
    } else {
        0.0
    };
    let return_pct = capital
        .filter(|c| *c > 0.0)
        .map(|c| format_signed_pct(r.net_usd / c * 100.0))
        .unwrap_or_else(|| "—".to_string());
    rsx! {
        tr { class: if bad { "bad" } else { "" },
            td {
                "{r.name}"
                if bad { span { class: "arb-drop", { t(lang, "arbitrage.perf.drop") } } }
            }
            td { class: "arb-num {tone}", { format_signed_usd(r.net_usd) } }
            td { class: "arb-num", { format!("{win_rate:.0}% ({}/{})", r.wins, r.count) } }
            td { class: "arb-num", "{return_pct}" }
            td { class: "arb-num", "{r.count}" }
        }
    }
}

/// A percent stat card (sibling of `stat_card`). `None` → "—".
fn pct_card(_lang: Language, label: &str, value: Option<f64>, hint: &str) -> Element {
    let (tone, text) = match value {
        Some(v) if v > 0.0 => ("sv pos", format_signed_pct(v)),
        Some(v) if v < 0.0 => ("sv neg", format_signed_pct(v)),
        Some(_) => ("sv flat", "+0.00%".to_string()),
        None => ("sv flat", "—".to_string()),
    };
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "{tone}", "{text}" }
            p { class: "sh", "{hint}" }
        }
    }
}

fn format_signed_usd(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "−" };
    format!("{sign}${:.2}", v.abs())
}

fn format_signed_pct(v: f64) -> String {
    let sign = if v >= 0.0 { "+" } else { "−" };
    format!("{sign}{:.2}%", v.abs())
}

/// "≈X days" / "≈Xh" basis label for the projection.
fn format_span(lang: Language, days: f64) -> String {
    if days < 1.0 {
        format!("{:.1}h", days * 24.0)
    } else {
        format!("{days:.1} {}", t(lang, "arbitrage.span.days"))
    }
}

/// Scope window length in ms, or `None` for "all" (no cutoff).
fn scope_window_ms(scope: &str) -> Option<f64> {
    match scope {
        "today" => Some(86_400_000.0),
        "7d" => Some(7.0 * 86_400_000.0),
        "30d" => Some(30.0 * 86_400_000.0),
        _ => None,
    }
}

fn is_usd_stable(asset: &str) -> bool {
    USD_STABLES.iter().any(|s| s.eq_ignore_ascii_case(asset))
}

/// Current wall-clock in ms since epoch. Browser-only; on native/SSR the panel
/// never renders real data (fetch parks), so 0.0 is fine there.
#[cfg(target_arch = "wasm32")]
fn now_ms() -> f64 {
    js_sys::Date::now()
}
#[cfg(not(target_arch = "wasm32"))]
fn now_ms() -> f64 {
    0.0
}

/// Parse an RFC3339 timestamp string to ms since epoch via the browser's
/// `Date.parse`. `None` on a non-wasm build or an unparseable string.
#[cfg(target_arch = "wasm32")]
fn parse_iso_ms(s: &str) -> Option<f64> {
    let v = js_sys::Date::parse(s);
    if v.is_nan() {
        None
    } else {
        Some(v)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn parse_iso_ms(_s: &str) -> Option<f64> {
    None
}

/// A trade's timestamp (ms since epoch), preferring `detected_at` and falling
/// back to `recorded_at`.
fn trade_ts_ms(row: &Value) -> Option<f64> {
    row.get("detected_at")
        .and_then(|v| v.as_str())
        .and_then(parse_iso_ms)
        .or_else(|| {
            row.get("recorded_at")
                .and_then(|v| v.as_str())
                .and_then(parse_iso_ms)
        })
}

/// Deployed capital = sum of free balances across the bot's exchanges, valued
/// in USD: stablecoins at $1, everything else via a USD-quoted snapshot quote.
/// Assets with no USD price are skipped (best-effort). `None` if nothing could
/// be valued. NOTE: there is no stored "deployed capital" field — this live
/// free-balance total drifts as balances move and counts idle funds; swap in a
/// configured figure here if one is ever added.
fn total_capital_usd(state: &Value) -> Option<f64> {
    let exchanges = state.get("exchanges")?.as_array()?;
    // BASE → USD price from any USD-quoted quote (first wins).
    let mut price: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    if let Some(quotes) = state.get("quotes").and_then(|q| q.as_array()) {
        for q in quotes {
            let sym = str_field(q, "symbol");
            let Some((base, quote)) = sym.split_once('/') else { continue };
            if !is_usd_stable(quote) {
                continue;
            }
            if let Some(bid) = num_opt(q, "best_bid") {
                if bid > 0.0 {
                    price.entry(base.to_uppercase()).or_insert(bid);
                }
            }
        }
    }
    let mut total = 0.0_f64;
    let mut valued_any = false;
    for ex in exchanges {
        let Some(balances) = ex.get("balances").and_then(|b| b.as_array()) else { continue };
        for bal in balances {
            let asset = str_field(bal, "asset");
            let free = match num_opt(bal, "free") {
                Some(f) if f > 0.0 => f,
                _ => continue,
            };
            if is_usd_stable(&asset) {
                total += free;
                valued_any = true;
            } else if let Some(p) = price.get(&asset.to_uppercase()) {
                total += free * p;
                valued_any = true;
            }
        }
    }
    if valued_any && total > 0.0 {
        Some(total)
    } else {
        None
    }
}

/// One small stat card: a label, a signed USD value (tinted by sign), an
/// optional count, and a one-line hint.
fn stat_card(lang: Language, label: &str, usd: f64, count: Option<u32>, hint: &str) -> Element {
    let tone = if usd > 0.0 {
        "sv fig pos"
    } else if usd < 0.0 {
        "sv fig neg"
    } else {
        "sv fig flat"
    };
    let sign = if usd >= 0.0 { "+" } else { "−" };
    let value = format!("{sign}${:.2}", usd.abs());
    let hint_text = match count {
        Some(n) => {
            let word = if n == 1 {
                t(lang, "arbitrage.trade.singular")
            } else {
                t(lang, "arbitrage.trade.plural")
            };
            format!("{n} {word} · {hint}")
        }
        None => hint.to_string(),
    };
    rsx! {
        div { class: "arb-stat",
            p { class: "sl", "{label}" }
            div { class: "{tone}", "{value}" }
            p { class: "sh", "{hint_text}" }
        }
    }
}

/// Fetch one page of trades, threading the active `status` filter and an
/// optional `before` cursor as query params. An empty `status` sends no
/// `status` param (the "All" chip). Returns the decoded page JSON, or `None`
/// if the service was unreachable.
async fn fetch_trades(status: &str, before: Option<i64>, profile_id: &str) -> Option<Value> {
    let mut path = workspace::scoped(
        &format!("/api/arbitrage/api/v1/trades?limit={TRADES_PAGE_LIMIT}"),
        profile_id,
    );
    if !status.is_empty() {
        path.push_str("&status=");
        path.push_str(status);
    }
    if let Some(c) = before {
        path.push_str("&before=");
        path.push_str(&c.to_string());
    }
    fetch(&path).await
}

/// Merge a fetched trades page into the accumulating row list. `reset` replaces
/// the list (filter change / first page); otherwise it appends (Load more).
/// A page shorter than the limit, a null cursor, or an unreachable service all
/// flag the end of history so the "Load more" button hides.
fn apply_trades_page(
    page: Option<Value>,
    reset: bool,
    mut rows: Signal<Vec<Value>>,
    mut cursor: Signal<Option<i64>>,
    mut reached_end: Signal<bool>,
) {
    let Some(page) = page else {
        // Service unreachable — keep whatever we have and stop paginating.
        reached_end.set(true);
        return;
    };
    let incoming = array_at(&page, "trades");
    let next = page.get("next_cursor").and_then(|v| v.as_i64());
    let short_page = incoming.len() < TRADES_PAGE_LIMIT as usize;
    if reset {
        rows.set(incoming);
    } else {
        let mut current = rows();
        extend_dedup_by_id(&mut current, incoming, "trade_id");
        rows.set(current);
    }
    cursor.set(next);
    if next.is_none() || short_page {
        reached_end.set(true);
    }
}

// --- Fetch + render glue. The REST client only runs in the browser; on
// native/SSR builds `fetch` parks forever so the resource stays in its loading
// state and the WASM hydrate is what actually pulls + renders the data.

#[cfg(target_arch = "wasm32")]
async fn fetch(path: &str) -> Option<Value> {
    rest_json::<Value>("GET", path, None).await.ok()
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch(_path: &str) -> Option<Value> {
    std::future::pending::<()>().await;
    None
}

/// POST a JSON body to the arbitrage service (browser only). Returns the decoded
/// response, or an error string on failure / non-web build.
#[cfg(target_arch = "wasm32")]
async fn post_json(path: &str, body: String) -> Result<Value, String> {
    rest_json::<Value>("POST", path, Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn post_json(_path: &str, _body: String) -> Result<Value, String> {
    Err("POST is only supported in web builds.".to_string())
}

/// Render a `use_resource` of fetched JSON: a placeholder while loading, an
/// error note if the service was unreachable, else the caller's view of the
/// decoded value.
fn render_resource(
    lang: Language,
    res: &Resource<Option<Value>>,
    loading: &str,
    view: impl FnOnce(&Value) -> Element,
) -> Element {
    match res.read().as_ref() {
        Some(Some(v)) => view(v),
        Some(None) => rsx!( div { class: "arb-empty", { t(lang, "arbitrage.unreachable") } } ),
        None => rsx!( div { class: "arb-empty", "{loading}" } ),
    }
}

/// Plan + usage strip in the hero, from `GET /entitlement`. Renders nothing
/// until the entitlement resolves (avoids a flash of wrong limits).
fn render_plan(lang: Language, res: &Resource<Option<Value>>) -> Element {
    let Some(Some(v)) = res.read().as_ref().cloned() else {
        return rsx!();
    };
    let tier = str_field(&v, "tier");
    let limits = v.get("limits").cloned().unwrap_or(Value::Null);
    let usage = v.get("usage").cloned().unwrap_or(Value::Null);
    let allow_live = bool_field(&limits, "allow_live");

    let bots = format!(
        "{}/{}",
        num_text(&usage, "profiles"),
        num_text(&limits, "max_profiles")
    );
    let active = format!(
        "{}/{}",
        num_text(&usage, "active_profiles"),
        num_text(&limits, "max_active_profiles")
    );
    let accounts = format!(
        "{}/{}",
        num_text(&usage, "exchange_accounts"),
        num_text(&limits, "max_exchange_accounts")
    );
    let notional = str_field(&limits, "max_trade_notional_usd");

    rsx! {
        div { class: "arb-plan",
            span { class: "tier", { tier } " " { t(lang, "arbitrage.plan.plan") } }
            span { class: "meter", { t(lang, "arbitrage.plan.bots") } " " b { { bots } } }
            span { class: "meter", { t(lang, "arbitrage.plan.active") } " " b { { active } } }
            span { class: "meter", { t(lang, "arbitrage.plan.accounts") } " " b { { accounts } } }
            span { class: "meter", { t(lang, "arbitrage.plan.maxnotional") } " " b { "$" { notional } } }
            if allow_live {
                span { class: "live-on", { t(lang, "arbitrage.plan.liveavailable") } }
            } else {
                span { class: "live-off", { t(lang, "arbitrage.plan.paperonly") } }
            }
        }
    }
}

// --- Per-trade P&L + attribution. Mirrors `describeTrade` in the source
// `format.ts`: realized P&L is computed from the actual fills minus each leg's
// fee (charged once), and a trade is flagged `from_hold` when it's a deferred
// resell of a previously-held lot.

/// Marker the bot stamps on `failure_reason` for a row that represents the
/// deferred-resell loop closing a previously-held lot. Must stay in sync with
/// the string written in the bot's execution path (`run_resell_loop`); the
/// source `format.ts` keys its `fromHold` flag on the same literal.
const DEFERRED_RESELL_MARKER: &str = "Deferred resell of held position";

/// Substrings the bot embeds in `failure_reason` for EVERY same-venue
/// hold-closure resell, across all five exit kinds (see `HeldExitKind::note`
/// in the bot's execution path). The breakeven / decay / stop-loss / max-age
/// notes all say "held position"; the reverse-arb netting note says "held
/// inventory". Matching either catches every hold closure — not just the
/// no-loss breakeven exit `DEFERRED_RESELL_MARKER` alone would.
const HOLD_RESELL_MARKERS: [&str; 2] = ["held position", "held inventory"];

/// Parse a JSON field that may be a number or a decimal string into `f64`.
fn num_opt(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if !s.is_empty() => s.parse::<f64>().ok(),
        _ => None,
    }
}

/// Same as `num_opt`, but for a field nested inside the `metadata` blob.
fn meta_num(v: &Value, key: &str) -> Option<f64> {
    v.get("metadata").and_then(|m| num_opt(m, key))
}

/// `true` only for the no-loss BREAKEVEN resell (its note carries
/// `DEFERRED_RESELL_MARKER`). Drives the "profit from holding / recovered to
/// breakeven" narrative, which would be dishonest for a loss-taking exit.
fn is_breakeven_resell(row: &Value) -> bool {
    str_field(row, "status") == "success"
        && row
            .get("failure_reason")
            .and_then(|v| v.as_str())
            .map(|r| r.contains(DEFERRED_RESELL_MARKER))
            .unwrap_or(false)
}

/// `true` when the row is a `success` that came from the resell loop closing a
/// previously-held lot — by ANY exit strategy (breakeven, time-decay,
/// reverse-arb, stop-loss, max-age), not just the no-loss breakeven resell.
/// All five are single-venue resells booked as `success`, so without this they
/// read as fresh cross-venue arbitrages. Drives the "resold from hold" badge
/// and P&L attribution.
fn from_hold(row: &Value) -> bool {
    str_field(row, "status") == "success"
        && row
            .get("failure_reason")
            .and_then(|v| v.as_str())
            .map(|r| HOLD_RESELL_MARKERS.iter().any(|m| r.contains(m)))
            .unwrap_or(false)
}

/// Realized P&L in the pair's quote currency, from the actual executed
/// quantity, both fill prices, and each leg's fee (charged once). `None` when
/// a trade didn't realize a P&L (failed/skipped/still-holding) or its fees are
/// unknown — matching the source so the subtotals reconcile with the History
/// tab's figures.
fn trade_pnl(row: &Value) -> Option<f64> {
    let qty = num_opt(row, "quantity")?;
    let buy_exec = num_opt(row, "buy_executed_price")?;
    let sell_exec = num_opt(row, "sell_executed_price")?;
    let buy_fee_bps = meta_num(row, "buy_fee_bps")?;
    let sell_fee_bps = meta_num(row, "sell_fee_bps")?;
    let pnl =
        qty * (sell_exec * (1.0 - sell_fee_bps / 10_000.0) - buy_exec * (1.0 + buy_fee_bps / 10_000.0));
    if pnl.is_finite() {
        Some(pnl)
    } else {
        None
    }
}

// --- History-tab formatters + narrative. Direct ports of the source
// `format.ts` (`formatBpsAsPercent`, `formatQuantity`, `formatPrice`,
// `describeTrade`) so the History tab shows the SAME columns, P&L, and
// per-trade explanation as the standalone dashboard.

/// Quote currency of a `BASE/QUOTE` symbol ("" when there's no slash).
fn quote_ccy(symbol: &str) -> String {
    symbol
        .split_once('/')
        .map(|(_, q)| q.to_string())
        .unwrap_or_default()
}

/// A bps value as a percentage (1 bps = 0.01%), 2 dp; "—" when absent.
fn format_bps_as_percent(v: Option<f64>) -> String {
    match v {
        Some(n) if n.is_finite() => format!("{:.2}%", n / 100.0),
        _ => "—".to_string(),
    }
}

/// Quantity with magnitude-scaled precision, trailing zeros trimmed.
fn format_quantity(v: Option<f64>) -> String {
    let Some(n) = v.filter(|x| x.is_finite()) else {
        return "—".to_string();
    };
    let abs = n.abs();
    let decimals = if abs >= 1.0 {
        4
    } else if abs >= 0.01 {
        6
    } else {
        8
    };
    let s = format!("{:.*}", decimals, n);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Exchange-reported price with consistent, magnitude-scaled decimals.
fn format_price(v: f64) -> String {
    let abs = v.abs();
    let decimals = if abs >= 1000.0 {
        2
    } else if abs >= 1.0 {
        4
    } else {
        6
    };
    format!("{:.*}", decimals, v)
}

/// P&L column text (`+/−abs quote`) and its tone class (`pos`/`neg`/`flat`).
fn pnl_label(pnl: Option<f64>, quote: &str) -> (String, &'static str) {
    match pnl {
        None => ("—".to_string(), "flat"),
        Some(p) => {
            let sign = if p >= 0.0 { "+" } else { "−" };
            let dp = if p.abs() >= 1.0 { 2 } else { 4 };
            let q = if quote.is_empty() {
                String::new()
            } else {
                format!(" {quote}")
            };
            let text = format!("{sign}{:.*}{q}", dp, p.abs());
            let tone = if p > 0.0 {
                "pos"
            } else if p < 0.0 {
                "neg"
            } else {
                "flat"
            };
            (text, tone)
        }
    }
}

/// Full "YYYY-MM-DD HH:MM:SS" for the History "When" column, from RFC3339.
fn fmt_datetime(s: &str) -> String {
    if s.is_empty() || s == "—" {
        return "—".to_string();
    }
    match s.split_once('T') {
        Some((date, rest)) => {
            let time = rest.split(['.', '+', 'Z']).next().unwrap_or(rest);
            // Drop a trailing numeric "-HH:MM" offset (time itself uses ':').
            let time = time.split('-').next().unwrap_or(time);
            format!("{date} {time}")
        }
        None => s.to_string(),
    }
}

/// Pill class for a trade status (green for success, amber otherwise).
fn status_badge_class(status: &str) -> &'static str {
    if status == "success" {
        "arb-pill"
    } else {
        "arb-pill warn"
    }
}

/// Human-readable status label; deferred resells get a distinct badge.
fn status_badge_label(lang: Language, status: &str, from_hold: bool) -> String {
    if from_hold {
        return t(lang, "arbitrage.trades.badge.fromhold").to_string();
    }
    let key = match status {
        "success" => "arbitrage.filter.success",
        "skipped" => "arbitrage.filter.skipped",
        "buy_only_held" => "arbitrage.filter.held",
        "buy_only_hedged" => "arbitrage.filter.buyhedge",
        "sell_only_hedged" => "arbitrage.filter.sellhedge",
        "failed" => "arbitrage.filter.failed",
        _ => return status.to_string(),
    };
    t(lang, key).to_string()
}

/// The per-trade "what happened" narrative — a port of the source
/// `describeTrade` status switch. `{placeholders}` in the templates are filled
/// from the row.
fn describe_trade_phrase(lang: Language, row: &Value) -> String {
    let status = str_field(row, "status");
    let buy_venue = str_field(row, "buy_exchange");
    let sell_venue = str_field(row, "sell_exchange");
    let buy_exec = num_opt(row, "buy_executed_price");
    let sell_exec = num_opt(row, "sell_executed_price");
    let buy_txt = buy_exec.map(format_price).unwrap_or_else(|| "—".into());
    let sell_txt = sell_exec.map(format_price).unwrap_or_else(|| "—".into());
    let qty_txt = format_quantity(num_opt(row, "quantity"));
    let buy_fee = meta_num(row, "buy_fee_bps");
    let sell_fee = meta_num(row, "sell_fee_bps");

    // Post-fee realized edge from the actual fills (matches the source).
    let net_after = match (buy_exec, sell_exec, buy_fee, sell_fee) {
        (Some(b), Some(s), Some(bf), Some(sf)) if b > 0.0 => {
            Some((s - b) / b * 10_000.0 - bf - sf)
        }
        _ => None,
    };
    let net_suffix = match net_after {
        Some(n) => tf(lang, "arbitrage.phrase.net_suffix", &[
            ("sign", if n >= 0.0 { "+" } else { "−" }.to_string()),
            ("n", format!("{:.2}", n.abs())),
            ("verdict", t(lang, if n >= 0.0 { "arbitrage.phrase.profit" } else { "arbitrage.phrase.loss" }).to_string()),
        ]),
        None => String::new(),
    };
    let reason = row
        .get("failure_reason")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let reason_suffix = if reason.is_empty() {
        String::new()
    } else {
        tf(lang, "arbitrage.phrase.reason_suffix", &[("reason", reason.to_string())])
    };
    let phrase = |key: &'static str, extra: &[(&str, String)]| {
        let mut args = vec![
            ("qty_txt", qty_txt.clone()),
            ("buy_venue", buy_venue.clone()),
            ("buy_txt", buy_txt.clone()),
            ("sell_venue", sell_venue.clone()),
            ("sell_txt", sell_txt.clone()),
            ("net_suffix", net_suffix.clone()),
            ("reason_suffix", reason_suffix.clone()),
        ];
        args.extend(extra.iter().cloned());
        tf(lang, key, &args)
    };

    match status.as_str() {
        "success" => {
            if is_breakeven_resell(row) {
                phrase("arbitrage.phrase.breakeven_resell", &[])
            } else if from_hold(row) {
                // Hold closed by an advanced exit strategy (time-decay,
                // reverse-arb netting, stop-loss, max-age) rather than the plain
                // breakeven resell. Still a single-venue close of held inventory
                // — not a fresh arb — so attribute it to the hold, but stay
                // honest: append the exit-kind note (which explains the why and
                // may be a loss) and let `net_suffix` show whether it made money.
                let note = if reason.is_empty() {
                    String::new()
                } else {
                    format!(" {reason}")
                };
                phrase("arbitrage.phrase.from_hold", &[("note", note)])
            } else {
                phrase("arbitrage.phrase.success", &[])
            }
        }
        "buy_only_hedged" => phrase("arbitrage.phrase.buy_only_hedged", &[]),
        "sell_only_hedged" => phrase("arbitrage.phrase.sell_only_hedged", &[]),
        "failed" => phrase("arbitrage.phrase.failed", &[]),
        "skipped" => {
            // A skip is either a passive *maker* order that rested but never
            // filled, or a real *taker* IOC miss — two different stories. The
            // maker case is marked by the executor's failure_reason; on a flat
            // / pegged book the price never *moves*, so the generic "market
            // moved" copy reads as wrong. Branch on the reason.
            let lower = reason.to_lowercase();
            if lower.contains("could not read live l2 depth") {
                // Transient missing input: the adapter has a depth endpoint and
                // the request failed this once. A retry, not a fix.
                phrase("arbitrage.phrase.no_depth", &[])
            } else if lower.contains("no bid level carries") {
                // The wall selector found nothing to lean on, so no order was
                // ever placed. The IOC-miss copy below would describe an order
                // that never existed, and would blame a market that did nothing.
                phrase("arbitrage.phrase.no_wall", &[])
            } else if lower.contains("already hold inventory") {
                // Benign and self-correcting: earlier grid levels are working.
                phrase("arbitrage.phrase.levels_taken", &[])
            } else if lower.contains("reads as a crash bid") {
                phrase("arbitrage.phrase.crash_bid", &[])
            } else if lower.contains("needs resistance above") {
                // Support found, but nothing above it far enough to cover the
                // round trip. The honest "this pair does not pay here" answer.
                phrase("arbitrage.phrase.no_resistance", &[])
            } else if lower.contains("live l2 book was empty") {
                phrase("arbitrage.phrase.empty_book", &[])
            } else if lower.contains("never reach the resistance") {
                // The entry priced fine, but the exit sits further away than the
                // pair has been moving: stuck inventory, not a thin profit.
                phrase("arbitrage.phrase.exit_too_far", &[])
            } else if lower.contains("maker resting order") {
                let tail = t(lang, if lower.contains("edge evaporated") {
                    "arbitrage.phrase.tail_evaporated"
                } else {
                    "arbitrage.phrase.tail_unreached"
                });
                phrase("arbitrage.phrase.maker_unfilled", &[("tail", tail.to_string())])
            } else {
                phrase("arbitrage.phrase.price_moved", &[])
            }
        }
        "buy_only_held" => phrase("arbitrage.phrase.buy_only_held", &[]),
        other => phrase("arbitrage.phrase.other", &[("other", other.to_string())]),
    }
}

// --- Defensive JSON helpers. The API shapes are stable, but a missing field
// should never blank the whole panel.

fn top_array(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn array_at(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::from("—"),
    }
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).map(value_text).unwrap_or_else(|| "—".into())
}

fn num_text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "0".into())
}

fn bool_field(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// A field that may be a number or decimal-string, rendered as a plain string
/// with an EMPTY (not "—") fallback — for seeding editable form inputs.
fn plain_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// An integer field rendered as a string, falling back to `default` when absent.
fn int_str(v: &Value, key: &str, default: i64) -> String {
    v.get(key)
        .and_then(|x| x.as_i64())
        .unwrap_or(default)
        .to_string()
}

/// Compact display for an RFC3339 timestamp: just the `HH:MM:SS` clock portion.
/// Deterministic across builds (no JS Date), enough for an operator feed. Passes
/// through "—"/empty and any string without a `T` separator unchanged.
fn fmt_time(s: &str) -> String {
    if s.is_empty() || s == "—" {
        return "—".to_string();
    }
    match s.split_once('T') {
        Some((_, rest)) => rest
            .split(['.', '+', 'Z', '-'])
            .next()
            .unwrap_or(rest)
            .to_string(),
        None => s.to_string(),
    }
}

/// Async sleep used to drive the live-feed poll loop. Browser-only; on
/// native/SSR it parks forever (the feed never polls there anyway).
#[cfg(target_arch = "wasm32")]
async fn sleep_ms(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}
#[cfg(not(target_arch = "wasm32"))]
async fn sleep_ms(_ms: u32) {
    std::future::pending::<()>().await;
}

/// Send a JSON body with an arbitrary method (PUT for auto-sweep upserts).
/// Returns the decoded response, or an error string on failure / non-web build.
#[cfg(target_arch = "wasm32")]
async fn send_json(method: &str, path: &str, body: String) -> Result<Value, String> {
    rest_json::<Value>(method, path, Some(body)).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_json(_method: &str, _path: &str, _body: String) -> Result<Value, String> {
    Err("Mutations are only supported in web builds.".to_string())
}
