use dioxus::prelude::*;
use crate::components::risk_disclosure::{
    persist_risk_disclosure, risk_disclosure_acknowledged, RiskDisclosureModal,
};
// The risk-limit field set is owned by the risk-management panel; the bot form
// renders the exact same component so a limit configured at creation time and
// one edited later in the dashboard can never drift apart.
use crate::components::hyperliquid_connect::HyperliquidConnect;
use crate::components::risk_management_panel::{RiskFieldsSections, RiskForm};
#[cfg(target_arch = "wasm32")]
use crate::components::risk_management_panel::build_body as build_risk_body;
use crate::i18n::{t, Language};
use serde::{Serialize, Deserialize};
use serde_json::Value;
use std::collections::BTreeMap;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

const BOT_FORM_CSS: &str = r#"
    /* ── Shell ────────────────────────────────────────────────────────── */
    .bot-form-shell {
        position: relative;
    }

    .bot-form-shell .form-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
        gap: 1rem 1.1rem;
    }

    .bot-form-shell .form-group {
        margin-bottom: 0;
    }

    /* ── Page header (title + subtitle) ───────────────────────────────── */
    .bot-form-heading {
        margin: 0;
        font-family: "Inter Tight", "Inter Tight Fallback", "Inter", "Inter Fallback", sans-serif;
        font-size: 1.65rem;
        font-weight: 700;
        letter-spacing: -0.02em;
        color: var(--text-light);
        line-height: 1.2;
    }

    .bot-form-heading__kicker {
        display: inline-block;
        margin-bottom: 0.55rem;
        padding: 0.18rem 0.55rem;
        border-radius: 999px;
        background: rgba(0, 178, 252, 0.084);
        color: var(--accent-brand);
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.68rem;
        font-weight: 700;
        letter-spacing: 0.16em;
        text-transform: uppercase;
    }

    .bot-form-subheading {
        margin: 0.65rem 0 0;
        color: var(--text-muted);
        font-size: 0.96rem;
        line-height: 1.55;
        max-width: 60ch;
    }

    /* ── Stage groupings (basics vs advanced) ─────────────────────────── */
    /* Visual containers only — they cluster sections so a beginner can see
       the must-fill area as one block, with advanced power-user controls
       clearly set apart below. No functional change. */
    .bot-form-stage {
        position: relative;
        margin-top: 1.6rem;
    }

    .bot-form-stage--basics {
        padding: 1.25rem 1.25rem 1.4rem;
        border-radius: 22px;
        border: 1px solid rgba(0, 178, 252, 0.126);
        background:
            linear-gradient(180deg, rgba(8, 18, 28, 0.45), rgba(4, 9, 14, 0.35)),
            radial-gradient(circle at 0% 0%, rgba(0, 178, 252, 0.049), transparent 55%);
    }

    .bot-form-stage--advanced {
        margin-top: 2.4rem;
        padding: 1.1rem 1.25rem 1.4rem;
        border-radius: 22px;
        border: 1px dashed rgba(255, 255, 255, 0.1);
        background: rgba(255, 255, 255, 0.012);
    }

    /* Sections inside basics keep their own border but lose the heavy top
       margin so they cluster tighter under the stage label. */
    .bot-form-stage--basics > .bot-form-section:first-of-type,
    .bot-form-stage--advanced > .bot-form-section:first-of-type {
        margin-top: 0.6rem;
    }

    .bot-form-stage__label {
        display: flex;
        flex-wrap: wrap;
        align-items: baseline;
        gap: 0.55rem 0.85rem;
        padding: 0.15rem 0.2rem 0.3rem;
        border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    }

    .bot-form-stage--basics .bot-form-stage__label {
        border-bottom-color: rgba(0, 178, 252, 0.154);
    }

    .bot-form-stage__kicker {
        display: inline-block;
        padding: 0.2rem 0.6rem;
        border-radius: 999px;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.66rem;
        font-weight: 700;
        letter-spacing: 0.18em;
        text-transform: uppercase;
    }

    .bot-form-stage--basics .bot-form-stage__kicker {
        background: rgba(0, 178, 252, 0.126);
        color: var(--accent-brand);
    }

    .bot-form-stage--advanced .bot-form-stage__kicker {
        background: rgba(255, 255, 255, 0.06);
        color: var(--text-muted);
    }

    .bot-form-stage__title {
        font-family: "Inter Tight", "Inter Tight Fallback", "Inter", "Inter Fallback", sans-serif;
        font-size: 1.04rem;
        font-weight: 700;
        letter-spacing: -0.01em;
        color: var(--text-light);
    }

    .bot-form-stage--advanced .bot-form-stage__title {
        color: rgba(237, 243, 248, 0.78);
    }

    .bot-form-stage__hint {
        margin: 0.55rem 0 0.2rem;
        color: var(--text-muted);
        font-size: 0.86rem;
        line-height: 1.5;
        max-width: 60ch;
    }

    @media (max-width: 640px) {
        .bot-form-stage--basics,
        .bot-form-stage--advanced {
            padding: 1rem 1rem 1.15rem;
            border-radius: 18px;
        }
    }

    /* ── Section card ─────────────────────────────────────────────────── */
    .bot-form-section {
        position: relative;
        margin-top: 1.5rem;
        padding: 1.25rem 1.4rem 1.35rem 1.5rem;
        border-radius: 18px;
        border: 1px solid rgba(255, 255, 255, 0.06);
        background: rgba(255, 255, 255, 0.018);
        transition: border-color 180ms ease, background 180ms ease;
    }

    .bot-form-section::before {
        content: '';
        position: absolute;
        left: 0;
        top: 1.4rem;
        bottom: 1.4rem;
        width: 3px;
        border-radius: 0 3px 3px 0;
        background: linear-gradient(180deg, var(--accent-brand) 0%, transparent 95%);
        opacity: 0.55;
    }

    .bot-form-section:hover {
        border-color: rgba(255, 255, 255, 0.1);
    }

    .bot-form-section--accent {
        border-color: rgba(0, 178, 252, 0.196);
        background:
            linear-gradient(180deg, rgba(8, 18, 28, 0.65), rgba(4, 9, 14, 0.6)),
            radial-gradient(circle at 92% 0%, rgba(0, 178, 252, 0.112), transparent 60%);
    }

    .bot-form-section--accent::before {
        opacity: 0.9;
    }

    .bot-form-section--collapsible {
        padding-left: 1.4rem;
    }

    .bot-form-section--collapsible::before {
        background: linear-gradient(180deg, var(--text-muted) 0%, transparent 95%);
        opacity: 0.3;
    }

    .bot-form-section--collapsible[open]::before {
        background: linear-gradient(180deg, var(--accent-brand) 0%, transparent 95%);
        opacity: 0.55;
    }

    /* ── Section header (number bubble + title + desc) ────────────────── */
    .bot-form-section__head {
        display: flex;
        align-items: flex-start;
        gap: 0.85rem;
        margin-bottom: 1.05rem;
    }

    .bot-form-section__num {
        flex: 0 0 auto;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.95rem;
        height: 1.95rem;
        border-radius: 999px;
        background: rgba(0, 178, 252, 0.084);
        color: var(--accent-brand);
        font-family: "IBM Plex Mono", monospace;
        font-size: 0.78rem;
        font-weight: 700;
        letter-spacing: 0.02em;
    }

    .bot-form-section__head-text {
        flex: 1 1 auto;
        min-width: 0;
        padding-top: 0.1rem;
    }

    .bot-form-section__title {
        font-family: "Inter Tight", "Inter Tight Fallback", "Inter", "Inter Fallback", sans-serif;
        font-size: 1.08rem;
        font-weight: 700;
        letter-spacing: -0.01em;
        color: var(--text-light);
        line-height: 1.3;
    }

    .bot-form-section__desc {
        margin: 0.2rem 0 0;
        color: var(--text-muted);
        font-size: 0.86rem;
        line-height: 1.5;
    }

    /* ── Field labels & inputs ────────────────────────────────────────── */
    .bot-form-field-label {
        display: block;
        margin-bottom: 0.45rem;
        font-family: "Inter", "Inter Fallback", sans-serif;
        font-size: 0.84rem;
        font-weight: 600;
        letter-spacing: 0;
        text-transform: none;
        color: rgba(237, 243, 248, 0.88);
    }

    .bot-form-field,
    .bot-form-shell .bot-form-field {
        width: 100%;
        padding: 0.7rem 0.85rem;
        background: rgba(4, 10, 16, 0.7);
        border: 1px solid rgba(255, 255, 255, 0.08);
        color: var(--text-light);
        border-radius: 11px;
        font-family: "Inter", "Inter Fallback", sans-serif;
        font-size: 0.94rem;
        transition: border-color 140ms ease, background 140ms ease, box-shadow 140ms ease;
    }

    .bot-form-field:hover {
        border-color: rgba(127, 211, 255, 0.22);
    }

    .bot-form-field:focus,
    .bot-form-field:focus-visible {
        outline: none;
        border-color: rgba(74, 222, 128, 0.6);
        background: rgba(6, 14, 22, 0.92);
        box-shadow: 0 0 0 3px rgba(0, 178, 252, 0.098);
    }

    .bot-form-field::placeholder {
        color: rgba(170, 189, 179, 0.42);
    }

    .bot-form-field--mono {
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.88rem;
        letter-spacing: 0.01em;
    }

    /* ── Mode chips (paper / live) — large, prominent ────────────────── */
    .bot-form-chip-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.6rem;
    }

    .bot-form-chip {
        flex: 1 1 14rem;
        min-width: 12rem;
        padding: 0.85rem 1rem;
        border-radius: 14px;
        border: 1px solid rgba(255, 255, 255, 0.08);
        background: rgba(255, 255, 255, 0.022);
        color: var(--text-muted);
        cursor: pointer;
        text-align: left;
        font-weight: 600;
        line-height: 1.4;
        transition: transform 140ms ease, border-color 140ms ease, background 140ms ease, color 140ms ease, box-shadow 140ms ease;
    }

    .bot-form-chip__title {
        display: block;
        font-size: 0.96rem;
        font-weight: 700;
        margin-bottom: 0.2rem;
        color: var(--text-light);
    }

    .bot-form-chip__sub {
        display: block;
        font-weight: 500;
        font-size: 0.82rem;
        color: var(--text-muted);
        line-height: 1.45;
    }

    .bot-form-chip:hover {
        transform: translateY(-1px);
        border-color: rgba(0, 178, 252, 0.224);
        background: rgba(0, 178, 252, 0.028);
    }

    .bot-form-chip.is-active {
        border-color: rgba(74, 222, 128, 0.7);
        background: linear-gradient(135deg, rgba(0, 178, 252, 0.126), rgba(0, 178, 252, 0.042));
        color: var(--text-light);
        box-shadow: 0 0 0 1px rgba(0, 178, 252, 0.126), 0 8px 24px rgba(0, 0, 0, 0.18);
    }

    .bot-form-chip.is-active .bot-form-chip__title {
        color: var(--text-light);
    }

    .bot-form-chip.is-active .bot-form-chip__sub {
        color: rgba(237, 243, 248, 0.78);
    }

    /* ── Compact preset chips (style/risk) — 3 across when wide ──────── */
    .bot-form-preset-row {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
        gap: 0.55rem;
    }

    .bot-form-preset-row .bot-form-chip {
        flex: 1;
        min-width: 0;
        padding: 0.7rem 0.85rem;
    }

    .bot-form-preset-row .bot-form-chip__title {
        font-size: 0.92rem;
    }

    .bot-form-preset-row .bot-form-chip__sub {
        font-size: 0.78rem;
    }

    /* ── Timeframe pills ──────────────────────────────────────────────── */
    .bot-form-tf-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.35rem;
        margin-top: 0.5rem;
    }

    .bot-form-tf-chip {
        padding: 0.4rem 0.85rem;
        border-radius: 999px;
        border: 1px solid rgba(255, 255, 255, 0.08);
        background: rgba(255, 255, 255, 0.022);
        color: var(--text-muted);
        cursor: pointer;
        font-family: "IBM Plex Mono", monospace;
        font-size: 0.78rem;
        font-weight: 700;
        letter-spacing: 0.04em;
        transition: border-color 140ms ease, background 140ms ease, color 140ms ease;
    }

    .bot-form-tf-chip:hover {
        border-color: rgba(0, 178, 252, 0.224);
        color: var(--text-light);
    }

    .bot-form-tf-chip.is-active {
        border-color: rgba(74, 222, 128, 0.6);
        background: rgba(0, 178, 252, 0.112);
        color: var(--text-light);
    }

    /* Group-header label sits above a timeframe row. The warn variant is
       used for the "Not recommended" header above 1m/5m/15m/30m. */
    .bot-form-tf-group-label {
        margin-top: 0.85rem;
        font-size: 0.72rem;
        font-weight: 600;
        letter-spacing: 0.06em;
        text-transform: uppercase;
        color: var(--text-muted);
    }
    .bot-form-tf-group-label--warn {
        color: rgba(248, 180, 100, 0.9);
    }

    /* Discouraged-timeframe chips: warning amber tint, faded by default,
       darker amber on hover/active. Same shape as regular chips so users
       can still click them — but the colour signals risk. */
    .bot-form-tf-chip--warn {
        border-color: rgba(248, 180, 100, 0.22);
        color: rgba(248, 180, 100, 0.72);
    }
    .bot-form-tf-chip--warn:hover {
        border-color: rgba(248, 180, 100, 0.6);
        color: rgba(248, 180, 100, 1);
    }
    .bot-form-tf-chip--warn.is-active {
        border-color: rgba(248, 180, 100, 0.8);
        background: rgba(248, 180, 100, 0.14);
        color: rgba(248, 180, 100, 1);
    }

    /* ── Buttons ──────────────────────────────────────────────────────── */
    .bot-form-actions {
        display: flex;
        gap: 0.7rem;
        flex-wrap: wrap;
        align-items: center;
        margin-top: 1.2rem;
    }

    .bot-form-submit-btn {
        flex: 1 1 14rem;
        max-width: 22rem;
        padding: 1rem 1.4rem;
        border-radius: 14px;
        border: 1px solid rgba(74, 222, 128, 0.55);
        background: linear-gradient(135deg, rgba(0, 178, 252, 0.95), rgba(0, 120, 200, 0.95));
        color: #04130d;
        cursor: pointer;
        font-weight: 800;
        font-size: 0.98rem;
        letter-spacing: 0.01em;
        box-shadow: 0 12px 28px rgba(0, 120, 200, 0.28), inset 0 0 0 1px rgba(255, 255, 255, 0.16);
        transition: transform 140ms ease, box-shadow 140ms ease, opacity 140ms ease;
    }

    .bot-form-submit-btn:hover {
        transform: translateY(-1px);
        box-shadow: 0 16px 36px rgba(0, 120, 200, 0.36), inset 0 0 0 1px rgba(255, 255, 255, 0.22);
    }

    .bot-form-secondary-btn {
        padding: 0.85rem 1.2rem;
        border-radius: 12px;
        border: 1px solid rgba(255, 255, 255, 0.1);
        background: rgba(255, 255, 255, 0.03);
        color: var(--text-light);
        cursor: pointer;
        font-weight: 600;
        font-size: 0.9rem;
        transition: transform 140ms ease, border-color 140ms ease, background 140ms ease, opacity 140ms ease;
    }

    .bot-form-secondary-btn:hover {
        transform: translateY(-1px);
        border-color: rgba(0, 178, 252, 0.28);
        background: rgba(0, 178, 252, 0.042);
    }

    /* Validation-first hero button: walk-forward is the recommended primary
       action, so it's filled/accented to stand out from the secondary
       diagnostics (backtest / Monte Carlo). */
    .bot-form-primary-btn {
        padding: 0.85rem 1.4rem;
        border-radius: 12px;
        border: 1px solid rgba(0, 178, 252, 0.65);
        background: linear-gradient(135deg, rgba(0, 178, 252, 0.95), rgba(46, 170, 125, 0.95));
        color: #04140d;
        cursor: pointer;
        font-weight: 800;
        font-size: 0.92rem;
        box-shadow: 0 4px 14px rgba(0, 178, 252, 0.175);
        transition: transform 140ms ease, box-shadow 140ms ease, opacity 140ms ease;
    }

    .bot-form-primary-btn:hover {
        transform: translateY(-1px);
        box-shadow: 0 6px 20px rgba(0, 178, 252, 0.245);
    }

    .bot-form-submit-btn:disabled,
    .bot-form-primary-btn:disabled,
    .bot-form-secondary-btn:disabled {
        cursor: not-allowed;
        opacity: 0.45;
        transform: none;
        box-shadow: none;
    }

    .bot-form-spinner {
        display: inline-block;
        width: 0.9em;
        height: 0.9em;
        margin-right: 0.45rem;
        vertical-align: -0.12em;
        border: 2px solid rgba(255, 255, 255, 0.25);
        border-top-color: #00b2fc;
        border-radius: 50%;
        animation: bot-form-spin 0.7s linear infinite;
    }
    @keyframes bot-form-spin { to { transform: rotate(360deg); } }

    /* ── Hint / info panels ───────────────────────────────────────────── */
    .bot-form-hint-panel {
        padding: 0.85rem 1rem;
        border-radius: 12px;
        border: 1px solid rgba(0, 178, 252, 0.126);
        background: rgba(0, 178, 252, 0.035);
        color: rgba(223, 232, 228, 0.85);
        font-size: 0.88rem;
        line-height: 1.55;
    }

    .bot-form-hint-panel.is-error {
        border-color: rgba(239, 68, 68, 0.45);
        background: rgba(239, 68, 68, 0.10);
        color: #fecaca;
    }

    .bot-form-hint-panel.is-success {
        border-color: rgba(0, 178, 252, 0.50);
        background: rgba(0, 178, 252, 0.084);
        color: #d1fae5;
    }

    /* ── Backtest / Monte Carlo result card (v3 design) ──────────────────
     * "Data terminal" feel: a top accent bar replaces the side stripe,
     * the headline is dominant, metrics use a clean divider strip (no
     * boxes), and charts get explicit titled wells.
     *
     * Shared by 3 callers: create-bot form preview, dashboard Research
     * tab (fresh saved-bot click), dashboard Research tab (latest
     * persisted row).
     * ─────────────────────────────────────────────────────────────────── */
    .bot-form-result-card {
        position: relative;
        margin-top: 0.85rem;
        padding: 1.35rem 1.4rem 1.3rem;
        border-radius: 18px;
        border: 1px solid rgba(255, 255, 255, 0.07);
        background:
            radial-gradient(120% 80% at 100% 0%, rgba(0, 178, 252, 0.049), transparent 55%),
            linear-gradient(170deg, rgba(14, 22, 38, 0.96), rgba(6, 12, 22, 0.99));
        box-shadow: 0 20px 44px rgba(0, 0, 0, 0.45),
                    inset 0 1px 0 rgba(255, 255, 255, 0.04);
        overflow: hidden;
    }
    /* Top edge accent bar — color-coded per kind. Replaces the left
     * stripe; sits flush with the rounded top corner. */
    .bot-form-result-card::before {
        content: "";
        position: absolute;
        left: 0; right: 0; top: 0;
        height: 3px;
        background: linear-gradient(90deg, rgba(0, 178, 252, 0.95), rgba(77, 208, 225, 0.85));
    }
    .bot-form-result-card.is-mc {
        background:
            radial-gradient(120% 80% at 100% 0%, rgba(140, 130, 255, 0.08), transparent 55%),
            linear-gradient(170deg, rgba(14, 22, 38, 0.96), rgba(6, 12, 22, 0.99));
    }
    .bot-form-result-card.is-mc::before {
        background: linear-gradient(90deg, rgba(140, 130, 255, 0.95), rgba(190, 130, 255, 0.85));
    }

    .bot-form-result-card__head {
        display: flex;
        justify-content: space-between;
        align-items: flex-start;
        gap: 1rem;
        flex-wrap: wrap;
        position: relative;
        z-index: 1;
    }
    .bot-form-result-card__head-left {
        display: flex;
        flex-direction: column;
        gap: 0.3rem;
        min-width: 0;
    }
    .bot-form-result-card__badges {
        display: flex;
        gap: 0.4rem;
        align-items: center;
        flex-wrap: wrap;
    }
    .bot-form-result-card__badge {
        display: inline-flex;
        align-items: center;
        gap: 0.35rem;
        padding: 0.18rem 0.6rem;
        border-radius: 999px;
        font-size: 0.66rem;
        font-weight: 700;
        text-transform: uppercase;
        letter-spacing: 0.1em;
        width: fit-content;
    }
    .bot-form-result-card__badge.backtest {
        background: rgba(0, 178, 252, 0.098);
        color: #6fefc4;
        border: 1px solid rgba(0, 178, 252, 0.252);
    }
    .bot-form-result-card__badge.montecarlo {
        background: rgba(140, 130, 255, 0.14);
        color: #ddd7ff;
        border: 1px solid rgba(140, 130, 255, 0.4);
    }
    .bot-form-result-card__badge.preview {
        background: rgba(248, 180, 100, 0.13);
        color: #fbd29a;
        border: 1px solid rgba(248, 180, 100, 0.38);
    }
    .bot-form-result-card__title {
        color: #f8fafc;
        font-weight: 700;
        font-size: 1.05rem;
        letter-spacing: 0.005em;
    }
    .bot-form-result-card__sub {
        color: rgba(148, 163, 184, 0.66);
        font-size: 0.78rem;
        line-height: 1.45;
        font-family: 'IBM Plex Mono', monospace;
    }

    /* Hero = the big number. No box around it, just generous breathing
     * room. The kind color is reserved for the number itself. */
    .bot-form-result-card__hero {
        margin-top: 1rem;
        padding: 0;
        position: relative;
        z-index: 1;
        display: flex;
        flex-direction: column;
        gap: 0.35rem;
    }
    .bot-form-result-card__headline {
        font-size: 2.25rem;
        font-weight: 800;
        letter-spacing: -0.02em;
        line-height: 1;
        font-variant-numeric: tabular-nums;
    }
    .bot-form-result-card__headline.positive { color: #00e6a8; }
    .bot-form-result-card__headline.negative { color: #ff7070; }
    .bot-form-result-card__headline.neutral  { color: #f8fafc; }
    .bot-form-result-card__hero-sub {
        color: rgba(203, 213, 225, 0.78);
        font-size: 0.85rem;
        line-height: 1.45;
        max-width: 60ch;
    }

    /* Metric strip — divider-separated chips, not boxed tiles. Cleaner
     * scanning, less visual noise. Wraps gracefully on narrow widths. */
    .bot-form-result-card__metrics {
        display: flex;
        flex-wrap: wrap;
        gap: 0;
        margin-top: 1.2rem;
        padding: 0.85rem 0 0;
        border-top: 1px solid rgba(255, 255, 255, 0.06);
        position: relative;
        z-index: 1;
    }
    .bot-form-result-card__metric {
        flex: 1 1 140px;
        padding: 0.35rem 1rem;
        border-right: 1px solid rgba(255, 255, 255, 0.05);
    }
    .bot-form-result-card__metric:first-child { padding-left: 0; }
    .bot-form-result-card__metric:last-child  { border-right: none; padding-right: 0; }
    .bot-form-result-card__metric-label {
        color: rgba(148, 163, 184, 0.55);
        font-size: 0.66rem;
        text-transform: uppercase;
        letter-spacing: 0.1em;
        font-weight: 600;
    }
    .bot-form-result-card__metric-value {
        color: #f8fafc;
        font-weight: 700;
        font-size: 1.02rem;
        margin-top: 0.35rem;
        font-variant-numeric: tabular-nums;
    }
    .bot-form-result-card__metric-value.positive { color: #00e6a8; }
    .bot-form-result-card__metric-value.negative { color: #ff7070; }

    /* Section title for the chart area. Same hierarchy as the dashboard's
     * `.dex-section-title` so the card reads as part of the dashboard. */
    .bot-form-result-card__section-title {
        color: #f8fafc;
        font-weight: 700;
        font-size: 0.88rem;
        margin-top: 1.3rem;
        letter-spacing: 0.02em;
        text-transform: uppercase;
        position: relative;
        z-index: 1;
    }
    .bot-form-result-card__section-sub {
        color: rgba(148, 163, 184, 0.6);
        font-size: 0.76rem;
        margin-top: 0.25rem;
        line-height: 1.5;
        max-width: 65ch;
        position: relative;
        z-index: 1;
    }

    /* Chart well — solid panel with a subtle inset glow, no fancy
     * gradients competing with the SVG inside. */
    .bot-form-result-card__chart {
        margin-top: 0.7rem;
        padding: 0.95rem 1rem;
        border-radius: 14px;
        background: rgba(8, 14, 26, 0.55);
        border: 1px solid rgba(255, 255, 255, 0.045);
        box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.03);
        position: relative;
        z-index: 1;
    }
    .bot-form-result-card__chart + .bot-form-result-card__chart { margin-top: 0.6rem; }
    .bot-form-result-card__chart-title {
        color: rgba(148, 163, 184, 0.6);
        font-size: 0.68rem;
        text-transform: uppercase;
        letter-spacing: 0.1em;
        font-weight: 600;
        margin-bottom: 0.5rem;
    }

    /* Legacy classes kept for the histogram bar rows used by the MC
     * render path (`render_mc_histogram_svg` doesn't use these but the
     * static fallback HTML does). */
    .bot-form-result-card__bars {
        display: flex;
        flex-direction: column;
        gap: 0.5rem;
        margin-top: 0.7rem;
    }
    .bot-form-result-card__bar-row {
        display: grid;
        grid-template-columns: 120px 1fr 56px;
        gap: 0.7rem;
        align-items: center;
        font-size: 0.76rem;
    }
    .bot-form-result-card__bar-track {
        height: 10px;
        background: rgba(148, 163, 184, 0.14);
        border-radius: 999px;
        overflow: hidden;
    }
    .bot-form-result-card__bar-fill {
        height: 100%;
        background: linear-gradient(90deg, rgba(63, 207, 155, 0.45), rgba(77, 208, 225, 0.9));
    }
    .bot-form-result-card__bar-fill.loss {
        background: linear-gradient(90deg, rgba(239, 68, 68, 0.65), rgba(245, 158, 11, 0.9));
    }
    .bot-form-result-card__range {
        color: rgba(203, 213, 225, 0.78);
        font-family: 'IBM Plex Mono', monospace;
    }
    .bot-form-result-card__count {
        color: #f8fafc;
        text-align: right;
        font-family: 'IBM Plex Mono', monospace;
    }

    .bot-form-hint-panel strong {
        display: block;
        color: var(--text-light);
        font-size: 0.9rem;
        margin-bottom: 0.15rem;
    }

    .bot-form-hint-panel p {
        margin: 0;
    }

    /* ── Review summary (last card before submit) ─────────────────────── */
    .bot-form-review {
        margin: 0;
        display: grid;
        gap: 0.65rem;
    }

    .bot-form-review__kicker {
        margin: 0;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.7rem;
        font-weight: 700;
        letter-spacing: 0.18em;
        text-transform: uppercase;
        color: var(--accent-brand);
    }

    .bot-form-review__row {
        display: grid;
        grid-template-columns: minmax(110px, 140px) 1fr;
        gap: 0.85rem;
        align-items: baseline;
        font-size: 0.92rem;
        line-height: 1.5;
    }

    .bot-form-review__row > dt {
        margin: 0;
        font-size: 0.84rem;
        font-weight: 500;
        color: var(--text-muted);
    }

    .bot-form-review__row > dd {
        margin: 0;
        color: var(--text-light);
        font-weight: 600;
    }

    /* ── Checkbox row ─────────────────────────────────────────────────── */
    .bot-form-checkbox-row {
        display: flex;
        align-items: center;
        gap: 0.65rem;
        padding: 0.65rem 0.85rem;
        border-radius: 11px;
        border: 1px solid rgba(255, 255, 255, 0.08);
        background: rgba(255, 255, 255, 0.022);
        color: var(--text-light);
        cursor: pointer;
        font-size: 0.9rem;
        transition: border-color 140ms ease, background 140ms ease;
    }

    .bot-form-checkbox-row:hover {
        border-color: rgba(0, 178, 252, 0.196);
        background: rgba(0, 178, 252, 0.028);
    }

    .bot-form-checkbox-row input[type="checkbox"] {
        accent-color: var(--accent-brand);
        width: 16px;
        height: 16px;
    }

    /* ── Code block / JSON ────────────────────────────────────────────── */
    .bot-form-code {
        background: rgba(4, 10, 16, 0.92);
        color: var(--text-light);
        padding: 0.95rem 1.05rem;
        border-radius: 11px;
        border: 1px solid rgba(255, 255, 255, 0.06);
        overflow-x: auto;
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.84rem;
        line-height: 1.55;
        white-space: pre;
    }

    /* ── Validation errors ────────────────────────────────────────────── */
    .bot-form-errors {
        padding: 0.75rem 0.95rem;
        border-radius: 11px;
        border: 1px solid rgba(255, 71, 87, 0.3);
        background: rgba(255, 71, 87, 0.06);
        color: #ffb3ba;
    }

    .bot-form-errors small {
        display: block;
        color: #ffb3ba;
        font-size: 0.86rem;
        line-height: 1.55;
    }

    /* ── JSON docs panel ──────────────────────────────────────────────── */
    .bot-form-doc {
        display: grid;
        gap: 0.85rem;
        margin-top: 0.85rem;
    }

    .bot-form-doc-group {
        padding: 0.85rem 1rem;
        border-radius: 11px;
        border: 1px solid rgba(255, 255, 255, 0.06);
        background: rgba(4, 10, 16, 0.45);
    }

    .bot-form-doc-group h5 {
        margin: 0 0 0.5rem;
        font-family: "Inter", "Inter Fallback", sans-serif;
        font-size: 0.86rem;
        font-weight: 700;
        letter-spacing: 0;
        text-transform: none;
        color: var(--accent-brand-light);
    }

    .bot-form-doc-group ul {
        margin: 0;
        padding: 0 0 0 1.1rem;
        color: rgba(223, 232, 228, 0.82);
        font-size: 0.86rem;
        line-height: 1.65;
    }

    .bot-form-doc-group code {
        font-family: "IBM Plex Mono", monospace;
        color: var(--accent-brand-light);
        font-size: 0.82rem;
        background: rgba(0, 178, 252, 0.056);
        padding: 0.05rem 0.3rem;
        border-radius: 4px;
    }

    /* ── Disclosures ──────────────────────────────────────────────────── */
    .bot-form-disclosure-summary {
        cursor: pointer;
        color: var(--accent-brand-light);
        font-weight: 600;
        font-size: 0.9rem;
        padding: 0.3rem 0;
        user-select: none;
        list-style: none;
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
    }

    .bot-form-disclosure-summary::-webkit-details-marker {
        display: none;
    }

    .bot-form-disclosure-summary::before {
        content: '+';
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.05rem;
        height: 1.05rem;
        border-radius: 999px;
        background: rgba(0, 178, 252, 0.098);
        color: var(--accent-brand);
        font-weight: 700;
        font-size: 0.78rem;
        transition: transform 140ms ease, background 140ms ease;
    }

    details[open] > .bot-form-disclosure-summary::before {
        content: '−';
        background: rgba(0, 178, 252, 0.154);
    }

    /* ── Per-field help: hover tooltip on a "?" badge ─────────────────── */
    .bot-form-help-tip {
        position: relative;
        display: inline-flex;
        align-items: center;
        margin-top: 0.5rem;
        cursor: help;
        outline: none;
    }

    .bot-form-help-tip__icon {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.1rem;
        height: 1.1rem;
        border-radius: 999px;
        background: rgba(255, 255, 255, 0.06);
        color: var(--text-muted);
        font-family: "Inter", "Inter Fallback", sans-serif;
        font-weight: 700;
        font-size: 0.75rem;
        line-height: 1;
        transition: background 140ms ease, color 140ms ease;
    }

    .bot-form-help-tip:hover .bot-form-help-tip__icon,
    .bot-form-help-tip:focus .bot-form-help-tip__icon,
    .bot-form-help-tip:focus-within .bot-form-help-tip__icon {
        background: rgba(0, 178, 252, 0.154);
        color: var(--accent-brand);
    }

    .bot-form-help-tip__body {
        position: absolute;
        left: 0;
        bottom: calc(100% + 8px);
        z-index: 50;
        width: max-content;
        max-width: min(320px, calc(100vw - 2rem));
        padding: 0.65rem 0.8rem;
        border-radius: 10px;
        background: rgba(4, 10, 16, 0.98);
        border: 1px solid rgba(0, 178, 252, 0.224);
        color: var(--text-light);
        font-size: 0.84rem;
        font-weight: 400;
        line-height: 1.5;
        text-transform: none;
        letter-spacing: 0;
        box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
        opacity: 0;
        visibility: hidden;
        transform: translateY(4px);
        transition: opacity 140ms ease, transform 140ms ease, visibility 140ms ease;
        pointer-events: none;
        white-space: normal;
        text-align: left;
    }

    .bot-form-help-tip__body::after {
        content: '';
        position: absolute;
        top: 100%;
        left: 12px;
        border: 6px solid transparent;
        border-top-color: rgba(0, 178, 252, 0.224);
    }

    .bot-form-help-tip:hover .bot-form-help-tip__body,
    .bot-form-help-tip:focus .bot-form-help-tip__body,
    .bot-form-help-tip:focus-within .bot-form-help-tip__body {
        opacity: 1;
        visibility: visible;
        transform: translateY(0);
    }

    /* ── Inline helper links (under broker dropdown) ──────────────────── */
    .bot-form-inline-link,
    .bot-form-inline-link:visited {
        display: inline-flex;
        align-items: center;
        gap: 0.25rem;
        padding: 0;
        background: none;
        border: none;
        color: var(--accent-brand-light);
        text-decoration: none;
        font-family: inherit;
        font-size: 0.82rem;
        font-weight: 600;
        cursor: pointer;
    }

    .bot-form-inline-link:hover,
    .bot-form-inline-link:focus {
        color: var(--text-light);
        text-decoration: underline;
    }

    .bot-form-inline-link::after {
        content: '→';
        font-weight: 700;
        opacity: 0.7;
        transition: transform 140ms ease;
    }

    .bot-form-inline-link:hover::after {
        transform: translateX(2px);
        opacity: 1;
    }

    .bot-form-inline-link--button {
        outline: none;
    }

    /* ── Required-field marker (red "*" after label) ──────────────────── */
    .bot-form-required-mark {
        margin-left: 0.25rem;
        color: var(--danger-color, #ff4757);
        font-weight: 700;
        cursor: help;
    }

    /* ── Register-broker-credential CTA strip ─────────────────────────── */
    .bot-form-register-strip {
        display: flex;
        flex-wrap: wrap;
        gap: 0.6rem 0.9rem;
        align-items: center;
        margin-bottom: 1rem;
        padding: 0.75rem 0.9rem;
        border-radius: 12px;
        border: 1px solid rgba(255, 255, 255, 0.06);
        background: rgba(255, 255, 255, 0.018);
    }

    .bot-form-register-btn {
        display: inline-flex;
        align-items: center;
        gap: 0.45rem;
        padding: 0.55rem 0.95rem;
        border-radius: 10px;
        border: 1px dashed rgba(0, 178, 252, 0.5);
        background: rgba(0, 178, 252, 0.042);
        color: var(--accent-brand-light);
        font-weight: 600;
        font-size: 0.88rem;
        text-decoration: none;
        white-space: nowrap;
        transition: border-color 140ms ease, background 140ms ease, color 140ms ease, transform 140ms ease;
    }

    .bot-form-register-btn:hover {
        border-style: solid;
        border-color: rgba(74, 222, 128, 0.7);
        background: rgba(0, 178, 252, 0.098);
        color: var(--text-light);
        transform: translateY(-1px);
    }

    .bot-form-register-btn__plus {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.1rem;
        height: 1.1rem;
        border-radius: 999px;
        background: rgba(0, 178, 252, 0.154);
        color: var(--accent-brand);
        font-weight: 800;
        font-size: 0.86rem;
        line-height: 1;
    }

    /* Stronger emphasis when the user has zero saved keys for the broker. */
    .bot-form-register-btn--accent {
        border-style: solid;
        border-color: rgba(74, 222, 128, 0.7);
        background: linear-gradient(135deg, rgba(0, 178, 252, 0.126), rgba(0, 178, 252, 0.042));
        color: var(--text-light);
        box-shadow: 0 0 0 1px rgba(0, 178, 252, 0.126);
    }

    .bot-form-register-note {
        margin: 0;
        flex: 1 1 14rem;
        color: var(--text-muted);
        font-size: 0.84rem;
        line-height: 1.5;
    }

    /* ── Indicator group inside Advanced section ──────────────────────── */
    .bot-form-indicator-group {
        margin-top: 1rem;
        padding: 0.85rem 1rem;
        border-radius: 12px;
        border: 1px solid rgba(255, 255, 255, 0.05);
        background: rgba(255, 255, 255, 0.012);
    }

    .bot-form-indicator-group__title {
        margin: 0 0 0.6rem;
        font-family: "Inter", "Inter Fallback", sans-serif;
        font-size: 0.88rem;
        font-weight: 700;
        color: var(--accent-brand-light);
    }

    /* ── Inline error under field ─────────────────────────────────────── */
    .bot-form-field-error {
        display: block;
        margin-top: 0.4rem;
        color: #ffb3ba;
        font-size: 0.82rem;
        line-height: 1.45;
    }

    /* ── Inline warning under field (amber, less alarming than error) ─── */
    .bot-form-field-warning {
        display: block;
        margin-top: 0.4rem;
        color: rgba(248, 180, 100, 0.95);
        font-size: 0.82rem;
        line-height: 1.45;
    }

    /* ── Mobile tweaks ────────────────────────────────────────────────── */
    @media (max-width: 640px) {
        .bot-form-section {
            padding: 1.1rem 1.1rem 1.15rem 1.25rem;
        }
        .bot-form-section__head {
            gap: 0.65rem;
        }
        .bot-form-heading {
            font-size: 1.4rem;
        }
        .bot-form-submit-btn {
            flex-basis: 100%;
            max-width: none;
        }
    }

    /* ── Wizard: step navigation ──────────────────────────────────────── */
    /* Steps stay mounted; the inactive ones are hidden by class (a non-empty
       class string diffs reliably, unlike toggling inline style to ""). */
    .bot-form-step.is-hidden { display: none; }

    .bot-form-stepper {
        display: flex;
        align-items: stretch;
        gap: 0.4rem;
        margin: 1.5rem 0 0.4rem;
        padding: 0.45rem;
        border-radius: 16px;
        border: 1px solid rgba(255, 255, 255, 0.06);
        background: rgba(8, 16, 24, 0.5);
        overflow-x: auto;
    }
    .bot-form-step-tab {
        flex: 1 1 0;
        min-width: 130px;
        display: flex;
        align-items: center;
        gap: 0.6rem;
        padding: 0.6rem 0.75rem;
        border: 1px solid transparent;
        border-radius: 12px;
        background: transparent;
        color: var(--text-muted);
        cursor: pointer;
        text-align: left;
        font-family: inherit;
        transition: background 0.15s ease, border-color 0.15s ease, color 0.15s ease;
    }
    .bot-form-step-tab:hover { background: rgba(255, 255, 255, 0.04); }
    .bot-form-step-tab.is-active {
        border-color: rgba(0, 178, 252, 0.28);
        background: rgba(0, 178, 252, 0.056);
        color: var(--text-light);
    }
    .bot-form-step-tab__marker {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        width: 1.7rem;
        height: 1.7rem;
        flex: 0 0 auto;
        border-radius: 999px;
        border: 1px solid rgba(255, 255, 255, 0.16);
        font-family: "IBM Plex Mono", "SFMono-Regular", Consolas, monospace;
        font-size: 0.82rem;
        font-weight: 700;
        color: var(--text-muted);
        background: rgba(0, 0, 0, 0.2);
    }
    .bot-form-step-tab.is-active .bot-form-step-tab__marker {
        border-color: var(--accent-brand);
        color: #04121a;
        background: var(--accent-brand);
    }
    .bot-form-step-tab.is-done .bot-form-step-tab__marker {
        border-color: rgba(0, 178, 252, 0.5);
        color: var(--accent-brand);
        background: rgba(0, 178, 252, 0.084);
    }
    .bot-form-step-tab.has-error .bot-form-step-tab__marker {
        border-color: rgba(248, 113, 113, 0.7);
        color: #fca5a5;
        background: rgba(248, 113, 113, 0.14);
    }
    .bot-form-step-tab__text {
        display: flex;
        flex-direction: column;
        line-height: 1.15;
        min-width: 0;
    }
    .bot-form-step-tab__title {
        font-size: 0.9rem;
        font-weight: 700;
        color: inherit;
        white-space: nowrap;
    }
    .bot-form-step-tab__sub {
        font-size: 0.72rem;
        color: var(--text-muted);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    /* ── Wizard: Back / Next bar ──────────────────────────────────────── */
    .bot-form-stepnav {
        display: flex;
        align-items: center;
        gap: 0.75rem;
        margin-top: 1.6rem;
        padding-top: 1.2rem;
        border-top: 1px solid rgba(255, 255, 255, 0.07);
    }
    .bot-form-stepnav__spacer { flex: 1 1 auto; }
    .bot-form-nav-btn {
        display: inline-flex;
        align-items: center;
        gap: 0.4rem;
        padding: 0.72rem 1.35rem;
        border-radius: 12px;
        border: 1px solid rgba(255, 255, 255, 0.16);
        background: rgba(255, 255, 255, 0.03);
        color: var(--text-light);
        font-family: inherit;
        font-size: 0.95rem;
        font-weight: 600;
        cursor: pointer;
        transition: background 0.15s ease, border-color 0.15s ease, filter 0.15s ease;
    }
    .bot-form-nav-btn:hover { background: rgba(255, 255, 255, 0.07); }
    .bot-form-nav-btn--primary {
        border-color: var(--accent-brand);
        background: var(--accent-brand);
        color: #04121a;
        font-weight: 700;
    }
    .bot-form-nav-btn--primary:hover { filter: brightness(1.06); }

    @media (max-width: 640px) {
        .bot-form-step-tab { min-width: 0; padding: 0.5rem; justify-content: center; }
        .bot-form-step-tab__sub { display: none; }
        .bot-form-step-tab__title { font-size: 0.78rem; }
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

    /// Plain-language "what this does to trading" phrase for the live preview.
    fn effect_phrase(self) -> &'static str {
        match self {
            Self::Conservative => "waits for stronger signals and trades less often",
            Self::Balanced => "a middle ground between patience and activity",
            Self::Aggressive => "acts on weaker signals and trades more often",
        }
    }
}

/// Which of the two mutually-exclusive strategy setup paths the user is on.
/// `Proven` = pick a validated library strategy (sets everything, recommended).
/// `Custom` = choose the trading method + speed + aggressiveness by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrategySetup {
    Proven,
    Custom,
}

impl QuickLaunchStyle {
    fn label_key(self) -> &'static str {
        match self {
            Self::Trend => "bot_form.style.trend.label",
            Self::Swing => "bot_form.style.swing.label",
            Self::Scalping => "bot_form.style.scalping.label",
        }
    }

    /// One-word "how fast it trades" tag shown in the custom builder preview.
    fn speed_word(self) -> &'static str {
        match self {
            Self::Trend => "slow",
            Self::Swing => "medium",
            Self::Scalping => "fast",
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
    WalkForward,
    /// The full validation battery composed into one artifact: backtest,
    /// causal timing permutation, walk-forward + significance, Monte Carlo,
    /// costs — with an APPROVED / REJECTED / NEEDS_MORE_DATA decision.
    ResearchReport,
}

/// Visual category for the form's status panel. Drives the panel's color so
/// the user can tell at a glance whether the message is a problem or a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Success,
    Error,
}

impl StatusKind {
    fn css_class(self) -> &'static str {
        match self {
            StatusKind::Info => "bot-form-hint-panel",
            StatusKind::Success => "bot-form-hint-panel is-success",
            StatusKind::Error => "bot-form-hint-panel is-error",
        }
    }
}

fn default_bot_type() -> String {
    "signal".to_string()
}

fn default_grid_spacing() -> String {
    "arithmetic".to_string()
}

fn default_regime_hysteresis() -> String { "7".to_string() }
fn default_regime_adx_trending() -> String { "22".to_string() }
fn default_regime_vol_high() -> String { "0.85".to_string() }
fn default_true_bool() -> bool { true }

// Volatility / volume filter defaults. These mirror
// `MarketFilterConfig::default()` on the server so a form that only flips the
// switch produces the same lookbacks the backend would have used.
fn default_mf_vol_metric() -> String { "annualized_realized".to_string() }
fn default_mf_vol_lookback() -> String { "30".to_string() }
fn default_mf_volume_metric() -> String { "relative".to_string() }
fn default_mf_volume_lookback() -> String { "20".to_string() }

#[derive(Clone)]
pub struct BotResearchRequest {
    pub kind: BotResearchKind,
    pub form: BotFormState,
    pub advanced_payload: Option<String>,
    /// Updater for the bot form's own status panel. The handler in the parent
    /// uses this so the user sees backtest / monte carlo result messages right
    /// next to the form they were just looking at — instead of on the dashboard
    /// research panel they're not viewing. Pass `StatusKind` so the panel can
    /// render success / error styling appropriately.
    pub set_form_status: EventHandler<(String, StatusKind)>,
    /// Pushes the full parsed API response (as raw JSON) back to the bot form
    /// so it can render a rich, in-place result card. The receiving closure is
    /// already specialized per button (backtest vs monte carlo), so the kind
    /// is implicit.
    pub set_form_result: EventHandler<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BotFormState {
    pub name: String,
    pub broker: String,
    pub symbol: String,
    pub watchlist: String,
    pub quantity: String,
    pub position_sizing_mode: String,
    pub balance_allocation_pct: String,
    pub risk_per_trade_pct: String,
    /// Fixed quote-currency (USD) amount per order, used when
    /// `position_sizing_mode == "fixed_notional"`. Server-side it rides on the
    /// `indicator_config.order_notional_usd` JSON key (merged at submit).
    pub order_notional_usd: String,
    /// Automatic risk distributor (multi-pair bots). When enabled, the bot
    /// spreads its allocation across the watchlist pairs and may hold several
    /// concurrently. These ride on `indicator_config.risk_distribution.*` and are
    /// merged at submit / split back out on load.
    pub risk_distribution_enabled: bool,
    /// "equal" | "inverse_vol" | "inverse_vol_corr".
    pub risk_distribution_scheme: String,
    pub risk_distribution_max_pairs: String,
    pub risk_distribution_per_pair_cap_pct: String,
    pub risk_distribution_min_weight_pct: String,
    pub risk_distribution_vol_lookback: String,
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
    /// RSI lookback. Server-side this lives inside `indicator_config.rsi_period`,
    /// so submit merges it into the `indicator_config` JSON object.
    #[serde(default)]
    pub rsi_period: String,
    /// MACD fast EMA period. Server-side: `indicator_config.macd_fast`.
    #[serde(default)]
    pub macd_fast: String,
    /// MACD slow EMA period. Server-side: `indicator_config.macd_slow`.
    #[serde(default)]
    pub macd_slow: String,
    pub ema_exponent: String,
    pub bollinger_exponent: String,
    pub macd_exponent: String,
    pub rsi_exponent: String,
    pub vwap_exponent: String,
    pub ichimoku_exponent: String,
    pub selling_exponent: String,
    /// Position-aware buy-pressure exponent. Server-side:
    /// `indicator_config.buying_exponent`. Always-on (engine default 1.0);
    /// engine caps at 2.5.
    #[serde(default)]
    pub buying_exponent: String,
    /// Strategy mode: "mean_reversion" (default), "trend_follow", or
    /// "adaptive" (sigmoid blend between the two based on ADX vs
    /// regime_adx_threshold). Server-side: `indicator_config.strategy_mode`.
    #[serde(default)]
    pub strategy_mode: String,
    /// Catalog template the form was filled from (`apply_strategy_template`).
    /// Server-side: `indicator_config.strategy_template_id`; lets analytics
    /// match the bot to its row in the strategy x pair matrix.
    #[serde(default)]
    pub strategy_template_id: String,
    /// Soft-weight floor on ADX. Blank = no filter. When set, signals are
    /// attenuated (not zeroed) when ADX falls below this value.
    /// Server-side: `indicator_config.adx_filter_min`.
    #[serde(default)]
    pub adx_filter_min: String,
    /// Soft-weight ceiling on ADX. Blank = no filter. When set, signals are
    /// attenuated when ADX rises above this value.
    /// Server-side: `indicator_config.adx_filter_max`.
    #[serde(default)]
    pub adx_filter_max: String,
    /// ADX cutoff used by `strategy_mode = "adaptive"` for the sigmoid
    /// blend. Default 25. Server-side: `indicator_config.regime_adx_threshold`.
    #[serde(default)]
    pub regime_adx_threshold: String,

    // ── Adaptive regime filter (NEW) ───────────────────────────────────
    // These six fields map to the server's `bot.regime_filter` block. When
    // `regime_enabled` is false (default), the bot trades on every bar and
    // these settings are inert. When true, the bot classifies the current
    // market regime each day and only trades during regimes whose flags
    // below are set. Backed by `regime_filter` in `HistoricalBotConfig`.
    #[serde(default)]
    pub regime_enabled: bool,
    #[serde(default = "default_regime_hysteresis")]
    pub regime_hysteresis_days: String,
    #[serde(default = "default_regime_adx_trending")]
    pub regime_adx_trending_threshold: String,
    #[serde(default = "default_regime_vol_high")]
    pub regime_vol_high_threshold: String,
    #[serde(default = "default_true_bool")]
    pub regime_trade_bull_trending: bool,
    #[serde(default)]
    pub regime_trade_bear_trending: bool,
    #[serde(default)]
    pub regime_trade_choppy_low_vol: bool,
    #[serde(default)]
    pub regime_trade_choppy_high_vol: bool,

    // ── Stop-loss & protective exits (NEW) ─────────────────────────────
    // Bot-type agnostic protective exits. When `pe_enabled` is false
    // (default), no `protective_exit` object is emitted and the bot's exits
    // are driven only by its strategy. When true, the non-empty triggers
    // below are serialized into a top-level `protective_exit` object (the
    // server splices it into `indicator_config.protective_exit`, exactly
    // like `regime_filter`). All percent fields are entered as PERCENT in the
    // UI (5 = 5%) and converted to FRACTIONS (0.05) at submit time.
    #[serde(default)]
    pub pe_enabled: bool,
    /// Percent of the bot's own coins a trend or confluence exit sells on spot.
    /// Blank = all. Independent of `pe_enabled`. Sent as a top-level
    /// `exit_sell_fraction` (50 → 0.5).
    #[serde(default)]
    pub exit_sell_pct: String,
    /// UI-only: when false (default) the protective-exit section shows just the
    /// beginner essentials (a preset picker + stop-loss % + take-profit %); when
    /// true it reveals the full parameter set (partial close, scale-out ladder,
    /// trailing, break-even, time stops). Not sent to the server.
    #[serde(default)]
    pub pe_advanced: bool,
    #[serde(default)]
    pub pe_stop_loss_pct: String,
    #[serde(default)]
    pub pe_stop_close_fraction: String,
    #[serde(default)]
    pub pe_take_profit_pct: String,
    #[serde(default)]
    pub pe_trailing_activate_pct: String,
    #[serde(default)]
    pub pe_trailing_distance_pct: String,
    #[serde(default)]
    pub pe_break_even_after_pct: String,
    #[serde(default)]
    pub pe_max_hold_bars: String,
    #[serde(default)]
    pub pe_max_hold_secs: String,
    // Take-profit ladder — up to 3 scale-out rungs. A rung is active when its
    // `pct` is non-empty; `close` (percent of remaining position) defaults to
    // 100% (full close) when blank.
    #[serde(default)]
    pub pe_tp1_pct: String,
    #[serde(default)]
    pub pe_tp1_close: String,
    #[serde(default)]
    pub pe_tp2_pct: String,
    #[serde(default)]
    pub pe_tp2_close: String,
    #[serde(default)]
    pub pe_tp3_pct: String,
    #[serde(default)]
    pub pe_tp3_close: String,

    // ── Volatility & volume trading filter (NEW) ───────────────────────
    // "Only trade when the market looks like this." Maps to the server's
    // top-level `market_filter` object (spliced into
    // `indicator_config.market_filter`, exactly like `protective_exit`).
    // When `mf_enabled` is false (default) nothing is emitted and the bot
    // trades on every bar. Volatility bounds are entered as PERCENT in the UI
    // (60 = 60% annualized / 1.5 = 1.5% ATR) and converted to FRACTIONS at
    // submit time; volume bounds are entered in the unit the chosen metric
    // uses and sent verbatim.
    #[serde(default)]
    pub mf_enabled: bool,
    /// `"annualized_realized"` (default) or `"atr_percent"`.
    #[serde(default = "default_mf_vol_metric")]
    pub mf_volatility_metric: String,
    #[serde(default = "default_mf_vol_lookback")]
    pub mf_volatility_lookback_bars: String,
    #[serde(default)]
    pub mf_min_volatility: String,
    #[serde(default)]
    pub mf_max_volatility: String,
    /// `"relative"` (default), `"quote_notional"` or `"base_volume"`.
    #[serde(default = "default_mf_volume_metric")]
    pub mf_volume_metric: String,
    #[serde(default = "default_mf_volume_lookback")]
    pub mf_volume_lookback_bars: String,
    #[serde(default)]
    pub mf_min_volume: String,
    #[serde(default)]
    pub mf_max_volume: String,
    /// Require the scanner's deterministic range-compression breakout before
    /// opening a new position. Off by default.
    #[serde(default)]
    pub mf_require_range_compression_breakout: bool,
    /// Opt-in: also hold EXITS while outside the band. Off by default so a
    /// filter can never trap an open position.
    #[serde(default)]
    pub mf_block_exits: bool,

    // ── Sentiment entry gate ───────────────────────────────────────────
    // Maps to the server's top-level `sentiment_filter` (spliced into
    // `indicator_config.sentiment_filter`). Live-only: backtests can't replay
    // it. Bounds are 0–100 index points, sent verbatim.
    #[serde(default)]
    pub sf_enabled: bool,
    #[serde(default)]
    pub sf_min_index: String,
    #[serde(default)]
    pub sf_max_index: String,
    #[serde(default)]
    pub sf_min_confidence: String,
    #[serde(default)]
    pub sf_avoid_crowded_longs: bool,
    /// Trade through a missing / low-confidence reading instead of holding.
    #[serde(default)]
    pub sf_allow_when_unavailable: bool,
    /// The loaded bot already had a gate, so turning it off must be sent as
    /// `enabled: false` — omitting it would leave the stored gate in place.
    #[serde(default)]
    pub sf_loaded: bool,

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
    // Cash-and-carry (funding-yield) fields; used when bot_type == "cash_carry".
    #[serde(default)]
    pub cc_symbols: String,
    #[serde(default)]
    pub cc_total_quote: String,
    #[serde(default)]
    pub cc_min_funding: String,
    #[serde(default)]
    pub cc_max_symbols: String,
    #[serde(default)]
    pub cc_perp_leverage: String,
    // Funding-fade fields; used when bot_type == "funding_fade".
    #[serde(default)]
    pub fd_symbols: String,
    #[serde(default)]
    pub fd_total_quote: String,
    #[serde(default)]
    pub fd_gate_quantile: String,
    #[serde(default)]
    pub fd_hold_hours: String,
    #[serde(default)]
    pub fd_z_window: String,
    /// Persistence filter: skip when funding is sustained-crowded (a trend).
    #[serde(default)]
    pub fd_persistence_filter: bool,
    // Market-making fields; used when bot_type == "market_making". EXPERIMENTAL —
    // not a validated return edge (kept out of the strategy library on purpose).
    #[serde(default)]
    pub mm_half_spread_bps: String,
    #[serde(default)]
    pub mm_levels: String,
    #[serde(default)]
    pub mm_level_spacing_bps: String,
    #[serde(default)]
    pub mm_order_size_base: String,
    #[serde(default)]
    pub mm_max_inventory_base: String,
    #[serde(default)]
    pub mm_inventory_skew_bps: String,
    #[serde(default)]
    pub mm_refresh_bps: String,
    #[serde(default)]
    pub mm_stop_lower: String,
    #[serde(default)]
    pub mm_stop_upper: String,
    #[serde(default)]
    pub mm_price_scale: String,
    #[serde(default)]
    pub mm_quantity_scale: String,
    // Donchian breakout fields; used when bot_type == "donchian". EXPERIMENTAL —
    // not a validated return edge (kept out of the strategy library on purpose).
    #[serde(default)]
    pub dn_entry_period: String,
    #[serde(default)]
    pub dn_exit_period: String,
    #[serde(default)]
    pub dn_order_size_base: String,
    #[serde(default)]
    pub dn_allow_short: bool,
    #[serde(default)]
    pub dn_trade_dependency: bool,
    #[serde(default)]
    pub dn_failsafe_period: String,
    #[serde(default)]
    pub dn_atr_period: String,
    #[serde(default)]
    pub dn_stop_atr_mult: String,
    #[serde(default)]
    pub dn_quantity_scale: String,
    // Composite fields; used when bot_type == "composite". Users pick the
    // voting signals and every setting (see components::composite_form).
    #[serde(default)]
    pub cp_members: Vec<crate::components::composite_form::CompositeMemberForm>,
    #[serde(default)]
    pub cp_vol_target_enabled: bool,
    #[serde(default)]
    pub cp_target_vol_pct: String,
    #[serde(default)]
    pub cp_vol_lookback_bars: String,
    #[serde(default)]
    pub cp_rebalance_band_pct: String,
    #[serde(default)]
    pub cp_max_weight_pct: String,
    /// The catalog preset's composite_config (JSON) when the form was filled
    /// from one. If the submitted config differs, the preset id is dropped so
    /// a user-edited composite is never shown as the tested preset.
    #[serde(default)]
    pub cp_preset_config: String,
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
    /// Risk limits for the "Risk management" step. These are NOT part of the
    /// `/api/bots` payload and never touch `indicator_config` — the risk layer
    /// keeps them in its own table, so the submit flow POSTs them separately to
    /// `/api/risk/limits` (scope_type="bot") once the bot id is known.
    /// `RiskForm::default()` means "every field blank" = no limits set, in
    /// which case no extra request is made at all.
    ///
    /// `pub(crate)` to match `RiskForm`'s own visibility — the risk field set is
    /// an internal detail shared with `risk_management_panel`, not part of this
    /// crate's public surface.
    #[serde(default)]
    pub(crate) risk: RiskForm,
}

impl Default for BotFormState {
    fn default() -> Self {
        Self {
            name: String::new(),
            // On-chain by default: a wallet is all a first-time user needs.
            // The engine routes "wallet" bots to the cheapest venue.
            broker: "wallet".to_string(),
            symbol: String::new(),
            watchlist: String::new(),
            quantity: String::new(),
            position_sizing_mode: "fixed_quantity".to_string(),
            balance_allocation_pct: String::new(),
            risk_per_trade_pct: String::new(),
            order_notional_usd: String::new(),
            risk_distribution_enabled: false,
            risk_distribution_scheme: "inverse_vol".to_string(),
            risk_distribution_max_pairs: String::new(),
            risk_distribution_per_pair_cap_pct: String::new(),
            risk_distribution_min_weight_pct: String::new(),
            risk_distribution_vol_lookback: String::new(),
            leverage: "1".to_string(),
            margin_type: String::new(),
            position_side: String::new(),
            // Default to 1h — distribution_sample.py shows this is where the
            // engine is consistently profitable. Users can opt down to 15m/5m
            // via the discouraged-timeframe chips if they understand the risk.
            timeframe: "1h".to_string(),
            sensitivity_buy: "1.0".to_string(),
            sensitivity_sell: "1.0".to_string(),
            // Lowered from 0.95 → 0.5 for usable previews. The strategy fires
            // when |buy − sell| > threshold × (buy + sell); 0.95 needs near-
            // unanimous signals and produces 0 trades on most real data.
            // Users wanting hyper-conservative gating can crank it back up.
            threshold: "0.5".to_string(),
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
            rsi_period: "14".to_string(),
            macd_fast: "12".to_string(),
            macd_slow: "26".to_string(),
            ema_exponent: "1.0".to_string(),
            bollinger_exponent: "1.15".to_string(),
            macd_exponent: "1.25".to_string(),
            rsi_exponent: "1.15".to_string(),
            vwap_exponent: "3.0".to_string(),
            ichimoku_exponent: "1.5".to_string(),
            selling_exponent: "2.5".to_string(),
            buying_exponent: "1.0".to_string(),
            strategy_mode: "mean_reversion".to_string(),
            strategy_template_id: String::new(),
            adx_filter_min: String::new(),
            adx_filter_max: String::new(),
            regime_adx_threshold: "25".to_string(),
            regime_enabled: false,
            regime_hysteresis_days: "7".to_string(),
            regime_adx_trending_threshold: "22".to_string(),
            regime_vol_high_threshold: "0.85".to_string(),
            regime_trade_bull_trending: true,
            regime_trade_bear_trending: false,
            regime_trade_choppy_low_vol: false,
            regime_trade_choppy_high_vol: false,
            pe_enabled: false,
            exit_sell_pct: String::new(),
            pe_advanced: false,
            pe_stop_loss_pct: String::new(),
            pe_stop_close_fraction: String::new(),
            pe_take_profit_pct: String::new(),
            pe_trailing_activate_pct: String::new(),
            pe_trailing_distance_pct: String::new(),
            pe_break_even_after_pct: String::new(),
            pe_max_hold_bars: String::new(),
            pe_max_hold_secs: String::new(),
            pe_tp1_pct: String::new(),
            pe_tp1_close: String::new(),
            pe_tp2_pct: String::new(),
            pe_tp2_close: String::new(),
            pe_tp3_pct: String::new(),
            pe_tp3_close: String::new(),
            // Volatility / volume filter: off, with the same lookback defaults
            // the server's `MarketFilterConfig::default()` uses.
            mf_enabled: false,
            mf_volatility_metric: default_mf_vol_metric(),
            mf_volatility_lookback_bars: default_mf_vol_lookback(),
            mf_min_volatility: String::new(),
            mf_max_volatility: String::new(),
            mf_volume_metric: default_mf_volume_metric(),
            mf_volume_lookback_bars: default_mf_volume_lookback(),
            mf_min_volume: String::new(),
            mf_max_volume: String::new(),
            mf_require_range_compression_breakout: false,
            mf_block_exits: false,
            sf_enabled: false,
            sf_min_index: String::new(),
            sf_max_index: String::new(),
            sf_min_confidence: String::new(),
            sf_avoid_crowded_longs: false,
            sf_allow_when_unavailable: false,
            sf_loaded: false,
            indicator_config: String::new(),
            bot_type: "signal".to_string(),
            grid_lower_price: String::new(),
            grid_upper_price: String::new(),
            grid_count: "10".to_string(),
            grid_total_quote: String::new(),
            grid_spacing: "arithmetic".to_string(),
            grid_stop_lower: String::new(),
            grid_stop_upper: String::new(),
            cc_symbols: String::new(),
            cc_total_quote: String::new(),
            cc_min_funding: "0".to_string(),
            cc_max_symbols: String::new(),
            cc_perp_leverage: "1".to_string(),
            fd_symbols: "BTCUSDT, ETHUSDT".to_string(),
            fd_total_quote: String::new(),
            fd_gate_quantile: "0.50".to_string(),
            fd_hold_hours: "24".to_string(),
            fd_z_window: "30".to_string(),
            // Recommended funding-fade config.
            fd_persistence_filter: true,
            mm_half_spread_bps: "10".to_string(),
            mm_levels: "1".to_string(),
            mm_level_spacing_bps: "0".to_string(),
            mm_order_size_base: String::new(),
            mm_max_inventory_base: String::new(),
            mm_inventory_skew_bps: "0".to_string(),
            mm_refresh_bps: "5".to_string(),
            mm_stop_lower: String::new(),
            mm_stop_upper: String::new(),
            mm_price_scale: String::new(),
            mm_quantity_scale: String::new(),
            dn_entry_period: "20".to_string(),
            dn_exit_period: "10".to_string(),
            dn_order_size_base: String::new(),
            dn_allow_short: false,
            dn_trade_dependency: false,
            dn_failsafe_period: String::new(),
            dn_atr_period: String::new(),
            dn_stop_atr_mult: String::new(),
            dn_quantity_scale: String::new(),
            cp_members: Vec::new(),
            cp_vol_target_enabled: false,
            cp_target_vol_pct: String::new(),
            cp_vol_lookback_bars: String::new(),
            cp_rebalance_band_pct: String::new(),
            cp_max_weight_pct: String::new(),
            cp_preset_config: String::new(),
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
            risk: RiskForm::default(),
        }
    }
}

/// Plain-language rendering of the entry gates configured in the form. Keeping
/// this beside `BotFormState` means the copy always describes the same fields
/// that are serialized into the live bot and the backtest request.
fn market_condition_summary(form: &BotFormState) -> String {
    let mut conditions = Vec::new();

    if form.regime_enabled {
        let mut regimes = Vec::new();
        if form.regime_trade_bull_trending { regimes.push("bull trend"); }
        if form.regime_trade_bear_trending { regimes.push("bear trend"); }
        if form.regime_trade_choppy_low_vol { regimes.push("calm range"); }
        if form.regime_trade_choppy_high_vol { regimes.push("volatile chop"); }

        if regimes.is_empty() {
            conditions.push("no market regimes (the bot will stay in cash)".to_string());
        } else {
            conditions.push(format!("regime is {}", regimes.join(" or ")));
        }
    }

    if form.mf_enabled {
        let metric = if form.mf_volatility_metric == "atr_percent" {
            "ATR"
        } else {
            "annualized volatility"
        };
        match (form.mf_min_volatility.trim(), form.mf_max_volatility.trim()) {
            ("", "") => {}
            (min, "") => conditions.push(format!("{metric} is at least {min}%")),
            ("", max) => conditions.push(format!("{metric} is no more than {max}%")),
            (min, max) => conditions.push(format!("{metric} is between {min}% and {max}%")),
        }

        match (form.mf_min_volume.trim(), form.mf_max_volume.trim()) {
            ("", "") => {}
            (min, "") => conditions.push(format!("volume is at least {min}")),
            ("", max) => conditions.push(format!("volume is no more than {max}")),
            (min, max) => conditions.push(format!("volume is between {min} and {max}")),
        }
    }

    if form.sf_enabled {
        match (form.sf_min_index.trim(), form.sf_max_index.trim()) {
            ("", "") => {}
            (min, "") => conditions.push(format!("the sentiment index is at least {min}")),
            ("", max) => conditions.push(format!("the sentiment index is no more than {max}")),
            (min, max) => conditions.push(format!("the sentiment index is between {min} and {max}")),
        }
        if form.sf_avoid_crowded_longs {
            conditions.push("longs are not crowded".to_string());
        }
    }

    let mut summary = if conditions.is_empty() {
        "No entry conditions are enabled: the bot may trade in any market condition.".to_string()
    } else {
        format!("Open new trades only when {}.", conditions.join(" AND "))
    };
    if form.sf_enabled && !conditions.is_empty() {
        summary.push_str(" The sentiment conditions apply to the live bot only; backtests run without them.");
    }
    summary
}

/// The `sentiment_filter` object for the payload, or `None` when there is
/// nothing to send (gate off and never stored).
fn sentiment_filter_payload(form: &BotFormState) -> Option<Value> {
    let num = |s: &str| -> Option<f64> {
        let t = s.trim();
        if t.is_empty() { None } else { t.parse::<f64>().ok() }
    };
    if !form.sf_enabled {
        return form.sf_loaded.then(|| serde_json::json!({ "enabled": false }));
    }
    let mut sf = serde_json::Map::new();
    sf.insert("enabled".into(), Value::Bool(true));
    for (key, value) in [
        ("min_index", num(&form.sf_min_index)),
        ("max_index", num(&form.sf_max_index)),
        ("min_confidence", num(&form.sf_min_confidence)),
    ] {
        if let Some(v) = value {
            sf.insert(key.into(), serde_json::json!(v));
        }
    }
    sf.insert("avoid_crowded_longs".into(), Value::Bool(form.sf_avoid_crowded_longs));
    sf.insert(
        "when_unavailable".into(),
        Value::String(if form.sf_allow_when_unavailable { "allow" } else { "hold" }.into()),
    );
    Some(Value::Object(sf))
}

/// Standard timeframes shown as chips. 30m, 1h, 2h, 4h, 1d are neutral —
/// no preference signal in the UI. We don't push longer timeframes
/// (multi-day) since most users want daily activity at the most.
const COMMON_TIMEFRAMES: &[&str] = &["30m", "1h", "2h", "4h", "1d"];

/// Short timeframes — kept selectable but flagged in the UI. The same
/// engine + param surface produces a much worse distribution at
/// 15m/5m/1m (most random configs lose money + fee drag eats the
/// edge), so we warn rather than silently let users pick them.
const SHORT_TIMEFRAMES: &[&str] = &["1m", "5m", "15m"];

#[component]
pub fn BotForm(
    on_created: EventHandler<String>,
    /// Optional handler invoked when the user clicks "Publish to Marketplace".
    /// Receives the built bot-config payload as JSON so the parent can wrap it
    /// in marketplace metadata (title, description, risk) and POST it. The
    /// button only renders when this is set — `BotForm` never publishes itself.
    #[props(default)] on_publish: Option<EventHandler<Value>>,
    #[props(default)] on_research: Option<EventHandler<BotResearchRequest>>,
    /// Optional handler invoked when the user clicks "Register API keys".
    /// Receives the currently-selected broker slug so parents can pre-select
    /// it in their credentials panel and the user just pastes their keys.
    /// Empty string means no broker chosen yet. When omitted, the button
    /// falls back to opening `/profile?tab=brokers` in a new tab so the
    /// form keeps working anywhere it's mounted (modals, standalone pages).
    #[props(default)] on_register_credential: Option<EventHandler<String>>,
    #[props(default = Vec::<StoredCredentialOption>::new())] credentials: Vec<StoredCredentialOption>,
    #[props(default = Vec::<SupportedBrokerOption>::new())] brokers: Vec<SupportedBrokerOption>,
    /// Optional strategy-template id to auto-apply (e.g. set by the dashboard
    /// "Strategies" tab's "Use this strategy" button). Reactive: when it changes
    /// to a new id, the matching template is applied once the catalog has loaded.
    #[props(default)] preset: Option<ReadOnlySignal<Option<String>>>,
) -> Element {
    let language_ctx = use_context::<Signal<Language>>();
    let language = *language_ctx.read();

    let mut form = use_signal(BotFormState::default);
    let mut connected_creds = use_signal(Vec::<StoredCredentialOption>::new);
    // The shared `RiskFieldsSections` component owns its values through a
    // `Signal<RiskForm>`, so the risk step edits this signal and an effect
    // mirrors it into `form.risk`. `form` stays the single source of truth for
    // everything downstream (submit reads `risk_form` directly as well, so a
    // value typed and immediately submitted can't be lost to effect timing).
    let risk_form = use_signal(RiskForm::default);
    use_effect(move || {
        let next = risk_form.read().clone();
        if form.peek().risk != next {
            form.with_mut(|f| f.risk = next);
        }
    });
    let mut quick_risk = use_signal(|| QuickLaunchRisk::Balanced);
    let mut quick_style = use_signal(|| QuickLaunchStyle::Swing);
    // Which "starting point" currently governs the strategy profile: a validated
    // template (`applied_template` non-empty) OR the quick style/risk presets.
    // They are mutually exclusive — applying one clears the other — so the
    // highlighted control always matches the live config the form will submit,
    // and there is no ambiguity about which selection won.
    let mut quick_active = use_signal(|| false);
    // Which of the two setup paths the Strategy step shows. Defaults to `Proven`
    // (the recommended validated-library path). A segmented control lets the user
    // switch; the effect below keeps it on `Proven` whenever a template governs
    // (e.g. applied via deep-link) so the visible tab always matches the config.
    let mut strategy_setup = use_signal(|| StrategySetup::Proven);
    // Curated, validated, regime-tagged strategy library (single source of
    // truth = backend /api/strategy-library). None while loading.
    let strategy_library = use_resource(|| async move { fetch_strategy_library().await });
    // The id of the template the user applied (for the active-card highlight).
    let mut applied_template = use_signal(String::new);
    // A governing template always means the Proven path is the active one.
    use_effect(move || {
        if !applied_template.read().is_empty() {
            strategy_setup.set(StrategySetup::Proven);
        }
    });
    // Deep-link: when arriving from the Trading Presets page as
    // `/dashboard?strategy=<id>`, auto-apply that template once the catalog
    // loads. Runs again when the resource resolves; the applied_template guard
    // makes it idempotent so we never clobber the user's later edits.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        if !applied_template.read().is_empty() {
            return;
        }
        let lib = strategy_library.read();
        let Some(list) = lib.as_ref() else { return };
        if list.is_empty() {
            return;
        }
        let want = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .unwrap_or_default()
            .trim_start_matches('?')
            .split('&')
            .find_map(|kv| kv.strip_prefix("strategy=").map(|s| s.to_string()));
        if let Some(id) = want {
            if let Some(tpl) = list.iter().find(|t| t.id == id).cloned() {
                form.with_mut(|f| apply_strategy_template(f, &tpl));
                applied_template.set(tpl.id);
            }
        }
    });
    // Reactive `preset` prop (dashboard "Strategies" tab → "Use this strategy"):
    // apply whenever it changes to a new id, even after the user has applied
    // another template. `last_preset` makes it idempotent per distinct value so
    // it never fights the user's manual in-form picks.
    #[cfg(target_arch = "wasm32")]
    {
        let mut last_preset = use_signal(String::new);
        use_effect(move || {
            let Some(sig) = preset else { return };
            let want = sig.read().clone().unwrap_or_default();
            if want.is_empty() || want == *last_preset.read() {
                return;
            }
            let lib = strategy_library.read();
            let Some(list) = lib.as_ref() else { return };
            if let Some(tpl) = list.iter().find(|t| t.id == want).cloned() {
                form.with_mut(|f| apply_strategy_template(f, &tpl));
                applied_template.set(tpl.id);
                last_preset.set(want);
            }
        });
    }
    // The Raw JSON box starts EMPTY. An empty box means "just use the form" —
    // the create/merge path already falls back to the form fields — so users
    // aren't shown a pre-filled JSON blob they never wrote. It's populated only
    // when the user (or a "Load …"/"Build from form" button) explicitly fills
    // it. The sync effect below leaves an empty box untouched.
    let mut advanced_payload = use_signal(String::new);
    // ── Two-way sync: basic form ⇄ raw-JSON editor ─────────────────────────
    // The form is the canonical state. This effect regenerates the JSON box
    // whenever the form's *effective bot config* diverges from what the box
    // already encodes. The box→form direction is driven directly by the
    // textarea/preset handlers below (they parse the JSON through
    // `apply_payload_to_form`), so the two never drift.
    //
    // The guard compares both sides through `apply_payload_to_form` ("does this
    // JSON mean the same bot?") rather than by raw string. That preserves a rich
    // payload — preset envelopes, hand formatting, research blocks, indicator
    // keys with no form field — whenever it already agrees with the form, and
    // only rewrites the box to the canonical mirror when a *basic-form* edit
    // actually changed the config. Because the rewrite sets the box exactly
    // equal to the mirror, the next pass always compares equal: it cannot loop.
    use_effect(move || {
        // Read `form` first so this effect always re-subscribes to it.
        let snapshot = form.read().clone();
        // An empty box is intentional ("use the form"). Don't auto-fill it — the
        // user asked for a clean box until they choose to populate it.
        if advanced_payload.peek().trim().is_empty() {
            return;
        }
        let mirror = serde_json::to_string_pretty(&bot_payload_from_form_or_default(&snapshot))
            .unwrap_or_else(|_| "{}".to_string());
        let effective = |raw: &str| -> Option<BotFormState> {
            serde_json::from_str::<Value>(raw).ok().map(|v| {
                let mut probe = BotFormState::default();
                apply_payload_to_form(&mut probe, &v);
                probe
            })
        };
        let mirror_effective = effective(&mirror);
        // `peek` (not `read`) so the effect subscribes only to `form` — editing
        // the box never re-triggers this effect on its own.
        if mirror_effective.is_some() && effective(&advanced_payload.peek()) == mirror_effective {
            return; // box already encodes this exact config — leave it untouched
        }
        advanced_payload.set(mirror);
    });
    let status = use_signal(|| Option::<(String, StatusKind)>::None);
    // Most-recent backtest / monte carlo result returned by the parent's research
    // handler. Rendered as rich cards under the form so the user sees full detail
    // without leaving the page.
    let last_backtest_result = use_signal(|| Option::<Value>::None);
    let last_simulation_result = use_signal(|| Option::<Value>::None);
    let last_walk_forward_result = use_signal(|| Option::<Value>::None);
    let last_research_report_result = use_signal(|| Option::<Value>::None);
    let is_submitting = use_signal(|| false);
    // Per-button "in flight" flags. Set on click, cleared when the parent's
    // set_form_status callback fires with a non-Info kind (Success/Error =
    // run finished). Drives the inline spinner on each research button.
    let is_running_backtest = use_signal(|| false);
    let is_running_monte_carlo = use_signal(|| false);
    let is_running_walk_forward = use_signal(|| false);
    let is_running_research_report = use_signal(|| false);
    // Errors render only after the user attempts to create. Prevents the
    // empty-form-on-first-render from flashing a wall of red text.
    let mut submitted = use_signal(|| false);
    // Which wizard step is showing: 0 = Basics, 1 = Strategy, 2 = Sizing & Risk,
    // 3 = Review & Launch. Every section stays mounted (hidden via `display`) so
    // form state, effects and submit-time validation are unaffected by stepping.
    let mut wizard_step = use_signal(|| 0usize);
    // Bring the top of the form into view whenever the step changes, so each step
    // starts at its heading rather than wherever the last one was scrolled to.
    // Skips the initial mount so simply loading the page never yanks the scroll.
    #[cfg(target_arch = "wasm32")]
    let mut wizard_scrolled_once = use_signal(|| false);
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let _ = wizard_step.read();
        if !*wizard_scrolled_once.peek() {
            wizard_scrolled_once.set(true);
            return;
        }
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("bot-form-wizard-top"))
        {
            el.scroll_into_view_with_bool(true);
        }
    });

    // Read the form snapshot once per render so all derived strings stay coherent.
    let form_state = form.read().clone();

    // Stored credentials plus any connected in this session (e.g. a Hyperliquid
    // wallet approval), so a fresh connection is selectable without a reload.
    let creds_ref: Vec<StoredCredentialOption> = credentials
        .iter()
        .chain(connected_creds.read().iter())
        .cloned()
        .collect();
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
    let is_hyperliquid = broker.eq_ignore_ascii_case("hyperliquid");
    let has_stored_credential = !form_state.credential_id.trim().is_empty();
    let has_inline_credentials = !form_state.api_key.trim().is_empty()
        && !form_state.secret_key.trim().is_empty();

    // The raw-JSON override is authoritative at submit time when it contains
    // meaningful content. Parse it here so any required-field check below can
    // be skipped when the user has already provided that key through the JSON
    // editor — otherwise the form would block a perfectly valid submit.
    let advanced_parsed: Option<Value> = {
        let raw = advanced_payload.read().clone();
        if should_use_advanced_payload(&raw) {
            serde_json::from_str(&raw).ok()
        } else {
            None
        }
    };
    let adv_has = |key: &str| advanced_field_present(&advanced_parsed, key);
    let adv_has_credentials =
        adv_has("credential_id") || (adv_has("api_key") && adv_has("secret_key"));

    let position_sizing_mode = if form_state.position_sizing_mode.trim().is_empty() {
        "fixed_quantity".to_string()
    } else {
        form_state.position_sizing_mode.trim().to_string()
    };

    // Required-mark booleans. These are reused by the label rendering further
    // down so the asterisk only appears when the field is actually required
    // for *this* submit (mode + advanced-JSON contents considered).
    let name_required = !adv_has("name");
    let broker_required = !adv_has("broker");
    let symbol_required = !adv_has("symbol");
    let chain_required =
        broker.eq_ignore_ascii_case("onchain") && !adv_has("chain");
    let quantity_required =
        position_sizing_mode == "fixed_quantity" && !adv_has("quantity");
    let balance_pct_required =
        position_sizing_mode == "percent_of_equity" && !adv_has("balance_allocation_pct");
    let risk_pct_required =
        position_sizing_mode == "risk_per_trade" && !adv_has("risk_per_trade_pct");
    let notional_required =
        position_sizing_mode == "fixed_notional" && !adv_has("order_notional_usd");

    if name_required && name.is_empty() {
        let msg = t(language, "bot_form.error.name_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("name", msg);
    }
    if broker_required && broker.is_empty() {
        let msg = t(language, "bot_form.error.broker_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("broker", msg);
    }
    if symbol_required && symbol.is_empty() {
        let msg = t(language, "bot_form.error.symbol_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("symbol", msg);
    }
    if chain_required && form_state.chain.trim().is_empty() {
        let msg = t(language, "bot_form.error.chain_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("chain", msg);
    }
    if quantity_required && form_state.quantity.trim().is_empty() {
        let msg = t(language, "bot_form.error.quantity_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("quantity", msg);
    }
    if !matches!(
        position_sizing_mode.as_str(),
        "fixed_quantity" | "percent_of_equity" | "risk_per_trade" | "vol_targeted" | "fixed_notional"
    ) {
        let msg = t(language, "bot_form.error.sizing_mode_invalid").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("sizing_mode", msg);
    }
    if notional_required && form_state.order_notional_usd.trim().is_empty() {
        let msg = t(language, "bot_form.error.notional_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("order_notional_usd", msg);
    }
    if !indicator_valid {
        let msg = t(language, "bot_form.error.indicator_invalid").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("indicator_config", msg);
    }

    // ── typed sub-config gating for market_making / donchian (step 1) ─────────
    // These mirror the bounds enforced in bot_payload_from_form so the wizard can
    // block Next/Submit on invalid input instead of only erroring at submit time.
    // Blank required fields are flagged so the step can't be skipped empty.
    {
        // Positive-required numeric field: present, parses, strictly > 0.
        // Takes the error sinks as params (not captured) so the inline checks
        // below can borrow them freely.
        fn req_pos(
            key: &'static str,
            label: &str,
            raw: &str,
            errors: &mut Vec<String>,
            fe: &mut BTreeMap<&'static str, String>,
        ) {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                let msg = format!("{label} is required.");
                errors.push(msg.clone());
                fe.insert(key, msg);
            } else if !matches!(trimmed.parse::<f64>(), Ok(v) if v > 0.0) {
                let msg = format!("{label} must be a number greater than 0.");
                errors.push(msg.clone());
                fe.insert(key, msg);
            }
        }
        if form_state.bot_type == "market_making" {
            // half_spread_bps: > 0 and <= 5000.
            {
                let trimmed = form_state.mm_half_spread_bps.trim();
                if trimmed.is_empty() {
                    let msg = "Half-spread (bps) is required.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("mm_half_spread_bps", msg);
                } else if !matches!(trimmed.parse::<f64>(), Ok(v) if v > 0.0 && v <= 5000.0) {
                    let msg = "Half-spread (bps) must be > 0 and <= 5000.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("mm_half_spread_bps", msg);
                }
            }
            // levels: integer in [1, 50].
            {
                let trimmed = form_state.mm_levels.trim();
                if trimmed.is_empty() {
                    let msg = "Levels is required.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("mm_levels", msg);
                } else if !matches!(trimmed.parse::<i64>(), Ok(v) if (1..=50).contains(&v)) {
                    let msg = "Levels must be a whole number between 1 and 50.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("mm_levels", msg);
                }
            }
            req_pos("mm_order_size_base", "Order size (base)", &form_state.mm_order_size_base, &mut validation_errors, &mut field_errors);
            req_pos("mm_max_inventory_base", "Max inventory (base)", &form_state.mm_max_inventory_base, &mut validation_errors, &mut field_errors);
            req_pos("mm_refresh_bps", "Refresh (bps)", &form_state.mm_refresh_bps, &mut validation_errors, &mut field_errors);
            // stop_upper must exceed stop_lower when both are set.
            if let (Ok(lo), Ok(hi)) = (
                form_state.mm_stop_lower.trim().parse::<f64>(),
                form_state.mm_stop_upper.trim().parse::<f64>(),
            ) {
                if hi <= lo {
                    let msg = "Stop upper must be strictly greater than stop lower.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("mm_stop_upper", msg);
                }
            }
        }
        if form_state.bot_type == "composite" {
            if let Err(msg) = crate::components::composite_form::build_config(&form_state) {
                validation_errors.push(msg.clone());
                field_errors.insert("cp_config", msg);
            }
        }
        if form_state.bot_type == "donchian" {
            // entry_period: integer in [2, 1000].
            let entry_val = form_state.dn_entry_period.trim().parse::<i64>().ok();
            {
                let trimmed = form_state.dn_entry_period.trim();
                if trimmed.is_empty() {
                    let msg = "Entry period is required.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("dn_entry_period", msg);
                } else if !matches!(entry_val, Some(v) if (2..=1000).contains(&v)) {
                    let msg = "Entry period must be a whole number between 2 and 1000.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("dn_entry_period", msg);
                }
            }
            // exit_period: integer >= 1 and <= entry_period.
            {
                let trimmed = form_state.dn_exit_period.trim();
                let exit_val = trimmed.parse::<i64>().ok();
                if trimmed.is_empty() {
                    let msg = "Exit period is required.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("dn_exit_period", msg);
                } else if !matches!(exit_val, Some(v) if v >= 1)
                    || matches!((exit_val, entry_val), (Some(x), Some(e)) if x > e)
                {
                    let msg = "Exit period must be >= 1 and <= entry period.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("dn_exit_period", msg);
                }
            }
            req_pos("dn_order_size_base", "Order size (base)", &form_state.dn_order_size_base, &mut validation_errors, &mut field_errors);
            // failsafe_period: when set, > entry_period and <= 1000.
            if !form_state.dn_failsafe_period.trim().is_empty() {
                let fs = form_state.dn_failsafe_period.trim().parse::<i64>().ok();
                let ok = matches!((fs, entry_val), (Some(f), Some(e)) if f > e && f <= 1000)
                    || matches!(fs, Some(f) if entry_val.is_none() && (1..=1000).contains(&f));
                if !ok {
                    let msg = "Failsafe period must be > entry period and <= 1000.".to_string();
                    validation_errors.push(msg.clone());
                    field_errors.insert("dn_failsafe_period", msg);
                }
            }
        }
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
    let label_notional = t(language, "bot_form.field.notional_usd");
    validate_non_negative("order_notional_usd", label_notional, &form_state.order_notional_usd, &mut validation_errors);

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

    if balance_pct_required && form_state.balance_allocation_pct.trim().is_empty() {
        let msg = t(language, "bot_form.error.balance_pct_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("balance_pct", msg);
    }
    if risk_pct_required && form_state.risk_per_trade_pct.trim().is_empty() {
        let msg = t(language, "bot_form.error.risk_pct_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("risk_pct", msg);
    }
    if !form_state.simulation_mode
        && broker_requires_keys
        && !has_stored_credential
        && !has_inline_credentials
        && !adv_has_credentials
    {
        let msg = t(language, "bot_form.error.live_credential_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("credential", msg);
    }
    if !form_state.simulation_mode
        && broker.eq_ignore_ascii_case("coinbase")
        && !has_stored_credential
        && has_inline_credentials
        && form_state.passphrase.trim().is_empty()
        && !adv_has("passphrase")
        && !adv_has("credential_id")
    {
        let msg = t(language, "bot_form.error.passphrase_required").to_string();
        validation_errors.push(msg.clone());
        field_errors.insert("passphrase", msg);
    }

    // Map each active field error to the wizard step that owns its input, so the
    // stepper can flag which step still needs attention (surfaced once the user
    // has attempted a step advance or launch). Computed from the full error map
    // before it is shadowed to empty for the "don't flash red on load" rule.
    let mut step_blocking = [false; 4];
    for key in field_errors.keys() {
        let step = match *key {
            "name" | "broker" | "symbol" | "chain" => 0,
            // Typed sub-config for grid/market_making/donchian renders in step 1.
            k if k.starts_with("mm_") || k.starts_with("dn_") => 1,
            "sizing_mode" | "quantity" | "balance_pct" | "risk_pct"
            | "order_notional_usd" | "leverage" => 2,
            _ => 3,
        };
        step_blocking[step] = true;
    }

    let can_submit = validation_errors.is_empty();
    let show_errors = *submitted.read();
    // Hide validation noise on first render: keep can_submit accurate but don't
    // surface field-level red text until the user actually clicks Create.
    let field_errors = if show_errors { field_errors } else { BTreeMap::new() };
    // Primary CTA stays enabled even when invalid — clicking it reveals errors.
    // Secondary research buttons (Backtest/Monte Carlo) remain gated on validity.
    let submit_disabled = *is_submitting.read();
    let research_disabled = !can_submit || *is_submitting.read();

    let selected_broker_label = brokers_ref
        .iter()
        .find(|item| item.slug == broker)
        .map(|item| item.label.clone())
        .unwrap_or_else(|| t(language, "bot_form.summary.no_broker").to_string());

    let filtered_creds: Vec<StoredCredentialOption> = if broker.is_empty() {
        creds_ref.clone()
    } else {
        creds_ref
            .iter()
            .filter(|c| c.broker.eq_ignore_ascii_case(&broker))
            .cloned()
            .collect()
    };
    let no_creds_for_broker = !broker.is_empty() && filtered_creds.is_empty();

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
        "fixed_notional" => {
            let amt = if form_state.order_notional_usd.trim().is_empty() {
                "--".to_string()
            } else {
                form_state.order_notional_usd.trim().to_string()
            };
            format!("${} {}", amt, t(language, "bot_form.summary.notional_short"))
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

    // Strategy step: which setup path is active, and whether to show the manual
    // "trading method" picker. The method block is hidden on the Proven path
    // (the template sets it) but always shown for grid bots so its price-range
    // config stays reachable.
    let current_setup = *strategy_setup.read();
    let show_method_section = current_setup == StrategySetup::Custom
        || form_state.bot_type == "grid"
        || form_state.bot_type == "market_making"
        || form_state.bot_type == "donchian"
        || form_state.bot_type == "composite";

    // Wizard step labels (title, subtitle) and the currently-showing step.
    let current_step = *wizard_step.read();
    let step_meta: [(&str, &str); 4] = [
        ("Basics", "Name · market · mode"),
        ("Strategy", "How it decides to trade"),
        ("Sizing & Risk", "Size · limits · exits"),
        ("Review", "Connect · confirm · launch"),
    ];

    // Risk-acknowledgement gate. A first-time launcher must explicitly accept
    // the automated-trading risk disclosure before any bot is created; the
    // choice is remembered so returning users aren't re-prompted.
    let mut risk_acked = use_signal(risk_disclosure_acknowledged);
    let mut show_risk_modal = use_signal(|| false);

    // Bot-creation logic, factored out so both the submit button (when risk is
    // already acknowledged) and the risk modal's accept button can trigger it
    // without duplicating the create flow.
    let submit_bot = move || {
        #[cfg(target_arch = "wasm32")]
        {
            let mut payload = form.read().clone();
            // Read the risk step straight from its own signal rather than
            // relying on the mirror effect having run — a limit typed and
            // immediately submitted must not be lost.
            let risk = risk_form.read().clone();
            payload.risk = risk.clone();
            let advanced = advanced_payload.read().clone();
            // `/api/bots` only accepts the FLAT shape (name/broker/symbol at the
            // root). A preset loads the richer "envelope" shape (bot fields under
            // `bot`, plus research blocks) into the box — but the form has already
            // absorbed it via two-way sync, so for an envelope we create from the
            // (flat) form. A flat power-user JSON is still sent verbatim.
            let advanced_is_envelope = serde_json::from_str::<Value>(&advanced)
                .ok()
                .map(|v| v.get("bot").is_some() || v.get("backtest").is_some())
                .unwrap_or(false);
            let use_advanced = !advanced_is_envelope && should_use_advanced_payload(&advanced);
            let mut form = form;
            let mut status = status;
            let mut is_submitting = is_submitting;
            let mut advanced_payload = advanced_payload;
            let mut submitted = submitted;
            let mut quick_risk = quick_risk;
            let mut quick_style = quick_style;
            let mut quick_active = quick_active;
            let mut applied_template = applied_template;
            let mut strategy_setup = strategy_setup;
            let mut wizard_step = wizard_step;
            let mut risk_acked = risk_acked;
            let mut show_risk_modal = show_risk_modal;
            let mut risk_form = risk_form;
            let on_created = on_created;
            is_submitting.set(true);
            status.set(None);
            spawn_local(async move {
                let result = if use_advanced {
                    create_bot_from_json(&advanced, &risk).await
                } else {
                    // For an envelope payload the form is the source of truth;
                    // skip the merge so nested `bot`/`backtest` keys don't leak
                    // into the flat create request.
                    let merge_src = if advanced_is_envelope { String::new() } else { advanced };
                    create_bot(&payload, &merge_src).await
                };
                match result {
                    // The bot was created either way. `risk_ok == false` means
                    // the limits the user configured did NOT make it to the
                    // server, so the message carries a warning and is shown as
                    // such instead of a plain success.
                    Ok((message, risk_ok)) => {
                        let kind = if risk_ok { StatusKind::Success } else { StatusKind::Error };
                        status.set(Some((message.clone(), kind)));
                        form.set(BotFormState::default());
                        risk_form.set(RiskForm::default());
                        // Fully clean the form for the next bot — including
                        // emptying the Raw JSON box rather than re-seeding it.
                        advanced_payload.set(String::new());
                        quick_risk.set(QuickLaunchRisk::Balanced);
                        quick_style.set(QuickLaunchStyle::Swing);
                        quick_active.set(false);
                        applied_template.set(String::new());
                        strategy_setup.set(StrategySetup::Proven);
                        submitted.set(false);
                        wizard_step.set(0);
                        on_created.call(message);
                    }
                    Err(err) => {
                        if err == ACK_LIVE_RISK_SENTINEL {
                            // Server has no durable acknowledgement yet (e.g. a
                            // returning user whose acceptance only lived in this
                            // browser before the gate existed). Re-show the
                            // disclosure; accepting it syncs the server, then
                            // retries the create.
                            risk_acked.set(false);
                            show_risk_modal.set(true);
                        } else {
                            status.set(Some((err, StatusKind::Error)));
                        }
                    }
                }
                is_submitting.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut status = status;
            status.set(Some((
                t(language, "bot_form.action.web_only").to_string(),
                StatusKind::Info,
            )));
        }
    };

    rsx! {
        div { class: "card bot-form-shell",
            style { {BOT_FORM_CSS} }
            h3 { class: "bot-form-heading",
                span { class: "bot-form-heading__kicker", {t(language, "bot_form.heading_kicker")} }
                {t(language, "bot_form.title")}
            }
            p { class: "bot-form-subheading", {t(language, "bot_form.subtitle")} }

            // ── Wizard progress: four clickable steps ───────────────────────
            div { id: "bot-form-wizard-top", class: "bot-form-stepper", role: "tablist",
                {(0..4usize).map(|i| {
                    let is_active = i == current_step;
                    let is_done = i < current_step;
                    let has_err = show_errors && step_blocking[i];
                    let marker = if has_err { "!".to_string() }
                        else if is_done { "✓".to_string() }
                        else { format!("{}", i + 1) };
                    let mut tab_class = String::from("bot-form-step-tab");
                    if is_active { tab_class.push_str(" is-active"); }
                    else if is_done { tab_class.push_str(" is-done"); }
                    if has_err { tab_class.push_str(" has-error"); }
                    let (title, sub) = step_meta[i];
                    rsx! {
                        button {
                            key: "{i}",
                            r#type: "button",
                            class: "{tab_class}",
                            onclick: move |_| wizard_step.set(i),
                            span { class: "bot-form-step-tab__marker", "{marker}" }
                            span { class: "bot-form-step-tab__text",
                                span { class: "bot-form-step-tab__title", "{title}" }
                                span { class: "bot-form-step-tab__sub", "{sub}" }
                            }
                        }
                    }
                })}
            }

            div { class: "bot-form-wizard",

            // ── Step 1 · Basics ─────────────────────────────────────────────
            div { class: if current_step == 0 { "bot-form-step" } else { "bot-form-step is-hidden" },

            // ── 1. Identity ─────────────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "01" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.identity.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.identity.desc")} }
                    }
                }
                div { class: "form-group",
                    label { class: "bot-form-field-label",
                        {t(language, "bot_form.field.name")}
                        if name_required { {required_mark(language)} }
                    }
                    input {
                        class: "bot-form-field",
                        r#type: "text",
                        placeholder: "{t(language, \"bot_form.field.name.placeholder\")}",
                        value: "{form_state.name}",
                        oninput: move |evt| form.with_mut(|f| f.name = evt.value()),
                    }
                    if let Some(msg) = field_errors.get("name").cloned() {
                        small { class: "bot-form-field-error", "{msg}" }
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
                            // Live is gated for cash-and-carry until basis-validation.
                            disabled: form_state.bot_type == "cash_carry",
                            class: if !form_state.simulation_mode && form_state.bot_type != "cash_carry" { "bot-form-chip is-active" } else { "bot-form-chip" },
                            onclick: move |_| form.with_mut(|f| {
                                if f.bot_type != "cash_carry" {
                                    f.simulation_mode = false;
                                }
                            }),
                            span { class: "bot-form-chip__title", {t(language, "bot_form.mode.live")} }
                            span { class: "bot-form-chip__sub",
                                if form_state.bot_type == "cash_carry" { "Gated — validating" } else { {t(language, "bot_form.mode.live.summary")} }
                            }
                        }
                    }
                }
            }

            // ── 2. Market ──────────────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "02" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.market.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.market.desc")} }
                    }
                }
                div { class: "form-grid",
                    div { class: "form-group",
                        label { class: "bot-form-field-label",
                            {t(language, "bot_form.field.broker")}
                            if broker_required { {required_mark(language)} }
                        }
                        // Combined broker selector. Top group = the user's
                        // connected brokers (so they can pick a key they've
                        // already saved in one shot); bottom group = the
                        // exchange catalog for connecting something new.
                        // Selecting a saved entry auto-fills both `broker`
                        // and `credential_id` so the user doesn't need to
                        // touch the second dropdown.
                        //
                        // Encoding: "saved::<credential_id>" for saved keys,
                        // bare slug otherwise. We resolve the broker slug
                        // from the credential when applying the change.
                        select {
                            class: "bot-form-field",
                            value: if !form_state.credential_id.is_empty() {
                                format!("saved::{}", form_state.credential_id)
                            } else {
                                form_state.broker.clone()
                            },
                            onchange: {
                                let creds_for_apply = creds_ref.clone();
                                move |evt: Event<FormData>| {
                                    let value = evt.value();
                                    if let Some(cid) = value.strip_prefix("saved::") {
                                        let cid = cid.to_string();
                                        let broker_slug = creds_for_apply
                                            .iter()
                                            .find(|c| c.credential_id == cid)
                                            .map(|c| c.broker.clone())
                                            .unwrap_or_default();
                                        form.with_mut(|f| {
                                            f.credential_id = cid.clone();
                                            f.broker = broker_slug.clone();
                                        });
                                    } else {
                                        // Picking a catalog entry resets the
                                        // saved-credential pointer so the user
                                        // can paste fresh keys for this broker.
                                        form.with_mut(|f| {
                                            f.credential_id = String::new();
                                            f.broker = value.clone();
                                        });
                                    }
                                }
                            },
                            option { value: "", disabled: true, {t(language, "bot_form.field.broker.placeholder")} }
                            if !creds_ref.is_empty() {
                                optgroup { label: "{t(language, \"bot_form.field.broker.your_brokers\")}",
                                    for cred in creds_ref.iter() {
                                        option { value: "saved::{cred.credential_id}",
                                            "{cred.label} — {cred.broker}"
                                        }
                                    }
                                }
                                optgroup { label: "{t(language, \"bot_form.field.broker.connect_new\")}",
                                    for broker_opt in brokers_ref.iter() {
                                        option { value: "{broker_opt.slug}", "{broker_opt.label}" }
                                    }
                                }
                            } else {
                                for broker_opt in brokers_ref.iter() {
                                    option { value: "{broker_opt.slug}", "{broker_opt.label}" }
                                }
                            }
                        }
                        if let Some(msg) = field_errors.get("broker").cloned() {
                            small { class: "bot-form-field-error", "{msg}" }
                        }
                        div { style: "margin-top: 0.4rem; display: flex; gap: 0.85rem; flex-wrap: wrap; font-size: 0.82rem;",
                            // Plain anchor with target=_blank. dioxus-router's source
                            // confirms it doesn't intercept anchors that opt into a
                            // new tab, and the broker-api-guide page is registered at
                            // `/:lang/broker-api-guide` so the deep link resolves
                            // server-side as long as the SPA fallback is configured.
                            {
                                let guide_href = format!("/{}/broker-api-guide", language.as_path());
                                rsx! {
                                    a {
                                        href: "{guide_href}",
                                        target: "_blank",
                                        rel: "noopener noreferrer",
                                        class: "bot-form-inline-link",
                                        {t(language, "bot_form.market.api_guide_link")}
                                    }
                                }
                            }
                            // "Register API keys" mirrors the Connect-section CTA so
                            // the path is reachable before the user even flips to Live
                            // mode. Passes the currently-selected broker to the parent
                            // so the Brokers workspace can pre-select it in its own
                            // form and the user just pastes their keys.
                            if let Some(handler) = on_register_credential.clone() {
                                button {
                                    r#type: "button",
                                    class: "bot-form-inline-link bot-form-inline-link--button",
                                    onclick: {
                                        let broker_slug = broker.clone();
                                        move |_| handler.call(broker_slug.clone())
                                    },
                                    {t(language, "bot_form.market.save_keys_link")}
                                }
                            } else {
                                a {
                                    href: "/profile?tab=brokers",
                                    target: "_blank",
                                    rel: "noopener noreferrer",
                                    class: "bot-form-inline-link",
                                    {t(language, "bot_form.market.save_keys_link")}
                                }
                            }
                        }
                    }
                    if form_state.broker.eq_ignore_ascii_case("onchain") {
                        div { class: "form-group",
                            label { class: "bot-form-field-label",
                                {t(language, "bot_form.field.chain")}
                                if chain_required { {required_mark(language)} }
                            }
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
                                small { class: "bot-form-field-error", "{msg}" }
                            }
                        }
                    }
                    div { class: "form-group",
                        label { class: "bot-form-field-label",
                            {t(language, "bot_form.field.symbol")}
                            if symbol_required { {required_mark(language)} }
                        }
                        input {
                            class: "bot-form-field",
                            r#type: "text",
                            placeholder: "{t(language, \"bot_form.field.symbol.placeholder\")}",
                            value: "{form_state.symbol}",
                            oninput: move |evt| form.with_mut(|f| f.symbol = evt.value()),
                        }
                        if let Some(msg) = field_errors.get("symbol").cloned() {
                            small { class: "bot-form-field-error", "{msg}" }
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
                        // Single row of standard timeframe chips. Short ones
                        // (1m/5m/15m) get the warning chip style; everything
                        // else is neutral. No "Recommended" header — we don't
                        // push users toward any specific length.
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
                            for tf in SHORT_TIMEFRAMES.iter() {
                                {
                                    let tf_str = (*tf).to_string();
                                    let tf_owned = tf_str.clone();
                                    let active = form_state.timeframe.trim() == tf_str;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: if active { "bot-form-tf-chip bot-form-tf-chip--warn is-active" } else { "bot-form-tf-chip bot-form-tf-chip--warn" },
                                            title: "{t(language, \"bot_form.field.timeframe.short_warning\")}",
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
                        // Show the inline warning only when a short timeframe is
                        // currently selected. Otherwise the help disclosure is
                        // enough; the form should stay quiet for normal use.
                        {
                            let tf_trimmed = form_state.timeframe.trim();
                            let is_short = SHORT_TIMEFRAMES.iter().any(|t| *t == tf_trimmed);
                            if is_short {
                                rsx! {
                                    small { class: "bot-form-field-warning",
                                        {t(language, "bot_form.field.timeframe.short_warning")}
                                    }
                                }
                            } else {
                                rsx! { }
                            }
                        }
                        {help_disclosure(language, "bot_form.help.timeframe")}
                    }
                }
            }

            } // ── end Step 1 · Basics ──

            // ── Step 2 · Strategy ───────────────────────────────────────────
            div { class: if current_step == 1 { "bot-form-step" } else { "bot-form-step is-hidden" },

            // ── 03. Strategy setup: proven vs build-your-own ───────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "03" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", "Choose your strategy" }
                        p { class: "bot-form-section__desc",
                            "Two ways to start. Most people should begin from a proven strategy — you can always switch and fine-tune afterwards." }
                    }
                }
                // Segmented control: the two setup paths made explicit, so it is
                // clear only one is active at a time (no more disappearing chips).
                div { class: "bot-form-chip-row",
                    button {
                        r#type: "button",
                        class: if current_setup == StrategySetup::Proven { "bot-form-chip is-active" } else { "bot-form-chip" },
                        onclick: move |_| strategy_setup.set(StrategySetup::Proven),
                        span { class: "bot-form-chip__title", "⭐ Start from a proven strategy" }
                        span { class: "bot-form-chip__sub", "Pick a validated, backtested setup. Recommended." }
                    }
                    button {
                        r#type: "button",
                        class: if current_setup == StrategySetup::Custom { "bot-form-chip is-active" } else { "bot-form-chip" },
                        onclick: move |_| {
                            strategy_setup.set(StrategySetup::Custom);
                            // Hand control to the manual presets and apply the current
                            // defaults so the live config matches the selectors that
                            // are about to appear.
                            applied_template.set(String::new());
                            quick_active.set(true);
                            form.with_mut(|f| apply_quick_launch_preset(f, *quick_risk.read(), *quick_style.read()));
                        },
                        span { class: "bot-form-chip__title", "🎛️ Build your own" }
                        span { class: "bot-form-chip__sub", "Choose the method, speed and how aggressive it trades." }
                    }
                }

                // Trading method (the engine). Hidden on the Proven path — the
                // chosen strategy sets it — but always shown for grid bots so the
                // price-range config below stays reachable.
                if show_method_section {
                label { class: "bot-form-field-label", style: "display: block; margin-top: 1.1rem;", "Trading method" }
                div { class: "form-group",
                    select {
                        class: "bot-form-field",
                        value: "{form_state.bot_type}",
                        onchange: move |evt| form.with_mut(|f| {
                            f.bot_type = evt.value();
                            if f.bot_type == "composite" {
                                crate::components::composite_form::ensure_started(f);
                            }
                            // Cash-and-carry is paper-only until live execution is validated.
                            if f.bot_type == "cash_carry" {
                                f.simulation_mode = true;
                            }
                        }),
                        option { value: "signal", "Signal — indicator-driven" }
                        option { value: "grid", "Grid — spot grid trading" }
                        option { value: "cash_carry", "Funding Yield — cash & carry (market-neutral)" }
                        option { value: "funding_fade", "Funding Fade — contrarian funding-rate fade" }
                        option { value: "market_making", "Market Making — resting two-sided quotes (experimental)" }
                        option { value: "donchian", "Donchian Breakout — Turtle channel breakout (experimental)" }
                        option { value: "composite", "Composite — combine signals you choose into one position" }
                    }
                }

                if form_state.bot_type == "grid" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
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
                        small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                            "Grid bots ignore the indicator weights below — those settings only apply to signal bots." }
                    }
                }

                if form_state.bot_type == "cash_carry" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
                        h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Funding-yield (cash & carry) configuration" }
                        p { style: "margin: 0 0 0.6rem; font-size: 0.85rem; opacity: 0.75;",
                            "Delta-neutral: holds spot long and an equal short on the perpetual, collecting the funding longs pay. It is market-neutral (it does not bet on price direction) and earns a steady yield while funding is positive." }
                        div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                            "⚠ Paper trading only for now. Live execution is being validated (real basis risk + dual-leg order sync) and is disabled until that gate is cleared — selecting this strategy forces Paper mode." }
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Symbols * (comma-separated)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "text",
                                    placeholder: "BTCUSDT, ETHUSDT, LINKUSDT",
                                    value: "{form_state.cc_symbols}",
                                    oninput: move |evt| form.with_mut(|f| f.cc_symbols = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Total quote * (USDT to deploy)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Spot notional split across active legs",
                                    value: "{form_state.cc_total_quote}",
                                    oninput: move |evt| form.with_mut(|f| f.cc_total_quote = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Min funding rate (per 8h, decimal)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "0 = collect only positive funding",
                                    value: "{form_state.cc_min_funding}",
                                    oninput: move |evt| form.with_mut(|f| f.cc_min_funding = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Max symbols held (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "Top funders only",
                                    value: "{form_state.cc_max_symbols}",
                                    oninput: move |evt| form.with_mut(|f| f.cc_max_symbols = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Perp leverage (1 = fully hedged)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    min: "1",
                                    placeholder: "1.0",
                                    value: "{form_state.cc_perp_leverage}",
                                    oninput: move |evt| form.with_mut(|f| f.cc_perp_leverage = evt.value()),
                                }
                            }
                        }
                        small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                            "Coin selection matters: stick to deep, persistently-positive-funding majors. The Min funding rate keeps the book out of negative-funding regimes (where carry bleeds). Indicator weights below are ignored." }
                    }
                }

                if form_state.bot_type == "funding_fade" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
                        h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Funding-fade configuration" }
                        p { style: "margin: 0 0 0.6rem; font-size: 0.85rem; opacity: 0.75;",
                            "Directional contrarian fade: when perpetual funding is crowded (high z-score, longs paying) it goes SHORT; when very negative it goes LONG. Trades only top-conviction signals, holds 24h, equal-weight across the pool. The platform's one walk-forward-validated return edge." }
                        div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                            "⚠ Validated on MAJORS only (BTC, ETH) — extra symbols are experimental. Live trading places real perpetual orders and additionally requires operator enablement on the server; until then a Live bot runs as a paper simulation." }
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Symbols * (comma-separated)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "text",
                                    placeholder: "BTCUSDT, ETHUSDT",
                                    value: "{form_state.fd_symbols}",
                                    oninput: move |evt| form.with_mut(|f| f.fd_symbols = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Total quote * (USDT to deploy)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Split equally across the pool",
                                    value: "{form_state.fd_total_quote}",
                                    oninput: move |evt| form.with_mut(|f| f.fd_total_quote = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Conviction gate quantile (0–1)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    min: "0",
                                    max: "1",
                                    placeholder: "0.50 = trade top 50% of |z|",
                                    value: "{form_state.fd_gate_quantile}",
                                    oninput: move |evt| form.with_mut(|f| f.fd_gate_quantile = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Hold (hours)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "24",
                                    value: "{form_state.fd_hold_hours}",
                                    oninput: move |evt| form.with_mut(|f| f.fd_hold_hours = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Z-score window (settlements)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "2",
                                    placeholder: "30 (~10 days at 8h funding)",
                                    value: "{form_state.fd_z_window}",
                                    oninput: move |evt| form.with_mut(|f| f.fd_z_window = evt.value()),
                                }
                            }
                        }
                        label { class: "form-group", style: "display: flex; align-items: flex-start; gap: 0.5rem; margin-top: 0.5rem; cursor: pointer;",
                            input {
                                r#type: "checkbox",
                                style: "margin-top: 0.2rem;",
                                checked: form_state.fd_persistence_filter,
                                onchange: move |evt| form.with_mut(|f| f.fd_persistence_filter = evt.value() == "true"),
                            }
                            span {
                                strong { "Persistence filter" }
                                br {}
                                span { style: "opacity: 0.75; font-size: 0.8rem;",
                                    "Skip the fade when funding has stayed piled up on the crowded side for ~a week — that's a structural \
                                     trend, not a fresh spike, and fading it gets run over. Stacks with the divergence filter above: in testing \
                                     it lifted the per-trade edge and improved the worst year further, at the cost of trading a bit less. Recommended." }
                            }
                        }
                        small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                            "Defaults are the validated config (BTC+ETH, top-50% gate, 24h hold, 30-settlement z-window). Indicator weights below are ignored." }
                    }
                }

                if form_state.bot_type == "market_making" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
                        h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Market-making configuration" }
                        p { style: "margin: 0 0 0.6rem; font-size: 0.85rem; opacity: 0.75;",
                            "Posts resting two-sided quotes around the mid, cancels-and-replaces as price moves, and skews quotes by inventory to stay flat. Sizes are in BASE units (e.g. BTC), spreads in basis points (1 bp = 0.01%)." }
                        div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                            "⚠ Experimental. This is NOT a validated return edge — it is offered as a tool to run and study, not a strategy we claim is profitable. Market making carries real inventory and adverse-selection risk. Paper-test first." }
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Half-spread (bps) *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    min: "0",
                                    placeholder: "10 = quote ±0.10% around mid",
                                    value: "{form_state.mm_half_spread_bps}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_half_spread_bps = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Levels *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "1 = one quote per side",
                                    value: "{form_state.mm_levels}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_levels = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Level spacing (bps)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    min: "0",
                                    placeholder: "0 = stack at the same spread",
                                    value: "{form_state.mm_level_spacing_bps}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_level_spacing_bps = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Order size (base) *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Base units per quote (e.g. 0.001 BTC)",
                                    value: "{form_state.mm_order_size_base}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_order_size_base = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Max inventory (base) *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Cap on net base position",
                                    value: "{form_state.mm_max_inventory_base}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_max_inventory_base = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Inventory skew (bps)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    min: "0",
                                    placeholder: "0 = symmetric quotes",
                                    value: "{form_state.mm_inventory_skew_bps}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_inventory_skew_bps = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Refresh (bps) *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Cancel-replace when mid moves this far",
                                    value: "{form_state.mm_refresh_bps}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_refresh_bps = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Stop lower (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Halt if price falls below this",
                                    value: "{form_state.mm_stop_lower}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_stop_lower = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Stop upper (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Halt if price rises above this",
                                    value: "{form_state.mm_stop_upper}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_stop_upper = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Price scale (decimals, optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "0",
                                    placeholder: "Venue price tick decimals",
                                    value: "{form_state.mm_price_scale}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_price_scale = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Quantity scale (decimals, optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "0",
                                    placeholder: "Venue lot decimals",
                                    value: "{form_state.mm_quantity_scale}",
                                    oninput: move |evt| form.with_mut(|f| f.mm_quantity_scale = evt.value()),
                                }
                            }
                        }
                        small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                            "Indicator weights below are ignored for market-making bots." }
                    }
                }

                if form_state.bot_type == "composite" {
                    crate::components::composite_form::CompositeEditor {
                        form: form,
                        error: field_errors.get("cp_config").cloned(),
                    }
                }

                if form_state.bot_type == "donchian" {
                    div { style: "margin-top: 1rem; padding: 1rem; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(0, 178, 252, 0.126);",
                        h4 { style: "margin: 0 0 0.4rem; font-size: 1rem;", "Donchian breakout configuration" }
                        p { style: "margin: 0 0 0.6rem; font-size: 0.85rem; opacity: 0.75;",
                            "Classic Turtle-style channel breakout: enters on a new N-bar high (or low, if shorts are allowed) and exits on the opposite M-bar extreme. Order size is in BASE units." }
                        div { style: "margin: 0 0 0.85rem; padding: 0.6rem 0.75rem; background: rgba(255,196,0,0.10); border: 1px solid rgba(255,196,0,0.35); border-radius: 6px; font-size: 0.82rem;",
                            "⚠ Experimental. This is NOT a validated return edge — trend-breakout rules failed our walk-forward haircut. It is offered as a tool to run and study, not a strategy we claim is profitable. Paper-test first." }
                        div { class: "form-grid",
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Entry period *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "2",
                                    placeholder: "20 = breakout of the 20-bar channel",
                                    value: "{form_state.dn_entry_period}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_entry_period = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Exit period *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "10 = exit on the 10-bar opposite extreme",
                                    value: "{form_state.dn_exit_period}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_exit_period = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Order size (base) *" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "Base units per entry (e.g. 0.01 BTC)",
                                    value: "{form_state.dn_order_size_base}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_order_size_base = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Failsafe period (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "Wider channel that always trades",
                                    value: "{form_state.dn_failsafe_period}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_failsafe_period = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "ATR period (optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "1",
                                    placeholder: "For the ATR stop",
                                    value: "{form_state.dn_atr_period}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_atr_period = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Stop (ATR mult, optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "any",
                                    placeholder: "e.g. 2 = 2×ATR stop",
                                    value: "{form_state.dn_stop_atr_mult}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_stop_atr_mult = evt.value()),
                                }
                            }
                            div { class: "form-group",
                                label { class: "bot-form-field-label", "Quantity scale (decimals, optional)" }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    step: "1",
                                    min: "0",
                                    placeholder: "Venue lot decimals",
                                    value: "{form_state.dn_quantity_scale}",
                                    oninput: move |evt| form.with_mut(|f| f.dn_quantity_scale = evt.value()),
                                }
                            }
                        }
                        label { class: "form-group", style: "display: flex; align-items: flex-start; gap: 0.5rem; margin-top: 0.75rem; cursor: pointer;",
                            input {
                                r#type: "checkbox",
                                style: "margin-top: 0.2rem;",
                                checked: form_state.dn_allow_short,
                                onchange: move |evt| form.with_mut(|f| f.dn_allow_short = evt.value() == "true"),
                            }
                            span {
                                strong { "Allow shorts" }
                                br {}
                                span { style: "opacity: 0.75; font-size: 0.8rem;",
                                    "Also enter on N-bar lows (symmetric breakout). Off = long-only." }
                            }
                        }
                        label { class: "form-group", style: "display: flex; align-items: flex-start; gap: 0.5rem; margin-top: 0.5rem; cursor: pointer;",
                            input {
                                r#type: "checkbox",
                                style: "margin-top: 0.2rem;",
                                checked: form_state.dn_trade_dependency,
                                onchange: move |evt| form.with_mut(|f| f.dn_trade_dependency = evt.value() == "true"),
                            }
                            span {
                                strong { "Turtle trade-dependency filter" }
                                br {}
                                span { style: "opacity: 0.75; font-size: 0.8rem;",
                                    "Skip the entry channel after a winning trade (the classic Turtle last-trade filter); the failsafe channel still trades." }
                            }
                        }
                        small { style: "display: block; opacity: 0.7; margin-top: 0.5rem; font-size: 0.8rem;",
                            "Indicator weights below are ignored for Donchian bots." }
                    }
                }
                } // end if show_method_section
            }

            // ── 04. Strategy details (proven library OR manual dials) ──────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "04" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title",
                            if current_setup == StrategySetup::Proven { "Pick a proven strategy" } else { "Set speed & aggressiveness" }
                        }
                        p { class: "bot-form-section__desc",
                            if current_setup == StrategySetup::Proven {
                                "Choose a validated setup by the market you're trading. It fills in the whole config — tweak anything afterwards."
                            } else {
                                "Two quick dials set sensible defaults for signal periods, sensitivity and exits. Fine-tune later in the advanced section."
                            }
                        }
                    }
                }
                // How the three config sources layer, so the user knows what
                // wins while they fill the form. Each later layer overrides the
                // matching values from the layer above it.
                details { class: "bot-form-hint-panel", style: "margin-bottom: 1rem;",
                    summary { style: "cursor: pointer; font-weight: 600; list-style: revert;", {t(language, "bot_form.settings_combine.title")} }
                    ol { style: "margin: 0.5rem 0 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem; line-height: 1.5;",
                        li {
                            strong { {t(language, "bot_form.settings_combine.preset_label")} }
                            {t(language, "bot_form.settings_combine.preset_text")}
                        }
                        li {
                            strong { {t(language, "bot_form.settings_combine.fields_label")} }
                            {t(language, "bot_form.settings_combine.fields_text")}
                        }
                        li {
                            strong { {t(language, "bot_form.settings_combine.json_label")} }
                            {t(language, "bot_form.settings_combine.json_text")}
                        }
                    }
                }
                div { style: "display: grid; gap: 1rem;",
                    // ── Proven path: pick one validated strategy ────────────
                    if current_setup == StrategySetup::Proven {
                    div {
                        label { class: "bot-form-field-label",
                            {t(language, "bot_form.strategy.start_from_label")}
                            span { style: "font-weight: 400; color: var(--text-muted);",
                                {t(language, "bot_form.strategy.start_from_hint")} }
                        }
                        match strategy_library.read().as_ref() {
                            None => rsx! {
                                p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0;", {t(language, "bot_form.strategy.loading")} }
                            },
                            Some(list) if list.is_empty() => rsx! {
                                p { style: "color: var(--text-muted); font-size: 0.85rem; margin: 0;",
                                    {t(language, "bot_form.strategy.unavailable")} }
                            },
                            Some(list) => {
                                // Selectable picker: one dropdown chooses the strategy and a
                                // single detail card describes the current pick — instead of a
                                // wall of chips that all render their full description at once.
                                // Localize the backend (English) copy for display; id/config
                                // are preserved so apply behaviour is language-independent.
                                let active = applied_template.read().clone();
                                let display_list: Vec<StrategyTemplateDto> = list
                                    .iter()
                                    .map(|t| crate::components::strategy_i18n::localize_strategy(language, t))
                                    .collect();
                                let selected = display_list.iter().find(|t| t.id == active).cloned();
                                rsx! {
                                    select {
                                        class: "bot-form-field",
                                        value: "{active}",
                                        onchange: move |evt| {
                                            let id = evt.value();
                                            if let Some(list) = strategy_library.read().as_ref() {
                                                if let Some(tpl) = list.iter().find(|t| t.id == id).cloned() {
                                                    form.with_mut(|f| apply_strategy_template(f, &tpl));
                                                    applied_template.set(tpl.id.clone());
                                                    // A validated template now governs — drop any quick-preset highlight.
                                                    quick_active.set(false);
                                                }
                                            }
                                        },
                                        option { value: "", disabled: true, {t(language, "bot_form.strategy.choose_placeholder")} }
                                        for tpl in display_list.iter() {
                                            option { key: "{tpl.id}", value: "{tpl.id}", "{tpl.category} · {tpl.name}" }
                                        }
                                    }
                                    // Detail card for the currently selected strategy only.
                                    if let Some(tpl) = selected {
                                        div { class: "bot-form-chip is-active",
                                            style: "display: flex; flex-direction: column; align-items: flex-start; gap: 0.35rem; text-align: left; margin-top: 0.6rem;",
                                            span { style: "font-size: 0.68rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--accent, #6aa0ff); font-weight: 600;",
                                                "{tpl.category}" }
                                            span { class: "bot-form-chip__title", "{tpl.name}" }
                                            span { class: "bot-form-chip__sub", "{tpl.summary}" }
                                            span { style: "font-size: 0.72rem; color: var(--text-muted); font-style: italic;",
                                                {format!("{} {}", t(language, "bot_form.strategy.headsup_prefix"), tpl.honest_caveat)} }
                                            if !tpl.metrics.is_empty() {
                                                span { style: "display: flex; flex-direction: column; gap: 0.15rem; margin-top: 0.2rem; border-top: 1px solid rgba(148,163,184,0.15); padding-top: 0.25rem; align-self: stretch;",
                                                    for stat in tpl.metrics.iter() {
                                                        span { style: "display: flex; justify-content: space-between; gap: 0.5rem; font-size: 0.7rem;",
                                                            span { style: "color: var(--text-muted);", "{stat.label}" }
                                                            span { style: "color: var(--text-secondary); font-weight: 600; text-align: right;", "{stat.value}" }
                                                        }
                                                    }
                                                }
                                            }
                                            span { style: "display: flex; gap: 0.4rem; flex-wrap: wrap; margin-top: 0.15rem;",
                                                span { style: "font-size: 0.66rem; padding: 0.1rem 0.4rem; border-radius: 0.4rem; background: rgba(120,180,120,0.15); color: #6cc06c;",
                                                    "{tpl.validation}" }
                                                if tpl.fund_deployable {
                                                    span { style: "font-size: 0.66rem; padding: 0.1rem 0.4rem; border-radius: 0.4rem; background: rgba(120,150,220,0.15); color: #8aa6e6;",
                                                        {t(language, "bot_form.strategy.fund_deployable")} }
                                                }
                                            }
                                        }
                                    }
                                    p { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0.5rem 0 0;",
                                        {t(language, "bot_form.strategy.no_promise")} }
                                }
                            }
                        }
                    }
                    } // ── end Proven path ──

                    // ── Build-your-own path: two labelled dials ─────────────
                    if current_setup == StrategySetup::Custom {
                        div {
                            label { class: "bot-form-field-label",
                                "1 · Trading speed"
                                span { style: "font-weight: 400; color: var(--text-muted);", " — how often it looks to trade" }
                            }
                            div { class: "bot-form-preset-row",
                                for style in [QuickLaunchStyle::Trend, QuickLaunchStyle::Swing, QuickLaunchStyle::Scalping] {
                                    button {
                                        r#type: "button",
                                        class: if *quick_style.read() == style { "bot-form-chip is-active" } else { "bot-form-chip" },
                                        onclick: move |_| {
                                            quick_style.set(style);
                                            quick_active.set(true);
                                            applied_template.set(String::new());
                                            form.with_mut(|f| apply_quick_launch_preset(f, *quick_risk.read(), style));
                                        },
                                        span { class: "bot-form-chip__title", {t(language, style.label_key())} }
                                        span { class: "bot-form-chip__sub", {t(language, style.summary_key())} }
                                    }
                                }
                            }
                        }
                        div { style: "margin-top: 0.9rem;",
                            label { class: "bot-form-field-label",
                                "2 · Aggressiveness"
                                span { style: "font-weight: 400; color: var(--text-muted);", " — how sure it must be before trading" }
                            }
                            div { class: "bot-form-preset-row",
                                for risk in [QuickLaunchRisk::Conservative, QuickLaunchRisk::Balanced, QuickLaunchRisk::Aggressive] {
                                    button {
                                        r#type: "button",
                                        class: if *quick_risk.read() == risk { "bot-form-chip is-active" } else { "bot-form-chip" },
                                        onclick: move |_| {
                                            quick_risk.set(risk);
                                            quick_active.set(true);
                                            applied_template.set(String::new());
                                            form.with_mut(|f| apply_quick_launch_preset(f, risk, *quick_style.read()));
                                        },
                                        span { class: "bot-form-chip__title",
                                            {t(language, risk.label_key())}
                                            if risk == QuickLaunchRisk::Balanced {
                                                span { style: "margin-left: 0.4rem; font-size: 0.6rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em; color: var(--accent-brand);",
                                                    "Recommended" }
                                            }
                                        }
                                        span { class: "bot-form-chip__sub", {t(language, risk.summary_key())} }
                                    }
                                }
                            }
                        }
                        // Live plain-language recap of the two dials combined.
                        div { style: "margin-top: 0.9rem; padding: 0.7rem 0.85rem; border-radius: 10px; border: 1px solid rgba(0, 178, 252, 0.154); background: rgba(0, 178, 252, 0.042); font-size: 0.85rem; line-height: 1.5;",
                            span { style: "color: var(--text-muted);", "This bot: " }
                            span { style: "color: var(--text-light); font-weight: 600;",
                                {format!("{} speed · {} aggressiveness", quick_style.read().speed_word(), t(language, quick_risk.read().label_key()).to_lowercase())} }
                            span { style: "color: var(--text-muted);",
                                {format!(" — {}.", quick_risk.read().effect_phrase())} }
                        }
                    }
                }
            }

            } // ── end Step 2 · Strategy ──

            // ── Step 3 · Sizing & Risk ──────────────────────────────────────
            div { class: if current_step == 2 { "bot-form-step" } else { "bot-form-step is-hidden" },

            // ── 4. Position sizing ─────────────────────────────────────────
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "05" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.sizing.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.sizing.desc")} }
                    }
                }
                // Beginner-friendly: only the order quantity is required up front.
                // Sizing mode, allocation/risk %, leverage, margin and position side
                // sit behind one disclosure for users who need finer control.
                div { class: "form-group",
                    label { class: "bot-form-field-label",
                        {t(language, "bot_form.field.quantity")}
                        if let Some(base) = base_asset_from_symbol(&form_state.symbol) {
                            span {
                                class: "bot-form-field-unit",
                                style: "margin-left: 0.35rem; color: var(--text-muted); font-weight: 500; font-size: 0.88em;",
                                "({base})"
                            }
                        }
                        if quantity_required { {required_mark(language)} }
                    }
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
                    {
                        // Inline hint that names the unit and what one unit means
                        // for the current symbol. Beats a generic "base order size"
                        // line because the user immediately sees that 0.001 on a
                        // BTCUSDT bot means ~0.001 BTC, not 0.001 USDT.
                        let hint = match base_asset_from_symbol(&form_state.symbol) {
                            Some(base) => t(language, "bot_form.field.quantity.unit_hint")
                                .replace("{base}", &base),
                            None => t(language, "bot_form.field.quantity.unit_hint_unknown").to_string(),
                        };
                        rsx! {
                            small {
                                class: "bot-form-field-hint",
                                style: "display: block; color: var(--text-muted); margin-top: 0.25rem; font-size: 0.8rem;",
                                "{hint}"
                            }
                        }
                    }
                    {help_disclosure(language, "bot_form.help.quantity")}
                    if let Some(msg) = field_errors.get("quantity").cloned() {
                        small { class: "bot-form-field-error", "{msg}" }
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
                                option { value: "fixed_notional", {t(language, "bot_form.option.fixed_notional")} }
                                option { value: "percent_of_equity", {t(language, "bot_form.option.percent_of_equity")} }
                                option { value: "risk_per_trade", {t(language, "bot_form.option.risk_per_trade")} }
                            }
                            {help_disclosure(language, "bot_form.help.position_sizing_mode")}
                        }
                        if position_sizing_mode == "fixed_notional" {
                            div { class: "form-group",
                                label { class: "bot-form-field-label",
                                    {t(language, "bot_form.field.notional_usd")}
                                    if notional_required { {required_mark(language)} }
                                }
                                input {
                                    class: "bot-form-field",
                                    r#type: "number",
                                    inputmode: "decimal",
                                    placeholder: "{t(language, \"bot_form.field.notional_usd.placeholder\")}",
                                    min: "0",
                                    step: "any",
                                    value: "{form_state.order_notional_usd}",
                                    oninput: move |evt| form.with_mut(|f| f.order_notional_usd = evt.value()),
                                }
                                {help_disclosure(language, "bot_form.help.order_notional_usd")}
                                if let Some(msg) = field_errors.get("order_notional_usd").cloned() {
                                    small { class: "bot-form-field-error", "{msg}" }
                                }
                            }
                        }
                        if position_sizing_mode == "percent_of_equity" {
                            div { class: "form-group",
                                label { class: "bot-form-field-label",
                                    {t(language, "bot_form.field.balance_pct")}
                                    if balance_pct_required { {required_mark(language)} }
                                }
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
                                    small { class: "bot-form-field-error", "{msg}" }
                                }
                            }
                        }
                        if position_sizing_mode == "risk_per_trade" {
                            div { class: "form-group",
                                label { class: "bot-form-field-label",
                                    {t(language, "bot_form.field.risk_pct")}
                                    if risk_pct_required { {required_mark(language)} }
                                }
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
                                    small { class: "bot-form-field-error", "{msg}" }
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
                                small { class: "bot-form-field-error", "{msg}" }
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

            // ── 5. Risk management ─────────────────────────────────────────
            // Deliberately a plain sibling section, NOT nested under any
            // `bot_type` conditional: the risk layer enforces these caps for
            // every bot type, so every bot type must be able to set them here.
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "06" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.risk.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.risk.desc")} }
                    }
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.risk.hint")}
                }
                RiskFieldsSections { form: risk_form, lang: language }
                p { class: "bot-form-section__desc", style: "margin-top: 0.7rem; opacity: 0.8;",
                    {t(language, "risk_mgmt.pct_hint")}
                }
            }

            // ── 7. Volatility & volume trading filter ──────────────────────
            // Presented together with the risk limits above: another opt-in
            // guardrail the user chooses per bot. A plain sibling section that
            // applies across bot types — emitted as a top-level `market_filter`
            // object (see `bot_payload_from_form`). It gates ENTRIES; exits
            // stay open unless the user explicitly opts into holding them too.
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "07" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.market_filter.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.market_filter.desc")} }
                    }
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.market_filter.hint")}
                }
                // Self-managed strategies run their own book (resting quotes,
                // delta-neutral legs) and their tick can't be paused without
                // stranding orders, so the engine does not gate them. Say so
                // rather than let a user set a filter that silently won't apply.
                if matches!(form_state.bot_type.as_str(), "grid" | "market_making" | "cash_carry" | "funding_fade") {
                    div { style: "margin-top: 0.6rem; padding: 0.7rem 0.85rem; border-radius: 10px; border: 1px solid rgba(234, 179, 8, 0.4); background: rgba(234, 179, 8, 0.08); color: #fde68a; font-size: 0.82rem; line-height: 1.5;",
                        {t(language, "bot_form.market_filter.self_managed_note")}
                    }
                }
                // A readable, always-visible statement of the gates matters
                // more than exposing another technical knob. It also makes it
                // obvious what a subsequent backtest is actually testing.
                div { style: "margin-top: 0.8rem; padding: 0.75rem 0.9rem; border-radius: 10px; border: 1px solid rgba(0, 178, 252, 0.196); background: rgba(0, 178, 252, 0.042);",
                    div { style: "color: #9edcff; font-size: 0.72rem; font-weight: 700; letter-spacing: 0.08em; text-transform: uppercase;", "Your entry rule" }
                    div { style: "margin-top: 0.28rem; color: #e2e8f0; font-size: 0.86rem; line-height: 1.5;", {market_condition_summary(&form_state)} }
                    div { style: "margin-top: 0.32rem; color: var(--text-muted); font-size: 0.76rem; line-height: 1.45;", "This exact rule is included in the bot payload and its backtest. Protective exits remain active even when an entry condition blocks a new trade." }
                }
                {
                    let mut f_bull_only = form.clone();
                    let mut f_volatile_chop = form.clone();
                    let mut f_calm_range = form.clone();
                    let mut f_any_market = form.clone();
                    rsx! {
                        div { style: "margin-top: 0.95rem;",
                            div { style: "color: #f8fafc; font-size: 0.88rem; font-weight: 600;", "Start with a market thesis" }
                            div { style: "margin-top: 0.2rem; color: var(--text-muted); font-size: 0.78rem; line-height: 1.45;", "These recipes overwrite the market-condition settings below. Test a small number of variants rather than searching every possible combination." }
                            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.55rem;",
                                button {
                                    r#type: "button", class: "bot-form-chip",
                                    onclick: move |_| f_bull_only.with_mut(|f| {
                                        f.regime_enabled = true;
                                        f.regime_trade_bull_trending = true;
                                        f.regime_trade_bear_trending = false;
                                        f.regime_trade_choppy_low_vol = false;
                                        f.regime_trade_choppy_high_vol = false;
                                        f.mf_enabled = false;
                                    }),
                                    "Bull trend only"
                                }
                                button {
                                    r#type: "button", class: "bot-form-chip",
                                    onclick: move |_| f_volatile_chop.with_mut(|f| {
                                        f.regime_enabled = true;
                                        f.regime_trade_bull_trending = false;
                                        f.regime_trade_bear_trending = false;
                                        f.regime_trade_choppy_low_vol = false;
                                        f.regime_trade_choppy_high_vol = true;
                                        f.mf_enabled = true;
                                        f.mf_volatility_metric = "annualized_realized".into();
                                        f.mf_min_volatility = "40".into();
                                        f.mf_max_volatility = String::new();
                                        f.mf_min_volume = String::new();
                                        f.mf_max_volume = String::new();
                                    }),
                                    "Volatile chop only"
                                }
                                button {
                                    r#type: "button", class: "bot-form-chip",
                                    onclick: move |_| f_calm_range.with_mut(|f| {
                                        f.regime_enabled = true;
                                        f.regime_trade_bull_trending = false;
                                        f.regime_trade_bear_trending = false;
                                        f.regime_trade_choppy_low_vol = true;
                                        f.regime_trade_choppy_high_vol = false;
                                        f.mf_enabled = true;
                                        f.mf_volatility_metric = "annualized_realized".into();
                                        f.mf_min_volatility = String::new();
                                        f.mf_max_volatility = "120".into();
                                        f.mf_min_volume = String::new();
                                        f.mf_max_volume = String::new();
                                    }),
                                    "Calm range only"
                                }
                                button {
                                    r#type: "button", class: "bot-form-chip",
                                    onclick: move |_| f_any_market.with_mut(|f| {
                                        f.regime_enabled = false;
                                        f.mf_enabled = false;
                                    }),
                                    "No condition gate"
                                }
                            }
                        }
                    }
                }
                {
                    let mf_enabled = form_state.mf_enabled;
                    let vol_metric = form_state.mf_volatility_metric.clone();
                    let volume_metric = form_state.mf_volume_metric.clone();
                    let mut f_toggle = form.clone();
                    let mut f_vmetric = form.clone();
                    let mut f_vlook = form.clone();
                    let mut f_vmin = form.clone();
                    let mut f_vmax = form.clone();
                    let mut f_qmetric = form.clone();
                    let mut f_qlook = form.clone();
                    let mut f_qmin = form.clone();
                    let mut f_qmax = form.clone();
                    let mut f_block = form.clone();
                    let mut f_setup = form.clone();
                    let mut f_p_calm = form.clone();
                    let mut f_p_active = form.clone();
                    let mut f_p_liquid = form.clone();
                    // Units + placeholders follow the selected metric so the
                    // number the user types always means what the label says.
                    let vol_is_atr = vol_metric == "atr_percent";
                    let vol_unit_hint = if vol_is_atr {
                        t(language, "bot_form.market_filter.vol.unit.atr")
                    } else {
                        t(language, "bot_form.market_filter.vol.unit.annualized")
                    };
                    let (vol_min_ph, vol_max_ph) = if vol_is_atr { ("0.5", "5") } else { ("30", "150") };
                    let volume_unit_hint = match volume_metric.as_str() {
                        "quote_notional" => t(language, "bot_form.market_filter.volume.unit.quote"),
                        "base_volume" => t(language, "bot_form.market_filter.volume.unit.base"),
                        _ => t(language, "bot_form.market_filter.volume.unit.relative"),
                    };
                    let (volume_min_ph, volume_max_ph) = match volume_metric.as_str() {
                        "quote_notional" => ("1000000", "50000000"),
                        "base_volume" => ("10", "500"),
                        _ => ("0.7", "5"),
                    };
                    rsx! {
                        div { class: "bot-form-indicator-group",
                            style: if mf_enabled {
                                "border: 1px solid rgba(34, 197, 94, 0.4); border-radius: 12px; padding: 1rem; background: rgba(34, 197, 94, 0.05); margin-top: 0.75rem;"
                            } else {
                                "border: 1px dashed rgba(148, 163, 184, 0.3); border-radius: 12px; padding: 1rem; margin-top: 0.75rem;"
                            },
                            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                div {
                                    div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;",
                                        {t(language, "bot_form.market_filter.toggle_label")}
                                    }
                                    div { style: "color: var(--text-muted); font-size: 0.8rem; margin-top: 0.2rem; line-height: 1.45;",
                                        {t(language, "bot_form.market_filter.toggle_desc")}
                                    }
                                }
                                label { class: "bot-form-switch",
                                    style: "display: inline-flex; align-items: center; gap: 0.5rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: mf_enabled,
                                        onchange: move |evt| f_toggle.with_mut(|f| f.mf_enabled = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.85rem; color: #f8fafc;",
                                        if mf_enabled { {t(language, "common.enabled")} } else { {t(language, "common.disabled")} }
                                    }
                                }
                            }
                            if mf_enabled {
                                // ── Quick presets ──
                                div { style: "margin-top: 1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.market_filter.presets.group")}
                                }
                                div { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0.2rem 0 0.5rem 0; line-height: 1.45;",
                                    {t(language, "bot_form.market_filter.presets.hint")}
                                }
                                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_p_calm.with_mut(|f| {
                                            f.mf_volatility_metric = "annualized_realized".into();
                                            f.mf_min_volatility = String::new();
                                            f.mf_max_volatility = "120".into();
                                            f.mf_min_volume = String::new();
                                            f.mf_max_volume = String::new();
                                        }),
                                        {t(language, "bot_form.market_filter.preset.calm")}
                                    }
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_p_active.with_mut(|f| {
                                            f.mf_volatility_metric = "annualized_realized".into();
                                            f.mf_min_volatility = "40".into();
                                            f.mf_max_volatility = String::new();
                                            f.mf_min_volume = String::new();
                                            f.mf_max_volume = String::new();
                                        }),
                                        {t(language, "bot_form.market_filter.preset.active")}
                                    }
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_p_liquid.with_mut(|f| {
                                            f.mf_volume_metric = "relative".into();
                                            f.mf_min_volume = "0.7".into();
                                            f.mf_max_volume = String::new();
                                        }),
                                        {t(language, "bot_form.market_filter.preset.liquid")}
                                    }
                                }

                                // ── Volatility band ──
                                div { style: "margin-top: 1.1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.market_filter.vol.group")}
                                }
                                div { class: "form-grid", style: "margin-top: 0.5rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.vol.metric")} }
                                        select {
                                            class: "bot-form-field",
                                            value: "{vol_metric}",
                                            onchange: move |evt| f_vmetric.with_mut(|f| f.mf_volatility_metric = evt.value()),
                                            option { value: "annualized_realized", {t(language, "bot_form.market_filter.vol.metric.annualized")} }
                                            option { value: "atr_percent", {t(language, "bot_form.market_filter.vol.metric.atr")} }
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;", "{vol_unit_hint}" }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.vol.lookback")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "3",
                                            placeholder: "30",
                                            value: "{form_state.mf_volatility_lookback_bars}",
                                            oninput: move |evt| f_vlook.with_mut(|f| f.mf_volatility_lookback_bars = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.vol.lookback.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.vol.min")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0",
                                            placeholder: "{vol_min_ph}",
                                            value: "{form_state.mf_min_volatility}",
                                            oninput: move |evt| f_vmin.with_mut(|f| f.mf_min_volatility = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.vol.min.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.vol.max")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0",
                                            placeholder: "{vol_max_ph}",
                                            value: "{form_state.mf_max_volatility}",
                                            oninput: move |evt| f_vmax.with_mut(|f| f.mf_max_volatility = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.vol.max.hint")}
                                        }
                                    }
                                }

                                // ── Volume band ──
                                div { style: "margin-top: 1.1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.market_filter.volume.group")}
                                }
                                div { class: "form-grid", style: "margin-top: 0.5rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.volume.metric")} }
                                        select {
                                            class: "bot-form-field",
                                            value: "{volume_metric}",
                                            onchange: move |evt| f_qmetric.with_mut(|f| f.mf_volume_metric = evt.value()),
                                            option { value: "relative", {t(language, "bot_form.market_filter.volume.metric.relative")} }
                                            option { value: "quote_notional", {t(language, "bot_form.market_filter.volume.metric.quote")} }
                                            option { value: "base_volume", {t(language, "bot_form.market_filter.volume.metric.base")} }
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;", "{volume_unit_hint}" }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.volume.lookback")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "2",
                                            placeholder: "20",
                                            value: "{form_state.mf_volume_lookback_bars}",
                                            oninput: move |evt| f_qlook.with_mut(|f| f.mf_volume_lookback_bars = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.volume.lookback.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.volume.min")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "any", min: "0",
                                            placeholder: "{volume_min_ph}",
                                            value: "{form_state.mf_min_volume}",
                                            oninput: move |evt| f_qmin.with_mut(|f| f.mf_min_volume = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.volume.min.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.market_filter.volume.max")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "any", min: "0",
                                            placeholder: "{volume_max_ph}",
                                            value: "{form_state.mf_max_volume}",
                                            oninput: move |evt| f_qmax.with_mut(|f| f.mf_max_volume = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.volume.max.hint")}
                                        }
                                    }
                                }

                                // ── Exit behaviour (the dangerous knob) ──
                                label { style: "display: flex; align-items: flex-start; gap: 0.55rem; margin-top: 1.1rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: form_state.mf_require_range_compression_breakout,
                                        onchange: move |evt| f_setup.with_mut(|f| f.mf_require_range_compression_breakout = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.83rem; color: #f8fafc; line-height: 1.45;",
                                        "Require a confirmed range-compression breakout for new entries"
                                        br {}
                                        span { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            "Uses completed candles only: five-bar contraction, close above the prior 20-bar high, and at least 1.2× relative volume. It never blocks exits."
                                        }
                                    }
                                }
                                label { style: "display: flex; align-items: flex-start; gap: 0.55rem; margin-top: 1.1rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: form_state.mf_block_exits,
                                        onchange: move |evt| f_block.with_mut(|f| f.mf_block_exits = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.83rem; color: #f8fafc; line-height: 1.45;",
                                        {t(language, "bot_form.market_filter.block_exits")}
                                        br {}
                                        span { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.market_filter.block_exits.hint")}
                                        }
                                    }
                                }
                                div { style: "margin-top: 0.7rem; color: var(--text-muted); font-size: 0.78rem; line-height: 1.5;",
                                    {t(language, "bot_form.market_filter.honesty_note")}
                                }
                            }
                        }
                    }
                }
                // ── Sentiment entry gate ──
                {
                    let mut f_sf = form.clone();
                    let mut f_min = form.clone();
                    let mut f_max = form.clone();
                    let mut f_conf = form.clone();
                    let mut f_crowd = form.clone();
                    let mut f_avail = form.clone();
                    let mut f_p_contra = form.clone();
                    let mut f_p_trend = form.clone();
                    let sf_enabled = form_state.sf_enabled;
                    let parse = |s: &str| s.trim().parse::<f64>().ok();
                    let sf_min = parse(&form_state.sf_min_index);
                    let sf_max = parse(&form_state.sf_max_index);
                    rsx! {
                        div { class: "bot-form-indicator-group",
                            style: if sf_enabled {
                                "border: 1px solid rgba(34, 197, 94, 0.4); border-radius: 12px; padding: 1rem; background: rgba(34, 197, 94, 0.05); margin-top: 0.75rem;"
                            } else {
                                "border: 1px dashed rgba(148, 163, 184, 0.3); border-radius: 12px; padding: 1rem; margin-top: 0.75rem;"
                            },
                            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                div {
                                    div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;", {t(language, "bot_form.sentiment.toggle_label")} }
                                    div { style: "color: var(--text-muted); font-size: 0.8rem; margin-top: 0.2rem; line-height: 1.45; max-width: 70ch;", {t(language, "bot_form.sentiment.toggle_desc")} }
                                }
                                label { class: "bot-form-switch",
                                    style: "display: inline-flex; align-items: center; gap: 0.5rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: sf_enabled,
                                        onchange: move |evt| f_sf.with_mut(|f| f.sf_enabled = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.85rem; color: #f8fafc;",
                                        if sf_enabled { {t(language, "common.enabled")} } else { {t(language, "common.disabled")} }
                                    }
                                }
                            }
                            if sf_enabled {
                                div { style: "margin-top: 0.8rem;",
                                    crate::components::sentiment_panel::SentimentReadout { min_index: sf_min, max_index: sf_max }
                                }
                                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-top: 0.7rem;",
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_p_contra.with_mut(|f| {
                                            f.sf_min_index = String::new();
                                            f.sf_max_index = "80".into();
                                            f.sf_avoid_crowded_longs = true;
                                        }),
                                        {t(language, "bot_form.sentiment.preset.no_euphoria")}
                                    }
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_p_trend.with_mut(|f| {
                                            f.sf_min_index = "40".into();
                                            f.sf_max_index = String::new();
                                            f.sf_avoid_crowded_longs = false;
                                        }),
                                        {t(language, "bot_form.sentiment.preset.no_fear")}
                                    }
                                }
                                div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 0.75rem; margin-top: 0.8rem;",
                                    div { class: "bot-form-field",
                                        label { {t(language, "bot_form.sentiment.min_index")} }
                                        input { r#type: "number", min: "0", max: "100", step: "1", placeholder: "—",
                                            value: "{form_state.sf_min_index}",
                                            oninput: move |evt| f_min.with_mut(|f| f.sf_min_index = evt.value()),
                                        }
                                    }
                                    div { class: "bot-form-field",
                                        label { {t(language, "bot_form.sentiment.max_index")} }
                                        input { r#type: "number", min: "0", max: "100", step: "1", placeholder: "—",
                                            value: "{form_state.sf_max_index}",
                                            oninput: move |evt| f_max.with_mut(|f| f.sf_max_index = evt.value()),
                                        }
                                    }
                                    div { class: "bot-form-field",
                                        label { {t(language, "bot_form.sentiment.min_confidence")} }
                                        input { r#type: "number", min: "0", max: "100", step: "5", placeholder: "—",
                                            value: "{form_state.sf_min_confidence}",
                                            oninput: move |evt| f_conf.with_mut(|f| f.sf_min_confidence = evt.value()),
                                        }
                                    }
                                }
                                if sf_min.zip(sf_max).is_some_and(|(lo, hi)| lo >= hi) {
                                    div { style: "margin-top: 0.5rem; color: #fca5a5; font-size: 0.8rem;", {t(language, "bot_form.sentiment.band_invalid")} }
                                }
                                label { style: "display: flex; align-items: flex-start; gap: 0.55rem; margin-top: 0.9rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: form_state.sf_avoid_crowded_longs,
                                        onchange: move |evt| f_crowd.with_mut(|f| f.sf_avoid_crowded_longs = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.83rem; color: #f8fafc; line-height: 1.45;",
                                        {t(language, "bot_form.sentiment.avoid_crowded")}
                                        br {}
                                        span { style: "color: var(--text-muted); font-size: 0.78rem;", {t(language, "bot_form.sentiment.avoid_crowded.hint")} }
                                    }
                                }
                                label { style: "display: flex; align-items: flex-start; gap: 0.55rem; margin-top: 0.7rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: form_state.sf_allow_when_unavailable,
                                        onchange: move |evt| f_avail.with_mut(|f| f.sf_allow_when_unavailable = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.83rem; color: #f8fafc; line-height: 1.45;",
                                        {t(language, "bot_form.sentiment.allow_unavailable")}
                                        br {}
                                        span { style: "color: var(--text-muted); font-size: 0.78rem;", {t(language, "bot_form.sentiment.allow_unavailable.hint")} }
                                    }
                                }
                                div { style: "margin-top: 0.7rem; padding: 0.6rem 0.8rem; border-radius: 10px; border: 1px solid rgba(234, 179, 8, 0.4); background: rgba(234, 179, 8, 0.08); color: #fde68a; font-size: 0.8rem; line-height: 1.5;",
                                    {t(language, "bot_form.sentiment.live_only")}
                                }
                            }
                        }
                    }
                }
            }

            // ── 8. Stop-loss & protective exits ────────────────────────────
            // Deliberately a plain sibling section, NOT nested under any
            // `bot_type` conditional: protective exits apply to EVERY bot type,
            // so every bot type must be able to set them here. Emitted as a
            // top-level `protective_exit` object (see `bot_payload_from_form`).
            section { class: "bot-form-section",
                div { class: "bot-form-section__head",
                    div { class: "bot-form-section__num", "08" }
                    div { class: "bot-form-section__head-text",
                        div { class: "bot-form-section__title", {t(language, "bot_form.section.protective.title")} }
                        p { class: "bot-form-section__desc", {t(language, "bot_form.section.protective.desc")} }
                    }
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.protective.hint")}
                }
                // Self-managed strategies (grid / market-making / funding-yield /
                // funding-fade) control their own exits and drawdown, so the
                // engine intentionally ignores these settings for them. Say so up
                // front rather than let a user set a stop that silently won't fire.
                if matches!(form_state.bot_type.as_str(), "grid" | "market_making" | "cash_carry" | "funding_fade") {
                    div { style: "margin-top: 0.6rem; padding: 0.7rem 0.85rem; border-radius: 10px; border: 1px solid rgba(234, 179, 8, 0.4); background: rgba(234, 179, 8, 0.08); color: #fde68a; font-size: 0.82rem; line-height: 1.5;",
                        {t(language, "bot_form.protective.self_managed_note")}
                    }
                }
                {
                    let pe_enabled = form_state.pe_enabled;
                    let pe_advanced = form_state.pe_advanced;
                    let mut f_exit = form.clone();
                    let mut form_toggle = form.clone();
                    let mut f_adv = form.clone();
                    let mut f_pc = form.clone();
                    let mut f_pb = form.clone();
                    let mut f_pa = form.clone();
                    let mut f_sl = form.clone();
                    let mut f_slc = form.clone();
                    let mut f_tp = form.clone();
                    let mut f_tp1p = form.clone();
                    let mut f_tp1c = form.clone();
                    let mut f_tp2p = form.clone();
                    let mut f_tp2c = form.clone();
                    let mut f_tp3p = form.clone();
                    let mut f_tp3c = form.clone();
                    let mut f_ta = form.clone();
                    let mut f_td = form.clone();
                    let mut f_be = form.clone();
                    let mut f_bars = form.clone();
                    let mut f_secs = form.clone();
                    rsx! {
                        div { class: "form-group", style: "margin-top: 0.75rem;",
                            label { class: "bot-form-field-label", {t(language, "bot_form.exit_sell_pct")} }
                            input {
                                class: "bot-form-field",
                                r#type: "number", step: "1", min: "1", max: "100",
                                placeholder: "100",
                                value: "{form_state.exit_sell_pct}",
                                oninput: move |evt| f_exit.with_mut(|f| f.exit_sell_pct = evt.value()),
                            }
                            small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                {t(language, "bot_form.exit_sell_pct.hint")}
                            }
                        }
                        div { class: "bot-form-indicator-group",
                            style: if pe_enabled {
                                "border: 1px solid rgba(34, 197, 94, 0.4); border-radius: 12px; padding: 1rem; background: rgba(34, 197, 94, 0.05); margin-top: 0.75rem;"
                            } else {
                                "border: 1px dashed rgba(148, 163, 184, 0.3); border-radius: 12px; padding: 1rem; margin-top: 0.75rem;"
                            },
                            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                div {
                                    div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;",
                                        {t(language, "bot_form.protective.toggle_label")}
                                    }
                                    div { style: "color: var(--text-muted); font-size: 0.8rem; margin-top: 0.2rem; line-height: 1.45;",
                                        {t(language, "bot_form.protective.toggle_desc")}
                                    }
                                }
                                label { class: "bot-form-switch",
                                    style: "display: inline-flex; align-items: center; gap: 0.5rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: pe_enabled,
                                        onchange: move |evt| form_toggle.with_mut(|f| f.pe_enabled = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.85rem; color: #f8fafc;",
                                        if pe_enabled { {t(language, "common.enabled")} } else { {t(language, "common.disabled")} }
                                    }
                                }
                            }
                            if pe_enabled {
                                // ── Beginner presets: one click fills sensible
                                // stop / take-profit / trailing values. ──
                                div { style: "margin-top: 1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.protective.presets.group")}
                                }
                                div { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0.2rem 0 0.5rem 0; line-height: 1.45;",
                                    {t(language, "bot_form.protective.presets.hint")}
                                }
                                div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_pc.with_mut(|f| {
                                            f.pe_stop_loss_pct = "3".into();
                                            f.pe_take_profit_pct = "6".into();
                                            f.pe_trailing_activate_pct = "4".into();
                                            f.pe_trailing_distance_pct = "2".into();
                                            f.pe_break_even_after_pct = "3".into();
                                        }),
                                        {t(language, "bot_form.protective.preset.conservative")}
                                    }
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_pb.with_mut(|f| {
                                            f.pe_stop_loss_pct = "5".into();
                                            f.pe_take_profit_pct = "12".into();
                                            f.pe_trailing_activate_pct = "6".into();
                                            f.pe_trailing_distance_pct = "3".into();
                                            f.pe_break_even_after_pct = String::new();
                                        }),
                                        {t(language, "bot_form.protective.preset.balanced")}
                                    }
                                    button {
                                        r#type: "button", class: "bot-form-chip",
                                        onclick: move |_| f_pa.with_mut(|f| {
                                            f.pe_stop_loss_pct = "10".into();
                                            f.pe_take_profit_pct = "25".into();
                                            f.pe_trailing_activate_pct = "12".into();
                                            f.pe_trailing_distance_pct = "5".into();
                                            f.pe_break_even_after_pct = String::new();
                                        }),
                                        {t(language, "bot_form.protective.preset.aggressive")}
                                    }
                                }
                                // ── Essentials: the two fields a beginner needs. ──
                                div { class: "form-grid", style: "margin-top: 1rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.stop_loss_pct")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0",
                                            placeholder: "5",
                                            value: "{form_state.pe_stop_loss_pct}",
                                            oninput: move |evt| f_sl.with_mut(|f| f.pe_stop_loss_pct = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.stop_loss_pct.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.take_profit_pct")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0",
                                            placeholder: "10",
                                            value: "{form_state.pe_take_profit_pct}",
                                            oninput: move |evt| f_tp.with_mut(|f| f.pe_take_profit_pct = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.take_profit_pct.hint")}
                                        }
                                    }
                                }
                                // ── Advanced options toggle ──
                                button {
                                    r#type: "button",
                                    style: "margin-top: 1rem; background: none; border: none; color: #60a5fa; font-size: 0.85rem; font-weight: 600; cursor: pointer; padding: 0;",
                                    onclick: move |_| f_adv.with_mut(|f| f.pe_advanced = !f.pe_advanced),
                                    if pe_advanced {
                                        {t(language, "bot_form.protective.advanced.hide")}
                                    } else {
                                        {t(language, "bot_form.protective.advanced.show")}
                                    }
                                }
                                if pe_advanced {
                                // ── Partial close on stop (advanced) ──────────
                                div { style: "margin-top: 1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.protective.stop.group")}
                                }
                                div { class: "form-grid", style: "margin-top: 0.5rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.stop_close_fraction")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", max: "100",
                                            placeholder: "100",
                                            value: "{form_state.pe_stop_close_fraction}",
                                            oninput: move |evt| f_slc.with_mut(|f| f.pe_stop_close_fraction = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.stop_close_fraction.hint")}
                                        }
                                    }
                                }
                                // Scale-out ladder (up to 3 rungs).
                                div { style: "margin-top: 0.75rem; color: #f8fafc; font-size: 0.82rem; font-weight: 600;",
                                    {t(language, "bot_form.protective.ladder.title")}
                                }
                                div { style: "color: var(--text-muted); font-size: 0.78rem; margin: 0.2rem 0 0.5rem 0; line-height: 1.45;",
                                    {t(language, "bot_form.protective.ladder.hint")}
                                }
                                div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem 0.75rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_pct")} " 1" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "2",
                                            value: "{form_state.pe_tp1_pct}",
                                            oninput: move |evt| f_tp1p.with_mut(|f| f.pe_tp1_pct = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_close")} " 1" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", max: "100", placeholder: "50",
                                            value: "{form_state.pe_tp1_close}",
                                            oninput: move |evt| f_tp1c.with_mut(|f| f.pe_tp1_close = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_pct")} " 2" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "5",
                                            value: "{form_state.pe_tp2_pct}",
                                            oninput: move |evt| f_tp2p.with_mut(|f| f.pe_tp2_pct = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_close")} " 2" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", max: "100", placeholder: "100",
                                            value: "{form_state.pe_tp2_close}",
                                            oninput: move |evt| f_tp2c.with_mut(|f| f.pe_tp2_close = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_pct")} " 3" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "",
                                            value: "{form_state.pe_tp3_pct}",
                                            oninput: move |evt| f_tp3p.with_mut(|f| f.pe_tp3_pct = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.ladder.rung_close")} " 3" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", max: "100", placeholder: "100",
                                            value: "{form_state.pe_tp3_close}",
                                            oninput: move |evt| f_tp3c.with_mut(|f| f.pe_tp3_close = evt.value()),
                                        }
                                    }
                                }
                                // ── Trailing ───────────────────────────────
                                div { style: "margin-top: 1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.protective.trailing.group")}
                                }
                                div { class: "form-grid", style: "margin-top: 0.5rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.trailing_activate_pct")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "3",
                                            value: "{form_state.pe_trailing_activate_pct}",
                                            oninput: move |evt| f_ta.with_mut(|f| f.pe_trailing_activate_pct = evt.value()),
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.trailing_distance_pct")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "2",
                                            value: "{form_state.pe_trailing_distance_pct}",
                                            oninput: move |evt| f_td.with_mut(|f| f.pe_trailing_distance_pct = evt.value()),
                                        }
                                    }
                                }
                                div { style: "color: var(--text-muted); font-size: 0.78rem; margin-top: 0.3rem; line-height: 1.45;",
                                    {t(language, "bot_form.protective.trailing.hint")}
                                }
                                // ── Break-even + time stop ─────────────────
                                div { style: "margin-top: 1rem; color: #f8fafc; font-size: 0.88rem; font-weight: 600;",
                                    {t(language, "bot_form.protective.other.group")}
                                }
                                div { class: "form-grid", style: "margin-top: 0.5rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.break_even_after_pct")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.1", min: "0", placeholder: "3",
                                            value: "{form_state.pe_break_even_after_pct}",
                                            oninput: move |evt| f_be.with_mut(|f| f.pe_break_even_after_pct = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.break_even_after_pct.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.max_hold_bars")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", placeholder: "100",
                                            value: "{form_state.pe_max_hold_bars}",
                                            oninput: move |evt| f_bars.with_mut(|f| f.pe_max_hold_bars = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.max_hold_bars.hint")}
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", {t(language, "bot_form.protective.max_hold_secs")} }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "0", placeholder: "86400",
                                            value: "{form_state.pe_max_hold_secs}",
                                            oninput: move |evt| f_secs.with_mut(|f| f.pe_max_hold_secs = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            {t(language, "bot_form.protective.max_hold_secs.hint")}
                                        }
                                    }
                                }
                                div { style: "margin-top: 0.7rem; color: var(--text-muted); font-size: 0.78rem; line-height: 1.5;",
                                    {t(language, "bot_form.protective.perp_note")}
                                }
                                } // end if pe_advanced
                            }
                        }
                    }
                }
            }


            } // ── end Step 3 · Sizing & Risk ──

            // ── Step 4 · Review & Launch ────────────────────────────────────
            div { class: if current_step == 3 { "bot-form-step" } else { "bot-form-step is-hidden" },

            // ── 8. Credentials (only when Live + broker needs keys) ────────
            if show_credentials_section {
                section { class: "bot-form-section",
                    div { class: "bot-form-section__head",
                        div { class: "bot-form-section__num", "08" }
                        div { class: "bot-form-section__head-text",
                            div { class: "bot-form-section__title", {t(language, "bot_form.section.connect.title")} }
                            p { class: "bot-form-section__desc", {t(language, "bot_form.section.connect.desc")} }
                        }
                    }
                    // Prominent CTA so a first-time user understands they can register
                    // broker keys once and reuse them across bots — instead of copy-pasting
                    // into every new bot. Prefer the in-app callback (no page reload) when
                    // a parent supplies one; otherwise fall back to a new-tab link so the
                    // form keeps working when mounted in a modal or other isolated context.
                    // Hyperliquid is wallet-native: connect + sign once instead of pasting
                    // exchange keys. The new credential is selected for this bot right away.
                    if broker.eq_ignore_ascii_case("wallet") {
                        crate::components::connect_to_trade::ConnectToTradePanel {
                            lang: language,
                            futures_first: form_state.leverage.trim().parse::<i32>().map(|l| l > 1).unwrap_or(false),
                        }
                    } else if is_hyperliquid {
                        HyperliquidConnect {
                            language,
                            on_connected: move |credential_id: String| {
                                connected_creds.with_mut(|c| c.push(StoredCredentialOption {
                                    credential_id: credential_id.clone(),
                                    broker: "hyperliquid".to_string(),
                                    label: "Hyperliquid".to_string(),
                                }));
                                form.with_mut(|f| f.credential_id = credential_id);
                            },
                        }
                    } else {
                    div { class: "bot-form-register-strip",
                        if let Some(handler) = on_register_credential.clone() {
                            button {
                                r#type: "button",
                                class: if no_creds_for_broker { "bot-form-register-btn bot-form-register-btn--accent" } else { "bot-form-register-btn" },
                                onclick: {
                                    let broker_slug = broker.clone();
                                    move |_| handler.call(broker_slug.clone())
                                },
                                span { class: "bot-form-register-btn__plus", "+" }
                                {t(language, "bot_form.connect.register_cta")}
                            }
                        } else {
                            // Fallback for stand-alone usage (no parent dashboard).
                            // Uses a plain anchor since Profile-with-tab-query isn't
                            // expressible via the typed Route enum.
                            a {
                                class: if no_creds_for_broker { "bot-form-register-btn bot-form-register-btn--accent" } else { "bot-form-register-btn" },
                                href: "/profile?tab=brokers",
                                target: "_blank",
                                rel: "noopener noreferrer",
                                span { class: "bot-form-register-btn__plus", "+" }
                                {t(language, "bot_form.connect.register_cta")}
                            }
                        }
                        p { class: "bot-form-register-note",
                            if no_creds_for_broker && !broker.is_empty() {
                                {format!(
                                    "{} {} {}",
                                    t(language, "bot_form.connect.register_empty_prefix"),
                                    selected_broker_label,
                                    t(language, "bot_form.connect.register_empty_suffix"),
                                )}
                            } else {
                                {t(language, "bot_form.connect.register_note")}
                            }
                        }
                    }
                    }
                    div { class: "form-grid",
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.stored_credential")} }
                            select {
                                class: "bot-form-field",
                                value: "{form_state.credential_id}",
                                onchange: move |evt| form.with_mut(|f| f.credential_id = evt.value()),
                                option { value: "", {t(language, "bot_form.field.stored_credential.none")} }
                                for cred in filtered_creds.iter() {
                                    option { value: "{cred.credential_id}", "{cred.label} ({cred.broker})" }
                                }
                            }
                            if let Some(msg) = field_errors.get("credential").cloned() {
                                small { class: "bot-form-field-error", "{msg}" }
                            }
                        }
                        if !has_stored_credential && !is_hyperliquid {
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
                                        small { class: "bot-form-field-error", "{msg}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "bot-form-stage bot-form-stage--advanced",
                div { class: "bot-form-stage__label",
                    span { class: "bot-form-stage__kicker", {t(language, "bot_form.stage.advanced.kicker")} }
                    span { class: "bot-form-stage__title", {t(language, "bot_form.stage.advanced.title")} }
                }
                p { class: "bot-form-stage__hint",
                    {t(language, "bot_form.stage.advanced.hint")}
                }

            // ── 6. Indicator settings (advanced, collapsible) ─────────────
            details { class: "bot-form-section bot-form-section--collapsible",
                summary { class: "bot-form-disclosure-summary", style: "font-size: 1rem;",
                    {t(language, "bot_form.section.indicators.title")}
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.4rem;",
                    {t(language, "bot_form.section.indicators.desc")}
                }
                p { class: "bot-form-section__desc", style: "margin-top: 0.25rem; font-style: italic; opacity: 0.8;",
                    "These are the live values the bot will use. A strategy or quick preset above just fills them in — whatever shows here is final, so any manual change overrides the preset." }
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
                        ("bot_form.field.macd_fast", "macd_fast", form_state.macd_fast.clone(), false),
                        ("bot_form.field.macd_slow", "macd_slow", form_state.macd_slow.clone(), false),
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
                        ("bot_form.field.rsi_period", "rsi_period", form_state.rsi_period.clone(), false),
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
                        ("bot_form.field.buying_exponent", "buying_exponent", form_state.buying_exponent.clone(), true),
                        ("bot_form.field.adx_filter_min", "adx_filter_min", form_state.adx_filter_min.clone(), true),
                        ("bot_form.field.adx_filter_max", "adx_filter_max", form_state.adx_filter_max.clone(), true),
                        ("bot_form.field.regime_adx_threshold", "regime_adx_threshold", form_state.regime_adx_threshold.clone(), true),
                    ],
                    form,
                )}
                // Strategy mode: enum dropdown — the only non-numeric input in
                // the signal group, so it lives outside `indicator_group`.
                div { class: "bot-form-indicator-group",
                    div { class: "form-grid",
                        div { class: "form-group",
                            label { class: "bot-form-field-label", {t(language, "bot_form.field.strategy_mode")} }
                            select {
                                class: "bot-form-field",
                                value: "{form_state.strategy_mode}",
                                onchange: move |evt| form.with_mut(|f| f.strategy_mode = evt.value()),
                                option { value: "mean_reversion", {t(language, "bot_form.field.strategy_mode.mean_reversion")} }
                                option { value: "trend_follow", {t(language, "bot_form.field.strategy_mode.trend_follow")} }
                                option { value: "adaptive", {t(language, "bot_form.field.strategy_mode.adaptive")} }
                            }
                            {help_disclosure(language, "bot_form.help.strategy_mode")}
                        }
                    }
                }

                // ── Adaptive regime filter (NEW) ─────────────────────────
                // Backend backed by `bot.regime_filter`. When the toggle is
                // off, all fields below are inert and the bot trades on every
                // bar (legacy behavior). When on, the bot classifies the
                // daily regime and only trades during checked regimes.
                {
                    let regime_enabled = form_state.regime_enabled;
                    let mut form_toggle = form.clone();
                    let mut form_hyst = form.clone();
                    let mut form_adx = form.clone();
                    let mut form_vol = form.clone();
                    let mut form_bull = form.clone();
                    let mut form_bear = form.clone();
                    let mut form_lo = form.clone();
                    let mut form_hi = form.clone();
                    rsx! {
                        div { class: "bot-form-indicator-group",
                            style: if regime_enabled {
                                "border: 1px solid rgba(34, 197, 94, 0.4); border-radius: 12px; padding: 1rem; background: rgba(34, 197, 94, 0.05); margin-top: 0.75rem;"
                            } else {
                                "border: 1px dashed rgba(148, 163, 184, 0.3); border-radius: 12px; padding: 1rem; margin-top: 0.75rem;"
                            },
                            div { style: "display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;",
                                div {
                                    div { style: "color: #f8fafc; font-weight: 700; font-size: 0.95rem;",
                                        "Adaptive Regime Filter"
                                    }
                                    div { style: "color: var(--text-muted); font-size: 0.8rem; margin-top: 0.2rem; line-height: 1.45;",
                                        "Classify the market each day (bull / bear / chop) and trade only during selected regimes, holding cash otherwise. A risk filter that historically cut losses in unfavourable regimes — not a way to beat holding in a clean bull."
                                    }
                                }
                                label { class: "bot-form-switch",
                                    style: "display: inline-flex; align-items: center; gap: 0.5rem; cursor: pointer;",
                                    input {
                                        r#type: "checkbox",
                                        checked: regime_enabled,
                                        onchange: move |evt| form_toggle.with_mut(|f| f.regime_enabled = evt.value() == "true"),
                                    }
                                    span { style: "font-size: 0.85rem; color: #f8fafc;",
                                        if regime_enabled { "Enabled" } else { "Disabled" }
                                    }
                                }
                            }
                            if regime_enabled {
                                div { class: "form-grid", style: "margin-top: 0.85rem;",
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", "Hysteresis (days)" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "1", min: "1", max: "30",
                                            value: "{form_state.regime_hysteresis_days}",
                                            oninput: move |evt| form_hyst.with_mut(|f| f.regime_hysteresis_days = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            "Consecutive same-regime days before switching. 7 = weekly stability for majors; 2 = days for meme coins."
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", "ADX trend threshold" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.5", min: "10", max: "40",
                                            value: "{form_state.regime_adx_trending_threshold}",
                                            oninput: move |evt| form_adx.with_mut(|f| f.regime_adx_trending_threshold = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            "ADX above this = trending. Below = chop. Default 22."
                                        }
                                    }
                                    div { class: "form-group",
                                        label { class: "bot-form-field-label", "High-vol threshold (annual)" }
                                        input {
                                            class: "bot-form-field",
                                            r#type: "number", step: "0.05", min: "0.30", max: "2.5",
                                            value: "{form_state.regime_vol_high_threshold}",
                                            oninput: move |evt| form_vol.with_mut(|f| f.regime_vol_high_threshold = evt.value()),
                                        }
                                        small { style: "color: var(--text-muted); font-size: 0.78rem;",
                                            "Splits low-vol chop from high-vol chop. 0.85 ≈ normal crypto; >1.0 = stress."
                                        }
                                    }
                                }
                                div { style: "margin-top: 1rem;",
                                    div { style: "color: #f8fafc; font-size: 0.88rem; font-weight: 600; margin-bottom: 0.45rem;",
                                        "Trade in these regimes:"
                                    }
                                    div { style: "display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.5rem;",
                                        label { style: "display: flex; align-items: center; gap: 0.45rem; cursor: pointer; padding: 0.4rem 0.6rem; border-radius: 8px; background: rgba(15, 23, 42, 0.5);",
                                            input {
                                                r#type: "checkbox",
                                                checked: form_state.regime_trade_bull_trending,
                                                onchange: move |evt| form_bull.with_mut(|f| f.regime_trade_bull_trending = evt.value() == "true"),
                                            }
                                            span { style: "font-size: 0.85rem;", "Bull trending" }
                                            span { style: "font-size: 0.72rem; color: var(--text-muted); margin-left: auto;", "(ADX↑, price↑)" }
                                        }
                                        label { style: "display: flex; align-items: center; gap: 0.45rem; cursor: pointer; padding: 0.4rem 0.6rem; border-radius: 8px; background: rgba(15, 23, 42, 0.5);",
                                            input {
                                                r#type: "checkbox",
                                                checked: form_state.regime_trade_bear_trending,
                                                onchange: move |evt| form_bear.with_mut(|f| f.regime_trade_bear_trending = evt.value() == "true"),
                                            }
                                            span { style: "font-size: 0.85rem;", "Bear trending" }
                                            span { style: "font-size: 0.72rem; color: var(--text-muted); margin-left: auto;", "(ADX↑, price↓)" }
                                        }
                                        label { style: "display: flex; align-items: center; gap: 0.45rem; cursor: pointer; padding: 0.4rem 0.6rem; border-radius: 8px; background: rgba(15, 23, 42, 0.5);",
                                            input {
                                                r#type: "checkbox",
                                                checked: form_state.regime_trade_choppy_low_vol,
                                                onchange: move |evt| form_lo.with_mut(|f| f.regime_trade_choppy_low_vol = evt.value() == "true"),
                                            }
                                            span { style: "font-size: 0.85rem;", "Choppy (low vol)" }
                                            span { style: "font-size: 0.72rem; color: var(--text-muted); margin-left: auto;", "(ADX↓, calm)" }
                                        }
                                        label { style: "display: flex; align-items: center; gap: 0.45rem; cursor: pointer; padding: 0.4rem 0.6rem; border-radius: 8px; background: rgba(15, 23, 42, 0.5);",
                                            input {
                                                r#type: "checkbox",
                                                checked: form_state.regime_trade_choppy_high_vol,
                                                onchange: move |evt| form_hi.with_mut(|f| f.regime_trade_choppy_high_vol = evt.value() == "true"),
                                            }
                                            span { style: "font-size: 0.85rem;", "Choppy (high vol)" }
                                            span { style: "font-size: 0.72rem; color: var(--text-muted); margin-left: auto;", "(ADX↓, wild)" }
                                        }
                                    }
                                    div { style: "margin-top: 0.6rem; color: var(--text-muted); font-size: 0.78rem; line-height: 1.5;",
                                        "Unchecked regimes = the bot holds cash. The default (bull-only) gave +33% portfolio average over 4 years vs −14% for always-on trading in our walk-forward tests."
                                    }
                                }
                            }
                        }
                    }
                }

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
                                checked: form_state.risk_distribution_enabled,
                                onchange: move |_| {
                                    let cur = form.read().risk_distribution_enabled;
                                    form.with_mut(|f| f.risk_distribution_enabled = !cur);
                                }
                            }
                            span { style: "font-weight: 600;", "Automatic risk distributor (multi-pair)" }
                        }
                        p { class: "bot-form-section__desc", style: "margin-top: 0.3rem;",
                            "Spread this bot's allocated capital across its watchlist pairs and trade several at once. Each order is sized to its pair's risk-weighted share of the allocation."
                        }
                        if form_state.risk_distribution_enabled {
                            div { class: "form-grid", style: "margin-top: 0.55rem;",
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", "Weighting scheme" }
                                    select {
                                        class: "bot-form-field",
                                        value: "{form_state.risk_distribution_scheme}",
                                        onchange: move |evt| form.with_mut(|f| f.risk_distribution_scheme = evt.value()),
                                        option { value: "inverse_vol", "Inverse volatility (risk parity)" }
                                        option { value: "inverse_vol_corr", "Correlation-adjusted risk parity" }
                                        option { value: "equal", "Equal weight" }
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", "Max concurrent pairs" }
                                    input {
                                        class: "bot-form-field",
                                        r#type: "number",
                                        inputmode: "numeric",
                                        placeholder: "no limit",
                                        value: "{form_state.risk_distribution_max_pairs}",
                                        oninput: move |evt| form.with_mut(|f| f.risk_distribution_max_pairs = evt.value()),
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", "Per-pair cap (0–1)" }
                                    input {
                                        class: "bot-form-field",
                                        r#type: "number",
                                        inputmode: "decimal",
                                        placeholder: "e.g. 0.5 = max 50%",
                                        value: "{form_state.risk_distribution_per_pair_cap_pct}",
                                        oninput: move |evt| form.with_mut(|f| f.risk_distribution_per_pair_cap_pct = evt.value()),
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", "Min weight (0–1)" }
                                    input {
                                        class: "bot-form-field",
                                        r#type: "number",
                                        inputmode: "decimal",
                                        placeholder: "e.g. 0.1 = min 10%",
                                        value: "{form_state.risk_distribution_min_weight_pct}",
                                        oninput: move |evt| form.with_mut(|f| f.risk_distribution_min_weight_pct = evt.value()),
                                    }
                                }
                                div { class: "form-group",
                                    label { class: "bot-form-field-label", "Vol lookback (bars)" }
                                    input {
                                        class: "bot-form-field",
                                        r#type: "number",
                                        inputmode: "numeric",
                                        placeholder: "default 30",
                                        value: "{form_state.risk_distribution_vol_lookback}",
                                        oninput: move |evt| form.with_mut(|f| f.risk_distribution_vol_lookback = evt.value()),
                                    }
                                }
                            }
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
                        small { class: "bot-form-field-error", "{msg}" }
                    }
                }

            }

            // ── 7. Raw JSON payload (advanced, collapsible) ────────────────
            details { class: "bot-form-section bot-form-section--collapsible",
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
                        onclick: move |_| {
                            let raw = advanced_trend_payload();
                            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                form.with_mut(|f| apply_payload_to_form(f, &v));
                            }
                            advanced_payload.set(raw);
                        },
                        {t(language, "bot_form.json.load_trend")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            let raw = advanced_swing_payload();
                            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                form.with_mut(|f| apply_payload_to_form(f, &v));
                            }
                            advanced_payload.set(raw);
                        },
                        {t(language, "bot_form.json.load_swing")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            let raw = advanced_scalping_payload();
                            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                form.with_mut(|f| apply_payload_to_form(f, &v));
                            }
                            advanced_payload.set(raw);
                        },
                        {t(language, "bot_form.json.load_scalping")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            let raw = advanced_example_payload();
                            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                form.with_mut(|f| apply_payload_to_form(f, &v));
                            }
                            advanced_payload.set(raw);
                        },
                        {t(language, "bot_form.json.load_example")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            let raw = advanced_empty_payload();
                            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                                form.with_mut(|f| apply_payload_to_form(f, &v));
                            }
                            advanced_payload.set(raw);
                        },
                        {t(language, "bot_form.json.load_empty")}
                    }
                    button {
                        r#type: "button",
                        class: "bot-form-secondary-btn",
                        style: "min-width: 9rem; padding: 0.55rem 0.85rem; font-size: 0.85rem;",
                        onclick: move |_| {
                            // Force a clean re-serialisation from the form (drops
                            // any envelope/research blocks from the box). The sync
                            // effect would keep them otherwise.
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
                    oninput: move |evt| {
                        let raw = evt.value();
                        // Push the edit into the basic form so the two stay in
                        // sync. While the JSON is mid-edit / invalid we just hold
                        // the raw text; the form updates once it parses.
                        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                            form.with_mut(|f| apply_payload_to_form(f, &v));
                        }
                        advanced_payload.set(raw);
                    }
                }
                small { style: "display: block; color: var(--text-muted); margin-top: 0.4rem; font-size: 0.85rem; line-height: 1.55;",
                    {t(language, "bot_form.json.submit_note")}
                }
                {json_doc_panel(language)}
            }

            } // ─── end bot-form-stage--advanced ────────────────────────────

            // ── Review summary ─────────────────────────────────────────────
            section { class: "bot-form-section bot-form-section--accent",
                dl { class: "bot-form-review",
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
            if show_errors && !can_submit {
                div { class: "form-group bot-form-errors", style: "margin-top: 0.95rem;",
                    for error in &validation_errors {
                        small { "{error}" }
                    }
                }
            }
            if let Some((msg, kind)) = &status.read().clone() {
                div { class: kind.css_class(), style: "margin-top: 0.75rem;", "{msg}" }
            }
            if let Some(value) = last_research_report_result.read().clone() {
                { render_research_report_card(&value) }
            }
            if let Some(value) = last_backtest_result.read().clone() {
                { render_backtest_result_card(&value) }
            }
            if let Some(value) = last_simulation_result.read().clone() {
                { render_monte_carlo_result_card(&value) }
            }
            if let Some(value) = last_walk_forward_result.read().clone() {
                { render_walk_forward_result_card(&value) }
            }

            if *show_risk_modal.read() {
                RiskDisclosureModal {
                    lang: language,
                    on_accept: {
                        let submit_bot = submit_bot.clone();
                        move |_| {
                            persist_risk_disclosure();
                            risk_acked.set(true);
                            show_risk_modal.set(false);
                            // Record the acknowledgement server-side (the durable
                            // source of truth the live-trading guard checks) BEFORE
                            // retrying the create, so the guard sees it. Falls back
                            // to an immediate submit off-wasm.
                            #[cfg(target_arch = "wasm32")]
                            {
                                let submit_bot = submit_bot.clone();
                                spawn_local(async move {
                                    let _ = grpc_text(
                                        "POST",
                                        "/api/users/me/risk-acknowledge",
                                        None,
                                    )
                                    .await;
                                    submit_bot();
                                });
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            submit_bot();
                        }
                    },
                    on_cancel: move |_| {
                        show_risk_modal.set(false);
                    },
                }
            }

            // ── Actions ────────────────────────────────────────────────────
            div { class: "bot-form-actions",
                button {
                    r#type: "button",
                    class: "bot-form-submit-btn",
                    disabled: submit_disabled,
                    onclick: {
                        let submit_bot = submit_bot.clone();
                        move |_| {
                            if submit_disabled {
                                return;
                            }
                            // First click reveals validation errors. The button itself
                            // stays enabled regardless of validity so users can always
                            // trigger this surfacing path.
                            submitted.set(true);
                            if !can_submit {
                                return;
                            }
                            // Gate the very first launch on an explicit risk
                            // acknowledgement; the modal triggers the actual
                            // submit once accepted.
                            if !*risk_acked.read() {
                                show_risk_modal.set(true);
                                return;
                            }
                            submit_bot();
                        }
                    },
                    if *is_submitting.read() {
                        span { class: "bot-form-spinner" }
                        { t(language, "bot_form.action.creating") }
                    } else {
                        { t(language, "bot_form.action.create") }
                    }
                }
                if let Some(handler) = on_publish.as_ref() {
                    {
                        let handler = handler.clone();
                        let form_for_publish = form.clone();
                        let advanced_for_publish = advanced_payload.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                onclick: move |_| {
                                    // Hand the parent the same payload the create flow
                                    // would build: the raw JSON editor wins when it holds
                                    // a meaningful config, otherwise derive it from the form.
                                    let advanced_raw = advanced_for_publish.read().clone();
                                    let snapshot = form_for_publish.read().clone();
                                    let value: Value = if should_use_advanced_payload(&advanced_raw) {
                                        serde_json::from_str::<Value>(&advanced_raw)
                                            .unwrap_or_else(|_| bot_payload_from_form_or_default(&snapshot))
                                    } else {
                                        bot_payload_from_form_or_default(&snapshot)
                                    };
                                    handler.call(value);
                                },
                                { t(language, "bot_form.action.publish") }
                            }
                        }
                    }
                }
                if let Some(handler) = on_research.as_ref() {
                    {
                        let handler_bt = handler.clone();
                        let handler_mc = handler.clone();
                        let handler_wf = handler.clone();
                        let handler_rr = handler.clone();
                        let advanced_for_bt = advanced_payload.clone();
                        let advanced_for_mc = advanced_payload.clone();
                        let advanced_for_wf = advanced_payload.clone();
                        let advanced_for_rr = advanced_payload.clone();
                        let form_for_bt = form.clone();
                        let form_for_mc = form.clone();
                        let form_for_wf = form.clone();
                        let form_for_rr = form.clone();
                        let mut status_for_bt = status.clone();
                        let mut status_for_mc = status.clone();
                        let mut status_for_wf = status.clone();
                        let mut status_for_rr = status.clone();
                        let status_setter_bt = status.clone();
                        let status_setter_mc = status.clone();
                        let status_setter_wf = status.clone();
                        let status_setter_rr = status.clone();
                        let result_setter_bt = last_backtest_result.clone();
                        let result_setter_mc = last_simulation_result.clone();
                        let result_setter_wf = last_walk_forward_result.clone();
                        let result_setter_rr = last_research_report_result.clone();
                        let mut running_bt_click = is_running_backtest.clone();
                        let mut running_mc_click = is_running_monte_carlo.clone();
                        let mut running_wf_click = is_running_walk_forward.clone();
                        let mut running_rr_click = is_running_research_report.clone();
                        let running_bt_status = is_running_backtest.clone();
                        let running_mc_status = is_running_monte_carlo.clone();
                        let running_wf_status = is_running_walk_forward.clone();
                        let running_rr_status = is_running_research_report.clone();
                        let bt_in_flight = *is_running_backtest.read();
                        let mc_in_flight = *is_running_monte_carlo.read();
                        let wf_in_flight = *is_running_walk_forward.read();
                        let rr_in_flight = *is_running_research_report.read();
                        let any_in_flight =
                            bt_in_flight || mc_in_flight || wf_in_flight || rr_in_flight;
                        let bt_disabled = research_disabled || any_in_flight;
                        let mc_disabled = research_disabled || any_in_flight;
                        let wf_disabled = research_disabled || any_in_flight;
                        let rr_disabled = research_disabled || any_in_flight;
                        // Button order is deliberate: most important test
                        // first, left to right — the full research report
                        // (causal permutation + walk-forward + statistics),
                        // then walk-forward alone, then the supporting
                        // diagnostics (backtest, Monte Carlo).
                        rsx! {
                            button {
                                r#type: "button",
                                class: "bot-form-primary-btn",
                                disabled: rr_disabled,
                                title: "The complete evidence file: backtest, causal timing permutation test, walk-forward validation with significance statistics, Monte Carlo tail risk and full costs — composed into one report with an APPROVED / REJECTED / NEEDS MORE DATA decision that explains itself.",
                                onclick: move |_| {
                                    if research_disabled || *running_rr_click.read() { return; }
                                    let payload = form_for_rr.read().clone();
                                    let advanced_raw = advanced_for_rr.read().clone();
                                    let advanced = if should_use_advanced_payload(&advanced_raw) {
                                        Some(advanced_raw)
                                    } else {
                                        None
                                    };
                                    status_for_rr.set(Some((
                                        t(language, "bot_form.action.research_dispatched").to_string(),
                                        StatusKind::Info,
                                    )));
                                    running_rr_click.set(true);
                                    let mut setter = status_setter_rr.clone();
                                    let mut result_setter = result_setter_rr.clone();
                                    let mut running_done = running_rr_status.clone();
                                    handler_rr.call(BotResearchRequest {
                                        kind: BotResearchKind::ResearchReport,
                                        form: payload,
                                        advanced_payload: advanced,
                                        set_form_status: EventHandler::new(move |entry: (String, StatusKind)| {
                                            if !matches!(entry.1, StatusKind::Info) {
                                                running_done.set(false);
                                            }
                                            setter.set(Some(entry));
                                        }),
                                        set_form_result: EventHandler::new(move |value: Value| {
                                            result_setter.set(Some(value));
                                        }),
                                    });
                                },
                                if rr_in_flight {
                                    span { class: "bot-form-spinner", aria_hidden: "true" }
                                    "Compiling report…"
                                } else {
                                    "📋 Research Report (full battery)"
                                }
                            }
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                disabled: wf_disabled,
                                title: "The honest test: runs your strategy across multiple separate time periods to check the edge survives data the optimizer never saw. A single backtest can look great purely by luck — this catches overfitting before you risk money.",
                                onclick: move |_| {
                                    if research_disabled || *running_wf_click.read() { return; }
                                    let payload = form_for_wf.read().clone();
                                    let advanced_raw = advanced_for_wf.read().clone();
                                    let advanced = if should_use_advanced_payload(&advanced_raw) {
                                        Some(advanced_raw)
                                    } else {
                                        None
                                    };
                                    status_for_wf.set(Some((
                                        t(language, "bot_form.action.research_dispatched").to_string(),
                                        StatusKind::Info,
                                    )));
                                    running_wf_click.set(true);
                                    let mut setter = status_setter_wf.clone();
                                    let mut result_setter = result_setter_wf.clone();
                                    let mut running_done = running_wf_status.clone();
                                    handler_wf.call(BotResearchRequest {
                                        kind: BotResearchKind::WalkForward,
                                        form: payload,
                                        advanced_payload: advanced,
                                        set_form_status: EventHandler::new(move |entry: (String, StatusKind)| {
                                            if !matches!(entry.1, StatusKind::Info) {
                                                running_done.set(false);
                                            }
                                            setter.set(Some(entry));
                                        }),
                                        set_form_result: EventHandler::new(move |value: Value| {
                                            result_setter.set(Some(value));
                                        }),
                                    });
                                },
                                if wf_in_flight {
                                    span { class: "bot-form-spinner", aria_hidden: "true" }
                                    "Validating…"
                                } else {
                                    "✓ Validate (Walk-Forward)"
                                }
                            }
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                disabled: bt_disabled,
                                onclick: move |_| {
                                    if research_disabled || *running_bt_click.read() { return; }
                                    let payload = form_for_bt.read().clone();
                                    let advanced_raw = advanced_for_bt.read().clone();
                                    // Treat an empty / whitespace / "{}" textarea
                                    // as "advanced not provided" so the dashboard
                                    // falls back to the form-based default config
                                    // instead of forwarding an empty payload that
                                    // the backend would reject.
                                    let advanced = if should_use_advanced_payload(&advanced_raw) {
                                        Some(advanced_raw)
                                    } else {
                                        None
                                    };
                                    status_for_bt.set(Some((
                                        t(language, "bot_form.action.research_dispatched").to_string(),
                                        StatusKind::Info,
                                    )));
                                    running_bt_click.set(true);
                                    let mut setter = status_setter_bt.clone();
                                    let mut result_setter = result_setter_bt.clone();
                                    let mut running_done = running_bt_status.clone();
                                    handler_bt.call(BotResearchRequest {
                                        kind: BotResearchKind::Backtest,
                                        form: payload,
                                        advanced_payload: advanced,
                                        set_form_status: EventHandler::new(move |entry: (String, StatusKind)| {
                                            // Clear the spinner once the parent
                                            // reports a terminal status (Success
                                            // or Error). Info updates ("running…")
                                            // keep it spinning.
                                            if !matches!(entry.1, StatusKind::Info) {
                                                running_done.set(false);
                                            }
                                            setter.set(Some(entry));
                                        }),
                                        set_form_result: EventHandler::new(move |value: Value| {
                                            result_setter.set(Some(value));
                                        }),
                                    });
                                },
                                if bt_in_flight {
                                    span { class: "bot-form-spinner", aria_hidden: "true" }
                                    {t(language, "bot_form.action.research_running")}
                                } else {
                                    {t(language, "bot_form.action.backtest")}
                                }
                            }
                            button {
                                r#type: "button",
                                class: "bot-form-secondary-btn",
                                disabled: mc_disabled,
                                onclick: move |_| {
                                    if research_disabled || *running_mc_click.read() { return; }
                                    let payload = form_for_mc.read().clone();
                                    let advanced_raw = advanced_for_mc.read().clone();
                                    let advanced = if should_use_advanced_payload(&advanced_raw) {
                                        Some(advanced_raw)
                                    } else {
                                        None
                                    };
                                    status_for_mc.set(Some((
                                        t(language, "bot_form.action.research_dispatched").to_string(),
                                        StatusKind::Info,
                                    )));
                                    running_mc_click.set(true);
                                    let mut setter = status_setter_mc.clone();
                                    let mut result_setter = result_setter_mc.clone();
                                    let mut running_done = running_mc_status.clone();
                                    handler_mc.call(BotResearchRequest {
                                        kind: BotResearchKind::MonteCarlo,
                                        form: payload,
                                        advanced_payload: advanced,
                                        set_form_status: EventHandler::new(move |entry: (String, StatusKind)| {
                                            if !matches!(entry.1, StatusKind::Info) {
                                                running_done.set(false);
                                            }
                                            setter.set(Some(entry));
                                        }),
                                        set_form_result: EventHandler::new(move |value: Value| {
                                            result_setter.set(Some(value));
                                        }),
                                    });
                                },
                                if mc_in_flight {
                                    span { class: "bot-form-spinner", aria_hidden: "true" }
                                    {t(language, "bot_form.action.research_running")}
                                } else {
                                    {t(language, "bot_form.action.montecarlo")}
                                }
                            }
                        }
                    }
                }
            }
            if on_research.is_some() {
                small { style: "display: block; color: var(--text-muted); margin-top: 0.5rem; font-size: 0.82rem; line-height: 1.55;",
                    strong { { t(language, "botform_extra.validate_first") } }
                    "A single backtest can look great by pure luck. "
                    "Walk-forward re-tests your strategy across multiple separate time periods — including data the optimizer never saw — so you find out if the edge is real "
                    em { "before" }
                    " you risk money. Backtest and Monte Carlo are supporting diagnostics, not proof. We don't promise profits; we help you find out what actually holds up."
                }
            }

            } // ── end Step 4 · Review & Launch ──
            } // ── end .bot-form-wizard ──

            // ── Wizard: Back / Next ─────────────────────────────────────────
            div { class: "bot-form-stepnav",
                if current_step > 0 {
                    button {
                        r#type: "button",
                        class: "bot-form-nav-btn",
                        onclick: move |_| {
                            let s = *wizard_step.read();
                            if s > 0 { wizard_step.set(s - 1); }
                        },
                        "← Back"
                    }
                }
                div { class: "bot-form-stepnav__spacer" }
                if current_step < 3 {
                    button {
                        r#type: "button",
                        class: "bot-form-nav-btn bot-form-nav-btn--primary",
                        onclick: move |_| {
                            let s = *wizard_step.read();
                            // Advance only when the current step has no blocking
                            // error; otherwise reveal the field-level errors so the
                            // user sees exactly what to fix before moving on.
                            if step_blocking[s] {
                                submitted.set(true);
                            } else if s < 3 {
                                wizard_step.set(s + 1);
                            }
                        },
                        "Next →"
                    }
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
    // These presets carry the optimizer-discovered per-archetype winners
    // from the 350-trial random-search sweep on 2024 BTC/ETH/DOGE 5m data
    // (incremental-indicator engine, parallel-symbols optimizer):
    //
    //   Trend (BTC archetype): mean_reversion, thr 0.50, adx_filter_min 20
    //     — base profile is mean-rev, regime_filter swaps strategy when
    //     the market changes regime (see regime_* fields below).
    //   Swing (ETH archetype): trend_follow, thr 0.50, adx_filter_min 15
    //     — base profile is trend-follow; regime_filter swaps strategy.
    //   Scalping (DOGE archetype): adaptive, thr 0.50, ADX window 10-30
    //     — best total-return preset; regime_filter swaps strategy.
    //
    // Regime-driven strategy swap: `regime_filter.enabled = true`
    // classifies the broader market daily (bull/bear trending, low/high-
    // vol chop), and each regime carries its own optional IndicatorConfig
    // override. When the active regime changes (with hysteresis), the
    // bot literally swaps the active indicator config — different
    // strategy mode, different ADX gates, different exponents per regime.
    // Regimes flagged off in the trade toggles hold cash instead.
    //
    // Risk variants nudge threshold ±0.05 (Conservative tighter, Aggressive
    // looser). The 6 core indicators (EMA, Bollinger, MACD, RSI, VWAP,
    // Ichimoku) fire unconditionally with the normalised threshold gate;
    // SL/TP at 0 because the points engine relies on flipping sides to exit.
    form.ema_exponent = "1.5".to_string();
    form.bollinger_exponent = "1.15".to_string();
    form.macd_exponent = "1.25".to_string();
    form.rsi_exponent = "1.15".to_string();
    form.vwap_exponent = "1.2".to_string();
    form.ichimoku_exponent = "1.2".to_string();

    // Shared indicator periods — 1h scale: 24 bars = 1 day, 168 = 1 week.
    form.timeframe = "1h".to_string();
    form.ema_short_period = "24".to_string();
    form.ema_long_period = "168".to_string();
    form.bollinger_period = "48".to_string();
    form.signal_period = "30".to_string();
    form.tenkan_period = "24".to_string();
    form.kijun_period = "60".to_string();
    form.senkou_span_b_period = "120".to_string();
    form.chikou_span_period = "60".to_string();

    // All three presets are 1h sweep winners from the all-knobs optimizer
    // run with the smoothed-blend engine + asymmetric exponent caps +
    // robustness gate. Each survived ±10% perturbation on every numeric
    // param. Results over 2 years:
    //
    //   Trend (BTC mean-rev):  +88.20% / 20.22% DD, ADX soft-floor 20
    //   Swing (ETH trend-foll):+73.33% / 19.32% DD, ADX soft-floor 15
    //   Scalping (DOGE adapt): +143.39% / 36.96% DD, ADX window 10-30
    //
    // Exponents within the engine caps (buy ≤ 2.5, sell ≤ 5.0).
    // Each preset writes the dedicated form fields directly so they show up
    // in the UI inputs (not hidden inside the JSON textarea). The
    // indicator_config blob carries only the indicator-period defaults
    // that don't have their own UI controls yet.
    // Shared regime_filter defaults — every style flips these on; the
    // per-regime trade toggles below differ by style. Hysteresis 7 days
    // + ADX threshold 22 + vol_high 0.85 = the empirically-validated
    // calibration from the meta_bot phase-2 iteration-B run.
    form.regime_enabled = true;
    form.regime_hysteresis_days = "7".to_string();
    form.regime_adx_trending_threshold = "22".to_string();
    form.regime_vol_high_threshold = "0.85".to_string();

    let (base_threshold, indicator_blob) = match style {
        QuickLaunchStyle::Trend => {
            form.sensitivity_buy = "1.20".to_string();
            form.sensitivity_sell = "0.40".to_string();
            form.selling_exponent = "1.50".to_string();
            form.buying_exponent = "1.64".to_string();
            form.strategy_mode = "mean_reversion".to_string();
            form.adx_filter_min = "20".to_string();
            form.adx_filter_max = String::new();
            form.regime_adx_threshold = "27".to_string();
            // Trend earns its edge in directional moves. Trade in
            // bull/bear/low-vol-chop; cash in high-vol chop.
            form.regime_trade_bull_trending = true;
            form.regime_trade_bear_trending = true;
            form.regime_trade_choppy_low_vol = true;
            form.regime_trade_choppy_high_vol = false;
            (0.50_f64, r#"{"rsi_period":14,"macd_fast":24,"macd_slow":168,"macd_signal":30,"adx_period":14,"bollinger_stddev":2.0}"#)
        }
        QuickLaunchStyle::Swing => {
            form.sensitivity_buy = "1.20".to_string();
            form.sensitivity_sell = "0.40".to_string();
            form.selling_exponent = "3.98".to_string();
            form.buying_exponent = "2.50".to_string();
            form.strategy_mode = "trend_follow".to_string();
            form.adx_filter_min = "15".to_string();
            form.adx_filter_max = String::new();
            form.regime_adx_threshold = "23".to_string();
            // Swing harvests directional pushes (bull) and quiet
            // mean-reverting ranges (choppy_low_vol). Cash in high-vol chop.
            form.regime_trade_bull_trending = true;
            form.regime_trade_bear_trending = true;
            form.regime_trade_choppy_low_vol = true;
            form.regime_trade_choppy_high_vol = false;
            (0.50_f64, r#"{"rsi_period":14,"macd_fast":24,"macd_slow":168,"macd_signal":30,"adx_period":14,"bollinger_stddev":2.0}"#)
        }
        QuickLaunchStyle::Scalping => {
            form.sensitivity_buy = "1.20".to_string();
            form.sensitivity_sell = "0.40".to_string();
            form.selling_exponent = "1.96".to_string();
            form.buying_exponent = "0.88".to_string();
            form.strategy_mode = "adaptive".to_string();
            form.adx_filter_min = "10".to_string();
            form.adx_filter_max = "30".to_string();
            form.regime_adx_threshold = "23".to_string();
            // Scalping needs price movement. Trade bull/bear/high-vol chop;
            // skip low-vol chop (too few wiggles to harvest).
            form.regime_trade_bull_trending = true;
            form.regime_trade_bear_trending = true;
            form.regime_trade_choppy_low_vol = false;
            form.regime_trade_choppy_high_vol = true;
            (0.50_f64, r#"{"rsi_period":14,"macd_fast":24,"macd_slow":168,"macd_signal":30,"adx_period":14,"bollinger_stddev":2.0}"#)
        }
    };
    form.indicator_config = indicator_blob.to_string();

    // Risk = ±0.05 around archetype threshold. Stricter (higher) = fewer
    // higher-conviction trades; looser (lower) = more trades, larger
    // drawdowns. All other sensitivity / exponent params stay per-style.
    let thr = match risk {
        QuickLaunchRisk::Conservative => base_threshold + 0.05,
        QuickLaunchRisk::Balanced => base_threshold,
        QuickLaunchRisk::Aggressive => (base_threshold - 0.05).max(0.30),
    };
    form.threshold = format!("{:.2}", thr);

    // Signal-driven exits — fixed SL/TP at 0 (points engine flips sides).
    form.stop_loss_partial = "0.0".to_string();
    form.stop_loss_lower_half_average = "0.0".to_string();
    form.stop_loss_last = "0.0".to_string();
    form.stop_loss_trailing_start = "0.0".to_string();
    form.stop_loss_trailing_end = "0.0".to_string();
    form.take_profit_partial = "0.0".to_string();
    form.take_profit_lower_half_average = "0.0".to_string();
    form.take_profit_last = "0.0".to_string();
    form.take_profit_trailing_start = "0.0".to_string();
    form.take_profit_trailing_end = "0.0".to_string();
}

// ── Curated strategy library (validated, regime-tagged) ──────────────────────
// Mirrors the backend `GET /api/strategy-library` (src/strategy_library.rs).
// The catalog is the single source of truth; we read each template's resolved
// `config` (an IndicatorConfig) and copy it into the form so the choices — and
// the live behaviour they produce — always match what was validated.

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct StrategyStatDto {
    pub label: String,
    pub value: String,
}

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct StrategyTemplateDto {
    pub id: String,
    pub name: String,
    /// Family grouping header ("Trend-following", "Mean-reversion", …). Empty on
    /// older backends → card falls back to ungrouped.
    #[serde(default)]
    pub family: String,
    pub category: String,
    pub summary: String,
    pub honest_caveat: String,
    /// When to TURN IT ON — the regime this situational tool is built for. The
    /// card LEADS with this pair instead of an average-gain number. Empty on
    /// older backends → the block is skipped.
    #[serde(default)]
    pub best_when: String,
    /// When to TURN IT OFF — the regime where leaving it on hurts.
    #[serde(default)]
    pub avoid_when: String,
    /// What it does while its intended regime is present.
    #[serde(default)]
    pub in_regime: String,
    /// The cost of leaving it on through the WRONG regime.
    #[serde(default)]
    pub out_of_regime: String,
    /// True for a flagged parameter variant not separately validated.
    #[serde(default)]
    pub is_variant: bool,
    pub validation: String,
    /// Labelled walk-forward performance stats, shown on the card so users see
    /// how each strategy did in testing before choosing it.
    #[serde(default)]
    pub metrics: Vec<StrategyStatDto>,
    #[serde(default)]
    pub fund_deployable: bool,
    /// "validated" (passed a publication gate) or "experimental" (listed
    /// without passing one). Empty on older backends = treat as validated.
    #[serde(default)]
    pub status: String,
    /// Resolved validated IndicatorConfig (raw JSON; fields read on apply).
    #[serde(default)]
    pub config: Value,
    /// Evidence badges derived server-side from stored validation runs (with
    /// the registry study as labelled fallback). Empty on older backends.
    #[serde(default)]
    pub badges: Vec<StrategyBadgeDto>,
    /// Newest stored engine revalidation (run id, verdict, date…); raw JSON.
    #[serde(default)]
    pub last_validated: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct StrategyBadgeDto {
    pub key: String,
    pub label: String,
    pub earned: bool,
    #[serde(default)]
    pub detail: String,
}

/// One entry of the public rejection log — research we ran and killed,
/// published with the evidence.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct RejectedStrategyDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub what_was_tested: String,
    #[serde(default)]
    pub verdict: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub tested_at: String,
    #[serde(default)]
    pub pivot: Option<String>,
}

/// The two honest framing notes shown above the preset grid: presets are
/// situational (not always-on), and the automatic regime filter lags / often
/// switches too late. Empty strings on older backends → the banner is skipped.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct LibraryNotesDto {
    #[serde(default)]
    pub situational: String,
    #[serde(default)]
    pub regime_filter: String,
}

#[derive(serde::Deserialize)]
struct StrategyLibraryResponse {
    #[serde(default)]
    templates: Vec<StrategyTemplateDto>,
    #[serde(default)]
    rejected: Vec<RejectedStrategyDto>,
    #[serde(default)]
    notes: LibraryNotesDto,
}

/// Fetch the curated catalog. Empty on non-wasm (SSG) or transient error —
/// the picker simply doesn't render, leaving the raw form fully usable.
pub async fn fetch_strategy_library() -> Vec<StrategyTemplateDto> {
    fetch_strategy_library_full().await.0
}

/// Catalog + rejection log + framing notes in one fetch (same envelope).
pub async fn fetch_strategy_library_full()
-> (Vec<StrategyTemplateDto>, Vec<RejectedStrategyDto>, LibraryNotesDto) {
    #[cfg(target_arch = "wasm32")]
    {
        crate::utils::grpc_proxy::grpc_json::<StrategyLibraryResponse>(
            "GET",
            "/api/strategy-library",
            None,
        )
        .await
        .map(|r| (r.templates, r.rejected, r.notes))
        .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        (Vec::new(), Vec::new(), LibraryNotesDto::default())
    }
}

/// Format an f64 form value without a trailing ".0" (so "22.0" → "22").
fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Apply a validated template's config to the form. Reads the backend-resolved
/// `config` (single source of truth) rather than hardcoding any values.
pub fn apply_strategy_template(form: &mut BotFormState, tpl: &StrategyTemplateDto) {
    let c = &tpl.config;
    form.strategy_template_id = tpl.id.clone();
    // The public defensive tool has historical risk evidence but no verified
    // live record or validated AI timing. Start its trial in paper mode.
    if tpl.id == "drawdown_shield" {
        form.simulation_mode = true;
    }
    // Standing rule: our validated discovery is on the 1h timeframe.
    form.timeframe = "1h".to_string();

    if let Some(m) = c.get("strategy_mode").and_then(|v| v.as_str()) {
        form.strategy_mode = m.to_string();
    }
    form.adx_filter_min = c
        .get("adx_filter_min")
        .and_then(|v| v.as_f64())
        .map(fmt_num)
        .unwrap_or_default();
    form.adx_filter_max = c
        .get("adx_filter_max")
        .and_then(|v| v.as_f64())
        .map(fmt_num)
        .unwrap_or_default();

    // Regime filter (the live engine enforces it — sits in cash off-regime).
    match c.get("regime_filter").filter(|v| !v.is_null()) {
        Some(rf) => {
            form.regime_enabled = rf.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            if let Some(v) = rf.get("hysteresis_days").and_then(|v| v.as_u64()) {
                form.regime_hysteresis_days = v.to_string();
            }
            if let Some(v) = rf.get("adx_trending_threshold").and_then(|v| v.as_f64()) {
                form.regime_adx_trending_threshold = fmt_num(v);
            }
            if let Some(v) = rf.get("vol_high_threshold").and_then(|v| v.as_f64()) {
                form.regime_vol_high_threshold = fmt_num(v);
            }
            let b = |k: &str| rf.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
            form.regime_trade_bull_trending = b("trade_bull_trending");
            form.regime_trade_bear_trending = b("trade_bear_trending");
            form.regime_trade_choppy_low_vol = b("trade_choppy_low_vol");
            form.regime_trade_choppy_high_vol = b("trade_choppy_high_vol");
        }
        None => {
            form.regime_enabled = false;
        }
    }

    // Vol-targeting params have no dedicated form field — stash them in the
    // indicator_config blob (merged at submit) and switch sizing to vol_targeted.
    let mut blob = serde_json::Map::new();
    if let Some(v) = c.get("target_annualized_vol").filter(|v| !v.is_null()) {
        blob.insert("target_annualized_vol".to_string(), v.clone());
        form.position_sizing_mode = "vol_targeted".to_string();
    }
    if let Some(v) = c.get("vol_lookback_bars").filter(|v| !v.is_null()) {
        blob.insert("vol_lookback_bars".to_string(), v.clone());
    }
    // Slow-trend gate (Drawdown / Balanced Shield) — no dedicated form fields,
    // so carry them in the indicator_config blob like the vol-target params.
    if let Some(v) = c.get("trend_filter_ma_bars").filter(|v| !v.is_null()) {
        blob.insert("trend_filter_ma_bars".to_string(), v.clone());
    }
    if let Some(v) = c.get("trend_below_exposure").filter(|v| !v.is_null()) {
        blob.insert("trend_below_exposure".to_string(), v.clone());
    }
    // Composite presets: the members and vol target have no form fields, so the
    // whole validated composite_config rides in the blob with its bot_type.
    if c.get("bot_type").and_then(|v| v.as_str()) == Some("composite") {
        blob.insert("bot_type".to_string(), Value::String("composite".to_string()));
        if let Some(v) = c.get("composite_config").filter(|v| !v.is_null()) {
            blob.insert("composite_config".to_string(), v.clone());
            crate::components::composite_form::fill_from_config(form, v);
            form.cp_preset_config = v.to_string();
        }
        form.simulation_mode = true;
    } else {
        form.cp_preset_config.clear();
    }
    form.indicator_config = if blob.is_empty() {
        String::new()
    } else {
        serde_json::to_string(&Value::Object(blob)).unwrap_or_default()
    };

    // Dedicated bot types (e.g. the funding-fade non-price edge) carry their own
    // config rather than IndicatorConfig fields — switch the form to that bot
    // type and pre-fill its inputs so the preset is one-click usable. Decimal
    // fields may serialise as a number OR a string, so parse both.
    let f64_of = |v: &Value| -> Option<f64> {
        v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
    };
    if let Some(bt) = c.get("bot_type").and_then(|v| v.as_str()) {
        form.bot_type = bt.to_string();
        if bt == "funding_fade" {
            // Experimental listing: start on paper.
            form.simulation_mode = true;
            if let Some(ff) = c.get("funding_fade_config").and_then(|v| v.as_object()) {
                if let Some(syms) = ff.get("symbols").and_then(|v| v.as_array()) {
                    let joined =
                        syms.iter().filter_map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
                    if !joined.is_empty() {
                        form.fd_symbols = joined;
                    }
                }
                if let Some(tq) = ff.get("total_quote").and_then(f64_of) {
                    form.fd_total_quote = fmt_num(tq);
                }
                if let Some(q) = ff.get("gate_quantile").and_then(f64_of) {
                    form.fd_gate_quantile = fmt_num(q);
                }
                if let Some(h) = ff.get("hold_hours").and_then(|v| v.as_u64()) {
                    form.fd_hold_hours = h.to_string();
                }
                if let Some(z) = ff.get("z_window").and_then(|v| v.as_u64()) {
                    form.fd_z_window = z.to_string();
                }
                form.fd_persistence_filter =
                    ff.get("persistence_filter").and_then(|v| v.as_bool()).unwrap_or(false);
            }
        }
    }
}

/// Inverse of [`bot_payload_from_form`]: parse a create-bot payload back INTO the
/// structured form so the raw-JSON editor and the basic form stay in lock-step.
///
/// Accepts both shapes we produce/consume:
/// - the flat shape the form serialises (every bot field at the root), and
/// - the "envelope" shape the JSON presets use (`symbol`/`timeframe` at the root,
///   the bot fields nested under `bot`, plus optional `backtest`/`monte_carlo`
///   research blocks).
///
/// Only fields the form can represent are pulled in. Anything else is preserved
/// rather than dropped: research blocks stay untouched in the JSON box, and
/// indicator keys without a dedicated input (e.g. `macd_signal`, `adx_period`,
/// `bollinger_stddev`) are stashed back into the `indicator_config` blob so a
/// round-trip is loss-free.
pub fn apply_payload_to_form(form: &mut BotFormState, payload: &Value) {
    let Some(root) = payload.as_object() else {
        return;
    };
    // Envelope nests the bot fields under "bot"; the flat shape keeps them at the
    // root. symbol/timeframe live at the top level in both.
    let bot = root.get("bot").and_then(|v| v.as_object()).unwrap_or(root);

    let str_from = |obj: &serde_json::Map<String, Value>, key: &str| -> Option<String> {
        obj.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
    };
    // Numbers may arrive as JSON numbers or numeric strings; normalise both
    // through fmt_num so the value matches what the form would re-serialise.
    let num_from = |obj: &serde_json::Map<String, Value>, key: &str| -> String {
        match obj.get(key) {
            Some(Value::Number(n)) => n.as_f64().map(fmt_num).unwrap_or_default(),
            Some(Value::String(s)) if !s.trim().is_empty() => {
                s.trim().parse::<f64>().ok().map(fmt_num).unwrap_or_default()
            }
            _ => String::new(),
        }
    };
    let bool_from =
        |obj: &serde_json::Map<String, Value>, key: &str, dflt: bool| -> bool {
            obj.get(key).and_then(|v| v.as_bool()).unwrap_or(dflt)
        };

    // ── identity / market ─────────────────────────────────────────────────
    form.name = str_from(bot, "name").unwrap_or_default();
    form.broker = str_from(bot, "broker").unwrap_or_default();
    form.symbol = str_from(root, "symbol")
        .or_else(|| str_from(bot, "symbol"))
        .unwrap_or_default();
    form.timeframe = str_from(root, "timeframe")
        .or_else(|| str_from(bot, "timeframe"))
        .unwrap_or_default();
    if let Some(arr) = bot.get("watchlist").and_then(|v| v.as_array()) {
        form.watchlist = arr
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(", ");
    } else {
        form.watchlist = String::new();
    }

    // ── sizing / execution ────────────────────────────────────────────────
    form.quantity = num_from(bot, "quantity");
    if let Some(v) = str_from(bot, "position_sizing_mode") {
        form.position_sizing_mode = v;
    }
    form.balance_allocation_pct = num_from(bot, "balance_allocation_pct");
    form.risk_per_trade_pct = num_from(bot, "risk_per_trade_pct");
    form.leverage = num_from(bot, "leverage");
    form.margin_type = str_from(bot, "margin_type").unwrap_or_default();
    form.position_side = str_from(bot, "position_side").unwrap_or_default();
    form.only_best_signal = bool_from(bot, "only_best_signal", false);
    form.is_minimal = bool_from(bot, "is_minimal", false);
    form.simulation_mode = bool_from(bot, "simulation_mode", true);

    // ── signal / exits / indicator periods (all live at the bot root) ──────
    const BOT_NUM_FIELDS: &[&str] = &[
        "sensitivity_buy",
        "sensitivity_sell",
        "threshold",
        "stop_loss_partial",
        "stop_loss_lower_half_average",
        "stop_loss_last",
        "stop_loss_trailing_start",
        "stop_loss_trailing_end",
        "take_profit_partial",
        "take_profit_lower_half_average",
        "take_profit_last",
        "take_profit_trailing_start",
        "take_profit_trailing_end",
        "ema_short_period",
        "ema_long_period",
        "bollinger_period",
        "signal_period",
        "tenkan_period",
        "kijun_period",
        "senkou_span_b_period",
        "chikou_span_period",
        "ema_exponent",
        "bollinger_exponent",
        "macd_exponent",
        "rsi_exponent",
        "vwap_exponent",
        "ichimoku_exponent",
        "selling_exponent",
    ];
    for key in BOT_NUM_FIELDS {
        set_field(form, key, num_from(bot, key));
    }

    // ── indicator_config: split the dedicated keys back into form fields and
    // keep the rest in the blob so power-user extras survive the round-trip ──
    let mut blob = bot
        .get("indicator_config")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    // bot_type marker + its typed sub-config (only present for grid/cash-carry/
    // funding-fade). Pull them into the dedicated fields.
    form.bot_type = blob
        .remove("bot_type")
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_else(default_bot_type);

    if let Some(grid) = blob.remove("grid_config").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        form.grid_lower_price = num_from(&grid, "lower_price");
        form.grid_upper_price = num_from(&grid, "upper_price");
        form.grid_count = num_from(&grid, "grid_count");
        form.grid_total_quote = num_from(&grid, "total_quote");
        form.grid_spacing =
            str_from(&grid, "spacing").unwrap_or_else(default_grid_spacing);
        form.grid_stop_lower = num_from(&grid, "stop_lower");
        form.grid_stop_upper = num_from(&grid, "stop_upper");
    }
    if let Some(cc) = blob.remove("cash_carry_config").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        if let Some(arr) = cc.get("symbols").and_then(|v| v.as_array()) {
            form.cc_symbols = arr
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join(", ");
        }
        form.cc_total_quote = num_from(&cc, "total_quote");
        form.cc_min_funding = num_from(&cc, "min_funding_rate");
        form.cc_max_symbols = num_from(&cc, "max_symbols");
        form.cc_perp_leverage = num_from(&cc, "perp_leverage");
    }
    if let Some(fd) = blob.remove("funding_fade_config").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        if let Some(arr) = fd.get("symbols").and_then(|v| v.as_array()) {
            form.fd_symbols = arr
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join(", ");
        }
        form.fd_total_quote = num_from(&fd, "total_quote");
        form.fd_gate_quantile = num_from(&fd, "gate_quantile");
        form.fd_hold_hours = num_from(&fd, "hold_hours");
        form.fd_z_window = num_from(&fd, "z_window");
        form.fd_persistence_filter =
            fd.get("persistence_filter").and_then(|v| v.as_bool()).unwrap_or(false);
    }
    if let Some(mm) = blob.remove("market_making_config").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        form.mm_half_spread_bps = num_from(&mm, "half_spread_bps");
        form.mm_levels = num_from(&mm, "levels");
        form.mm_level_spacing_bps = num_from(&mm, "level_spacing_bps");
        form.mm_order_size_base = num_from(&mm, "order_size_base");
        form.mm_max_inventory_base = num_from(&mm, "max_inventory_base");
        form.mm_inventory_skew_bps = num_from(&mm, "inventory_skew_bps");
        form.mm_refresh_bps = num_from(&mm, "refresh_bps");
        form.mm_stop_lower = num_from(&mm, "stop_lower");
        form.mm_stop_upper = num_from(&mm, "stop_upper");
        form.mm_price_scale = num_from(&mm, "price_scale");
        form.mm_quantity_scale = num_from(&mm, "quantity_scale");
    }
    if let Some(cp) = blob.remove("composite_config").filter(|v| v.is_object()) {
        crate::components::composite_form::fill_from_config(form, &cp);
        // A saved bot keeps its preset id only while its config is the
        // preset's (edits drop the id at submit), so the saved config is the
        // preset baseline.
        form.cp_preset_config = if blob.get("strategy_template_id").and_then(|v| v.as_str()).is_some() {
            cp.to_string()
        } else {
            String::new()
        };
    }
    if let Some(dn) = blob.remove("donchian_config").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        form.dn_entry_period = num_from(&dn, "entry_period");
        form.dn_exit_period = num_from(&dn, "exit_period");
        form.dn_order_size_base = num_from(&dn, "order_size_base");
        form.dn_allow_short =
            dn.get("allow_short").and_then(|v| v.as_bool()).unwrap_or(false);
        form.dn_trade_dependency =
            dn.get("trade_dependency").and_then(|v| v.as_bool()).unwrap_or(false);
        form.dn_failsafe_period = num_from(&dn, "failsafe_period");
        form.dn_atr_period = num_from(&dn, "atr_period");
        form.dn_stop_atr_mult = num_from(&dn, "stop_atr_mult");
        form.dn_quantity_scale = num_from(&dn, "quantity_scale");
    }
    // Automatic risk distributor: lift `risk_distribution` into its dedicated
    // form fields so editing a multi-pair bot shows the saved settings.
    if let Some(rd) = blob.remove("risk_distribution").and_then(|v| match v {
        Value::Object(m) => Some(m),
        _ => None,
    }) {
        form.risk_distribution_enabled =
            rd.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
        form.risk_distribution_scheme =
            str_from(&rd, "scheme").unwrap_or_else(|| "inverse_vol".to_string());
        form.risk_distribution_max_pairs = num_from(&rd, "max_concurrent_pairs");
        form.risk_distribution_per_pair_cap_pct = num_from(&rd, "per_pair_cap_pct");
        form.risk_distribution_min_weight_pct = num_from(&rd, "min_weight_pct");
        form.risk_distribution_vol_lookback = num_from(&rd, "vol_lookback_bars");
    }

    // strategy_mode is a string; the rest are numeric and handled by set_field.
    form.strategy_mode = blob
        .remove("strategy_mode")
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_default();
    // Fixed-notional amount rides on the indicator_config blob; lift it into its
    // dedicated form field so editing a fixed_notional bot shows the value.
    form.order_notional_usd = num_from(&blob, "order_notional_usd");
    blob.remove("order_notional_usd");
    const IND_NUM_FIELDS: &[&str] = &[
        "buying_exponent",
        "adx_filter_min",
        "adx_filter_max",
        "regime_adx_threshold",
        "rsi_period",
        "macd_fast",
        "macd_slow",
    ];
    for key in IND_NUM_FIELDS {
        let v = num_from(&blob, key);
        blob.remove(*key);
        set_field(form, key, v);
    }
    // Whatever indicator keys remain have no dedicated input — preserve them.
    form.indicator_config = if blob.is_empty() {
        String::new()
    } else {
        serde_json::to_string(&Value::Object(blob)).unwrap_or_default()
    };

    // ── adaptive regime filter (bot-root block) ───────────────────────────
    match bot.get("regime_filter").filter(|v| !v.is_null()) {
        Some(rf) => {
            form.regime_enabled =
                rf.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            if let Some(v) = rf.get("hysteresis_days").and_then(|v| v.as_u64()) {
                form.regime_hysteresis_days = v.to_string();
            }
            if let Some(v) = rf.get("adx_trending_threshold").and_then(|v| v.as_f64()) {
                form.regime_adx_trending_threshold = fmt_num(v);
            }
            if let Some(v) = rf.get("vol_high_threshold").and_then(|v| v.as_f64()) {
                form.regime_vol_high_threshold = fmt_num(v);
            }
            let b = |k: &str| rf.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
            form.regime_trade_bull_trending = b("trade_bull_trending");
            form.regime_trade_bear_trending = b("trade_bear_trending");
            form.regime_trade_choppy_low_vol = b("trade_choppy_low_vol");
            form.regime_trade_choppy_high_vol = b("trade_choppy_high_vol");
        }
        None => {
            form.regime_enabled = false;
        }
    }

    // Same two-source read as protective exits below.
    form.exit_sell_pct = bot
        .get("exit_sell_fraction")
        .and_then(|v| v.as_f64())
        .or_else(|| bot.get("indicator_config")?.get("exit_sell_fraction")?.as_f64())
        // Round: 0.29 * 100 isn't exactly 29.
        .map(|v| fmt_num((v * 10_000.0).round() / 100.0))
        .unwrap_or_default();

    // ── protective exits (bot-root block, mirror of emit) ─────────────────
    // The form emits `protective_exit` at the payload root; the server stores
    // it under `indicator_config.protective_exit`. Read the root first (round-
    // trips the create payload faithfully), then fall back to the nested copy
    // so an edited-bot config populates the fields too. All fractions → percent.
    let pe_src = bot
        .get("protective_exit")
        .filter(|v| !v.is_null())
        .or_else(|| {
            bot.get("indicator_config")
                .and_then(|v| v.as_object())
                .and_then(|ic| ic.get("protective_exit"))
                .filter(|v| !v.is_null())
        });
    match pe_src {
        Some(pe) => {
            // fraction f64 → percent string ("0.05" → "5").
            let pct = |k: &str| -> String {
                pe.get(k)
                    .and_then(|v| v.as_f64())
                    .map(|v| fmt_num(v * 100.0))
                    .unwrap_or_default()
            };
            let uint = |k: &str| -> String {
                pe.get(k)
                    .and_then(|v| v.as_u64())
                    .map(|v| v.to_string())
                    .unwrap_or_default()
            };
            form.pe_enabled = pe.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            form.pe_stop_loss_pct = pct("stop_loss_pct");
            form.pe_stop_close_fraction = pct("stop_close_fraction");
            form.pe_take_profit_pct = pct("take_profit_pct");
            form.pe_trailing_activate_pct = pct("trailing_activate_pct");
            form.pe_trailing_distance_pct = pct("trailing_distance_pct");
            form.pe_break_even_after_pct = pct("break_even_after_pct");
            form.pe_max_hold_bars = uint("max_hold_bars");
            form.pe_max_hold_secs = uint("max_hold_secs");
            // Ladder → up to 3 rung rows.
            let rungs = pe
                .get("take_profit_ladder")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let rung_pct = |i: usize| -> String {
                rungs
                    .get(i)
                    .and_then(|r| r.get("pct"))
                    .and_then(|v| v.as_f64())
                    .map(|v| fmt_num(v * 100.0))
                    .unwrap_or_default()
            };
            let rung_close = |i: usize| -> String {
                rungs
                    .get(i)
                    .and_then(|r| r.get("close_fraction"))
                    .and_then(|v| v.as_f64())
                    .map(|v| fmt_num(v * 100.0))
                    .unwrap_or_default()
            };
            form.pe_tp1_pct = rung_pct(0);
            form.pe_tp1_close = rung_close(0);
            form.pe_tp2_pct = rung_pct(1);
            form.pe_tp2_close = rung_close(1);
            form.pe_tp3_pct = rung_pct(2);
            form.pe_tp3_close = rung_close(2);
        }
        None => {
            form.pe_enabled = false;
        }
    }

    // ── volatility / volume filter (bot-root block, mirror of emit) ───────
    // Same two-source read as protective exits: the create payload carries it
    // at the root, the persisted bot under `indicator_config.market_filter`.
    // Volatility bounds are fractions on the wire and percents in the UI;
    // volume bounds keep the unit of their metric.
    let mf_src = bot
        .get("market_filter")
        .filter(|v| !v.is_null())
        .or_else(|| {
            bot.get("indicator_config")
                .and_then(|v| v.as_object())
                .and_then(|ic| ic.get("market_filter"))
                .filter(|v| !v.is_null())
        });
    match mf_src {
        Some(mf) => {
            let pct = |k: &str| -> String {
                mf.get(k)
                    .and_then(|v| v.as_f64())
                    .map(|v| fmt_num(v * 100.0))
                    .unwrap_or_default()
            };
            let num = |k: &str| -> String {
                mf.get(k)
                    .and_then(|v| v.as_f64())
                    .map(fmt_num)
                    .unwrap_or_default()
            };
            form.mf_enabled = mf.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            form.mf_volatility_metric = mf
                .get("volatility_metric")
                .and_then(|v| v.as_str())
                .unwrap_or("annualized_realized")
                .to_string();
            form.mf_volume_metric = mf
                .get("volume_metric")
                .and_then(|v| v.as_str())
                .unwrap_or("relative")
                .to_string();
            form.mf_volatility_lookback_bars = mf
                .get("volatility_lookback_bars")
                .and_then(|v| v.as_u64())
                .map(|v| v.to_string())
                .unwrap_or_else(default_mf_vol_lookback);
            form.mf_volume_lookback_bars = mf
                .get("volume_lookback_bars")
                .and_then(|v| v.as_u64())
                .map(|v| v.to_string())
                .unwrap_or_else(default_mf_volume_lookback);
            form.mf_min_volatility = pct("min_volatility");
            form.mf_max_volatility = pct("max_volatility");
            form.mf_min_volume = num("min_volume");
            form.mf_max_volume = num("max_volume");
            form.mf_block_exits = mf.get("block_exits").and_then(|v| v.as_bool()).unwrap_or(false);
            form.mf_require_range_compression_breakout = mf
                .get("require_range_compression_breakout")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        }
        None => {
            form.mf_enabled = false;
        }
    }

    // ── sentiment gate (same two-source read) ─────────────────────────────
    let sf_src = bot
        .get("sentiment_filter")
        .filter(|v| !v.is_null())
        .or_else(|| {
            bot.get("indicator_config")
                .and_then(|v| v.as_object())
                .and_then(|ic| ic.get("sentiment_filter"))
                .filter(|v| !v.is_null())
        });
    match sf_src {
        Some(sf) => {
            let num = |k: &str| -> String {
                sf.get(k).and_then(|v| v.as_f64()).map(fmt_num).unwrap_or_default()
            };
            form.sf_loaded = true;
            form.sf_enabled = sf.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            form.sf_min_index = num("min_index");
            form.sf_max_index = num("max_index");
            form.sf_min_confidence = num("min_confidence");
            form.sf_avoid_crowded_longs =
                sf.get("avoid_crowded_longs").and_then(|v| v.as_bool()).unwrap_or(false);
            form.sf_allow_when_unavailable =
                sf.get("when_unavailable").and_then(|v| v.as_str()) == Some("allow");
        }
        None => {
            form.sf_enabled = false;
            form.sf_loaded = false;
        }
    }

    // ── credentials / linkage ─────────────────────────────────────────────
    form.strategy_id = str_from(bot, "strategy_id").unwrap_or_default();
    form.org_id = str_from(bot, "org_id").unwrap_or_default();
    form.credential_id = str_from(bot, "credential_id").unwrap_or_default();
    form.api_key = str_from(bot, "api_key").unwrap_or_default();
    form.secret_key = str_from(bot, "secret_key").unwrap_or_default();
    form.passphrase = str_from(bot, "passphrase").unwrap_or_default();
    form.chain = str_from(bot, "chain").unwrap_or_default();
}

fn indicator_group(
    language: Language,
    title_key: &'static str,
    fields: &[(&'static str, &'static str, String, bool)],
    mut form: Signal<BotFormState>,
) -> Element {
    rsx! {
        div { class: "bot-form-indicator-group",
            div { class: "bot-form-indicator-group__title",
                {t(language, title_key)}
            }
            div { class: "form-grid",
                for (label_key, field_id, value, is_decimal) in fields.iter() {
                    {
                        let label_key = *label_key;
                        let field_id = *field_id;
                        let value = value.clone();
                        let is_decimal = *is_decimal;
                        let step = if is_decimal { "any" } else { "1" };
                        let help_key = indicator_help_key(field_id);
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
                                if let Some(key) = help_key {
                                    {help_disclosure(language, key)}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Resolves an indicator field's `field_id` to its help-text i18n key, if any.
/// Fields without a mapping render no tooltip — keeps the form clean for
/// self-explanatory inputs while letting unfamiliar ones (RSI period, MACD
/// fast/slow, etc.) carry an inline explanation.
fn indicator_help_key(field_id: &str) -> Option<&'static str> {
    match field_id {
        "ema_short_period" => Some("bot_form.help.ema_short_period"),
        "ema_long_period" => Some("bot_form.help.ema_long_period"),
        "ema_exponent" => Some("bot_form.help.ema_exponent"),
        "macd_fast" => Some("bot_form.help.macd_fast"),
        "macd_slow" => Some("bot_form.help.macd_slow"),
        "signal_period" => Some("bot_form.help.signal_period"),
        "macd_exponent" => Some("bot_form.help.macd_exponent"),
        "bollinger_period" => Some("bot_form.help.bollinger_period"),
        "bollinger_exponent" => Some("bot_form.help.bollinger_exponent"),
        "rsi_period" => Some("bot_form.help.rsi_period"),
        "rsi_exponent" => Some("bot_form.help.rsi_exponent"),
        "vwap_exponent" => Some("bot_form.help.vwap_exponent"),
        "tenkan_period" => Some("bot_form.help.tenkan_period"),
        "kijun_period" => Some("bot_form.help.kijun_period"),
        "senkou_span_b_period" => Some("bot_form.help.senkou_span_b_period"),
        "chikou_span_period" => Some("bot_form.help.chikou_span_period"),
        "ichimoku_exponent" => Some("bot_form.help.ichimoku_exponent"),
        "sensitivity_buy" => Some("bot_form.help.sensitivity_buy"),
        "sensitivity_sell" => Some("bot_form.help.sensitivity_sell"),
        "threshold" => Some("bot_form.help.threshold"),
        "selling_exponent" => Some("bot_form.help.selling_exponent"),
        "buying_exponent" => Some("bot_form.help.buying_exponent"),
        "adx_filter_min" => Some("bot_form.help.adx_filter_min"),
        "adx_filter_max" => Some("bot_form.help.adx_filter_max"),
        "regime_adx_threshold" => Some("bot_form.help.regime_adx_threshold"),
        "stop_loss_partial" => Some("bot_form.help.stop_loss_partial"),
        "stop_loss_lower_half_average" => Some("bot_form.help.stop_loss_lower_half_average"),
        "stop_loss_last" => Some("bot_form.help.stop_loss_last"),
        "stop_loss_trailing_start" => Some("bot_form.help.stop_loss_trailing_start"),
        "stop_loss_trailing_end" => Some("bot_form.help.stop_loss_trailing_end"),
        "take_profit_partial" => Some("bot_form.help.take_profit_partial"),
        "take_profit_lower_half_average" => Some("bot_form.help.take_profit_lower_half_average"),
        "take_profit_last" => Some("bot_form.help.take_profit_last"),
        "take_profit_trailing_start" => Some("bot_form.help.take_profit_trailing_start"),
        "take_profit_trailing_end" => Some("bot_form.help.take_profit_trailing_end"),
        _ => None,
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
        "rsi_period" => form.rsi_period = value,
        "macd_fast" => form.macd_fast = value,
        "macd_slow" => form.macd_slow = value,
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
        "buying_exponent" => form.buying_exponent = value,
        "adx_filter_min" => form.adx_filter_min = value,
        "adx_filter_max" => form.adx_filter_max = value,
        "regime_adx_threshold" => form.regime_adx_threshold = value,
        "strategy_mode" => form.strategy_mode = value,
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
        details { class: "bot-form-section--collapsible", style: "margin-top: 0.8rem;",
        summary { class: "bot-form-disclosure-summary", style: "font-size: 0.92rem;",
            {t(language, "bot_form.json.doc.toggle")}
        }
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
}

const MINIMAL_EXAMPLE_PAYLOAD: &str = r#"{
  "name": "My BTC bot",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": "0.001"
}"#;

/// Hover tooltip — keyboard-accessible via `tabindex=0` so screen-readers and
/// keyboard users can focus the trigger and read the body.
fn help_disclosure(language: Language, body_key: &'static str) -> Element {
    let body = t(language, body_key);
    rsx! {
        span { class: "bot-form-help-tip", tabindex: "0", aria_label: "{body}",
            span { class: "bot-form-help-tip__icon", "?" }
            span { class: "bot-form-help-tip__body", role: "tooltip", "{body}" }
        }
    }
}

/// Red `*` shown after the label of a required field.
fn required_mark(language: Language) -> Element {
    let title = t(language, "bot_form.required");
    rsx! {
        span { class: "bot-form-required-mark", title: "{title}", aria_label: "{title}", "*" }
    }
}

/// True when the advanced-JSON editor parses to an object that contains `key`
/// with a meaningful value (not null, not an empty/whitespace string). Used by
/// the form-validation block to skip a "required" check when the user has
/// already provided that field through the raw-JSON override.
fn advanced_field_present(advanced: &Option<Value>, key: &str) -> bool {
    let Some(value) = advanced.as_ref().and_then(|v| v.get(key)) else {
        return false;
    };
    match value {
        Value::Null => false,
        Value::String(s) => !s.trim().is_empty(),
        _ => true,
    }
}

/// Best-effort extraction of the base asset from a trading-pair symbol, used to
/// label the order-quantity input with the unit the user is actually entering
/// (e.g. "Order quantity (BTC)" for BTCUSDT). Returns None when no pair
/// structure is recognized — the label then falls back to the plain wording.
fn base_asset_from_symbol(symbol: &str) -> Option<String> {
    let trimmed = symbol.trim().to_uppercase();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((base, _)) = trimmed.split_once('/') {
        return (!base.is_empty()).then(|| base.to_string());
    }
    if let Some((base, _)) = trimmed.split_once('-') {
        return (!base.is_empty()).then(|| base.to_string());
    }
    if let Some((base, _)) = trimmed.split_once('_') {
        return (!base.is_empty()).then(|| base.to_string());
    }
    // No delimiter — peel off a known quote suffix (longest match first so
    // USDT beats USD on a BTCUSDT-style ticker).
    const QUOTES: &[&str] = &[
        "USDT", "USDC", "BUSD", "FDUSD", "TUSD", "DAI",
        "USD", "EUR", "GBP", "JPY", "BRL",
        "BTC", "ETH", "BNB", "SOL", "MATIC", "AVAX",
    ];
    for quote in QUOTES {
        if trimmed.len() > quote.len() && trimmed.ends_with(quote) {
            return Some(trimmed[..trimmed.len() - quote.len()].to_string());
        }
    }
    None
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
    let position_sizing_mode = if form.position_sizing_mode.trim().is_empty() {
        "fixed_quantity".to_string()
    } else {
        form.position_sizing_mode.trim().to_string()
    };
    // Quantity is only a hard requirement in fixed-quantity mode. When the
    // user picks percent-of-equity or risk-per-trade, the bot derives the
    // size itself, so a blank field here is fine — we send 0 as a placeholder
    // and the advanced-JSON merge can still override it with a fallback.
    let quantity = if form.quantity.trim().is_empty()
        && matches!(
            position_sizing_mode.as_str(),
            "percent_of_equity" | "risk_per_trade" | "vol_targeted" | "fixed_notional"
        )
    {
        0.0
    } else {
        parse_f64("Quantity", &form.quantity)?
    };
    let balance_allocation_pct =
        optional_f64("Balance Allocation %", &form.balance_allocation_pct)?;
    let risk_per_trade_pct = optional_f64("Risk Per Trade %", &form.risk_per_trade_pct)?;
    let order_notional_usd = optional_f64("Order Notional (USD)", &form.order_notional_usd)?;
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
    // Merge form-driven indicator settings into the indicator_config JSON
    // object. Server-side these live inside `IndicatorConfig`, not as
    // top-level fields. User-typed JSON values win over form values
    // (`or_insert`), so the textarea remains a true power-user override.
    let rsi_period = optional_i32("RSI period", &form.rsi_period)?;
    let macd_fast = optional_i32("MACD fast period", &form.macd_fast)?;
    let macd_slow = optional_i32("MACD slow period", &form.macd_slow)?;
    let buying_exponent_v = optional_f64("Buying Exponent", &form.buying_exponent)?;
    let adx_filter_min_v = optional_f64("ADX Filter Min", &form.adx_filter_min)?;
    let adx_filter_max_v = optional_f64("ADX Filter Max", &form.adx_filter_max)?;
    let regime_adx_threshold_v =
        optional_f64("Regime ADX Threshold", &form.regime_adx_threshold)?;
    let strategy_mode_v = match form.strategy_mode.trim() {
        "" => None,
        m @ ("mean_reversion" | "trend_follow" | "adaptive") => Some(m.to_string()),
        other => {
            return Err(format!(
                "Strategy mode must be mean_reversion, trend_follow, or adaptive (got '{}').",
                other
            ));
        }
    };

    let mut indicator_config = if form.indicator_config.trim().is_empty() {
        None
    } else {
        let value: Value = serde_json::from_str(&form.indicator_config)
            .map_err(|_| "Indicator config must be valid JSON.".to_string())?;
        Some(value)
    };

    // Always merge form fields into the indicator_config map. JSON keys win
    // on conflict via `or_insert` — power users can override anything by
    // typing it in the textarea. Form-only fields fill in missing keys so
    // a partial JSON blob doesn't silently drop form-set values.
    let mut map = match indicator_config.take() {
        Some(Value::Object(m)) => m,
        Some(other) => {
            // Non-object override is unusual but allowed; restore and skip merge.
            indicator_config = Some(other);
            serde_json::Map::new()
        }
        None => serde_json::Map::new(),
    };
    if indicator_config.is_none() {
        if let Some(v) = rsi_period {
            map.entry("rsi_period").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = macd_fast {
            map.entry("macd_fast").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = macd_slow {
            map.entry("macd_slow").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = buying_exponent_v {
            map.entry("buying_exponent").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = adx_filter_min_v {
            map.entry("adx_filter_min").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = adx_filter_max_v {
            map.entry("adx_filter_max").or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = regime_adx_threshold_v {
            map.entry("regime_adx_threshold")
                .or_insert(serde_json::to_value(v).unwrap());
        }
        if let Some(v) = strategy_mode_v {
            map.entry("strategy_mode").or_insert(serde_json::to_value(v).unwrap());
        }
        if !map.is_empty() {
            indicator_config = Some(Value::Object(map));
        }
    }

    // Fixed-notional sizing: the dollar amount per order rides on the
    // indicator_config blob (the backend reads `indicator_config.order_notional_usd`).
    // Insert it unconditionally for that mode — even when a validated-template JSON
    // blob already populated indicator_config — so the user's chosen amount is sent.
    if position_sizing_mode == "fixed_notional" {
        if let Some(n) = order_notional_usd {
            let mut cfg_map = match indicator_config.take() {
                Some(Value::Object(m)) => m,
                Some(other) => {
                    // Non-object override (rare) — restore and skip; can't merge.
                    indicator_config = Some(other);
                    serde_json::Map::new()
                }
                None => serde_json::Map::new(),
            };
            if indicator_config.is_none() {
                cfg_map.insert(
                    "order_notional_usd".to_string(),
                    serde_json::to_value(n).unwrap(),
                );
                indicator_config = Some(Value::Object(cfg_map));
            }
        }
    }

    // Catalog template id rides on indicator_config so analytics can place the
    // bot in the strategy x pair matrix.
    let template_id = form.strategy_template_id.trim();
    if !template_id.is_empty() {
        match indicator_config.as_mut() {
            Some(Value::Object(m)) => {
                m.insert("strategy_template_id".to_string(), Value::String(template_id.to_string()));
            }
            Some(_) => {}
            None => {
                let mut m = serde_json::Map::new();
                m.insert("strategy_template_id".to_string(), Value::String(template_id.to_string()));
                indicator_config = Some(Value::Object(m));
            }
        }
    }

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

    // Cash-and-carry bots merge a typed `cash_carry_config` block. Backend
    // validation owns sanity checks; the frontend only enforces "parses".
    if form.bot_type.trim() == "cash_carry" {
        let total_quote = parse_f64("Cash & carry total quote", &form.cc_total_quote)?;
        let symbols: Vec<String> = parse_csv_list(&form.cc_symbols)
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        if symbols.is_empty() {
            return Err("Cash & carry requires at least one symbol.".to_string());
        }
        let min_funding = optional_f64("Cash & carry min funding rate", &form.cc_min_funding)?.unwrap_or(0.0);
        let max_symbols = optional_i32("Cash & carry max symbols", &form.cc_max_symbols)?;
        let perp_leverage = optional_f64("Cash & carry perp leverage", &form.cc_perp_leverage)?;

        let mut cc = serde_json::Map::new();
        cc.insert("symbols".to_string(), serde_json::to_value(&symbols).unwrap());
        cc.insert("total_quote".to_string(), serde_json::to_value(total_quote).unwrap());
        cc.insert("min_funding_rate".to_string(), serde_json::to_value(min_funding).unwrap());
        if let Some(v) = max_symbols {
            cc.insert("max_symbols".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = perp_leverage {
            cc.insert("perp_leverage".to_string(), serde_json::to_value(v).unwrap());
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'cash_carry'."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("bot_type".to_string(), Value::String("cash_carry".to_string()));
        cfg_map.insert("cash_carry_config".to_string(), Value::Object(cc));
        indicator_config = Some(Value::Object(cfg_map));
    }

    // Funding-fade bots merge a typed `funding_fade_config` block (field names
    // match the Rust struct). Backend validation owns the sanity checks.
    if form.bot_type.trim() == "funding_fade" {
        let total_quote = parse_f64("Funding fade total quote", &form.fd_total_quote)?;
        let symbols: Vec<String> = parse_csv_list(&form.fd_symbols)
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        if symbols.is_empty() {
            return Err("Funding fade requires at least one symbol.".to_string());
        }
        let gate_quantile = optional_f64("Funding fade gate quantile", &form.fd_gate_quantile)?;
        let hold_hours = optional_i32("Funding fade hold hours", &form.fd_hold_hours)?;
        let z_window = optional_i32("Funding fade z-window", &form.fd_z_window)?;

        let mut fd = serde_json::Map::new();
        fd.insert("symbols".to_string(), serde_json::to_value(&symbols).unwrap());
        fd.insert("total_quote".to_string(), serde_json::to_value(total_quote).unwrap());
        if let Some(v) = gate_quantile {
            fd.insert("gate_quantile".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = hold_hours {
            fd.insert("hold_hours".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = z_window {
            fd.insert("z_window".to_string(), serde_json::to_value(v).unwrap());
        }
        if form.fd_persistence_filter {
            fd.insert("persistence_filter".to_string(), Value::Bool(true));
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'funding_fade'."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("bot_type".to_string(), Value::String("funding_fade".to_string()));
        cfg_map.insert("funding_fade_config".to_string(), Value::Object(fd));
        indicator_config = Some(Value::Object(cfg_map));
    }

    // Market-making bots merge a typed `market_making_config` block (field names
    // match the Rust struct). Backend validation owns the deeper sanity checks;
    // the frontend enforces the documented bounds so the wizard can gate early.
    if form.bot_type.trim() == "market_making" {
        let half_spread_bps = parse_f64("Market making half-spread", &form.mm_half_spread_bps)?;
        if !(half_spread_bps > 0.0 && half_spread_bps <= 5000.0) {
            return Err("Market making half-spread (bps) must be > 0 and <= 5000.".to_string());
        }
        let levels = optional_i32("Market making levels", &form.mm_levels)?
            .ok_or_else(|| "Market making levels is required.".to_string())?;
        if !(1..=50).contains(&levels) {
            return Err("Market making levels must be between 1 and 50.".to_string());
        }
        let level_spacing_bps =
            optional_f64("Market making level spacing", &form.mm_level_spacing_bps)?;
        if let Some(v) = level_spacing_bps {
            if v < 0.0 {
                return Err("Market making level spacing (bps) must be >= 0.".to_string());
            }
        }
        let order_size_base = parse_f64("Market making order size", &form.mm_order_size_base)?;
        if !(order_size_base > 0.0) {
            return Err("Market making order size (base) must be > 0.".to_string());
        }
        let max_inventory_base =
            parse_f64("Market making max inventory", &form.mm_max_inventory_base)?;
        if !(max_inventory_base > 0.0) {
            return Err("Market making max inventory (base) must be > 0.".to_string());
        }
        let inventory_skew_bps =
            optional_f64("Market making inventory skew", &form.mm_inventory_skew_bps)?;
        if let Some(v) = inventory_skew_bps {
            if v < 0.0 {
                return Err("Market making inventory skew (bps) must be >= 0.".to_string());
            }
        }
        let refresh_bps = parse_f64("Market making refresh", &form.mm_refresh_bps)?;
        if !(refresh_bps > 0.0) {
            return Err("Market making refresh (bps) must be > 0.".to_string());
        }
        let stop_lower = optional_f64("Market making stop lower", &form.mm_stop_lower)?;
        if let Some(v) = stop_lower {
            if !(v > 0.0) {
                return Err("Market making stop lower must be > 0 when set.".to_string());
            }
        }
        let stop_upper = optional_f64("Market making stop upper", &form.mm_stop_upper)?;
        if let Some(v) = stop_upper {
            if !(v > 0.0) {
                return Err("Market making stop upper must be > 0 when set.".to_string());
            }
        }
        if let (Some(lo), Some(hi)) = (stop_lower, stop_upper) {
            if hi <= lo {
                return Err("Market making stop upper must be strictly greater than stop lower.".to_string());
            }
        }
        let price_scale = optional_i32("Market making price scale", &form.mm_price_scale)?;
        let quantity_scale = optional_i32("Market making quantity scale", &form.mm_quantity_scale)?;

        let mut mm = serde_json::Map::new();
        mm.insert("half_spread_bps".to_string(), serde_json::to_value(half_spread_bps).unwrap());
        mm.insert("levels".to_string(), serde_json::to_value(levels).unwrap());
        if let Some(v) = level_spacing_bps {
            mm.insert("level_spacing_bps".to_string(), serde_json::to_value(v).unwrap());
        }
        mm.insert("order_size_base".to_string(), serde_json::to_value(order_size_base).unwrap());
        mm.insert("max_inventory_base".to_string(), serde_json::to_value(max_inventory_base).unwrap());
        if let Some(v) = inventory_skew_bps {
            mm.insert("inventory_skew_bps".to_string(), serde_json::to_value(v).unwrap());
        }
        mm.insert("refresh_bps".to_string(), serde_json::to_value(refresh_bps).unwrap());
        if let Some(v) = stop_lower {
            mm.insert("stop_lower".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = stop_upper {
            mm.insert("stop_upper".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = price_scale {
            mm.insert("price_scale".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = quantity_scale {
            mm.insert("quantity_scale".to_string(), serde_json::to_value(v).unwrap());
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'market_making'."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("bot_type".to_string(), Value::String("market_making".to_string()));
        cfg_map.insert("market_making_config".to_string(), Value::Object(mm));
        indicator_config = Some(Value::Object(cfg_map));
    }

    // Composite bots: the editor's members and settings become
    // `composite_config`. A preset keeps its catalog id only while unchanged.
    if form.bot_type.trim() == "composite" {
        let cp = crate::components::composite_form::build_config(form)?;
        let unchanged_preset = crate::components::composite_form::matches_preset(form, &cp);
        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'composite'."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        if !unchanged_preset {
            cfg_map.remove("strategy_template_id");
        }
        cfg_map.insert("bot_type".to_string(), Value::String("composite".to_string()));
        cfg_map.insert("composite_config".to_string(), cp);
        indicator_config = Some(Value::Object(cfg_map));
    }

    // Donchian breakout bots merge a typed `donchian_config` block (field names
    // match the Rust struct). Backend validation owns the deeper sanity checks.
    if form.bot_type.trim() == "donchian" {
        let entry_period = optional_i32("Donchian entry period", &form.dn_entry_period)?
            .ok_or_else(|| "Donchian entry period is required.".to_string())?;
        if !(2..=1000).contains(&entry_period) {
            return Err("Donchian entry period must be between 2 and 1000.".to_string());
        }
        let exit_period = optional_i32("Donchian exit period", &form.dn_exit_period)?
            .ok_or_else(|| "Donchian exit period is required.".to_string())?;
        if exit_period < 1 || exit_period > entry_period {
            return Err("Donchian exit period must be >= 1 and <= entry period.".to_string());
        }
        let order_size_base = parse_f64("Donchian order size", &form.dn_order_size_base)?;
        if !(order_size_base > 0.0) {
            return Err("Donchian order size (base) must be > 0.".to_string());
        }
        let failsafe_period = optional_i32("Donchian failsafe period", &form.dn_failsafe_period)?;
        if let Some(v) = failsafe_period {
            if v <= entry_period || v > 1000 {
                return Err("Donchian failsafe period must be > entry period and <= 1000.".to_string());
            }
        }
        let atr_period = optional_i32("Donchian ATR period", &form.dn_atr_period)?;
        if let Some(v) = atr_period {
            if !(1..=1000).contains(&v) {
                return Err("Donchian ATR period must be between 1 and 1000.".to_string());
            }
        }
        let stop_atr_mult = optional_f64("Donchian stop ATR mult", &form.dn_stop_atr_mult)?;
        if let Some(v) = stop_atr_mult {
            if !(v > 0.0) {
                return Err("Donchian stop ATR multiple must be > 0 when set.".to_string());
            }
        }
        let quantity_scale = optional_i32("Donchian quantity scale", &form.dn_quantity_scale)?;

        let mut dn = serde_json::Map::new();
        dn.insert("entry_period".to_string(), serde_json::to_value(entry_period).unwrap());
        dn.insert("exit_period".to_string(), serde_json::to_value(exit_period).unwrap());
        dn.insert("order_size_base".to_string(), serde_json::to_value(order_size_base).unwrap());
        if form.dn_allow_short {
            dn.insert("allow_short".to_string(), Value::Bool(true));
        }
        if form.dn_trade_dependency {
            dn.insert("trade_dependency".to_string(), Value::Bool(true));
        }
        if let Some(v) = failsafe_period {
            dn.insert("failsafe_period".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = atr_period {
            dn.insert("atr_period".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = stop_atr_mult {
            dn.insert("stop_atr_mult".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = quantity_scale {
            dn.insert("quantity_scale".to_string(), serde_json::to_value(v).unwrap());
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object when bot_type is 'donchian'."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("bot_type".to_string(), Value::String("donchian".to_string()));
        cfg_map.insert("donchian_config".to_string(), Value::Object(dn));
        indicator_config = Some(Value::Object(cfg_map));
    }

    // Automatic risk distributor: when enabled, the bot spreads its allocation
    // across the watchlist pairs (capital-weighted) and may hold several at once.
    // Rides on `indicator_config.risk_distribution`; backend validation owns the
    // semantics, the frontend only enforces "parses".
    if form.risk_distribution_enabled {
        let scheme = match form.risk_distribution_scheme.trim() {
            "" | "inverse_vol" => "inverse_vol",
            "equal" => "equal",
            "inverse_vol_corr" => "inverse_vol_corr",
            other => return Err(format!("Unknown risk distribution scheme '{}'.", other)),
        };
        let max_pairs =
            optional_i32("Risk distributor max concurrent pairs", &form.risk_distribution_max_pairs)?;
        let per_pair_cap =
            optional_f64("Risk distributor per-pair cap", &form.risk_distribution_per_pair_cap_pct)?;
        let min_weight =
            optional_f64("Risk distributor min weight", &form.risk_distribution_min_weight_pct)?;
        let vol_lookback =
            optional_i32("Risk distributor vol lookback bars", &form.risk_distribution_vol_lookback)?;

        let mut rd = serde_json::Map::new();
        rd.insert("enabled".to_string(), Value::Bool(true));
        rd.insert("scheme".to_string(), Value::String(scheme.to_string()));
        if let Some(v) = max_pairs {
            rd.insert("max_concurrent_pairs".to_string(), serde_json::to_value(v.max(1)).unwrap());
        }
        if let Some(v) = per_pair_cap {
            rd.insert("per_pair_cap_pct".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = min_weight {
            rd.insert("min_weight_pct".to_string(), serde_json::to_value(v).unwrap());
        }
        if let Some(v) = vol_lookback {
            rd.insert("vol_lookback_bars".to_string(), serde_json::to_value(v.max(3)).unwrap());
        }

        let mut cfg_map = match indicator_config.take() {
            Some(Value::Object(m)) => m,
            Some(_) => {
                return Err(
                    "Indicator config JSON must be an object to enable the risk distributor."
                        .to_string(),
                )
            }
            None => serde_json::Map::new(),
        };
        cfg_map.insert("risk_distribution".to_string(), Value::Object(rd));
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
    // Live execution for cash-and-carry is gated until basis-validation — always
    // force Paper for that strategy regardless of the toggle.
    let force_sim = form.simulation_mode || form.bot_type.trim() == "cash_carry";
    body.insert("simulation_mode".to_string(), Value::Bool(force_sim));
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

    // Regime filter — only emit the block when the user enabled it, so
    // legacy payloads keep producing the legacy server shape.
    if form.regime_enabled {
        let parse_u32 = |s: &str, fallback: u32| s.trim().parse::<u32>().unwrap_or(fallback);
        let parse_f64 = |s: &str, fallback: f64| s.trim().parse::<f64>().unwrap_or(fallback);
        let regime_filter = serde_json::json!({
            "enabled": true,
            "hysteresis_days": parse_u32(&form.regime_hysteresis_days, 7),
            "adx_trending_threshold": parse_f64(&form.regime_adx_trending_threshold, 22.0),
            "vol_high_threshold": parse_f64(&form.regime_vol_high_threshold, 0.85),
            "classification_window_bars": 168u32,
            "trade_bull_trending": form.regime_trade_bull_trending,
            "trade_bear_trending": form.regime_trade_bear_trending,
            "trade_choppy_low_vol": form.regime_trade_choppy_low_vol,
            "trade_choppy_high_vol": form.regime_trade_choppy_high_vol,
        });
        body.insert("regime_filter".to_string(), regime_filter);
    }

    // Protective exits — bot-type agnostic stop-loss / take-profit / trailing /
    // break-even / time-stop layer. Emitted as a top-level `protective_exit`
    // object ONLY when the user enabled it AND set at least one trigger; the
    // server splices it into `indicator_config.protective_exit`, exactly like
    // `regime_filter` above. Every percent field is entered as PERCENT in the
    // UI and converted to a FRACTION here (5 → 0.05).
    let exit_sell_pct = form.exit_sell_pct.trim();
    if !exit_sell_pct.is_empty() {
        let pct = exit_sell_pct
            .parse::<f64>()
            .ok()
            .filter(|p| *p > 0.0 && *p <= 100.0)
            .ok_or_else(|| "Sell on trend exit must be more than 0% and at most 100%".to_string())?;
        body.insert("exit_sell_fraction".to_string(), serde_json::json!(pct / 100.0));
    }
    if form.pe_enabled {
        // A percent-string → fraction, only when present.
        let frac = |s: &str| -> Option<f64> {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                t.parse::<f64>().ok().map(|v| v / 100.0)
            }
        };
        let uint = |s: &str| -> Option<u64> {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                t.parse::<u64>().ok()
            }
        };

        // Build the scale-out ladder from whichever rung rows have a pct set.
        // `close_fraction` defaults to 1.0 (full close of the remaining
        // position) when that rung's close% is blank.
        let mut ladder: Vec<Value> = Vec::new();
        for (pct_s, close_s) in [
            (&form.pe_tp1_pct, &form.pe_tp1_close),
            (&form.pe_tp2_pct, &form.pe_tp2_close),
            (&form.pe_tp3_pct, &form.pe_tp3_close),
        ] {
            if let Some(pct) = frac(pct_s) {
                let close_fraction = frac(close_s).unwrap_or(1.0);
                ladder.push(serde_json::json!({
                    "pct": pct,
                    "close_fraction": close_fraction,
                }));
            }
        }

        let stop_loss_pct = frac(&form.pe_stop_loss_pct);
        let stop_close_fraction = frac(&form.pe_stop_close_fraction);
        let take_profit_pct = frac(&form.pe_take_profit_pct);
        let trailing_activate_pct = frac(&form.pe_trailing_activate_pct);
        let trailing_distance_pct = frac(&form.pe_trailing_distance_pct);
        let break_even_after_pct = frac(&form.pe_break_even_after_pct);
        let max_hold_bars = uint(&form.pe_max_hold_bars);
        let max_hold_secs = uint(&form.pe_max_hold_secs);

        // Only emit the object when at least one actual trigger is present —
        // an enabled-but-empty section must not ride on the payload.
        let has_trigger = stop_loss_pct.is_some()
            || take_profit_pct.is_some()
            || !ladder.is_empty()
            || (trailing_activate_pct.is_some() && trailing_distance_pct.is_some())
            || break_even_after_pct.is_some()
            || max_hold_bars.is_some()
            || max_hold_secs.is_some();

        if has_trigger {
            let mut pe = serde_json::Map::new();
            pe.insert("enabled".to_string(), Value::Bool(true));
            if let Some(v) = stop_loss_pct {
                pe.insert("stop_loss_pct".to_string(), serde_json::json!(v));
                // Only meaningful alongside a stop; omit otherwise.
                if let Some(cf) = stop_close_fraction {
                    pe.insert("stop_close_fraction".to_string(), serde_json::json!(cf));
                }
            }
            if let Some(v) = take_profit_pct {
                pe.insert("take_profit_pct".to_string(), serde_json::json!(v));
            }
            if !ladder.is_empty() {
                pe.insert("take_profit_ladder".to_string(), Value::Array(ladder));
            }
            // Trailing needs BOTH activate + distance to be meaningful.
            if let (Some(a), Some(d)) = (trailing_activate_pct, trailing_distance_pct) {
                pe.insert("trailing_activate_pct".to_string(), serde_json::json!(a));
                pe.insert("trailing_distance_pct".to_string(), serde_json::json!(d));
            }
            if let Some(v) = break_even_after_pct {
                pe.insert("break_even_after_pct".to_string(), serde_json::json!(v));
            }
            if let Some(v) = max_hold_bars {
                pe.insert("max_hold_bars".to_string(), serde_json::json!(v));
            }
            if let Some(v) = max_hold_secs {
                pe.insert("max_hold_secs".to_string(), serde_json::json!(v));
            }
            body.insert("protective_exit".to_string(), Value::Object(pe));
        }
    }

    // Volatility / volume trading filter — "only trade when the market looks
    // like this". Emitted as a top-level `market_filter` object ONLY when the
    // user enabled it AND set at least one bound; the server splices it into
    // `indicator_config.market_filter`. An enabled-but-empty section is a
    // no-op on the server too, but we don't ship a config that does nothing.
    //
    // Volatility bounds are entered as PERCENT in the UI (60 = 60% annualized,
    // 1.5 = 1.5% ATR) and converted to FRACTIONS here — the server's units.
    // Volume bounds carry the unit of the selected metric (a ratio for
    // `relative`, quote currency for `quote_notional`, base units for
    // `base_volume`) and are sent verbatim.
    if form.mf_enabled {
        let frac = |s: &str| -> Option<f64> {
            let t = s.trim();
            if t.is_empty() { None } else { t.parse::<f64>().ok().map(|v| v / 100.0) }
        };
        let raw = |s: &str| -> Option<f64> {
            let t = s.trim();
            if t.is_empty() { None } else { t.parse::<f64>().ok() }
        };
        let uint = |s: &str| -> Option<u64> {
            let t = s.trim();
            if t.is_empty() { None } else { t.parse::<u64>().ok() }
        };

        let min_volatility = frac(&form.mf_min_volatility);
        let max_volatility = frac(&form.mf_max_volatility);
        let min_volume = raw(&form.mf_min_volume);
        let max_volume = raw(&form.mf_max_volume);

        if min_volatility.is_some()
            || max_volatility.is_some()
            || min_volume.is_some()
            || max_volume.is_some()
            || form.mf_require_range_compression_breakout
        {
            let mut mf = serde_json::Map::new();
            mf.insert("enabled".to_string(), Value::Bool(true));
            mf.insert(
                "volatility_metric".to_string(),
                Value::String(match form.mf_volatility_metric.as_str() {
                    "atr_percent" => "atr_percent".to_string(),
                    _ => "annualized_realized".to_string(),
                }),
            );
            mf.insert(
                "volume_metric".to_string(),
                Value::String(match form.mf_volume_metric.as_str() {
                    "quote_notional" => "quote_notional".to_string(),
                    "base_volume" => "base_volume".to_string(),
                    _ => "relative".to_string(),
                }),
            );
            if let Some(n) = uint(&form.mf_volatility_lookback_bars) {
                mf.insert("volatility_lookback_bars".to_string(), serde_json::json!(n));
            }
            if let Some(n) = uint(&form.mf_volume_lookback_bars) {
                mf.insert("volume_lookback_bars".to_string(), serde_json::json!(n));
            }
            if let Some(v) = min_volatility {
                mf.insert("min_volatility".to_string(), serde_json::json!(v));
            }
            if let Some(v) = max_volatility {
                mf.insert("max_volatility".to_string(), serde_json::json!(v));
            }
            if let Some(v) = min_volume {
                mf.insert("min_volume".to_string(), serde_json::json!(v));
            }
            if let Some(v) = max_volume {
                mf.insert("max_volume".to_string(), serde_json::json!(v));
            }
            if form.mf_block_exits {
                mf.insert("block_exits".to_string(), Value::Bool(true));
            }
            if form.mf_require_range_compression_breakout {
                mf.insert(
                    "require_range_compression_breakout".to_string(),
                    Value::Bool(true),
                );
            }
            body.insert("market_filter".to_string(), Value::Object(mf));
        }
    }

    // Sentiment gate. Sent when on, or when switching off a stored one.
    if let Some(sf) = sentiment_filter_payload(form) {
        body.insert("sentiment_filter".to_string(), sf);
    }

    body.insert(
        "chain".to_string(),
        serde_json::to_value(optional_string(&form.chain)).unwrap(),
    );
    Ok(Value::Object(body))
}

/// Always-succeeds variant of `bot_payload_from_form`. Used by the research
/// (backtest / Monte Carlo) flow so that a user who hasn't typed every field
/// can still preview their strategy. Any blank required field is filled with
/// a sensible default (`broker = binance_spot`, `symbol = BTCUSDT`,
/// `quantity = 100`, plus zeroes for grid pricing) before delegating to the
/// strict serializer.
pub fn bot_payload_from_form_or_default(form: &BotFormState) -> Value {
    if let Ok(value) = bot_payload_from_form(form) {
        return value;
    }
    let mut filled = form.clone();
    if filled.broker.trim().is_empty() {
        filled.broker = "binance_spot".to_string();
    }
    if filled.symbol.trim().is_empty() {
        filled.symbol = "BTCUSDT".to_string();
    }
    if filled.quantity.trim().is_empty() {
        filled.quantity = "100".to_string();
    }
    if filled.bot_type.trim() == "grid" {
        if filled.grid_lower_price.trim().is_empty() {
            filled.grid_lower_price = "0".to_string();
        }
        if filled.grid_upper_price.trim().is_empty() {
            filled.grid_upper_price = "0".to_string();
        }
        if filled.grid_total_quote.trim().is_empty() {
            filled.grid_total_quote = "0".to_string();
        }
    }
    bot_payload_from_form(&filled).unwrap_or_else(|_| {
        serde_json::json!({
            "name": filled.name,
            "broker": "binance_spot",
            "symbol": "BTCUSDT",
            "quantity": 100.0,
            "watchlist": ["BTCUSDT"],
            "only_best_signal": false,
            "is_minimal": false,
            "simulation_mode": true,
            "position_sizing_mode": "fixed_quantity",
            "timeframe": "1h",
            "sensitivity_buy": 1.0,
            "sensitivity_sell": 1.0,
            "threshold": 0.5,
        })
    })
}

#[cfg(target_arch = "wasm32")]
/// The backend rejects a live bot when the user hasn't recorded a durable
/// risk acknowledgement, returning `{"error":"acknowledge_live_risk"}`. We pass
/// that token through unchanged so the submit flow can re-show the disclosure
/// (and sync the server) instead of surfacing a raw error.
const ACK_LIVE_RISK_SENTINEL: &str = "acknowledge_live_risk";

#[cfg(target_arch = "wasm32")]
fn map_create_error(raw: String) -> String {
    if raw == ACK_LIVE_RISK_SENTINEL {
        raw
    } else {
        friendly_error_message(&raw)
    }
}

/// Persist the "Risk management" step for a freshly-created bot.
///
/// Runs only when the user actually set something (`risk != RiskForm::default()`)
/// — an untouched step means "no limits", which is already the server's state,
/// so we skip the request entirely rather than POST an empty body.
///
/// Returns the message to show. The bot exists either way at this point, so a
/// failure here is reported as a *warning* on top of the success message: the
/// limits are never silently dropped, and the user is told to set them from
/// Dashboard → Risk management instead of believing they are active.
#[cfg(target_arch = "wasm32")]
async fn apply_risk_limits(message: String, bot_id: Option<String>, risk: &RiskForm) -> String {
    if *risk == RiskForm::default() {
        return message;
    }
    let Some(bot_id) = bot_id else {
        return format!(
            "{message} — but the risk limits could not be saved: the server did not return \
             the new bot's id. Set them from Dashboard → Risk management."
        );
    };
    let body = match build_risk_body("bot", &bot_id, risk) {
        Ok(b) => b,
        Err(err) => {
            return format!(
                "{message} — but the risk limits could not be saved: {err}. \
                 Set them from Dashboard → Risk management."
            )
        }
    };
    match grpc_text("POST", "/api/risk/limits", Some(body.to_string())).await {
        Ok(_) => message,
        Err(err) => format!(
            "{} — but the risk limits could not be saved: {}. \
             Set them from Dashboard → Risk management.",
            message,
            friendly_error_message(&err)
        ),
    }
}

#[cfg(target_arch = "wasm32")]
async fn create_bot(form: &BotFormState, advanced_raw: &str) -> Result<(String, bool), String> {
    let body = bot_payload_from_form(form)?;
    let merged = merge_form_with_advanced(body, advanced_raw);
    let text = grpc_text("POST", "/api/bots", Some(merged.to_string()))
        .await
        .map_err(map_create_error)?;
    let (message, bot_id) = parse_bot_create_response(&text)?;
    let final_message = apply_risk_limits(message.clone(), bot_id, &form.risk).await;
    let risk_ok = final_message == message;
    Ok((final_message, risk_ok))
}

#[cfg(target_arch = "wasm32")]
async fn create_bot_from_json(raw: &str, risk: &RiskForm) -> Result<(String, bool), String> {
    let body: Value =
        serde_json::from_str(raw).map_err(|err| format!("Advanced bot payload is invalid JSON: {err}"))?;
    let text = grpc_text("POST", "/api/bots", Some(body.to_string()))
        .await
        .map_err(map_create_error)?;
    let (message, bot_id) = parse_bot_create_response(&text)?;
    // The advanced/raw-JSON path still honours the Risk management step: the
    // limits live outside the `/api/bots` payload, so a power user pasting JSON
    // doesn't lose them.
    let final_message = apply_risk_limits(message.clone(), bot_id, risk).await;
    let risk_ok = final_message == message;
    Ok((final_message, risk_ok))
}

/// Fill in any field on the form payload that the user left blank by copying
/// the corresponding non-null value from the advanced JSON editor. Form fields
/// always WIN when they have a real value; advanced acts as a default
/// reservoir for things the basic form doesn't expose (e.g. raw `api_key`,
/// `secret_key`, `passphrase`, `chain`) and for fields the user cleared.
///
/// Treats a string field as "blank" if it's empty/whitespace, and treats any
/// JSON `null` as missing so the advanced value can fill in.
pub fn merge_form_with_advanced(form_payload: Value, advanced_raw: &str) -> Value {
    let trimmed = advanced_raw.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return form_payload;
    }
    let advanced: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return form_payload, // invalid advanced JSON → ignore it
    };
    let mut merged = form_payload;
    if let (Some(merged_obj), Some(advanced_obj)) =
        (merged.as_object_mut(), advanced.as_object())
    {
        for (key, advanced_val) in advanced_obj.iter() {
            if advanced_val.is_null() {
                continue;
            }
            let form_blank = match merged_obj.get(key) {
                None => true,
                Some(Value::Null) => true,
                Some(Value::String(s)) => s.trim().is_empty(),
                _ => false,
            };
            if form_blank {
                merged_obj.insert(key.clone(), advanced_val.clone());
            }
        }
    }
    merged
}

/// The proxy now passes the upstream response body straight through. When the
/// body is JSON like `{"success": false, "error": "..."}`, surface only the
/// `error` (or `message`) field so the user does not see escaped JSON.
fn friendly_error_message(raw: &str) -> String {
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        if let Some(msg) = value
            .get("error")
            .and_then(|v| v.as_str())
            .or_else(|| value.get("message").and_then(|v| v.as_str()))
        {
            return msg.to_string();
        }
    }
    raw.to_string()
}

// ── Inline result renderers (backtest / monte carlo) ─────────────────────
//
// These mirror the rich cards on the Dashboard's research panel so the user
// sees full detail right inside the bot form after a preview run, instead of
// having to hop to a different tab.

fn pct(v: f64) -> String { format!("{:+.2}%", v) }
fn pct_ratio(r: f64) -> String { format!("{:.1}%", r * 100.0) }
fn money(v: f64) -> String { format!("{:.2}", v) }
fn money_signed(v: f64) -> String { format!("{:+.2}", v) }

fn pl_class(v: f64) -> &'static str {
    if v > 0.0 { "positive" } else if v < 0.0 { "negative" } else { "neutral" }
}

/// Unified research report card: verdict banner, the ordered evidence checks
/// (most important first), key performance/cost/risk numbers, the causality
/// (permutation) result, and the embedded walk-forward card. Reads the raw
/// `/api/research-report` response Value.
pub fn render_research_report_card(value: &Value) -> Element {
    let decision = value.get("decision");
    let verdict = decision
        .and_then(|d| d.get("verdict"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let (verdict_color, verdict_label) = match verdict.as_str() {
        "APPROVED" => ("#22c55e", "APPROVED"),
        "REJECTED" => ("#ef4444", "REJECTED"),
        _ => ("#eab308", "NEEDS MORE DATA"),
    };
    let reasons: Vec<String> = decision
        .and_then(|d| d.get("reasons"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    // Checks arrive already ordered most-important-first from the backend —
    // rendered in that exact order.
    let checks: Vec<(String, String, String)> = decision
        .and_then(|d| d.get("checks"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some((
                        c.get("name")?.as_str()?.to_string(),
                        c.get("status")?.as_str()?.to_string(),
                        c.get("detail")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();

    let overview = value.get("overview");
    let name = overview
        .and_then(|o| o.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("Research report")
        .to_string();
    let symbol = overview
        .and_then(|o| o.get("symbol"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let timeframe = overview
        .and_then(|o| o.get("timeframe"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let window_months = overview
        .and_then(|o| o.get("window_months"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let perf = value.get("performance");
    let pget = |key: &str| perf.and_then(|p| p.get(key)).and_then(|v| v.as_f64());
    let return_pct = pget("return_pct").unwrap_or(0.0);
    let cagr = pget("cagr_pct");
    let sharpe = pget("sharpe_ratio");
    let sortino = pget("sortino_ratio");
    let calmar = pget("calmar_ratio");
    let profit_factor = pget("profit_factor");
    let expectancy = pget("expectancy");
    let max_dd = pget("max_drawdown").unwrap_or(0.0);

    let costs = value.get("costs");
    let cost_drag = costs
        .and_then(|c| c.get("cost_drag_pct"))
        .and_then(|v| v.as_f64());
    let per_side_bps = costs
        .and_then(|c| c.get("per_side_cost_bps"))
        .and_then(|v| v.as_f64());

    let risk = value.get("risk");
    let cvar95 = risk.and_then(|r| r.get("cvar_95")).and_then(|v| v.as_f64());
    let var95 = risk.and_then(|r| r.get("var_95")).and_then(|v| v.as_f64());

    let perm = value
        .get("causality")
        .and_then(|c| c.get("permutation"));
    let perm_p = perm
        .and_then(|p| p.get("p_value"))
        .and_then(|v| v.as_f64());
    let perm_note = perm
        .and_then(|p| p.get("note"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let validation = value.get("validation").cloned();
    let fmt_opt = |v: Option<f64>| v.map(|x| format!("{x:.2}")).unwrap_or_else(|| "—".into());

    rsx! {
        div { class: "bot-form-result-card",
            div { class: "bot-form-result-card__head",
                div { class: "bot-form-result-card__head-left",
                    div { class: "bot-form-result-card__badges",
                        span { class: "bot-form-result-card__badge backtest", "Research Report" }
                    }
                    div { class: "bot-form-result-card__title", "{name}" }
                    div { class: "bot-form-result-card__sub",
                        "{symbol} {timeframe} · {window_months:.1} months · backtest + causal permutation + walk-forward + Monte Carlo"
                    }
                }
            }
            div { class: "bot-form-result-card__hero",
                span {
                    style: "display: inline-flex; align-items: center; padding: 0.35rem 0.9rem; border-radius: 999px; font-size: 0.85rem; font-weight: 800; letter-spacing: 0.06em; color: {verdict_color}; border: 1.5px solid {verdict_color}77; background: {verdict_color}1a;",
                    "{verdict_label}"
                }
                if let Some(first) = reasons.first() {
                    div {
                        style: "margin-top: 0.55rem; color: var(--text-muted); font-size: 0.88rem; line-height: 1.5;",
                        "{first}"
                    }
                }
            }
            // Evidence checks, most important first (backend order preserved).
            div { style: "display: flex; flex-direction: column; gap: 0.4rem; margin: 0.6rem 0;",
                for (cname, status, detail) in checks.iter() {
                    div {
                        style: "display: flex; gap: 0.55rem; align-items: baseline; font-size: 0.84rem; line-height: 1.45;",
                        span {
                            style: match status.as_str() {
                                "pass" => "color: #22c55e; font-weight: 800; min-width: 1.1rem;",
                                "fail" => "color: #ef4444; font-weight: 800; min-width: 1.1rem;",
                                _ => "color: #eab308; font-weight: 800; min-width: 1.1rem;",
                            },
                            { match status.as_str() { "pass" => "✓", "fail" => "✗", _ => "⚠" } }
                        }
                        span {
                            span { style: "color: var(--text); font-weight: 700;",
                                { friendly_check_label(cname) }
                            }
                            span { style: "color: var(--text-muted);", " — {detail}" }
                        }
                    }
                }
            }
            div { class: "bot-form-result-card__metrics",
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Total Return" }
                    div {
                        class: if return_pct >= 0.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                        "{pct(return_pct)}"
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "CAGR" }
                    div { class: "bot-form-result-card__metric-value",
                        { cagr.map(|c| pct(c)).unwrap_or_else(|| "—".into()) }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Sharpe / Sortino / Calmar" }
                    div { class: "bot-form-result-card__metric-value",
                        { format!("{} / {} / {}", fmt_opt(sharpe), fmt_opt(sortino), fmt_opt(calmar)) }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Profit Factor / Expectancy" }
                    div { class: "bot-form-result-card__metric-value",
                        { format!("{} / {}", fmt_opt(profit_factor), expectancy.map(money_signed).unwrap_or_else(|| "—".into())) }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Max Drawdown" }
                    div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(max_dd)}" }
                }
                if let Some(p) = perm_p {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Timing Permutation p" }
                        div {
                            class: if p < 0.05 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value neutral" },
                            { if p < 0.001 { "< 0.001".to_string() } else { format!("{p:.3}") } }
                        }
                    }
                }
                if let (Some(v), Some(c)) = (var95, cvar95) {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "MC VaR95 / CVaR95" }
                        div { class: "bot-form-result-card__metric-value negative",
                            { format!("{:.1}% / {:.1}%", v * 100.0, c * 100.0) }
                        }
                    }
                }
                if let Some(d) = cost_drag {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Cost Drag (window)" }
                        div { class: "bot-form-result-card__metric-value",
                            { format!("{d:.2}% of balance") }
                            { per_side_bps.map(|b| format!(" · {b:.1} bps/side")).unwrap_or_default() }
                        }
                    }
                }
            }
            if !perm_note.is_empty() {
                div {
                    style: "color: var(--text-muted); font-size: 0.76rem; font-style: italic; line-height: 1.45; margin-bottom: 0.5rem;",
                    "{perm_note}"
                }
            }
            // Full walk-forward evidence (segments table, verdict, significance).
            if let Some(v) = validation {
                { render_walk_forward_result_card(&v) }
            }
        }
    }
}

fn friendly_check_label(name: &str) -> &'static str {
    match name {
        "causal_timing_permutation" => "Causal timing (permutation)",
        "out_of_sample_robustness" => "Walk-forward validation",
        "statistical_significance" => "Statistical significance",
        "beats_buy_and_hold" => "Beats buy & hold",
        "survives_costs" => "Survives costs",
        "tail_risk" => "Tail risk",
        "data_sufficiency" => "Data sufficiency",
        _ => "Check",
    }
}

/// Shared rich backtest result card. Used by the create-bot form for inline
/// previews, and by the dashboard's Research tab for freshly-clicked saved-bot
/// backtests. Reads from the raw `/api/backtests` POST response Value so both
/// callers can pass through whatever the backend returned without converting
/// to an intermediate struct.
pub fn render_backtest_result_card(value: &Value) -> Element {
    let name = value.get("backtest_name").and_then(|v| v.as_str()).unwrap_or("Backtest").to_string();
    let id = value.get("id").and_then(|v| v.as_str()).map(str::to_string);
    let preview = id.is_none();
    let initial_balance = value.get("initial_balance").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let final_balance = value.get("final_balance").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let profit_loss = value.get("profit_loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let return_pct = value.get("return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let total_trades = value.get("total_trades").and_then(|v| v.as_u64()).unwrap_or(0);
    let winning_trades = value.get("winning_trades").and_then(|v| v.as_u64()).unwrap_or(0);
    let losing_trades = value.get("losing_trades").and_then(|v| v.as_u64()).unwrap_or(0);
    let round_trips = value.get("round_trips").and_then(|v| v.as_u64()).unwrap_or(0);
    let win_rate = value.get("win_rate").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let max_drawdown = value.get("max_drawdown").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let sharpe = value.get("sharpe_ratio").and_then(|v| v.as_f64());
    let summary = value.get("summary").and_then(|v| v.as_str()).unwrap_or("").to_string();
    // Buy-and-hold baseline over the SAME candle window (backend may omit on
    // legacy rows). The honest yardstick: did actively trading beat holding?
    let bh_return = value.get("buy_hold_return_pct").and_then(|v| v.as_f64());
    let bh_final = value.get("buy_hold_final_balance").and_then(|v| v.as_f64());
    let alpha = value
        .get("alpha_vs_hold_pct")
        .and_then(|v| v.as_f64())
        .or_else(|| bh_return.map(|bh| return_pct - bh));
    // Realism additions surfaced when present (backend may omit on legacy rows)
    let slippage_paid = value.get("slippage_paid").and_then(|v| v.as_f64());
    let funding_paid = value.get("funding_paid").and_then(|v| v.as_f64());
    let stop_loss_hits = value.get("stop_loss_hits").and_then(|v| v.as_u64());
    let take_profit_hits = value.get("take_profit_hits").and_then(|v| v.as_u64());
    let liquidations = value.get("liquidations").and_then(|v| v.as_u64());
    // Institutional report metrics (backend sends null when a metric can't be
    // computed honestly — e.g. CAGR on a sub-month window — so absent = "—",
    // never a fabricated number).
    let cagr_pct = value.get("cagr_pct").and_then(|v| v.as_f64());
    let calmar = value.get("calmar_ratio").and_then(|v| v.as_f64());
    let sortino = value.get("sortino_ratio").and_then(|v| v.as_f64());
    let profit_factor = value.get("profit_factor").and_then(|v| v.as_f64());
    let expectancy = value.get("expectancy").and_then(|v| v.as_f64());
    // Period subtitle + monthly return derived from the actual window the
    // backtest covered. `candles` × timeframe → days → months. If the
    // backtest covered N months, compound-monthly = (1+ret/100)^(1/N) - 1.
    let candles = value.get("candles").and_then(|v| v.as_u64()).unwrap_or(0);
    let tf = value.get("timeframe").and_then(|v| v.as_str()).unwrap_or("1h").to_string();
    let tf_minutes: f64 = match tf.as_str() {
        "1m" => 1.0, "5m" => 5.0, "15m" => 15.0, "30m" => 30.0,
        "1h" => 60.0, "2h" => 120.0, "4h" => 240.0, "8h" => 480.0,
        "12h" => 720.0, "1d" => 1440.0, "3d" => 4320.0, "1w" => 10080.0,
        _ => 60.0,
    };
    let window_days = (candles as f64) * tf_minutes / (60.0 * 24.0);
    let window_months = (window_days / 30.4).max(1.0 / 30.0);
    let monthly_return = if return_pct.abs() > 0.0 && window_months > 0.0 {
        ((1.0 + return_pct / 100.0).powf(1.0 / window_months) - 1.0) * 100.0
    } else {
        0.0
    };
    let window_subtitle = if candles > 0 {
        let years = window_days / 365.25;
        if years >= 1.0 {
            format!("{:.1} years · {} {} candles · ${:.0} starting balance", years, candles, tf, initial_balance)
        } else {
            format!("{:.0} days · {} {} candles · ${:.0} starting balance", window_days, candles, tf, initial_balance)
        }
    } else {
        format!("{} candles · ${:.0} starting balance", tf, initial_balance)
    };

    let headline_class = format!("bot-form-result-card__headline {}", pl_class(profit_loss));

    // Short-window warning. Crypto regime cycles are longer than 1-2 months,
    // so a backtest covering ≤6 months is essentially a single regime sample
    // — strongly market-dependent and not predictive of recipe quality. The
    // catalog stats users see (e.g. +71%, +135%) are computed over 2-year
    // windows; reproducing those needs the full 17520 candles.
    let short_window = window_months < 6.0 && candles > 0;
    rsx! {
        div { class: "bot-form-result-card",
            div { class: "bot-form-result-card__head",
                div { class: "bot-form-result-card__head-left",
                    div { class: "bot-form-result-card__badges",
                        span { class: "bot-form-result-card__badge backtest", "Backtest" }
                        if preview {
                            span { class: "bot-form-result-card__badge preview", "Preview" }
                        }
                    }
                    div { class: "bot-form-result-card__title", "{name}" }
                    div { class: "bot-form-result-card__sub", "{window_subtitle}" }
                }
            }
            if short_window {
                div {
                    style: "background: rgba(248,180,100,0.12); border-left: 3px solid rgba(248,180,100,0.7); padding: 0.5rem 0.7rem; margin-bottom: 0.55rem; color: rgba(248,180,100,1); font-size: 0.78rem; line-height: 1.45;",
                    "⚠ Short window — this backtest covered less than 6 months of data, which is one market regime at most. The catalog's monthly returns are based on 2-year windows; expect noisy results below that don't reflect the preset's long-run performance. The fix is the API serving the full 17520 candles via paginated kline fetch."
                }
            }
            div { class: "bot-form-result-card__hero",
                div { class: "{headline_class}",
                    "{money_signed(profit_loss)} ({pct(return_pct)})"
                }
                if window_months >= 1.0 {
                    div {
                        style: "color: #a6e1ff; font-size: 0.9rem; font-weight: 700; margin-top: 0.35rem;",
                        "Avg. {pct(monthly_return)}/month over the backtest window"
                    }
                }
                if let (Some(bh), Some(a)) = (bh_return, alpha) {
                    div {
                        style: "margin-top: 0.4rem; font-size: 0.86rem; font-weight: 700;",
                        span { style: "color: #94a3b8;", "vs Buy & Hold ({pct(bh)}): " }
                        span {
                            style: if a >= 0.0 { "color: #22c55e;" } else { "color: #ef4444;" },
                            "{pct(a)} alpha"
                        }
                        span {
                            style: "color: #94a3b8; font-weight: 500;",
                            { if a >= 0.0 { " — strategy beat holding" } else { " — holding would have won" } }
                        }
                    }
                }
                if !summary.is_empty() {
                    div { class: "bot-form-result-card__hero-sub", "{summary}" }
                }
            }
            div { class: "bot-form-result-card__metrics",
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Initial / Final" }
                    div { class: "bot-form-result-card__metric-value", "{money(initial_balance)} → {money(final_balance)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Win Rate" }
                    div { class: "bot-form-result-card__metric-value", "{pct_ratio(win_rate)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Trades" }
                    div { class: "bot-form-result-card__metric-value", "{total_trades} total · {round_trips} round trips" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Wins / Losses" }
                    div { class: "bot-form-result-card__metric-value",
                        span { style: "color: #22c55e;", "{winning_trades} ✓" }
                        " · "
                        span { style: "color: #ef4444;", "{losing_trades} ✗" }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Max Drawdown" }
                    div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(max_drawdown)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Sharpe Ratio" }
                    div { class: "bot-form-result-card__metric-value",
                        { sharpe.map(|s| format!("{s:.2}")).unwrap_or_else(|| "—".into()) }
                    }
                }
                if let Some(s) = sortino {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Sortino Ratio" }
                        div { class: "bot-form-result-card__metric-value", "{s:.2}" }
                    }
                }
                if let Some(c) = cagr_pct {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "CAGR" }
                        div {
                            class: if c >= 0.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{pct(c)}"
                        }
                    }
                }
                if let Some(c) = calmar {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Calmar Ratio" }
                        div { class: "bot-form-result-card__metric-value", "{c:.2}" }
                    }
                }
                if let Some(pf) = profit_factor {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Profit Factor" }
                        div {
                            class: if pf >= 1.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{pf:.2}"
                        }
                    }
                }
                if let Some(e) = expectancy {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Expectancy / Trade" }
                        div {
                            class: if e >= 0.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{money_signed(e)}"
                        }
                    }
                }
                if let Some(bh) = bh_return {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Buy & Hold (same period)" }
                        div { class: "bot-form-result-card__metric-value",
                            "{pct(bh)}"
                            { bh_final.map(|f| format!(" → {}", money(f))).unwrap_or_default() }
                        }
                    }
                }
                if let Some(a) = alpha {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Alpha vs Hold" }
                        div {
                            class: if a >= 0.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{pct(a)}"
                        }
                    }
                }
                if let Some(s) = slippage_paid {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Slippage + Fees Paid" }
                        div { class: "bot-form-result-card__metric-value negative", "{money(s)}" }
                    }
                }
                if let Some(f) = funding_paid {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Funding Paid" }
                        div { class: "bot-form-result-card__metric-value negative", "{money(f)}" }
                    }
                }
                if let Some(n) = stop_loss_hits {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Stop-Loss Hits" }
                        div { class: "bot-form-result-card__metric-value", "{n}" }
                    }
                }
                if let Some(n) = take_profit_hits {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Take-Profit Hits" }
                        div { class: "bot-form-result-card__metric-value positive", "{n}" }
                    }
                }
                if let Some(n) = liquidations {
                    if n > 0 {
                        div { class: "bot-form-result-card__metric",
                            div { class: "bot-form-result-card__metric-label", "Liquidations" }
                            div { class: "bot-form-result-card__metric-value negative", "{n}" }
                        }
                    }
                }
            }
            div { class: "bot-form-result-card__chart",
                div { class: "bot-form-result-card__chart-title", "Performance overview" }
                {
                    render_backtest_visualization_svg(
                        initial_balance,
                        final_balance,
                        winning_trades,
                        losing_trades,
                        max_drawdown,
                    )
                }
            }
        }
    }
}

/// Shared rich Monte Carlo result card. Twin of [`render_backtest_result_card`]
/// — same callers, same contract: pass the raw `/api/monte-carlo` POST
/// response Value (or a saved row reshaped to the same shape) and get the
/// histogram + box plot + percentile metrics.
pub fn render_monte_carlo_result_card(value: &Value) -> Element {
    let name = value.get("simulation_name").and_then(|v| v.as_str()).unwrap_or("Monte Carlo").to_string();
    let id = value.get("id").and_then(|v| v.as_str()).map(str::to_string);
    let preview = id.is_none();
    let iterations = value.get("iterations").and_then(|v| v.as_u64()).unwrap_or(0);
    let initial_balance = value.get("initial_balance").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let final_balance_avg = value.get("final_balance_avg").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let final_balance_std = value.get("final_balance_std").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let p05 = value.get("final_balance_p05").and_then(|v| v.as_f64());
    let p25 = value.get("final_balance_p25").and_then(|v| v.as_f64());
    let p50 = value.get("final_balance_p50").and_then(|v| v.as_f64());
    let p75 = value.get("final_balance_p75").and_then(|v| v.as_f64());
    let p95 = value.get("final_balance_p95").and_then(|v| v.as_f64());
    // Realism additions surfaced when present
    let var_95 = value.get("var_95").and_then(|v| v.as_f64());
    let var_99 = value.get("var_99").and_then(|v| v.as_f64());
    let cvar_95 = value.get("cvar_95").and_then(|v| v.as_f64());
    let cvar_99 = value.get("cvar_99").and_then(|v| v.as_f64());
    let drawdown_p50 = value.get("drawdown_p50").and_then(|v| v.as_f64());
    let drawdown_p95 = value.get("drawdown_p95").and_then(|v| v.as_f64());
    let final_min = value.get("final_min").and_then(|v| v.as_f64());
    let final_max = value.get("final_max").and_then(|v| v.as_f64());
    let fat_tails = value.get("fat_tails").and_then(|v| v.as_bool()).unwrap_or(false);
    let student_t_df = value.get("student_t_df").and_then(|v| v.as_f64());
    let engine_mode = value.get("engine_mode").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let win_rate = value.get("win_rate").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let loss_rate = value.get("loss_rate").and_then(|v| v.as_f64()).unwrap_or((1.0 - win_rate).max(0.0));
    let max_drawdown = value.get("max_drawdown").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let sharpe = value.get("sharpe_ratio").and_then(|v| v.as_f64());
    let summary = value.get("summary").and_then(|v| v.as_str()).unwrap_or("").to_string();
    // Buy-and-hold comparison. strategy_replay carries a per-path B&H
    // distribution; both modes carry the historical hold reference.
    let bh_ref_return = value.get("bh_reference_return_pct").and_then(|v| v.as_f64());
    let bh_median = value.get("bh_median_ending").and_then(|v| v.as_f64());
    let bh_p05 = value.get("bh_p05_ending").and_then(|v| v.as_f64());
    let bh_p95 = value.get("bh_p95_ending").and_then(|v| v.as_f64());
    let bh_profit_prob = value.get("bh_profit_probability").and_then(|v| v.as_f64());
    let strategy_beats_hold = value.get("strategy_beats_hold_pct").and_then(|v| v.as_f64());
    let is_replay = engine_mode == "strategy_replay";
    let buckets: Vec<(f64, f64, u64)> = value
        .get("outcome_histogram")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|b| {
                    let s = b.get("start").and_then(|v| v.as_f64())?;
                    let e = b.get("end").and_then(|v| v.as_f64())?;
                    let c = b.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                    Some((s, e, c))
                })
                .collect()
        })
        .unwrap_or_default();
    let max_count = buckets.iter().map(|(_, _, c)| *c).max().unwrap_or(1).max(1);

    let pl = final_balance_avg - initial_balance;
    let headline_class = format!("bot-form-result-card__headline {}", pl_class(pl));
    // Horizon + monthly expected return derived from MC inputs. Use the real
    // elapsed `horizon_days` (steps × days_per_step) — NOT the raw step count,
    // which is timeframe dependent (8760 1h-steps is 365 days, not 8760).
    let horizon_days = value
        .get("horizon_days")
        .and_then(|v| v.as_f64())
        // Back-compat: older stored runs only have `horizon_steps` (and it was
        // effectively a daily step count in that era).
        .or_else(|| value.get("horizon_steps").and_then(|v| v.as_f64()))
        .unwrap_or(0.0);
    let horizon_months = (horizon_days / 30.4).max(1.0 / 30.0);
    let mc_monthly_return = if final_balance_avg > 0.0 && initial_balance > 0.0 && horizon_months > 0.0 {
        ((final_balance_avg / initial_balance).powf(1.0 / horizon_months) - 1.0) * 100.0
    } else {
        0.0
    };
    let horizon_label = if horizon_days > 0.0 {
        let years = horizon_days / 365.25;
        if years >= 1.0 {
            format!("{} simulated paths · {:.1}-year horizon · ${:.0} starting balance", iterations, years, initial_balance)
        } else {
            format!("{} simulated paths · {:.0}-day horizon · ${:.0} starting balance", iterations, horizon_days, initial_balance)
        }
    } else {
        format!("{} simulated paths · ${:.0} starting balance", iterations, initial_balance)
    };

    rsx! {
        div { class: "bot-form-result-card is-mc",
            div { class: "bot-form-result-card__head",
                div { class: "bot-form-result-card__head-left",
                    div { class: "bot-form-result-card__badges",
                        span { class: "bot-form-result-card__badge montecarlo", "Monte Carlo" }
                        if preview {
                            span { class: "bot-form-result-card__badge preview", "Preview" }
                        }
                    }
                    div { class: "bot-form-result-card__title", "{name}" }
                    div { class: "bot-form-result-card__sub", "{horizon_label}" }
                }
            }
            div { class: "bot-form-result-card__hero",
                div { class: "{headline_class}",
                    "Avg final {money(final_balance_avg)} (from {money(initial_balance)})"
                }
                if horizon_months >= 1.0 && mc_monthly_return.abs() > 0.001 {
                    div {
                        style: "color: #d3ccff; font-size: 0.9rem; font-weight: 700; margin-top: 0.35rem;",
                        "Expected {pct(mc_monthly_return)}/month across simulated paths"
                    }
                }
                if let Some(beats) = strategy_beats_hold {
                    div {
                        style: "margin-top: 0.4rem; font-size: 0.86rem; font-weight: 700;",
                        span {
                            style: if beats >= 0.5 { "color: #22c55e;" } else { "color: #ef4444;" },
                            "Strategy beat buy & hold in {pct_ratio(beats)} of paths"
                        }
                    }
                }
                if !summary.is_empty() {
                    div { class: "bot-form-result-card__hero-sub", "{summary}" }
                }
                if is_replay {
                    div {
                        style: "margin-top: 0.45rem; background: rgba(148,163,184,0.12); border-left: 3px solid rgba(148,163,184,0.6); padding: 0.45rem 0.65rem; color: #cbd5e1; font-size: 0.76rem; line-height: 1.4;",
                        "ℹ Strategy-replay runs your bot on randomly generated price paths with no trends, regimes, or mean-reversion. It's a stress test of how the strategy behaves on a structureless market — on a pure random walk no strategy can beat holding, so treat a loss here as 'no exploitable edge survives randomization', not a forecast."
                    }
                }
            }
            div { class: "bot-form-result-card__metrics",
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Iterations" }
                    div { class: "bot-form-result-card__metric-value", "{iterations}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Profit Probability" }
                    div { class: "bot-form-result-card__metric-value positive", "{pct_ratio(win_rate)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Loss Probability" }
                    div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(loss_rate)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Median (p50)" }
                    div { class: "bot-form-result-card__metric-value",
                        { p50.map(money).unwrap_or_else(|| "—".into()) }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "5%–95% range" }
                    div { class: "bot-form-result-card__metric-value",
                        {
                            match (p05, p95) {
                                (Some(a), Some(b)) => format!("{} to {}", money(a), money(b)),
                                _ => "—".to_string(),
                            }
                        }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Std Dev" }
                    div { class: "bot-form-result-card__metric-value", "{money(final_balance_std)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Worst Drawdown" }
                    div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(max_drawdown)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Sharpe Ratio" }
                    div { class: "bot-form-result-card__metric-value",
                        { sharpe.map(|s| format!("{s:.2}")).unwrap_or_else(|| "—".into()) }
                    }
                }
                if let Some(v) = var_95 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "VaR 95%" }
                        div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(v)}" }
                    }
                }
                if let Some(v) = cvar_95 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "CVaR 95% (avg loss in tail)" }
                        div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(v)}" }
                    }
                }
                if let Some(v) = var_99 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "VaR 99%" }
                        div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(v)}" }
                    }
                }
                if let Some(v) = cvar_99 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "CVaR 99%" }
                        div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(v)}" }
                    }
                }
                if let Some(d) = drawdown_p50 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Median Drawdown" }
                        div { class: "bot-form-result-card__metric-value", "{pct_ratio(d)}" }
                    }
                }
                if let Some(d) = drawdown_p95 {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "p95 Drawdown" }
                        div { class: "bot-form-result-card__metric-value negative", "{pct_ratio(d)}" }
                    }
                }
                if let (Some(lo), Some(hi)) = (final_min, final_max) {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Best / Worst Path" }
                        div { class: "bot-form-result-card__metric-value", "{money(lo)} / {money(hi)}" }
                    }
                }
                if fat_tails {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Engine" }
                        div { class: "bot-form-result-card__metric-value",
                            {
                                let df_str = student_t_df
                                    .map(|d| format!("{d:.0}"))
                                    .unwrap_or_else(|| "4".into());
                                match engine_mode.as_str() {
                                    "strategy_replay" => format!("Strategy replay on synthetic OHLC (Student-t df={df_str})"),
                                    "stochastic" => format!("Stochastic GBM market envelope (Student-t df={df_str})"),
                                    _ => format!("GBM · Student-t df={df_str}"),
                                }
                            }
                        }
                    }
                }
                if let Some(r) = bh_ref_return {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Buy & Hold (historical window)" }
                        div { class: "bot-form-result-card__metric-value", "{pct(r)}" }
                    }
                }
                if let Some(m) = bh_median {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "B&H median ending (same paths)" }
                        div { class: "bot-form-result-card__metric-value",
                            "{money(m)}"
                            { match (bh_p05, bh_p95) {
                                (Some(a), Some(b)) => format!(" ({} to {})", money(a), money(b)),
                                _ => String::new(),
                            } }
                        }
                    }
                }
                if let Some(bp) = bh_profit_prob {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "B&H profit probability" }
                        div { class: "bot-form-result-card__metric-value", "{pct_ratio(bp)}" }
                    }
                }
                if let Some(beats) = strategy_beats_hold {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Strategy beats hold" }
                        div {
                            class: if beats >= 0.5 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{pct_ratio(beats)} of paths"
                        }
                    }
                }
            }
            if !buckets.is_empty() {
                div { class: "bot-form-result-card__section-title", "Outcome Distribution" }
                div { class: "bot-form-result-card__section-sub",
                    "How {iterations} simulated paths ended. Bars below the dashed white line (your initial balance) are losses; bars above are profits."
                }
                div { class: "bot-form-result-card__chart",
                    {
                        render_mc_histogram_svg(
                            &buckets,
                            initial_balance,
                            p05, p50, p95,
                            max_count,
                        )
                    }
                }
                div { class: "bot-form-result-card__chart",
                    div { class: "bot-form-result-card__chart-title", "Percentile box plot" }
                    {
                        render_mc_box_summary_svg(initial_balance, p05, p25, p50, p75, p95)
                    }
                }
            }
        }
    }
}

pub fn render_walk_forward_result_card(value: &Value) -> Element {
    let symbol = value.get("symbol").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let timeframe = value.get("timeframe").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let n_segments = value.get("n_segments").and_then(|v| v.as_u64()).unwrap_or(0);
    let positive_periods = value.get("positive_periods").and_then(|v| v.as_u64()).unwrap_or(0);
    let total_periods = value.get("total_periods").and_then(|v| v.as_u64()).unwrap_or(n_segments);
    let positive_pct = value.get("positive_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mean_return = value.get("mean_return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let worst_return = value.get("worst_return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let best_return = value.get("best_return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let worst_dd = value.get("worst_drawdown_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mean_sharpe = value.get("mean_sharpe").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let robustness = value.get("robustness_score").and_then(|v| v.as_f64()).unwrap_or(0.0);
    // Buy-and-hold aggregates (backend may omit on legacy rows).
    let mean_bh_return = value.get("mean_buy_hold_return_pct").and_then(|v| v.as_f64());
    let mean_alpha = value.get("mean_alpha_pct").and_then(|v| v.as_f64());
    let segments_beating_hold = value.get("segments_beating_hold").and_then(|v| v.as_u64());
    let summary = value.get("summary").and_then(|v| v.as_str()).unwrap_or("").to_string();
    // Honest, plain-language verdict computed by the backend from the same
    // out-of-sample evidence. Shown first so a beginner reads the conclusion
    // before the numbers.
    let verdict = value.get("verdict").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let verdict_detail = value
        .get("verdict_detail")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let verdict_color = match verdict.as_str() {
        "Validated" => "#22c55e",
        "Promising" => "#eab308",
        "Likely no edge" => "#ef4444",
        _ => "#94a3b8",
    };
    let segments = value
        .get("segments")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    // Formal statistical evidence block (bootstrap p-value on segment alpha +
    // probabilistic Sharpe). Backend includes an honest low-power note for
    // small segment counts — shown verbatim.
    let significance = value.get("significance");
    let sig_p_value = significance
        .and_then(|s| s.get("alpha_bootstrap_p_value"))
        .and_then(|v| v.as_f64());
    let sig_psr_pct = significance
        .and_then(|s| s.get("probabilistic_sharpe"))
        .and_then(|v| v.as_f64())
        .map(|p| p * 100.0);
    let sig_note = significance
        .and_then(|s| s.get("note"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let robustness_class = if robustness >= 70.0 {
        "positive"
    } else if robustness >= 50.0 {
        "neutral"
    } else {
        "negative"
    };
    let robustness_label = if robustness >= 70.0 {
        "Robust"
    } else if robustness >= 50.0 {
        "Marginal"
    } else {
        "Fragile"
    };

    rsx! {
        div { class: "bot-form-result-card is-wf",
            div { class: "bot-form-result-card__head",
                div { class: "bot-form-result-card__head-left",
                    div { class: "bot-form-result-card__badges",
                        span { class: "bot-form-result-card__badge backtest", "Robustness Test" }
                        span { class: "bot-form-result-card__badge preview", "Walk-forward" }
                    }
                    div { class: "bot-form-result-card__title", "{symbol} {timeframe}" }
                    div { class: "bot-form-result-card__sub",
                        "Same bot config evaluated on {n_segments} contiguous time slices. Edge is robust when most slices remain profitable."
                    }
                }
            }
            div { class: "bot-form-result-card__hero",
                if !verdict.is_empty() {
                    div { style: "margin-bottom: 0.6rem;",
                        span {
                            style: "display: inline-flex; align-items: center; padding: 0.28rem 0.7rem; border-radius: 999px; font-size: 0.74rem; font-weight: 800; letter-spacing: 0.05em; text-transform: uppercase; color: {verdict_color}; border: 1px solid {verdict_color}55; background: {verdict_color}1a;",
                            "{verdict}"
                        }
                        if !verdict_detail.is_empty() {
                            div {
                                style: "margin-top: 0.4rem; color: var(--text-muted); font-size: 0.86rem; line-height: 1.5;",
                                "{verdict_detail}"
                            }
                        }
                        if !sig_note.is_empty() {
                            div {
                                style: "margin-top: 0.35rem; color: var(--text-muted); font-size: 0.78rem; line-height: 1.45; font-style: italic;",
                                "{sig_note}"
                            }
                        }
                    }
                }
                div {
                    class: "bot-form-result-card__headline {robustness_class}",
                    "Robustness {robustness:.0}/100 · {robustness_label}"
                }
                div {
                    style: "color: #d3ccff; font-size: 0.9rem; font-weight: 700; margin-top: 0.35rem;",
                    "{positive_periods}/{total_periods} segments profitable ({positive_pct:.0}%)"
                }
                if let Some(beat) = segments_beating_hold {
                    div {
                        style: "margin-top: 0.3rem; font-size: 0.86rem; font-weight: 700;",
                        span {
                            style: if beat * 2 >= total_periods.max(1) { "color: #22c55e;" } else { "color: #ef4444;" },
                            "Beat buy & hold in {beat}/{total_periods} segments"
                        }
                        { mean_alpha.map(|a| format!(" · mean alpha {}", pct(a))).unwrap_or_default() }
                    }
                }
                if !summary.is_empty() {
                    div { class: "bot-form-result-card__hero-sub", "{summary}" }
                }
            }
            div { class: "bot-form-result-card__metrics",
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Mean segment return" }
                    div { class: "bot-form-result-card__metric-value", "{pct(mean_return)}" }
                }
                if let Some(bh) = mean_bh_return {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Mean buy & hold" }
                        div { class: "bot-form-result-card__metric-value", "{pct(bh)}" }
                    }
                }
                if let Some(a) = mean_alpha {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Mean alpha vs hold" }
                        div {
                            class: if a >= 0.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value negative" },
                            "{pct(a)}"
                        }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Worst segment" }
                    div { class: "bot-form-result-card__metric-value negative", "{pct(worst_return)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Best segment" }
                    div { class: "bot-form-result-card__metric-value positive", "{pct(best_return)}" }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Worst drawdown" }
                    div { class: "bot-form-result-card__metric-value negative", "{worst_dd:.2}%" }
                }
                if let Some(p) = sig_p_value {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Alpha p-value (bootstrap)" }
                        div {
                            class: if p < 0.05 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value neutral" },
                            { if p < 0.001 { "< 0.001".to_string() } else { format!("{p:.3}") } }
                        }
                    }
                }
                if let Some(psr) = sig_psr_pct {
                    div { class: "bot-form-result-card__metric",
                        div { class: "bot-form-result-card__metric-label", "Probabilistic Sharpe" }
                        div {
                            class: if psr >= 95.0 { "bot-form-result-card__metric-value positive" } else { "bot-form-result-card__metric-value neutral" },
                            "{psr:.0}%"
                        }
                    }
                }
                div { class: "bot-form-result-card__metric",
                    div { class: "bot-form-result-card__metric-label", "Mean Sharpe" }
                    div { class: "bot-form-result-card__metric-value", "{mean_sharpe:.2}" }
                }
            }
            if !segments.is_empty() {
                div { class: "bot-form-result-card__section-title", "Per-segment results" }
                div { class: "bot-form-result-card__section-sub",
                    "Each row is one contiguous slice of history. Consistency across rows is what matters — a single big winner can hide a brittle strategy."
                }
                table { class: "bot-form-result-card__table",
                    style: "width: 100%; border-collapse: collapse; font-size: 0.85rem; margin-top: 0.5rem;",
                    thead {
                        tr {
                            th { style: "text-align: left; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Segment" }
                            th { style: "text-align: left; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Window" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Return" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Buy & Hold" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Alpha" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Max DD" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Sharpe" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "W / L" }
                            th { style: "text-align: right; padding: 0.35rem 0.5rem; color: var(--text-muted);", "Trades" }
                        }
                    }
                    tbody {
                        for seg in segments.iter() {
                            {
                                let idx = seg.get("segment_index").and_then(|v| v.as_u64()).unwrap_or(0);
                                let ret = seg.get("return_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let bh = seg.get("buy_hold_return_pct").and_then(|v| v.as_f64());
                                let alpha = seg.get("alpha_vs_hold_pct").and_then(|v| v.as_f64())
                                    .or_else(|| bh.map(|b| ret - b));
                                let dd = seg.get("max_drawdown").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let sh = seg.get("sharpe_ratio").and_then(|v| v.as_f64());
                                let tr_count = seg.get("total_trades").and_then(|v| v.as_u64()).unwrap_or(0);
                                let wins = seg.get("winning_trades").and_then(|v| v.as_u64());
                                let losses = seg.get("losing_trades").and_then(|v| v.as_u64());
                                let start_d = seg.get("start_date").and_then(|v| v.as_str()).unwrap_or("");
                                let end_d = seg.get("end_date").and_then(|v| v.as_str()).unwrap_or("");
                                let window = if start_d.is_empty() && end_d.is_empty() {
                                    "—".to_string()
                                } else {
                                    format!("{start_d} → {end_d}")
                                };
                                let ret_cls = pl_class(ret);
                                let alpha_cls = alpha.map(pl_class).unwrap_or("");
                                let sh_str = sh.map(|s| format!("{:.2}", s)).unwrap_or_else(|| "—".into());
                                let bh_str = bh.map(pct).unwrap_or_else(|| "—".into());
                                let alpha_str = alpha.map(pct).unwrap_or_else(|| "—".into());
                                let wl_str = match (wins, losses) {
                                    (Some(w), Some(l)) => format!("{w}/{l}"),
                                    _ => "—".to_string(),
                                };
                                rsx! {
                                    tr {
                                        td { style: "padding: 0.3rem 0.5rem;", "#{idx + 1}" }
                                        td { style: "padding: 0.3rem 0.5rem; color: var(--text-muted); font-size: 0.78rem; white-space: nowrap;", "{window}" }
                                        td { class: "{ret_cls}", style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{pct(ret)}" }
                                        td { style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums; color: var(--text-muted);", "{bh_str}" }
                                        td { class: "{alpha_cls}", style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{alpha_str}" }
                                        td { style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{dd:.2}%" }
                                        td { style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{sh_str}" }
                                        td { style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{wl_str}" }
                                        td { style: "text-align: right; padding: 0.3rem 0.5rem; font-variant-numeric: tabular-nums;", "{tr_count}" }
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

// ── SVG: monte-carlo histogram with reference lines ────────────────────
//
// Produces a vertical-bar histogram (one bar per backend bucket) with:
//   - red fill for buckets that ended below initial balance, green for above
//   - dashed vertical line at the initial balance ("break-even")
//   - solid vertical line at the median (p50)
//   - faint shaded band between p05 and p95
//   - x-axis ticks at min, initial, median, max (whichever are unique)
//   - y-axis count tick at the tallest bar
fn render_mc_histogram_svg(
    buckets: &[(f64, f64, u64)],
    initial: f64,
    p05: Option<f64>,
    p50: Option<f64>,
    p95: Option<f64>,
    max_count: u64,
) -> Element {
    if buckets.is_empty() {
        return rsx! { div {} };
    }
    let view_w: f64 = 800.0;
    let view_h: f64 = 280.0;
    let pad_l: f64 = 56.0;
    let pad_r: f64 = 16.0;
    let pad_t: f64 = 18.0;
    let pad_b: f64 = 36.0;
    let plot_w = view_w - pad_l - pad_r;
    let plot_h = view_h - pad_t - pad_b;
    let x_min = buckets.first().map(|b| b.0).unwrap_or(0.0);
    let x_max = buckets
        .last()
        .map(|b| b.1)
        .unwrap_or(initial)
        .max(initial.max(p95.unwrap_or(initial)));
    let x_min = x_min.min(initial.min(p05.unwrap_or(initial)));
    let span = (x_max - x_min).max(1e-9);
    let map_x = move |v: f64| pad_l + ((v - x_min) / span) * plot_w;
    let map_y = move |count: u64| {
        let frac = count as f64 / max_count.max(1) as f64;
        pad_t + plot_h * (1.0 - frac)
    };

    // Coloring: bars whose midpoint is at or above initial → green, else red.
    let bar_color = |start: f64, end: f64| -> &'static str {
        let mid = (start + end) / 2.0;
        if mid >= initial { "#22c55e" } else { "#ef4444" }
    };

    let band_left = p05.map(map_x);
    let band_right = p95.map(map_x);

    rsx! {
        svg {
            width: "100%",
            height: format!("{view_h}px"),
            view_box: format!("0 0 {view_w} {view_h}"),
            style: "display: block; margin-top: 0.5rem; border-radius: 10px; background: rgba(15,23,42,0.55); border: 1px solid rgba(148,163,184,0.10);",

            // p05–p95 shaded band
            if let (Some(lx), Some(rx)) = (band_left, band_right) {
                rect {
                    x: lx, y: pad_t,
                    width: (rx - lx).max(0.0),
                    height: plot_h,
                    fill: "rgba(148,163,184,0.08)",
                }
            }

            // Y-axis baseline
            line {
                x1: pad_l, y1: pad_t + plot_h,
                x2: view_w - pad_r, y2: pad_t + plot_h,
                stroke: "rgba(148,163,184,0.30)",
                stroke_width: "1",
            }
            // Y-axis tick (max count)
            line {
                x1: pad_l - 4.0, y1: pad_t,
                x2: pad_l, y2: pad_t,
                stroke: "rgba(148,163,184,0.35)",
                stroke_width: "1",
            }
            text {
                x: pad_l - 8.0, y: pad_t + 4.0,
                fill: "rgba(203,213,225,0.78)",
                "text-anchor": "end",
                "font-size": "10px",
                "font-family": "'IBM Plex Mono', monospace",
                "{max_count}"
            }
            text {
                x: pad_l - 8.0, y: pad_t + plot_h + 4.0,
                fill: "rgba(203,213,225,0.78)",
                "text-anchor": "end",
                "font-size": "10px",
                "font-family": "'IBM Plex Mono', monospace",
                "0"
            }

            // Bars
            for (start, end, count) in buckets.iter().copied() {
                {
                    let x1 = map_x(start);
                    let x2 = map_x(end);
                    let w = (x2 - x1 - 1.5).max(1.0);
                    let y = map_y(count);
                    let h = (pad_t + plot_h - y).max(0.0);
                    let color = bar_color(start, end);
                    rsx! {
                        rect {
                            x: x1 + 0.75, y: y,
                            width: w, height: h,
                            fill: color,
                            "fill-opacity": "0.78",
                            rx: "1.5", ry: "1.5",
                        }
                    }
                }
            }

            // Initial balance reference (dashed white)
            line {
                x1: map_x(initial), y1: pad_t,
                x2: map_x(initial), y2: pad_t + plot_h,
                stroke: "rgba(248,250,252,0.85)",
                stroke_width: "1.4",
                stroke_dasharray: "4 4",
            }
            text {
                x: map_x(initial), y: pad_t - 6.0,
                fill: "rgba(248,250,252,0.85)",
                "text-anchor": "middle",
                "font-size": "10px",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("initial {:.0}", initial)}
            }

            // Median line (solid cyan)
            if let Some(median) = p50 {
                line {
                    x1: map_x(median), y1: pad_t,
                    x2: map_x(median), y2: pad_t + plot_h,
                    stroke: "#4dd0e1",
                    stroke_width: "1.5",
                }
                text {
                    x: map_x(median), y: pad_t + plot_h + 28.0,
                    fill: "#4dd0e1",
                    "text-anchor": "middle",
                    "font-size": "10px",
                    "font-family": "'IBM Plex Mono', monospace",
                    {format!("median {:.0}", median)}
                }
            }

            // X-axis end labels
            text {
                x: pad_l, y: pad_t + plot_h + 14.0,
                fill: "rgba(203,213,225,0.78)",
                "text-anchor": "start",
                "font-size": "10px",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("{:.0}", x_min)}
            }
            text {
                x: view_w - pad_r, y: pad_t + plot_h + 14.0,
                fill: "rgba(203,213,225,0.78)",
                "text-anchor": "end",
                "font-size": "10px",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("{:.0}", x_max)}
            }
            // Legend
            rect { x: pad_l, y: view_h - 14.0, width: "10", height: "10", fill: "#22c55e", "fill-opacity": "0.78", rx: "1", ry: "1" }
            text { x: pad_l + 14.0, y: view_h - 5.0, fill: "rgba(203,213,225,0.85)", "font-size": "10px", "Profitable" }
            rect { x: pad_l + 88.0, y: view_h - 14.0, width: "10", height: "10", fill: "#ef4444", "fill-opacity": "0.78", rx: "1", ry: "1" }
            text { x: pad_l + 102.0, y: view_h - 5.0, fill: "rgba(203,213,225,0.85)", "font-size": "10px", "Loss" }
        }
    }
}

// Mini box-and-whisker that summarises the percentile distribution under the
// histogram. Helps the user see the spread at a glance even when the histogram
// has only a few buckets.
fn render_mc_box_summary_svg(
    initial: f64,
    p05: Option<f64>,
    p25: Option<f64>,
    p50: Option<f64>,
    p75: Option<f64>,
    p95: Option<f64>,
) -> Element {
    let (lo, hi) = match (p05, p95) {
        (Some(a), Some(b)) => (a.min(initial), b.max(initial)),
        _ => return rsx! { div {} },
    };
    let view_w: f64 = 800.0;
    let view_h: f64 = 70.0;
    let pad_l: f64 = 56.0;
    let pad_r: f64 = 16.0;
    let plot_w = view_w - pad_l - pad_r;
    let span = (hi - lo).max(1e-9);
    let map_x = move |v: f64| pad_l + ((v - lo) / span) * plot_w;
    let mid_y = view_h * 0.55;

    rsx! {
        svg {
            width: "100%",
            height: format!("{view_h}px"),
            view_box: format!("0 0 {view_w} {view_h}"),
            style: "display: block; margin-top: 0.4rem;",
            // baseline whisker p05–p95
            line {
                x1: map_x(p05.unwrap_or(lo)), y1: mid_y,
                x2: map_x(p95.unwrap_or(hi)), y2: mid_y,
                stroke: "rgba(148,163,184,0.6)",
                stroke_width: "1.5",
            }
            // box p25–p75
            if let (Some(a), Some(b)) = (p25, p75) {
                rect {
                    x: map_x(a), y: mid_y - 12.0,
                    width: (map_x(b) - map_x(a)).max(2.0),
                    height: "24",
                    fill: "rgba(77,208,225,0.18)",
                    stroke: "#4dd0e1",
                    stroke_width: "1",
                    rx: "3", ry: "3",
                }
            }
            // median tick
            if let Some(m) = p50 {
                line {
                    x1: map_x(m), y1: mid_y - 14.0,
                    x2: map_x(m), y2: mid_y + 14.0,
                    stroke: "#f8fafc",
                    stroke_width: "2",
                }
            }
            // initial balance marker
            line {
                x1: map_x(initial), y1: mid_y - 18.0,
                x2: map_x(initial), y2: mid_y + 18.0,
                stroke: "rgba(248,250,252,0.7)",
                stroke_width: "1",
                stroke_dasharray: "3 3",
            }
            // labels
            for (label, value, color) in [
                ("p05", p05, "rgba(203,213,225,0.78)"),
                ("p25", p25, "#4dd0e1"),
                ("p50", p50, "#f8fafc"),
                ("p75", p75, "#4dd0e1"),
                ("p95", p95, "rgba(203,213,225,0.78)"),
            ] {
                if let Some(v) = value {
                    text {
                        x: map_x(v), y: mid_y + 32.0,
                        fill: "{color}",
                        "text-anchor": "middle",
                        "font-size": "9px",
                        "font-family": "'IBM Plex Mono', monospace",
                        {format!("{label} {v:.0}")}
                    }
                }
            }
            text {
                x: map_x(initial), y: mid_y - 22.0,
                fill: "rgba(248,250,252,0.85)",
                "text-anchor": "middle",
                "font-size": "9px",
                "font-family": "'IBM Plex Mono', monospace",
                "initial"
            }
        }
    }
}

// ── SVG: backtest visualisation ──────────────────────────────────────────
//
// One panel with three stacked rows:
//   1. Balance change (initial → final) as two side-by-side bars
//   2. Win/Loss split as a stacked horizontal bar
//   3. Drawdown gauge (% of equity lost from peak)
fn render_backtest_visualization_svg(
    initial: f64,
    final_b: f64,
    winning: u64,
    losing: u64,
    max_drawdown: f64,
) -> Element {
    let view_w: f64 = 800.0;
    let view_h: f64 = 220.0;
    let pad_l: f64 = 110.0;
    let pad_r: f64 = 20.0;
    let bar_max = view_w - pad_l - pad_r;
    let scale = initial.max(final_b).max(1e-9);
    let init_w = (initial / scale) * bar_max;
    let final_w = (final_b / scale) * bar_max;
    let final_color = if final_b >= initial { "#22c55e" } else { "#ef4444" };

    let total = (winning + losing).max(1);
    let win_frac = winning as f64 / total as f64;
    let win_w = bar_max * win_frac;
    let loss_w = bar_max - win_w;

    let dd_w = (max_drawdown.clamp(0.0, 1.0)) * bar_max;

    rsx! {
        svg {
            width: "100%",
            height: format!("{view_h}px"),
            view_box: format!("0 0 {view_w} {view_h}"),
            style: "display: block; margin-top: 0.5rem; border-radius: 10px; background: rgba(15,23,42,0.55); border: 1px solid rgba(148,163,184,0.10); padding: 0;",

            // Row 1 — initial bar
            text { x: pad_l - 10.0, y: 32.0, fill: "rgba(203,213,225,0.78)", "text-anchor": "end", "font-size": "11px", "Initial" }
            rect { x: pad_l, y: 18.0, width: init_w, height: "20", fill: "rgba(148,163,184,0.55)", rx: "3", ry: "3" }
            text { x: pad_l + init_w + 8.0, y: 32.0, fill: "#f8fafc", "font-size": "11px", "font-family": "'IBM Plex Mono', monospace", {format!("{initial:.2}")} }

            // Row 2 — final bar
            text { x: pad_l - 10.0, y: 60.0, fill: "rgba(203,213,225,0.78)", "text-anchor": "end", "font-size": "11px", "Final" }
            rect { x: pad_l, y: 46.0, width: final_w, height: "20", fill: final_color, "fill-opacity": "0.85", rx: "3", ry: "3" }
            text { x: pad_l + final_w + 8.0, y: 60.0, fill: "#f8fafc", "font-size": "11px", "font-family": "'IBM Plex Mono', monospace", {format!("{final_b:.2}")} }

            // Divider
            line { x1: pad_l, y1: 80.0, x2: view_w - pad_r, y2: 80.0, stroke: "rgba(148,163,184,0.18)", stroke_width: "1" }

            // Row 3 — wins / losses stacked bar
            text { x: pad_l - 10.0, y: 110.0, fill: "rgba(203,213,225,0.78)", "text-anchor": "end", "font-size": "11px", "Trades" }
            rect { x: pad_l, y: 96.0, width: win_w, height: "20", fill: "#22c55e", "fill-opacity": "0.85", rx: "3", ry: "3" }
            rect { x: pad_l + win_w, y: 96.0, width: loss_w, height: "20", fill: "#ef4444", "fill-opacity": "0.85", rx: "3", ry: "3" }
            text {
                x: pad_l + win_w / 2.0, y: 110.0,
                fill: "#04161b",
                "text-anchor": "middle",
                "font-size": "11px",
                "font-weight": "700",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("{winning} wins")}
            }
            text {
                x: pad_l + win_w + loss_w / 2.0, y: 110.0,
                fill: "#04161b",
                "text-anchor": "middle",
                "font-size": "11px",
                "font-weight": "700",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("{losing} losses")}
            }

            // Divider
            line { x1: pad_l, y1: 130.0, x2: view_w - pad_r, y2: 130.0, stroke: "rgba(148,163,184,0.18)", stroke_width: "1" }

            // Row 4 — drawdown gauge
            text { x: pad_l - 10.0, y: 162.0, fill: "rgba(203,213,225,0.78)", "text-anchor": "end", "font-size": "11px", "Drawdown" }
            rect { x: pad_l, y: 148.0, width: bar_max, height: "20", fill: "rgba(148,163,184,0.18)", rx: "3", ry: "3" }
            rect { x: pad_l, y: 148.0, width: dd_w, height: "20", fill: "#ef4444", "fill-opacity": "0.85", rx: "3", ry: "3" }
            text {
                x: pad_l + dd_w + 8.0, y: 162.0,
                fill: "#f8fafc",
                "font-size": "11px",
                "font-family": "'IBM Plex Mono', monospace",
                {format!("{:.1}% peak-to-trough", max_drawdown * 100.0)}
            }

            // Caption
            text { x: pad_l, y: 200.0, fill: "rgba(203,213,225,0.62)", "font-size": "10px",
                "Bars show the strategy's account balance change, trade outcomes, and the deepest drop from any peak."
            }
        }
    }
}

// Full-payload presets for the Raw JSON editor. Mirror the in-form Style
// presets at Balanced risk so power users can paste a known-good config
// without rebuilding it field-by-field. The `indicator_config` block uses
// the flat schema the server actually parses (see IndicatorConfig in
// trading_bot.rs); nested helpers like `rsi: { period }` are silently
// dropped by serde.
fn advanced_trend_payload() -> String {
    // DOGEUSDT trend follow — out-of-sample validated (scripts/honest_seed_search.py). Walk-forward ROBUST 2/3 holdout periods positive. Full ~4.25y backtest: +63.24% / 11.33% max DD / Sharpe 1.10. MC 1y: 68.9% profit probability. Always-on (no regime filter) — exactly the config that was validated.
    r#"{
  "symbol": "DOGEUSDT",
  "timeframe": "1h",
  "data_timeframe": "5m",
  "max_candles": 17520,
  "bot": {
    "name": "DOGEUSDT trend-follow",
    "broker": "binance_spot",
    "watchlist": ["DOGEUSDT"],
    "only_best_signal": false,
    "is_minimal": false,
    "simulation_mode": true,
    "sensitivity_buy": 0.4043,
    "sensitivity_sell": 1.2177,
    "threshold": 0.3379,
    "quantity": 1000.0,
    "position_sizing_mode": "fixed_quantity",
    "balance_allocation_pct": null,
    "risk_per_trade_pct": null,
    "stop_loss_partial": 0.0,
    "stop_loss_lower_half_average": 0.0,
    "stop_loss_last": 0.0,
    "stop_loss_trailing_start": 0.0,
    "stop_loss_trailing_end": 0.0,
    "take_profit_partial": 0.0,
    "take_profit_lower_half_average": 0.0,
    "take_profit_last": 0.0,
    "take_profit_trailing_start": 0.0,
    "take_profit_trailing_end": 0.0,
    "ema_short_period": 37,
    "ema_long_period": 111,
    "bollinger_period": 26,
    "signal_period": 39,
    "tenkan_period": 8,
    "kijun_period": 20,
    "senkou_span_b_period": 63,
    "chikou_span_period": 60,
    "ema_exponent": 1.159,
    "bollinger_exponent": 1.2138,
    "macd_exponent": 1.8331,
    "rsi_exponent": 1.6531,
    "vwap_exponent": 1.7847,
    "ichimoku_exponent": 1.1479,
    "selling_exponent": 3.1354,
    "indicator_config": {
      "strategy_mode": "trend_follow",
      "buying_exponent": 0.6331,
      "adx_filter_max": 52.9547,
      "regime_adx_threshold": 15.5148,
      "rsi_period": 14,
      "macd_fast": 37,
      "macd_slow": 111,
      "macd_signal": 39,
      "adx_period": 14,
      "bollinger_stddev": 2.0
    }
  },
  "backtest": {
    "initial_balance": 10000.0,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "initial_balance": 10000.0,
    "iterations": 1000,
    "horizon_steps": 8760,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0,
    "trades_per_step": 0.05
  }
}"#
    .to_string()
}

fn advanced_swing_payload() -> String {
    // SOLUSDT adaptive — out-of-sample validated (scripts/honest_seed_search.py). Walk-forward MARGINAL 2/3 holdout periods positive. Full ~4.25y backtest: +30.66% / 6.03% max DD / Sharpe 1.12. MC 1y: 59.1% profit probability. Always-on (no regime filter) — exactly the config that was validated.
    r#"{
  "symbol": "SOLUSDT",
  "timeframe": "1h",
  "data_timeframe": "5m",
  "max_candles": 17520,
  "bot": {
    "name": "SOLUSDT adaptive",
    "broker": "binance_spot",
    "watchlist": ["SOLUSDT"],
    "only_best_signal": false,
    "is_minimal": false,
    "simulation_mode": true,
    "sensitivity_buy": 0.5895,
    "sensitivity_sell": 0.8942,
    "threshold": 0.6271,
    "quantity": 2.0,
    "position_sizing_mode": "fixed_quantity",
    "balance_allocation_pct": null,
    "risk_per_trade_pct": null,
    "stop_loss_partial": 0.0,
    "stop_loss_lower_half_average": 0.0,
    "stop_loss_last": 0.0,
    "stop_loss_trailing_start": 0.0,
    "stop_loss_trailing_end": 0.0,
    "take_profit_partial": 0.0,
    "take_profit_lower_half_average": 0.0,
    "take_profit_last": 0.0,
    "take_profit_trailing_start": 0.0,
    "take_profit_trailing_end": 0.0,
    "ema_short_period": 9,
    "ema_long_period": 113,
    "bollinger_period": 18,
    "signal_period": 8,
    "tenkan_period": 13,
    "kijun_period": 35,
    "senkou_span_b_period": 44,
    "chikou_span_period": 60,
    "ema_exponent": 1.094,
    "bollinger_exponent": 1.7888,
    "macd_exponent": 1.0723,
    "rsi_exponent": 1.1764,
    "vwap_exponent": 1.0469,
    "ichimoku_exponent": 1.4296,
    "selling_exponent": 1.7826,
    "indicator_config": {
      "strategy_mode": "adaptive",
      "buying_exponent": 2.3694,
      "regime_adx_threshold": 21.6931,
      "rsi_period": 14,
      "macd_fast": 9,
      "macd_slow": 113,
      "macd_signal": 8,
      "adx_period": 14,
      "bollinger_stddev": 2.0
    }
  },
  "backtest": {
    "initial_balance": 10000.0,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "initial_balance": 10000.0,
    "iterations": 1000,
    "horizon_steps": 8760,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0,
    "trades_per_step": 0.05
  }
}"#
    .to_string()
}

fn advanced_scalping_payload() -> String {
    // LINKUSDT trend follow — out-of-sample validated (scripts/honest_seed_search.py). Walk-forward MARGINAL 2/3 holdout periods positive. Full ~4.25y backtest: +94.28% / 23.71% max DD / Sharpe 0.80. MC 1y: 76.3% profit probability. Always-on (no regime filter) — exactly the config that was validated.
    r#"{
  "symbol": "LINKUSDT",
  "timeframe": "1h",
  "data_timeframe": "5m",
  "max_candles": 17520,
  "bot": {
    "name": "LINKUSDT trend-follow",
    "broker": "binance_spot",
    "watchlist": ["LINKUSDT"],
    "only_best_signal": false,
    "is_minimal": false,
    "simulation_mode": true,
    "sensitivity_buy": 0.69,
    "sensitivity_sell": 1.0316,
    "threshold": 0.6387,
    "quantity": 34.0,
    "position_sizing_mode": "fixed_quantity",
    "balance_allocation_pct": null,
    "risk_per_trade_pct": null,
    "stop_loss_partial": 0.0,
    "stop_loss_lower_half_average": 0.0,
    "stop_loss_last": 0.0,
    "stop_loss_trailing_start": 0.0,
    "stop_loss_trailing_end": 0.0,
    "take_profit_partial": 0.0,
    "take_profit_lower_half_average": 0.0,
    "take_profit_last": 0.0,
    "take_profit_trailing_start": 0.0,
    "take_profit_trailing_end": 0.0,
    "ema_short_period": 13,
    "ema_long_period": 128,
    "bollinger_period": 28,
    "signal_period": 36,
    "tenkan_period": 8,
    "kijun_period": 37,
    "senkou_span_b_period": 54,
    "chikou_span_period": 60,
    "ema_exponent": 2.2028,
    "bollinger_exponent": 1.0709,
    "macd_exponent": 1.1463,
    "rsi_exponent": 1.3565,
    "vwap_exponent": 1.1059,
    "ichimoku_exponent": 1.8694,
    "selling_exponent": 4.4896,
    "indicator_config": {
      "strategy_mode": "trend_follow",
      "buying_exponent": 1.1691,
      "regime_adx_threshold": 23.8566,
      "rsi_period": 14,
      "macd_fast": 13,
      "macd_slow": 128,
      "macd_signal": 36,
      "adx_period": 14,
      "bollinger_stddev": 2.0
    }
  },
  "backtest": {
    "initial_balance": 10000.0,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "initial_balance": 10000.0,
    "iterations": 1000,
    "horizon_steps": 8760,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0,
    "trades_per_step": 0.05
  }
}"#
    .to_string()
}

fn advanced_example_payload() -> String {
    // AVAXUSDT mean reversion — out-of-sample validated (scripts/honest_seed_search.py). Walk-forward MARGINAL 2/3 holdout periods positive. Full ~4.25y backtest: +21.41% / 6.80% max DD / Sharpe 0.75. MC 1y: 55.9% profit probability. Always-on (no regime filter) — exactly the config that was validated.
    r#"{
  "symbol": "AVAXUSDT",
  "timeframe": "1h",
  "data_timeframe": "5m",
  "max_candles": 17520,
  "bot": {
    "name": "AVAXUSDT mean-reversion",
    "broker": "binance_spot",
    "watchlist": ["AVAXUSDT"],
    "only_best_signal": false,
    "is_minimal": false,
    "simulation_mode": true,
    "sensitivity_buy": 0.5352,
    "sensitivity_sell": 1.6945,
    "threshold": 0.5596,
    "quantity": 33.0,
    "position_sizing_mode": "fixed_quantity",
    "balance_allocation_pct": null,
    "risk_per_trade_pct": null,
    "stop_loss_partial": 0.0,
    "stop_loss_lower_half_average": 0.0,
    "stop_loss_last": 0.0,
    "stop_loss_trailing_start": 0.0,
    "stop_loss_trailing_end": 0.0,
    "take_profit_partial": 0.0,
    "take_profit_lower_half_average": 0.0,
    "take_profit_last": 0.0,
    "take_profit_trailing_start": 0.0,
    "take_profit_trailing_end": 0.0,
    "ema_short_period": 37,
    "ema_long_period": 86,
    "bollinger_period": 17,
    "signal_period": 9,
    "tenkan_period": 12,
    "kijun_period": 21,
    "senkou_span_b_period": 40,
    "chikou_span_period": 60,
    "ema_exponent": 2.3832,
    "bollinger_exponent": 1.1217,
    "macd_exponent": 1.091,
    "rsi_exponent": 1.6236,
    "vwap_exponent": 2.3937,
    "ichimoku_exponent": 1.0628,
    "selling_exponent": 4.2633,
    "indicator_config": {
      "strategy_mode": "mean_reversion",
      "buying_exponent": 1.8626,
      "adx_filter_min": 33.3925,
      "regime_adx_threshold": 37.9244,
      "rsi_period": 14,
      "macd_fast": 37,
      "macd_slow": 86,
      "macd_signal": 9,
      "adx_period": 14,
      "bollinger_stddev": 2.0
    }
  },
  "backtest": {
    "initial_balance": 10000.0,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0
  },
  "monte_carlo": {
    "initial_balance": 10000.0,
    "iterations": 1000,
    "horizon_steps": 8760,
    "broker_fee_bps": 6.0,
    "slippage_bps": 10.0,
    "trades_per_step": 0.05
  }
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

fn should_use_advanced_payload(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty() && trimmed != "{}"
}

/// Parse `POST /api/bots`'s response into `(message, bot_id)`.
///
/// The id is needed to attach the risk limits from the form's "Risk management"
/// step (`POST /api/risk/limits` is scoped by bot id), so it is returned
/// alongside the human message rather than discarded. It stays `Option` because
/// older/edge responses may only carry a message.
fn parse_bot_create_response(text: &str) -> Result<(String, Option<String>), String> {
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        if value.get("success").and_then(|v| v.as_bool()) == Some(false) {
            if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                return Err(error.to_string());
            }
        }
        let bot_id = value
            .get("bot_id")
            .or_else(|| value.get("id"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
            return Ok((message.to_string(), bot_id));
        }
        if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
            return Ok((format!("Bot created: {name}"), bot_id));
        }
        return Ok(("Bot created.".to_string(), bot_id));
    }
    Ok(("Bot created.".to_string(), None))
}

fn broker_requires_credentials(broker: &str) -> bool {
    !matches!(
        broker.trim().to_ascii_lowercase().as_str(),
        "pancakeswap" | "sushiswap" | "onchain" | "wallet"
    )
}

/// Venues that are "your wallet" to the user. The trading engine picks
/// among them (cheapest DEX route for spot, the perps protocol for
/// leverage), so the app shows them under one name.
pub fn is_wallet_venue(broker: &str) -> bool {
    matches!(
        broker.trim().to_ascii_lowercase().as_str(),
        "wallet" | "hyperliquid" | "hl" | "onchain" | "pancakeswap" | "sushiswap" | "gmx" | "gmx_v2" | "gmxv2"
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advanced_payload_is_used_when_non_empty() {
        assert!(should_use_advanced_payload(r#"{"name":"advanced"}"#));
    }

    /// The create response's `bot_id` is what scopes the risk-limits POST, so
    /// it must survive parsing rather than being dropped for the message alone.
    #[test]
    fn create_response_yields_message_and_bot_id() {
        let (msg, id) = parse_bot_create_response(
            r#"{"success":true,"bot_id":"11111111-2222-3333-4444-555555555555","message":"Bot created."}"#,
        )
        .unwrap();
        assert_eq!(msg, "Bot created.");
        assert_eq!(id.as_deref(), Some("11111111-2222-3333-4444-555555555555"));
    }

    #[test]
    fn create_response_without_bot_id_still_parses() {
        let (msg, id) = parse_bot_create_response(r#"{"success":true,"message":"Bot created."}"#).unwrap();
        assert_eq!(msg, "Bot created.");
        assert!(id.is_none());
    }

    #[test]
    fn create_response_surfaces_server_error() {
        let err = parse_bot_create_response(r#"{"success":false,"error":"acknowledge_live_risk"}"#)
            .unwrap_err();
        assert_eq!(err, "acknowledge_live_risk");
    }

    /// Risk limits are stored by the risk layer under their own scope, NOT on
    /// the bot row. They must never reach `/api/bots` — neither at the payload
    /// root nor smuggled inside `indicator_config`.
    #[test]
    fn risk_limits_never_leak_into_the_bot_payload() {
        let mut form = BotFormState::default();
        form.broker = "binance_spot".into();
        form.symbol = "BTCUSDT".into();
        form.quantity = "1".into();
        form.risk = RiskForm {
            max_total_exposure_pct: "80".into(),
            max_single_position_pct: "15".into(),
            daily_dd_halt_pct: "3".into(),
            require_stop_loss: true,
            breaker_action: "halt_only".into(),
            ..Default::default()
        };

        let payload = bot_payload_from_form(&form).expect("payload builds");
        assert!(payload.get("risk").is_none(), "risk must not ride on the bot payload");

        // Nothing risk-shaped anywhere in the serialized body, including the
        // indicator_config blob.
        let serialized = payload.to_string();
        for key in [
            "max_total_exposure_pct",
            "max_single_position_pct",
            "daily_dd_halt_pct",
            "require_stop_loss",
            "breaker_action",
        ] {
            assert!(
                !serialized.contains(key),
                "`{key}` leaked into the /api/bots body: {serialized}"
            );
        }
    }

    /// The risk step is bot-type agnostic, so the payload must stay clean for
    /// every bot type — not just the default `signal` one.
    #[test]
    fn risk_limits_stay_out_of_the_payload_for_every_bot_type() {
        for bot_type in ["signal", "grid", "cash_carry", "funding_fade"] {
            let mut form = BotFormState::default();
            form.broker = "binance_spot".into();
            form.symbol = "BTCUSDT".into();
            form.quantity = "1".into();
            form.bot_type = bot_type.to_string();
            form.grid_lower_price = "1".into();
            form.grid_upper_price = "2".into();
            form.risk = RiskForm {
                peak_dd_halt_pct: "10".into(),
                ..Default::default()
            };
            let payload = bot_payload_from_form_or_default(&form);
            assert!(
                !payload.to_string().contains("peak_dd_halt_pct"),
                "risk leaked for bot_type={bot_type}"
            );
        }
    }

    #[test]
    fn advanced_payload_is_not_used_when_blank_or_empty_object() {
        assert!(!should_use_advanced_payload(""));
        assert!(!should_use_advanced_payload("   "));
        assert!(!should_use_advanced_payload("{}"));
        assert!(!should_use_advanced_payload("  {}  "));
    }

    fn form_of(raw: &str) -> BotFormState {
        let v: Value = serde_json::from_str(raw).expect("preset is valid JSON");
        let mut f = BotFormState::default();
        apply_payload_to_form(&mut f, &v);
        f
    }

    /// The sync effect compares the box and the form-mirror through
    /// `apply_payload_to_form`. For a preset to be preserved (not flattened) and
    /// for the effect to terminate, `apply(build(apply(preset))) == apply(preset)`
    /// must hold. This proves that round-trip identity for every shipped preset.
    #[test]
    fn presets_round_trip_through_form_without_drift() {
        for raw in [
            advanced_trend_payload(),
            advanced_swing_payload(),
            advanced_scalping_payload(),
            advanced_example_payload(),
        ] {
            let from_preset = form_of(&raw);
            let rebuilt = bot_payload_from_form_or_default(&from_preset);
            let mut from_rebuilt = BotFormState::default();
            apply_payload_to_form(&mut from_rebuilt, &rebuilt);
            assert_eq!(
                from_preset, from_rebuilt,
                "preset did not round-trip: {raw}"
            );
        }
    }

    /// The preset's pair must actually reach the form (the original bug: a preset
    /// loaded a symbol the form never saw).
    #[test]
    fn presets_carry_their_symbol_into_the_form() {
        assert_eq!(form_of(&advanced_trend_payload()).symbol, "DOGEUSDT");
        assert_eq!(form_of(&advanced_swing_payload()).symbol, "SOLUSDT");
        assert_eq!(form_of(&advanced_scalping_payload()).symbol, "LINKUSDT");
        assert_eq!(form_of(&advanced_example_payload()).symbol, "AVAXUSDT");
    }

    /// Indicator keys with no dedicated form field must survive in the blob, and
    /// the dedicated ones must land in their fields.
    #[test]
    fn preset_indicator_config_splits_correctly() {
        let f = form_of(&advanced_trend_payload());
        assert_eq!(f.strategy_mode, "trend_follow");
        assert_eq!(f.timeframe, "1h");
        // macd_signal / adx_period / bollinger_stddev have no form field → blob.
        let blob: Value = serde_json::from_str(&f.indicator_config)
            .expect("blob is valid JSON");
        assert!(blob.get("macd_signal").is_some());
        assert!(blob.get("bollinger_stddev").is_some());
        // dedicated keys must NOT remain in the blob (they own form fields).
        assert!(blob.get("strategy_mode").is_none());
        assert!(blob.get("rsi_period").is_none());
    }

    /// The invariant the sync effect actually relies on: normalising a form
    /// through JSON and back is *idempotent*. The effect compares both the box
    /// and the form-mirror through `apply_payload_to_form`, so it only needs the
    /// SECOND pass to be a fixed point (the first pass may canonicalise number
    /// formatting, e.g. "1.0" → "1"). Idempotency here guarantees the effect
    /// converges and never rewrites the box in a loop.
    #[test]
    fn form_normalisation_is_idempotent() {
        let normalise = |f: &BotFormState| -> BotFormState {
            let mut out = BotFormState::default();
            apply_payload_to_form(&mut out, &bot_payload_from_form_or_default(f));
            out
        };
        let mut f = BotFormState::default();
        f.name = "My ETH bot".to_string();
        f.broker = "binance_spot".to_string();
        f.symbol = "ETHUSDT".to_string();
        f.quantity = "100".to_string();
        f.timeframe = "1h".to_string();
        f.strategy_mode = "adaptive".to_string();
        f.rsi_period = "14".to_string();

        let once = normalise(&f);
        let twice = normalise(&once);
        assert_eq!(once, twice, "normalisation must reach a fixed point");
    }

    #[test]
    fn exit_amount_is_sent_as_a_fraction_and_read_back() {
        let mut form = BotFormState::default();
        form.broker = "binance_spot".into();
        form.symbol = "BTCUSDT".into();
        form.quantity = "1".into();
        // Blank: nothing is sent, so the bot sells all its coins.
        assert!(bot_payload_from_form(&form).unwrap().get("exit_sell_fraction").is_none());

        form.exit_sell_pct = "29".into();
        let payload = bot_payload_from_form(&form).unwrap();
        assert_eq!(payload["exit_sell_fraction"].as_f64(), Some(0.29));
        let mut back = BotFormState::default();
        apply_payload_to_form(&mut back, &payload);
        assert_eq!(back.exit_sell_pct, "29");
        // Saved bots keep it inside `indicator_config`.
        let saved = serde_json::json!({ "indicator_config": { "exit_sell_fraction": 0.5 } });
        apply_payload_to_form(&mut back, &saved);
        assert_eq!(back.exit_sell_pct, "50");

        for bad in ["0", "-5", "101", "abc"] {
            form.exit_sell_pct = bad.into();
            assert!(bot_payload_from_form(&form).is_err(), "{bad}");
        }
    }

    /// A filled protective-exit form emits a top-level `protective_exit` object
    /// (mirroring `regime_filter`), converting every percent → fraction and
    /// building the scale-out ladder from the non-empty rung rows.
    #[test]
    fn protective_exit_emits_fractions_and_ladder() {
        let mut form = BotFormState::default();
        form.broker = "binance_spot".into();
        form.symbol = "BTCUSDT".into();
        form.quantity = "1".into();
        form.pe_enabled = true;
        form.pe_stop_loss_pct = "5".into(); // 5% → 0.05
        form.pe_stop_close_fraction = "100".into(); // 100% → 1.0
        form.pe_take_profit_pct = "10".into(); // → 0.10
        form.pe_trailing_activate_pct = "3".into(); // → 0.03
        form.pe_trailing_distance_pct = "2".into(); // → 0.02
        form.pe_break_even_after_pct = "3".into(); // → 0.03
        form.pe_max_hold_bars = "100".into();
        form.pe_max_hold_secs = "86400".into();
        // Two active rungs; rung 3 left blank.
        form.pe_tp1_pct = "2".into();
        form.pe_tp1_close = "50".into();
        form.pe_tp2_pct = "5".into();
        form.pe_tp2_close = "".into(); // blank close → defaults to 1.0

        let payload = bot_payload_from_form(&form).expect("payload builds");
        let pe = payload
            .get("protective_exit")
            .expect("protective_exit is emitted at the top level")
            .as_object()
            .expect("protective_exit is an object");

        assert_eq!(pe.get("enabled").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(pe.get("stop_loss_pct").and_then(|v| v.as_f64()), Some(0.05));
        assert_eq!(pe.get("stop_close_fraction").and_then(|v| v.as_f64()), Some(1.0));
        assert_eq!(pe.get("take_profit_pct").and_then(|v| v.as_f64()), Some(0.10));
        assert_eq!(pe.get("trailing_activate_pct").and_then(|v| v.as_f64()), Some(0.03));
        assert_eq!(pe.get("trailing_distance_pct").and_then(|v| v.as_f64()), Some(0.02));
        assert_eq!(pe.get("break_even_after_pct").and_then(|v| v.as_f64()), Some(0.03));
        assert_eq!(pe.get("max_hold_bars").and_then(|v| v.as_u64()), Some(100));
        assert_eq!(pe.get("max_hold_secs").and_then(|v| v.as_u64()), Some(86400));

        let ladder = pe
            .get("take_profit_ladder")
            .and_then(|v| v.as_array())
            .expect("ladder is an array");
        assert_eq!(ladder.len(), 2, "only the two non-empty rungs are emitted");
        assert_eq!(ladder[0].get("pct").and_then(|v| v.as_f64()), Some(0.02));
        assert_eq!(ladder[0].get("close_fraction").and_then(|v| v.as_f64()), Some(0.5));
        assert_eq!(ladder[1].get("pct").and_then(|v| v.as_f64()), Some(0.05));
        assert_eq!(
            ladder[1].get("close_fraction").and_then(|v| v.as_f64()),
            Some(1.0),
            "blank close% defaults to a full (1.0) close"
        );

        // Round-trips faithfully back into the form (fraction → percent).
        let mut back = BotFormState::default();
        apply_payload_to_form(&mut back, &payload);
        assert!(back.pe_enabled);
        assert_eq!(back.pe_stop_loss_pct, "5");
        assert_eq!(back.pe_take_profit_pct, "10");
        assert_eq!(back.pe_tp1_pct, "2");
        assert_eq!(back.pe_tp1_close, "50");
        assert_eq!(back.pe_tp2_pct, "5");
        assert_eq!(back.pe_tp2_close, "100");
    }

    /// With protective exits disabled, no `protective_exit` key may appear
    /// anywhere in the bot payload — for any bot type.
    #[test]
    fn protective_exit_absent_when_disabled() {
        for bot_type in ["signal", "grid", "cash_carry", "funding_fade"] {
            let mut form = BotFormState::default();
            form.broker = "binance_spot".into();
            form.symbol = "BTCUSDT".into();
            form.quantity = "1".into();
            form.bot_type = bot_type.to_string();
            form.grid_lower_price = "1".into();
            form.grid_upper_price = "2".into();
            // Values present but the master switch is off → nothing emitted.
            form.pe_enabled = false;
            form.pe_stop_loss_pct = "5".into();
            form.pe_take_profit_pct = "10".into();

            let payload = bot_payload_from_form_or_default(&form);
            assert!(
                payload.get("protective_exit").is_none(),
                "protective_exit leaked while disabled for bot_type={bot_type}"
            );
            assert!(
                !payload.to_string().contains("protective_exit"),
                "protective_exit string leaked for bot_type={bot_type}"
            );
        }
    }

    /// Enabled but with no trigger filled in must still omit the object — an
    /// empty section must not ride on the payload.
    #[test]
    fn protective_exit_omitted_when_enabled_but_empty() {
        let mut form = BotFormState::default();
        form.broker = "binance_spot".into();
        form.symbol = "BTCUSDT".into();
        form.quantity = "1".into();
        form.pe_enabled = true; // on, but every trigger blank
        let payload = bot_payload_from_form(&form).expect("payload builds");
        assert!(payload.get("protective_exit").is_none());
    }

    // ── Volatility / volume trading filter ────────────────────────────────

    fn base_form() -> BotFormState {
        let mut form = BotFormState::default();
        form.broker = "binance_spot".into();
        form.symbol = "BTCUSDT".into();
        form.quantity = "1".into();
        form
    }

    /// A filled filter emits a top-level `market_filter` object with volatility
    /// bounds converted from PERCENT (UI) to FRACTIONS (server) and volume
    /// bounds passed through in their metric's own unit.
    #[test]
    fn market_filter_emits_fractions_for_volatility_and_raw_volume() {
        let mut form = base_form();
        form.mf_enabled = true;
        form.mf_volatility_metric = "atr_percent".into();
        form.mf_volatility_lookback_bars = "14".into();
        form.mf_min_volatility = "0.5".into(); // 0.5% → 0.005
        form.mf_max_volatility = "4".into(); //   4%  → 0.04
        form.mf_volume_metric = "relative".into();
        form.mf_volume_lookback_bars = "20".into();
        form.mf_min_volume = "0.8".into(); // a ratio: verbatim
        form.mf_block_exits = true;

        let payload = bot_payload_from_form(&form).expect("payload builds");
        let mf = payload
            .get("market_filter")
            .expect("market_filter is emitted at the top level")
            .as_object()
            .expect("market_filter is an object");

        assert_eq!(mf.get("enabled").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(
            mf.get("volatility_metric").and_then(|v| v.as_str()),
            Some("atr_percent")
        );
        assert_eq!(
            mf.get("volume_metric").and_then(|v| v.as_str()),
            Some("relative")
        );
        assert_eq!(
            mf.get("volatility_lookback_bars").and_then(|v| v.as_u64()),
            Some(14)
        );
        let f = |k: &str| mf.get(k).and_then(|v| v.as_f64()).unwrap();
        assert!((f("min_volatility") - 0.005).abs() < 1e-12);
        assert!((f("max_volatility") - 0.04).abs() < 1e-12);
        // Volume is NOT divided by 100 — it carries its metric's unit.
        assert!((f("min_volume") - 0.8).abs() < 1e-12);
        assert!(mf.get("max_volume").is_none(), "blank bound must be omitted");
        assert_eq!(mf.get("block_exits").and_then(|v| v.as_bool()), Some(true));
    }

    /// With the master switch off, nothing filter-shaped may ride on the body
    /// for any bot type — even with values left in the fields.
    #[test]
    fn market_filter_absent_when_disabled() {
        for bot_type in ["signal", "grid", "cash_carry", "funding_fade"] {
            let mut form = base_form();
            form.bot_type = bot_type.to_string();
            form.grid_lower_price = "1".into();
            form.grid_upper_price = "2".into();
            form.mf_enabled = false;
            form.mf_min_volatility = "40".into();
            form.mf_min_volume = "0.8".into();

            let payload = bot_payload_from_form_or_default(&form);
            assert!(
                payload.get("market_filter").is_none(),
                "market_filter leaked while disabled for bot_type={bot_type}"
            );
            assert!(
                !payload.to_string().contains("market_filter"),
                "market_filter string leaked for bot_type={bot_type}"
            );
        }
    }

    /// Enabled but with no bound filled in must omit the object — shipping a
    /// config that gates nothing would just be noise on the bot.
    #[test]
    fn market_filter_omitted_when_enabled_but_empty() {
        let mut form = base_form();
        form.mf_enabled = true;
        let payload = bot_payload_from_form(&form).expect("payload builds");
        assert!(payload.get("market_filter").is_none());
    }

    /// The emit → hydrate round-trip must land back on the same UI values, for
    /// both the create-payload shape (root key) and the persisted-bot shape
    /// (nested under `indicator_config`).
    #[test]
    fn sentiment_gate_is_absent_until_enabled() {
        let form = base_form();
        let payload = bot_payload_from_form(&form).expect("payload builds");
        assert!(payload.get("sentiment_filter").is_none());
    }

    /// Switching off a stored gate must be sent explicitly: the update path
    /// keeps whatever block it isn't given.
    #[test]
    fn disabling_a_stored_sentiment_gate_sends_enabled_false() {
        let mut form = base_form();
        form.sf_loaded = true;
        form.sf_enabled = false;
        let payload = bot_payload_from_form(&form).expect("payload builds");
        assert_eq!(payload["sentiment_filter"], serde_json::json!({ "enabled": false }));
    }

    #[test]
    fn sentiment_gate_round_trips_through_hydration() {
        let mut form = base_form();
        form.sf_enabled = true;
        form.sf_max_index = "80".into();
        form.sf_min_confidence = "50".into();
        form.sf_avoid_crowded_longs = true;
        let payload = bot_payload_from_form(&form).expect("payload builds");
        let sf = payload.get("sentiment_filter").expect("emitted").clone();
        assert_eq!(sf["max_index"], 80.0);
        assert!(sf.get("min_index").is_none(), "blank bounds are omitted, not zero");
        assert_eq!(sf["when_unavailable"], "hold");

        let bot = serde_json::json!({ "indicator_config": { "sentiment_filter": sf } });
        let mut back = BotFormState::default();
        apply_payload_to_form(&mut back, &bot);
        assert!(back.sf_enabled && back.sf_loaded && back.sf_avoid_crowded_longs);
        assert_eq!(back.sf_max_index, "80");
        assert_eq!(back.sf_min_index, "");
        assert_eq!(back.sf_min_confidence, "50");
        assert!(!back.sf_allow_when_unavailable);
        assert!(market_condition_summary(&back).contains("no more than 80"));
    }

    #[test]
    fn market_filter_round_trips_through_hydration() {
        let mut form = base_form();
        form.mf_enabled = true;
        form.mf_volatility_metric = "annualized_realized".into();
        form.mf_volatility_lookback_bars = "45".into();
        form.mf_min_volatility = "40".into();
        form.mf_max_volatility = "150".into();
        form.mf_volume_metric = "quote_notional".into();
        form.mf_volume_lookback_bars = "10".into();
        form.mf_min_volume = "1000000".into();

        let payload = bot_payload_from_form(&form).expect("payload builds");

        for nested in [false, true] {
            let bot = if nested {
                // Persisted shape: the server stores it inside indicator_config.
                serde_json::json!({
                    "indicator_config": {
                        "market_filter": payload.get("market_filter").unwrap().clone()
                    }
                })
            } else {
                payload.clone()
            };
            let mut back = BotFormState::default();
            apply_payload_to_form(&mut back, &bot);

            assert!(back.mf_enabled, "nested={nested}");
            assert_eq!(back.mf_volatility_metric, "annualized_realized");
            assert_eq!(back.mf_volatility_lookback_bars, "45");
            assert_eq!(back.mf_min_volatility, "40");
            assert_eq!(back.mf_max_volatility, "150");
            assert_eq!(back.mf_volume_metric, "quote_notional");
            assert_eq!(back.mf_volume_lookback_bars, "10");
            assert_eq!(back.mf_min_volume, "1000000");
            assert_eq!(back.mf_max_volume, "");
            assert!(!back.mf_block_exits);
        }
    }

    /// A bot with no filter must hydrate to "off" rather than inheriting
    /// whatever was in the form before.
    #[test]
    fn hydrating_a_bot_without_a_filter_turns_it_off() {
        let mut form = base_form();
        form.mf_enabled = true;
        form.mf_min_volatility = "40".into();
        apply_payload_to_form(&mut form, &serde_json::json!({ "name": "x" }));
        assert!(!form.mf_enabled);
    }

    #[test]
    fn market_condition_summary_describes_the_live_entry_gates() {
        let mut form = base_form();
        form.regime_enabled = true;
        form.regime_trade_bull_trending = true;
        form.regime_trade_bear_trending = false;
        form.regime_trade_choppy_low_vol = false;
        form.regime_trade_choppy_high_vol = false;
        form.mf_enabled = true;
        form.mf_volatility_metric = "atr_percent".into();
        form.mf_min_volatility = "1".into();
        form.mf_max_volatility = "4".into();
        form.mf_min_volume = "0.8".into();

        assert_eq!(
            market_condition_summary(&form),
            "Open new trades only when regime is bull trend AND ATR is between 1% and 4% AND volume is at least 0.8."
        );
    }
}
